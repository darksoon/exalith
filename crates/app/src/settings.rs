//! Einstellungen als JSON im Konfigurationsordner. Bleibt alles auf dem eigenen Rechner.

use std::path::Path;

use exalith_core::files::{load_json, save_json};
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
    pub worth_selling_ex: f64,
    /// Auch Verkäufer zeigen, die man anschreiben muss.
    pub in_person: bool,
    /// Das Log des Spiels lesen. Nur auf ausdrücklichen Wunsch.
    pub read_log: bool,
    /// Leer: selbst suchen.
    pub log_path: String,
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
            worth_selling_ex: Rules::default().worth_selling_ex,
            in_person: false,
            read_log: false,
            log_path: String::new(),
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

    pub fn load(path: &Path) -> Self {
        load_json(path)
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        save_json(path, self)
    }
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
