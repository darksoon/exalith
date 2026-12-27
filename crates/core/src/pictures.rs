//! Bilder der Items von GGGs Bildserver, als `data:`-Adresse für die Oberfläche: sie selbst darf nicht ins Netz.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;

use crate::cache::Cache;

const HOST: &str = "https://web.poecdn.com/";
const GOODS: &str = "https://www.pathofexile.com/api/trade2/data/static";
const KEEP: Duration = Duration::from_secs(24 * 3600);
/// Nach einem Fehlschlag nicht bei jedem Tastendruck neu fragen.
const RETRY: Duration = Duration::from_secs(300);
/// Der Preis wartet auf das Bild, also nicht lange.
const PATIENCE: Duration = Duration::from_secs(2);
const MAX_BYTES: u64 = 512 << 10;

pub struct Pictures {
    agent: ureq::Agent,
    loaded: Cache<String, String>,
    /// Adresse je Währung, Rune, Essenz … (englischer Name) und ab wann neu gefragt wird.
    goods: Mutex<Option<(Instant, HashMap<String, String>)>>,
}

impl Default for Pictures {
    fn default() -> Self {
        Self {
            agent: ureq::Agent::config_builder()
                .timeout_global(Some(PATIENCE))
                .max_redirects(0)
                .user_agent(crate::USER_AGENT)
                .build()
                .into(),
            loaded: Cache::new(KEEP, 100),
            goods: Mutex::default(),
        }
    }
}

impl Pictures {
    /// `None`, wenn es kein Bild gibt oder es nicht schnell genug kommt.
    pub fn load(&self, url: &str) -> Option<String> {
        if !url.starts_with(HOST) {
            return None;
        }
        if let Some((_, known)) = self.loaded.get(url) {
            return Some(known);
        }
        let bytes = self
            .agent
            .get(url)
            .call()
            .and_then(|mut r| r.body_mut().with_config().limit(MAX_BYTES).read_to_vec())
            .map_err(|e| tracing::warn!("Bild: {e}"))
            .ok()?;
        let data = format!("data:{};base64,{}", kind(&bytes)?, STANDARD.encode(&bytes));
        self.loaded.put(url.to_owned(), data.clone());
        Some(data)
    }

    /// Das Bild von etwas, das die Währungsbörse handelt.
    pub fn good(&self, name: &str) -> Option<String> {
        let url = {
            let mut goods = self.goods.lock().unwrap_or_else(PoisonError::into_inner);
            if goods.as_ref().is_none_or(|(until, _)| Instant::now() >= *until) {
                let found = self
                    .agent
                    .get(GOODS)
                    .call()
                    .and_then(|mut r| r.body_mut().with_config().limit(4 << 20).read_to_string())
                    .map_err(|e| tracing::warn!("Bilder: {e}"))
                    .map(|text| addresses(&text))
                    .unwrap_or_default();
                let keep = if found.is_empty() { RETRY } else { KEEP };
                *goods = Some((Instant::now() + keep, found));
            }
            goods.as_ref()?.1.get(name)?.clone()
        };
        self.load(&url)
    }
}

/// Nur echte Bilder, erkannt am Inhalt.
fn kind(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else {
        None
    }
}

fn addresses(text: &str) -> HashMap<String, String> {
    let all: Value = serde_json::from_str(text).unwrap_or_default();
    all["result"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|group| group["entries"].as_array())
        .flatten()
        .filter_map(|e| {
            let path = e["image"].as_str()?.strip_prefix('/')?;
            Some((e["text"].as_str()?.to_owned(), format!("{HOST}{path}")))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pictures_from_the_picture_server() {
        let p = Pictures::default();
        assert_eq!(p.load("https://example.com/a.png"), None);
        assert_eq!(p.load("https://web.poecdn.com.example.com/a.png"), None);
        assert_eq!(kind(b"<svg onload=x>"), None);
        assert_eq!(kind(b"\x89PNG\r\n\x1a\n..."), Some("image/png"));
        assert_eq!(kind(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
    }

    #[test]
    fn addresses_by_english_name() {
        let text = r#"{"result":[{"id":"Currency","entries":[
            {"id":"divine","text":"Divine Orb","image":"/gen/image/x.png"},{"id":"sep","text":"Leer"}]}]}"#;
        let found = addresses(text);
        assert_eq!(found.len(), 1);
        assert_eq!(found["Divine Orb"], "https://web.poecdn.com/gen/image/x.png");
        assert!(addresses("<html>").is_empty());
    }
}
