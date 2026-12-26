//! „Meine Kiste“: Items, die sich der Spieler per Taste gemerkt hat, und wann sie im Build etwas bringen.
//!
//! Die Truhe selbst gibt GGG für PoE 2 nicht heraus. Hier steht nur, was der Spieler einzeln kopiert hat.

use serde::{Deserialize, Serialize};
use valtrix_poe_data::{ItemData, client_lang, parse_item};

use crate::check::{Character, CheckError};
use crate::verdict::{Fit, Reason};

/// Jedes Item wird durchgerechnet, irgendwo muss Schluss sein.
const MOST: usize = 300;
const MOST_CHARS: usize = 8000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    pub id: u32,
    /// Der kopierte Text, wie ihn das Spiel geliefert hat.
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stash {
    items: Vec<Kept>,
    /// Kennungen werden nie wieder vergeben, sonst träfe ein altes Ergebnis ein neues Item.
    last_id: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Added {
    New,
    Already,
    Full,
}

/// Was auf einem Item steht, ohne den Build zu fragen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    /// Name, sonst die Basis. Alles im englischen Wortlaut.
    pub name: String,
    pub base: String,
    /// Benötigte Stufe, 0 ohne Anforderung.
    pub level: u32,
    pub lines: Vec<String>,
}

impl Stash {
    pub fn items(&self) -> &[Kept] {
        &self.items
    }

    pub fn add(&mut self, text: &str) -> Result<Added, CheckError> {
        let text = text.trim();
        if text.is_empty() || text.len() > MOST_CHARS {
            return Err(CheckError::Nothing);
        }
        parse_item(text)?;
        if self.items.iter().any(|k| k.text == text) {
            return Ok(Added::Already);
        }
        if self.items.len() >= MOST {
            return Ok(Added::Full);
        }
        self.last_id = self.last_id.wrapping_add(1);
        let id = self.last_id;
        self.items.push(Kept {
            id,
            text: text.to_owned(),
        });
        Ok(Added::New)
    }

    /// `true`, wenn es das Item gab.
    pub fn remove(&mut self, id: u32) -> bool {
        let before = self.items.len();
        self.items.retain(|k| k.id != id);
        self.items.len() < before
    }
}

impl Kept {
    pub fn label(&self) -> Result<Label, CheckError> {
        Ok(label(&parse_item(&self.text)?.item))
    }

    /// Was das Item im Build brächte, wenn man die Stufe dafür hätte. Leer: passt an keinen Platz.
    pub fn fits(&self, character: &Character) -> Result<Vec<Fit>, CheckError> {
        let item = parse_item(&self.text)?.item;
        if item.flags.unidentified {
            return Ok(Vec::new());
        }
        let english = client_lang::to_english(&self.text).map(|(t, _)| t);
        let mut fits = character.fits(english.as_deref().unwrap_or(&self.text), &item.requirements)?;
        fits.retain(|f| crate::check::calculable(&f.slot));
        for f in &mut fits {
            f.missing.retain(|m| !matches!(m, Reason::NeedsLevel { .. }));
        }
        Ok(fits)
    }
}

fn label(item: &ItemData) -> Label {
    let lines = item.mods.iter().flat_map(|m| &m.lines);
    Label {
        name: item.display_name().to_owned(),
        base: item.base_type.clone().unwrap_or_default(),
        level: item.requirements.level.unwrap_or(0),
        lines: lines.map(|l| l.text.clone()).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::{load_json, save_json};

    const ITEM: &str = include_str!("../tests/items/dem-schicksal-zum-trotz.txt");

    #[test]
    fn items_are_kept_once_and_survive_a_restart() {
        let mut s = Stash::default();
        assert_eq!(s.add(ITEM).unwrap(), Added::New);
        assert_eq!(s.add(&format!("{ITEM}\n")).unwrap(), Added::Already);
        assert!(s.add("Hallo").is_err());
        let label = s.items()[0].label().unwrap();
        assert!(
            !label.name.is_empty() && label.level > 0 && !label.lines.is_empty(),
            "{label:?}"
        );

        let dir = std::env::temp_dir().join(format!("exalith-kiste-{}", std::process::id()));
        let path = dir.join("stash.json");
        save_json(&path, &s).unwrap();
        assert_eq!(load_json::<Stash>(&path), s);
        std::fs::write(&path, "{kaputt").unwrap();
        assert_eq!(load_json::<Stash>(&path), Stash::default());
        assert!(path.with_extension("json.defekt").exists());
        std::fs::remove_dir_all(dir).unwrap();

        assert!(s.remove(1) && !s.remove(1));
        s.add(ITEM).unwrap();
        assert_eq!(s.items()[0].id, 2);
    }
}
