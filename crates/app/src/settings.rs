//! Einstellungen als JSON im Konfigurationsordner. Bleibt alles auf dem eigenen Rechner.

use std::path::Path;

use exalith_core::files::{load_json, save_json};
use exalith_core::filter::{Gear, Wish};
use exalith_core::planner::Budget;
use exalith_core::text::Lang;
use exalith_core::verdict::{Goal, Phase, Rules};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lang: Lang,
    pub goal: Goal,
    pub phase: Phase,
    /// Leer: die aktuelle Liga.
    pub league: String,
    pub hotkey: String,
    /// Öffnet und schließt den Berater im Spiel.
    pub advisor_key: String,
    /// Merkt sich das Item unter der Maus für die Kiste.
    pub keep_key: String,
    /// Beim Merken von Währung die offene Währungstruhe vom Bildschirm ablesen.
    pub read_tab: bool,
    pub budget_divine: f64,
    /// Das Budget in Exalted. Ist es gesetzt, gilt es statt `budget_divine`.
    pub budget_exalted: Option<f64>,
    pub worth_selling_ex: f64,
    /// Auch Verkäufer zeigen, die man anschreiben muss.
    pub in_person: bool,
    /// Das Log des Spiels lesen. Nur auf ausdrücklichen Wunsch.
    pub read_log: bool,
    /// Leer: selbst suchen.
    pub log_path: String,
    /// Lootfilter: billigere Waren verschwinden, in Exalted.
    pub filter_least: f64,
    pub filter_gear: Gear,
    /// Währung und Gemmen auch unter der Grenze.
    pub filter_small: bool,
    pub filter_salvage: bool,
    /// Englische Namen.
    pub filter_always: Vec<String>,
    pub filter_never: Vec<String>,
    /// Nummer eines Tons im Spiel oder eine Datei im Ordner des Spiels.
    pub filter_sound: String,
    /// In Prozent.
    pub filter_volume: u32,
    /// Den Filter mit neuen Kursen neu schreiben, solange die App läuft.
    pub filter_fresh: bool,
    /// Beim Start auf GitHub nach einer neuen Version sehen.
    pub find_updates: bool,
    /// Eigenes Konto auf der Handelsseite, `Name#1234`, für die eigenen Angebote.
    pub account: String,
    /// Der geladene Build als PoB-XML.
    pub build: Option<String>,
    /// Datei von Path of Building, der die App folgt. Leer: keiner.
    pub build_file: String,
    /// Wann der Build geladen wurde, in Sekunden seit 1970. 0: unbekannt.
    pub build_since: u64,
    /// Wohin der Spieler den Berater gezogen hat, gezählt ab der Ecke seines Bildschirms.
    pub advisor_spot: Option<(f64, f64)>,
    /// Höher wird der Berater nicht. Leer: so hoch, wie der Inhalt braucht.
    pub advisor_height: Option<f64>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lang: Lang::default(),
            goal: Goal::default(),
            phase: Phase::default(),
            league: String::new(),
            hotkey: "F4".into(),
            advisor_key: "F6".into(),
            keep_key: "F7".into(),
            read_tab: true,
            budget_divine: 1.0,
            budget_exalted: None,
            worth_selling_ex: Rules::default().worth_selling_ex,
            in_person: false,
            read_log: false,
            log_path: String::new(),
            filter_least: 2.0,
            filter_gear: Gear::default(),
            filter_small: false,
            filter_salvage: false,
            filter_always: Vec::new(),
            filter_never: Vec::new(),
            filter_sound: "6".into(),
            filter_volume: 100,
            filter_fresh: true,
            find_updates: true,
            account: String::new(),
            build: None,
            build_file: String::new(),
            build_since: 0,
            advisor_spot: None,
            advisor_height: None,
        }
    }
}

impl Settings {
    pub fn rules(&self) -> Rules {
        Rules {
            goal: self.goal,
            phase: self.phase,
            worth_selling_ex: self.worth_selling_ex,
        }
    }

    pub fn budget(&self) -> Budget {
        self.budget_exalted
            .map_or(Budget::Divine(self.budget_divine), Budget::Exalted)
    }

    pub fn filter(&self) -> Wish {
        Wish {
            least: self.filter_least,
            gear: self.filter_gear,
            small: self.filter_small,
            salvage: self.filter_salvage,
            always: self.filter_always.clone(),
            never: self.filter_never.clone(),
            sound: self.filter_sound.clone(),
            volume: self.filter_volume,
            lang: self.lang,
        }
    }

    pub fn load(path: &Path) -> Self {
        if !path.exists() {
            // Erster Start: in der Sprache des Rechners.
            return Self {
                lang: system_lang(),
                ..Self::default()
            };
        }
        load_json(path)
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        save_json(path, self)
    }
}

/// Deutsch auf deutschen Rechnern, sonst Englisch.
#[cfg(not(windows))]
fn system_lang() -> Lang {
    let set = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|v| !v.is_empty());
    match set {
        Some(v) if v.starts_with("de") => Lang::De,
        _ => Lang::En,
    }
}

#[cfg(windows)]
fn system_lang() -> Lang {
    const GERMAN: u16 = 0x07;
    // SAFETY: der Aufruf hat keine Voraussetzungen. Die unteren zehn Bits nennen die Sprache ohne das Land.
    let id = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
    if id & 0x3ff == GERMAN { Lang::De } else { Lang::En }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_saving_and_a_broken_file() {
        let dir = std::env::temp_dir().join(format!("exalith-test-{}", std::process::id()));
        let path = dir.join("settings.json");
        let s = Settings {
            goal: Goal::Damage,
            budget_divine: 2.5,
            ..Settings::default()
        };
        s.save(&path).unwrap();
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path), s);

        std::fs::write(&path, "{kaputt").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
        assert!(path.with_extension("json.defekt").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unknown_or_missing_fields_are_fine() {
        let s: Settings = serde_json::from_str(r#"{"lang":"en","neu":1}"#).unwrap();
        assert_eq!((s.lang, s.hotkey.as_str()), (Lang::En, "F4"));
        assert!(!s.read_log, "das Log bleibt zu, bis jemand es einschaltet");
    }
}
