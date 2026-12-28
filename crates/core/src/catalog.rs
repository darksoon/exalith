//! Itemnamen, Eigenschaften und Ligen zum Suchen. Die Listen kommen von der Handelsseite und
//! liegen auf der Platte: gefragt wird höchstens alle [`FRESH`], so lange wie GGG es selbst vorgibt.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use valtrix_poe_data::l10n;
use valtrix_poe_data::trade_data::{self, Lang as GameLang};

use crate::text::{Lang, mod_line};

const DATA: &str = "https://www.pathofexile.com/api/trade2/data";
/// `cache-control: max-age=14400` der Handelsseite.
const FRESH: Duration = Duration::from_secs(4 * 3600);

/// Ein Name, nach dem sich suchen lässt: ein Einzigartiges oder eine Basis.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Nur bei Einzigartigen.
    pub name: Option<String>,
    pub base: String,
}

impl Entry {
    pub fn label(&self, lang: Lang) -> String {
        let show = |en: &str| match lang {
            Lang::De => l10n::name(en, GameLang::De).to_owned(),
            Lang::En => en.to_owned(),
        };
        match &self.name {
            Some(n) => format!("{}, {}", show(n), show(&self.base)),
            None => show(&self.base),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StatEntry {
    /// `explicit.stat_123`
    pub id: String,
    pub label: String,
}

struct Named {
    entry: Entry,
    /// Beide Sprachen klein geschrieben: gesucht wird immer in beiden.
    hay: [String; 2],
}

#[derive(Default)]
pub struct Catalog {
    items: Vec<Named>,
    pub leagues: Vec<String>,
}

impl Catalog {
    /// Von der Platte, wenn frisch, sonst aus dem Netz. Ohne Netz zählt auch der alte Stand.
    pub fn load(dir: &Path) -> Self {
        let read = |what: &str| fetch(dir, what).unwrap_or(Value::Null);
        Self::parse(&read("items"), &read("leagues"))
    }

    fn parse(items: &Value, leagues: &Value) -> Self {
        let lower = |e: &Entry, lang| e.label(lang).to_lowercase();
        Self {
            items: items["result"]
                .as_array()
                .into_iter()
                .flatten()
                .flat_map(|g| g["entries"].as_array().into_iter().flatten())
                // Abwandlungen (Legacy) heißen gleich und kämen sonst doppelt.
                .filter(|e| e["disc"].is_null())
                .filter_map(|e| {
                    let entry = Entry {
                        name: e["name"].as_str().map(str::to_owned),
                        base: e["type"].as_str()?.to_owned(),
                    };
                    let hay = [lower(&entry, Lang::De), lower(&entry, Lang::En)];
                    Some(Named { entry, hay })
                })
                .collect(),
            leagues: leagues["result"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|l| l["realm"] == "poe2")
                .filter_map(|l| l["id"].as_str().map(str::to_owned))
                .collect(),
        }
    }

    /// Ob Items und Ligen da sind. Sonst lohnt ein neuer Versuch.
    pub fn complete(&self) -> bool {
        !self.items.is_empty() && !self.leagues.is_empty()
    }

    /// Die neueste Liga ohne Hardcore; die Handelsseite nennt die neueste zuerst.
    pub fn current_league(&self) -> Option<&str> {
        self.leagues
            .iter()
            .map(String::as_str)
            .find(|l| !matches!(*l, "Standard" | "Hardcore") && !l.starts_with("HC "))
    }

    pub fn items(&self, typed: &str, max: usize) -> Vec<Entry> {
        let words = words(typed);
        let mut found: Vec<(usize, &Named)> = self
            .items
            .iter()
            .filter_map(|n| Some((n.hay.iter().filter_map(|h| rank(h, &words)).min()?, n)))
            .collect();
        found.sort_by_key(|(rank, _)| *rank);
        let mut out: Vec<Entry> = Vec::new();
        for (_, n) in found {
            if out.len() == max {
                break;
            }
            if !out.contains(&n.entry) {
                out.push(n.entry.clone());
            }
        }
        out
    }
}

/// „Allocates …“; danach folgt die Nummer des Knotens.
const ANOINT: &str = "stat_2954116742|";

/// Eigenschaften, deren Text alle getippten Wörter enthält. Summen über das ganze Item zuerst:
/// sie treffen am meisten, was Spieler meinen.
pub fn stats(typed: &str, lang: Lang, max: usize) -> Vec<StatEntry> {
    let words = words(typed);
    let mut found: Vec<(usize, StatEntry)> = trade_data::stat_defs()
        .iter()
        .filter_map(|d| {
            // Salbungen gibt es auf Amuletten; als `explicit` findet die Handelsseite nur Juwelen.
            let kinds = if d.number.starts_with(ANOINT) {
                ["enchant", "explicit", "implicit"]
            } else {
                ["pseudo", "explicit", "implicit"]
            };
            let kind = kinds.into_iter().find(|c| d.has_category(c))?;
            let local = d.en.strip_suffix(" (Local)");
            let en = local.unwrap_or(&d.en);
            let german = pseudo(en).unwrap_or_else(|| mod_line(en, Lang::De));
            let rank = [german.to_lowercase(), en.to_lowercase()]
                .iter()
                .filter_map(|h| rank(h, &words))
                .min()?;
            let mut label = match lang {
                Lang::De => german,
                Lang::En => en.to_owned(),
            }
            .replace('\n', " / ");
            if local.is_some() {
                label.push_str(match lang {
                    Lang::De => " (am Item selbst)",
                    Lang::En => " (on the item itself)",
                });
            }
            let id = format!("{kind}.{}", d.number);
            Some((rank + if kind == "pseudo" { 0 } else { 300 }, StatEntry { id, label }))
        })
        .collect();
    found.sort_by_key(|(rank, _)| *rank);
    // Gleicher Text, mehrere Kennungen: die Suche nimmt sie ohnehin zusammen.
    let mut seen = HashSet::new();
    found
        .into_iter()
        .map(|(_, s)| s)
        .filter(|s| seen.insert(s.label.clone()))
        .take(max)
        .collect()
}

/// Die Summen gibt es nur auf der Handelsseite, das Spiel hat dafür keine deutschen Texte.
fn pseudo(en: &str) -> Option<String> {
    let what = |s: &str| {
        Some(match s {
            "Fire Resistance" => "Feuerwiderstand",
            "Cold Resistance" => "Kältewiderstand",
            "Lightning Resistance" => "Blitzwiderstand",
            "Chaos Resistance" => "Chaoswiderstand",
            "Elemental Resistance" => "Elementarwiderstand",
            "Resistance" => "Widerstand",
            "all Elemental Resistances" => "alle Elementarwiderstände",
            "maximum Life" => "maximales Leben",
            "maximum Mana" => "maximales Mana",
            "maximum Energy Shield" => "maximaler Energieschild",
            "Strength" => "Stärke",
            "Dexterity" => "Geschick",
            "Intelligence" => "Intelligenz",
            "all Attributes" => "alle Attribute",
            _ => return None,
        })
    };
    if let Some(rest) = en.strip_prefix("+#% total ") {
        return Some(format!("+#% {} gesamt", what(rest.trim_start_matches("to "))?));
    }
    let rest = en.strip_prefix("+# total ")?;
    Some(format!("+# {} gesamt", what(rest.trim_start_matches("to "))?))
}

fn words(typed: &str) -> Vec<String> {
    typed.to_lowercase().split_whitespace().map(str::to_owned).collect()
}

/// Kleiner ist besser: erst Treffer am Anfang, dann am Wortanfang, dann kurze Texte.
fn rank(hay: &str, words: &[String]) -> Option<usize> {
    let first = words.first()?;
    if !words.iter().all(|w| hay.contains(w.as_str())) {
        return None;
    }
    // „+#% " davor zählt nicht als Anfang.
    let hay = hay.trim_start_matches(|c: char| !c.is_alphanumeric());
    let place = if hay.starts_with(first.as_str()) {
        0
    } else if hay.contains(&format!(" {first}")) {
        100
    } else {
        200
    };
    Some(place + hay.chars().count().min(99))
}

fn fetch(dir: &Path, what: &str) -> Option<Value> {
    let file: PathBuf = dir.join(format!("handel-{what}.json"));
    let stored = |file: &Path| serde_json::from_slice::<Value>(&std::fs::read(file).ok()?).ok();
    let fresh = std::fs::metadata(&file)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age < FRESH);
    if fresh && let Some(v) = stored(&file) {
        return Some(v);
    }
    match download(what) {
        Ok(v) => {
            let tmp = file.with_extension("neu");
            let saved = std::fs::create_dir_all(dir)
                .and_then(|()| std::fs::write(&tmp, v.to_string()))
                .and_then(|()| std::fs::rename(&tmp, &file));
            if let Err(e) = saved {
                tracing::warn!("{}: {e}", file.display());
            }
            Some(v)
        }
        Err(e) => {
            tracing::warn!("Liste {what}: {e}");
            stored(&file)
        }
    }
}

fn download(what: &str) -> Result<Value, String> {
    let text = ureq::get(format!("{DATA}/{what}"))
        .config()
        .timeout_global(Some(Duration::from_secs(20)))
        .user_agent(crate::USER_AGENT)
        .build()
        .call()
        .and_then(|mut r| r.body_mut().with_config().limit(8 << 20).read_to_string())
        .map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if v["result"].as_array().is_some_and(|r| !r.is_empty()) {
        Ok(v)
    } else {
        Err("leere Antwort".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn catalog() -> Catalog {
        Catalog::parse(
            &json!({"result": [{"id": "accessory", "entries": [
                {"type": "Ruby Ring"},
                {"type": "Heavy Belt"},
                {"type": "Heavy Belt", "name": "Headhunter", "text": "Headhunter Heavy Belt"},
                {"type": "Heavy Belt", "name": "Headhunter", "disc": "legacy"},
            ]}]}),
            &json!({"result": [
                {"id": "HC Neu", "realm": "poe2"}, {"id": "Neu", "realm": "poe2"}, {"id": "Standard", "realm": "poe2"}]}),
        )
    }

    #[test]
    fn names_are_found_in_both_languages() {
        let c = catalog();
        for typed in ["rubin", "ruby ri"] {
            assert_eq!(c.items(typed, 5)[0].base, "Ruby Ring", "{typed}");
        }
        let hh = c.items("headh", 5);
        assert_eq!(hh.len(), 1);
        assert_eq!(hh[0].name.as_deref(), Some("Headhunter"));
        assert!(c.items("", 5).is_empty());
    }

    #[test]
    fn the_newest_softcore_league_is_the_default() {
        assert_eq!(catalog().current_league(), Some("Neu"));
        assert_eq!(Catalog::default().current_league(), None);
    }

    #[test]
    fn stats_are_found_in_both_languages() {
        for typed in ["feuerwid", "fire resistance"] {
            let s = stats(typed, Lang::De, 5);
            assert_eq!(s[0].id, "pseudo.pseudo_total_fire_resistance", "{typed}: {s:?}");
            assert_eq!(s[0].label, "+#% Feuerwiderstand gesamt");
        }
        assert!(
            stats("maximalem leben", Lang::De, 8)
                .iter()
                .any(|s| s.id == "explicit.stat_3299347043")
        );
        assert_eq!(
            stats("allocates burnout", Lang::En, 1)[0].id,
            "enchant.stat_2954116742|35324"
        );
        let spell = stats("more spell damage", Lang::En, 20);
        assert_eq!(spell.iter().filter(|s| s.label == "#% more Spell Damage").count(), 1);
    }
}
