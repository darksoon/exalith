//! Kurzlebiger Zwischenspeicher: gleiche Fragen gehen nicht zweimal ins Netz.

use std::borrow::Borrow;
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

pub struct Cache<K, V> {
    keep: Duration,
    /// Obergrenze, damit eine lange Sitzung den Speicher nicht füllt.
    max: usize,
    map: Mutex<HashMap<K, (Instant, V)>>,
}

impl<K: Eq + Hash + Clone, V: Clone> Cache<K, V> {
    pub fn new(keep: Duration, max: usize) -> Self {
        Self {
            keep,
            max,
            map: Mutex::default(),
        }
    }

    fn map(&self) -> MutexGuard<'_, HashMap<K, (Instant, V)>> {
        self.map.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Der Wert und sein Alter, solange er frisch ist.
    pub fn get<Q: Eq + Hash + ?Sized>(&self, key: &Q) -> Option<(Duration, V)>
    where
        K: Borrow<Q>,
    {
        let map = self.map();
        let (at, value) = map.get(key)?;
        let age = at.elapsed();
        (age < self.keep).then(|| (age, value.clone()))
    }

    pub fn put(&self, key: K, value: V) {
        let mut map = self.map();
        map.retain(|_, (at, _)| at.elapsed() < self.keep);
        if map.len() >= self.max && !map.contains_key(&key) {
            let oldest = map.iter().min_by_key(|(_, (at, _))| *at).map(|(k, _)| k.clone());
            if let Some(k) = oldest {
                map.remove(&k);
            }
        }
        map.insert(key, (Instant::now(), value));
    }

    pub fn forget<Q: Eq + Hash + ?Sized>(&self, key: &Q)
    where
        K: Borrow<Q>,
    {
        self.map().remove(key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_expire_and_the_oldest_makes_room() {
        let c = Cache::new(Duration::from_millis(40), 2);
        c.put("a".to_owned(), 1);
        std::thread::sleep(Duration::from_millis(2));
        c.put("b".to_owned(), 2);
        c.put("c".to_owned(), 3);
        assert!(c.get("a").is_none());
        assert_eq!(c.get("b").map(|(_, v)| v), Some(2));
        c.forget("b");
        assert!(c.get("b").is_none());
        std::thread::sleep(Duration::from_millis(50));
        assert!(c.get("c").is_none());
    }
}
