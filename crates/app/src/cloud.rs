//! Die Kiste im Konto auf der Website. Aus, bis jemand seinen Schlüssel einträgt.

use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use exalith_core::files;
use exalith_core::site::{self, SITE, SiteError};
use exalith_core::stash::{Kept, Stash};
use exalith_core::text::{self, Lang};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter as _, Manager as _, State};
use tauri_plugin_opener::OpenerExt as _;

use crate::view::KeptView;
use crate::{App, lock};

/// Beim Preiseholen ändert sich die Kiste alle paar Sekunden, geschickt wird sie gesammelt.
const WAIT: Duration = Duration::from_secs(60);
const RETRY: Duration = Duration::from_secs(600);
const FILE: &str = "website.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    key: String,
    /// Die Kiste wurde absichtlich geleert, das Konto weiß es noch nicht.
    emptied: bool,
}

#[derive(Default)]
struct Status {
    key: String,
    emptied: bool,
    sent: Option<SystemTime>,
    problem: Option<SiteError>,
}

pub struct Cloud {
    status: Mutex<Status>,
    wake: Sender<Duration>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CloudView {
    connected: bool,
    /// Millisekunden seit 1970.
    sent: Option<u128>,
    problem: Option<String>,
}

#[derive(Serialize)]
struct Upload<'a> {
    lang: Lang,
    league: &'a str,
    /// Exalted je Divine.
    rate: f64,
    items: Vec<Item<'a>>,
    days: Vec<(u64, f64)>,
}

/// Preise in Divine: Exalted verlieren in jeder Liga schnell an Wert.
#[derive(Serialize)]
struct Item<'a> {
    #[serde(flatten)]
    label: &'a KeptView,
    low: Option<f64>,
    high: Option<f64>,
    rough: bool,
    prices: Vec<(u64, f64)>,
}

impl Cloud {
    pub fn new(app: &App, wake: Sender<Duration>) -> Self {
        let Saved { key, emptied } = files::load_json(&app.beside(FILE));
        let _ = wake.send(WAIT);
        Self {
            status: Mutex::new(Status {
                key,
                emptied,
                ..Status::default()
            }),
            wake,
        }
    }

    fn status(&self) -> MutexGuard<'_, Status> {
        self.status.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Die Kiste hat sich geändert.
    pub fn changed(&self) {
        let _ = self.wake.send(WAIT);
    }

    /// Das letzte Item ist weg. Muss einen Neustart überstehen, sonst bliebe es im Konto stehen.
    pub fn emptied(&self, app: &App) {
        let mut status = self.status();
        if status.key.is_empty() {
            return;
        }
        status.emptied = true;
        if let Err(e) = save(app, &status.key, true) {
            tracing::error!("Kiste im Konto: {e}");
        }
    }

    pub fn view(&self, lang: Lang) -> CloudView {
        let s = self.status();
        let since = |t: SystemTime| t.duration_since(SystemTime::UNIX_EPOCH).ok();
        CloudView {
            connected: !s.key.is_empty(),
            sent: s.sent.and_then(since).map(|d| d.as_millis()),
            problem: s.problem.as_ref().map(|e| text::site_problem(e, lang)),
        }
    }
}

fn upload(stash: &Stash, views: &[KeptView], league: &str, lang: Lang) -> Option<String> {
    let kept = |v: &KeptView| stash.items().iter().find(|k| k.id == v.id);
    let items = views.iter().filter_map(|v| Some(item(v, kept(v)?, league))).collect();
    let total = stash.total(league);
    serde_json::to_string(&Upload {
        lang,
        league,
        rate: total.ex_per_divine,
        items,
        days: stash.history(league).collect(),
    })
    .ok()
}

fn item<'a>(label: &'a KeptView, kept: &Kept, league: &str) -> Item<'a> {
    let range = kept
        .worth(league)
        .and_then(|w| w.range)
        .filter(|r| r.ex_per_divine > 0.0);
    Item {
        label,
        low: range.map(|r| r.low_ex / r.ex_per_divine),
        // Bei einem Mindestpreis zeigt die Website „ab“, wie bei jeder offenen Spanne (über das Fünffache).
        high: range.map(|r| if r.at_least { r.low_ex * 10.0 } else { r.high_ex } / r.ex_per_divine),
        rough: range.is_some_and(|r| r.trust == exalith_core::verdict::Trust::Low),
        prices: kept.history(league).collect(),
    }
}

