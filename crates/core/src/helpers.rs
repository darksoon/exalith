//! Weitere Rechenkerne auf eigenen Threads. Ein Kern gehört fest zu seinem Thread und braucht
//! einige Sekunden zum Starten. Darum starten die Helfer zusammen mit dem Hauptkern und bleiben,
//! bis der Charakter fertig gerechnet ist. Fällt einer aus, rechnen die übrigen seinen Teil.

use std::collections::VecDeque;
use std::num::NonZero;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

use valtrix_pobcalc::{Engine, STACK_SIZE};

use crate::check::{CheckError, pob};

type Job = Box<dyn FnOnce(&mut Engine) + Send>;

/// Mehr bringen kaum noch etwas.
const MOST: usize = 3;
/// Soviel braucht ein Helfer beim Rechnen höchstens, in MB.
const MEMORY: u64 = 600;
/// Soviel bleibt für das Spiel und den Hauptkern frei, in MB.
const SPARE: u64 = 2500;

/// Wie viele Helfer der Rechner verträgt: zusammen mit dem Hauptkern höchstens die Hälfte der
/// Kerne, denn das Spiel läuft nebenher. `free` ist der freie Speicher in MB.
pub fn affordable(free: Option<u64>) -> usize {
    let cores = thread::available_parallelism().map_or(1, NonZero::get);
    fitting(cores, free)
}

/// Freier Speicher in MB, soweit er sich ohne Systemaufruf erfahren lässt.
#[cfg(target_os = "linux")]
pub fn free_memory() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = text.lines().find_map(|l| l.strip_prefix("MemAvailable:"))?;
    let kb: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    Some(kb / 1024)
}
#[cfg(not(target_os = "linux"))]
pub fn free_memory() -> Option<u64> {
    None
}

fn fitting(cores: usize, free: Option<u64>) -> usize {
    let memory = free.map_or(1, |mb| mb.saturating_sub(SPARE) / MEMORY);
    (cores / 2)
        .saturating_sub(1)
        .min(usize::try_from(memory).unwrap_or(MOST))
        .min(MOST)
}

#[derive(Default)]
struct Queue {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Default)]
struct State {
    jobs: VecDeque<Job>,
    closed: bool,
}

impl Queue {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Der nächste Auftrag, sobald einer da ist. `None`: es kommt keiner mehr.
    fn wait(&self) -> Option<Job> {
        let mut state = self.lock();
        loop {
            if state.closed {
                return None;
            }
            if let Some(job) = state.jobs.pop_front() {
                return Some(job);
            }
            state = self.changed.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

#[derive(Default)]
pub(crate) struct Helpers {
    queue: Arc<Queue>,
    threads: Vec<JoinHandle<()>>,
}

/// Ergebnisse, die noch gerechnet werden.
pub(crate) struct Pending<T> {
    results: Receiver<(usize, T)>,
    many: usize,
}

impl Helpers {
    pub fn start(xml: &str, many: usize) -> Self {
        let queue = Arc::<Queue>::default();
        let spawn = |_| {
            let (queue, xml) = (Arc::clone(&queue), xml.to_owned());
            let spawned = thread::Builder::new().stack_size(STACK_SIZE).spawn(move || {
                let started = Engine::new().and_then(|mut e| e.load(&xml, &[]).map(|()| e));
                match started {
                    Ok(mut engine) => {
                        while let Some(job) = queue.wait() {
                            job(&mut engine);
                        }
                    }
                    Err(e) => tracing::warn!("Rechenhelfer: {e}"),
                }
            });
            spawned.inspect_err(|e| tracing::warn!("Rechenhelfer: {e}")).ok()
        };
        let threads = (0..many).filter_map(spawn).collect();
        Self { queue, threads }
    }

    /// Reiht Aufträge ein. Gerechnet wird, sobald ein Helfer frei ist, spätestens in `finish`.
    pub fn submit<T: Send + 'static>(
        &self,
        jobs: impl IntoIterator<Item = impl FnOnce(&mut Engine) -> T + Send + 'static>,
    ) -> Pending<T> {
        let (send, results) = channel();
        let mut many = 0;
        let mut state = self.queue.lock();
        for (at, job) in jobs.into_iter().enumerate() {
            let send = send.clone();
            many += 1;
            state.jobs.push_back(Box::new(move |engine| {
                // Wartet niemand mehr darauf, ist das Ergebnis überflüssig.
                let _ = send.send((at, job(engine)));
            }));
        }
        drop(state);
        self.queue.changed.notify_all();
        Pending { results, many }
    }

    /// Rechnet mit, bis nichts mehr offen ist, und liefert alles in der Reihenfolge der Aufträge.
    pub fn finish<T>(&self, engine: &mut Engine, pending: Pending<T>) -> Result<Vec<T>, CheckError> {
        loop {
            let job = self.queue.lock().jobs.pop_front();
            let Some(job) = job else { break };
            job(engine);
        }
        // Endet, sobald der letzte Auftrag erledigt oder mit seinem Helfer abgestürzt ist.
        let mut done: Vec<_> = pending.results.iter().collect();
        if done.len() < pending.many {
            return Err(pob("Rechenhelfer abgestürzt"));
        }
        done.sort_by_key(|(at, _)| *at);
        Ok(done.into_iter().map(|(_, result)| result).collect())
    }
}

impl Drop for Helpers {
    fn drop(&mut self) {
        let mut state = self.queue.lock();
        state.closed = true;
        state.jobs.clear();
        drop(state);
        self.queue.changed.notify_all();
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers_leave_room_for_the_game() {
        assert_eq!(fitting(16, Some(16_000)), 3);
        assert_eq!(fitting(8, Some(16_000)), 3);
        assert_eq!(fitting(6, Some(16_000)), 2);
        assert_eq!(fitting(4, Some(16_000)), 1);
        assert_eq!(fitting(2, Some(16_000)), 0);
        assert_eq!(fitting(1, None), 0);
        assert_eq!(fitting(16, Some(3800)), 2);
        assert_eq!(fitting(16, Some(2000)), 0);
        // Unbekannter Speicher: vorsichtig sein.
        assert_eq!(fitting(16, None), 1);
    }
}
