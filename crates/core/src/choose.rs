//! Selbst bestimmen, welche Werte eines Items beim Preis zählen.

use serde::{Deserialize, Serialize};
use valtrix_poe_data::trade_data::{category_for_class, has_local_stats, trade_stat};
use valtrix_poe_data::{ItemData, ModKind, Rarity};
use valtrix_pricecheck::filters::SearchFilters;

/// Eine Zeile zum Ankreuzen.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    /// Womit die Auswahl zurückkommt.
    pub id: String,
    pub what: What,
    pub on: bool,
    /// `None`: lässt sich nur an- und abwählen.
    pub min: Option<f64>,
    pub step: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum What {
    /// Eine Zeile des Items, englisch.
    Line(String),
    /// Mehrere Zeilen zusammen: Kennung und Summe.
    Total(String, f64),
    /// Eine Zahl des ganzen Items, etwa Rüstung oder Schaden pro Sekunde.
    Number(String, f64),
}

/// Was angekreuzt ist.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chosen {
    pub picks: Vec<Pick>,
    /// Nur dieselbe Basis, sonst alles derselben Art.
    pub this_base: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pick {
    pub id: String,
    pub min: Option<f64>,
}

/// Die übrigen Summen stehen schon als einzelne Zeile da.
const TOTALS: [&str; 2] = ["pseudo_total_life", "pseudo_total_elemental_resistance"];
const NUMBERS: [&str; 10] = [
    "dps",
    "pdps",
    "edps",
    "block",
    "ar",
    "ev",
    "es",
    "spirit",
    "lvl",
    "rune_sockets",
];

/// Bei Währung, Gemmen und Wegsteinen gibt es nichts zu wählen.
pub(crate) fn has_choice(item: &ItemData) -> bool {
    matches!(item.rarity, Some(Rarity::Magic | Rarity::Rare | Rarity::Unique))
        && !item.flags.unidentified
        && item
            .item_class
            .as_deref()
            .is_some_and(|c| !c.starts_with("Waystone") && category_for_class(c).is_some())
}

/// Ein Druck auf Plus oder Minus soll spürbar sein, egal wie groß die Zahl ist.
fn step(value: f64) -> f64 {
    match value.abs() {
        v if v < 10.0 && v.fract() > 0.0 => 0.1,
        v if v < 20.0 => 1.0,
        v if v < 100.0 => 2.0,
        v if v < 300.0 => 5.0,
        v if v < 1000.0 => 25.0,
        _ => 50.0,
    }
}

/// Alles, was sich ankreuzen lässt, so wie `f` gerade sucht.
pub(crate) fn choices(f: &SearchFilters) -> Vec<Choice> {
    let local = has_local_stats(f.item_class.as_deref().and_then(category_for_class));
    let lines = f.stats.iter().enumerate().filter_map(|(i, s)| {
        // Runen kann jeder tauschen. Was die Handelsseite nicht kennt, fiele still weg.
        if matches!(s.kind, ModKind::Rune | ModKind::Enchant) {
            return None;
        }
        let known = trade_stat(&s.template, s.kind, local)?;
        Some(Choice {
            id: format!("s{i}"),
            what: What::Line(s.text.clone()),
            on: s.enabled,
            min: s.min.filter(|_| !known.presence),
            step: step(s.item_value.unwrap_or_default()),
        })
    });
    let totals = f.totals.iter().enumerate();
    let totals = totals
        .filter(|(_, t)| TOTALS.contains(&t.id.as_str()))
        .map(|(i, t)| Choice {
            id: format!("t{i}"),
            what: What::Total(t.id.clone(), t.value),
            on: t.enabled,
            min: t.min,
            step: step(t.value),
        });
    let numbers = f.props.iter().enumerate();
    let numbers = numbers
        .filter(|(_, p)| NUMBERS.contains(&p.id.as_str()))
        .map(|(i, p)| Choice {
            id: format!("p{i}"),
            what: What::Number(p.id.clone(), p.value),
            on: p.enabled,
            min: p.min.filter(|_| p.id != "rune_sockets"),
            step: step(p.value),
        });
    lines.chain(totals).chain(numbers).collect()
}

/// Sucht nur noch nach dem, was angekreuzt ist.
pub(crate) fn choose(f: &mut SearchFilters, chosen: &Chosen) {
    let pick = |kind: char, i: usize| {
        let id = format!("{kind}{i}");
        chosen.picks.iter().find(|p| p.id == id)
    };
    let least = |p: &Pick, old: Option<f64>| p.min.filter(|m| m.is_finite()).or(old);
    for (i, s) in f.stats.iter_mut().enumerate() {
        let picked = pick('s', i);
        s.enabled = picked.is_some();
        s.min = picked.map_or(s.min, |p| least(p, s.min));
    }
    for (i, t) in f.totals.iter_mut().enumerate() {
        let picked = pick('t', i);
        t.enabled = picked.is_some();
        t.min = picked.map_or(t.min, |p| least(p, t.min));
    }
    for (i, n) in f.props.iter_mut().enumerate() {
        let picked = pick('p', i);
        n.enabled = picked.is_some();
        n.min = picked.map_or(n.min, |p| least(p, n.min));
    }
    f.single_mod = None;
    f.use_base_type = chosen.this_base;
}