/// Läuft im eigenen Thread, solange die App läuft.
pub fn run(handle: &AppHandle, inbox: &Receiver<Duration>) {
    let mut last = String::new();
    while let Ok(wait) = inbox.recv() {
        let mut left = wait;
        let started = std::time::Instant::now();
        // Wer gerade verbunden hat, will nicht warten.
        while let Ok(next) = inbox.recv_timeout(left) {
            left = next.min(wait.saturating_sub(started.elapsed()));
        }
        let cloud = handle.state::<Cloud>();
        let (key, emptied, sent) = {
            let s = cloud.status();
            (s.key.clone(), s.emptied, s.sent.is_some())
        };
        if key.is_empty() {
            last.clear();
            continue;
        }
        let app = handle.state::<App>();
        let views = crate::stash_of(&app);
        // Eine leere oder unlesbare Kiste überschreibt nicht, was im Konto schon steht.
        if views.is_empty() && !emptied {
            continue;
        }
        let lang = lock(&app.settings).lang;
        let league = lock(&app.market).league.clone();
        let Some(body) = upload(&lock(&app.stash), &views, &league, lang) else {
            continue;
        };
        let body_id = format!("{key}{body}");
        // Frisch verbunden: auch Unverändertes noch einmal, sonst käme nie eine Bestätigung.
        if sent && body_id == last {
            continue;
        }
        // Inzwischen getrennt: dann geht nichts mehr hinaus.
        if cloud.status().key != key {
            continue;
        }
        let result = site::send(SITE, &key, &body);
        // Wurde das letzte Item während des Sendens gelöscht, steht das alte noch im Konto.
        let settled = views.is_empty() || lock(&app.stash).here(&league).next().is_some();
        let mut status = cloud.status();
        // Zwischendurch getrennt oder neu verbunden: das Ergebnis gehört nicht mehr hierher.
        if status.key != key {
            continue;
        }
        status.problem = result.err();
        match &status.problem {
            None => {
                status.sent = Some(SystemTime::now());
                last = body_id;
                if status.emptied && settled {
                    status.emptied = false;
                    if let Err(e) = save(&app, &key, false) {
                        tracing::error!("Kiste im Konto: {e}");
                    }
                }
            }
            Some(e) => {
                tracing::warn!("Kiste im Konto: {e}");
                if matches!(e, SiteError::Network(_)) {
                    let _ = cloud.wake.send(RETRY);
                }
            }
        }
        drop(status);
        let _ = handle.emit("stash", ());
    }
}

fn save(app: &App, key: &str, emptied: bool) -> Result<(), String> {
    files::save_json(
        &app.beside(FILE),
        &Saved {
            key: key.into(),
            emptied,
        },
    )
    .map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn connect_site(handle: AppHandle, app: State<'_, App>, cloud: State<'_, Cloud>, key: &str) -> Result<(), String> {
    let key = key.trim();
    let lang = lock(&app.settings).lang;
    site::check(SITE, key).map_err(|e| text::site_problem(&e, lang))?;
    // Dasselbe Konto noch einmal: dass die Kiste geleert wurde, weiß es noch nicht.
    let emptied = {
        let s = cloud.status();
        s.key == key && s.emptied
    };
    save(&app, key, emptied)?;
    *cloud.status() = Status {
        key: key.into(),
        emptied,
        ..Status::default()
    };
    let _ = cloud.wake.send(Duration::ZERO);
    let _ = handle.emit("stash", ());
    Ok(())
}

/// Vergisst den Schlüssel. Was im Konto steht, löscht man dort.
#[tauri::command(async)]
pub fn disconnect_site(handle: AppHandle, app: State<'_, App>, cloud: State<'_, Cloud>) -> Result<(), String> {
    save(&app, "", false)?;
    *cloud.status() = Status::default();
    let _ = handle.emit("stash", ());
    Ok(())
}

#[tauri::command]
pub fn open_site(handle: AppHandle, app: State<'_, App>) -> Result<(), String> {
    let lang = lock(&app.settings).lang;
    let url = format!("{SITE}{}/stash/", if lang == Lang::En { "/en" } else { "" });
    handle.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use exalith_core::stash::{self, Worth};
    use exalith_core::verdict::{PriceRange, Rules, Trust};

    #[test]
    fn the_upload_has_what_the_website_reads() {
        let mut stash = Stash::default();
        let text = include_str!("../../core/tests/items/dem-schicksal-zum-trotz.txt");
        stash.add(text, "A").unwrap();
        let now = stash::now();
        let range = PriceRange {
            low_ex: 50.0,
            high_ex: 200.0,
            trust: Trust::High,
            ex_per_divine: 100.0,
            ex_per_chaos: None,
            chaos_rate: None,
            at_least: false,
        };
        let worth = Worth {
            at: now,
            league: "A".into(),
            range: Some(range),
        };
        stash.set_price(1, worth);
        stash.note_total("A", now);
        let view = KeptView::new(&stash.items()[0], None, Rules::default(), 1, Lang::De).unwrap();
        let sent: serde_json::Value = serde_json::from_str(&upload(&stash, &[view], "A", Lang::De).unwrap()).unwrap();
        let day = now / 86_400;
        assert_eq!(sent["days"], serde_json::json!([[day, 2.0]]));
        assert_eq!((&sent["lang"], &sent["rate"]), (&"de".into(), &100.0.into()));
        let item = &sent["items"][0];
        assert_eq!((&item["low"], &item["high"]), (&0.5.into(), &2.0.into()));
        assert_eq!(
            (&item["rough"], &item["keep"]),
            (&false.into(), &serde_json::Value::Null)
        );
        assert_eq!(item["prices"], serde_json::json!([[day, 2.0]]));
        assert!(!item["name"].as_str().unwrap().is_empty() && !item["lines"].as_array().unwrap().is_empty());
    }
}
