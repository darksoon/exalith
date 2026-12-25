//! Einstellungen als JSON im Konfigurationsordner. Bleibt alles auf dem eigenen Rechner.

use std::path::Path;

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
    /// Der geladene Build als PoB-XML.
    pub build: Option<String>,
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
            budget_divine: 1.0,
            worth_selling_ex: Rules::default().worth_selling_ex,
            in_person: false,
            read_log: false,
            log_path: String::new(),
            find_updates: true,
            build: None,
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
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&text).unwrap_or_else(|e| {
            tracing::warn!("Einstellungen nicht lesbar, nehme Vorgaben: {e}");
            // Die kaputte Datei nicht überschreiben, vielleicht steckt noch der Build darin.
            let _ = std::fs::rename(path, path.with_extension("json.defekt"));
            Self::default()
        })
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // Erst daneben schreiben: ein Absturz mittendrin kostet dann nicht die alte Datei.
        let tmp = path.with_extension("json.neu");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, path)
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
