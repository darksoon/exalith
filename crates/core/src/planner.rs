//! Upgrade-Planer: je Ausrüstungsplatz Angebote suchen, jedes durch Path of Building
//! rechnen und nach Gewinn pro Divine sortieren.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use serde_json::{Value, json};
use valtrix_pobcalc::TradeWeights;
use valtrix_pricecheck::currency::{Currency, Price, Rates};

use crate::check::{Character, CheckError, Market, lacking, pob};
use crate::listing::{Offer, offer};
use crate::verdict::{Goal, Rules, Verdict, VerdictKind, judge};

pub const SLOTS: [&str; 10] = [
    "Weapon 1",
    "Weapon 2",
    "Helmet",
    "Body Armour",
    "Gloves",
    "Boots",
    "Amulet",
    "Ring 1",
    "Ring 2",
    "Belt",
];

/// So viele Angebote holt die Handelsseite mit einer Anfrage.
const OFFERS: usize = 10;
/// Gibt es mehr Treffer, als die Handelsseite nennt, sind das nur die billigsten. Dann kommt eine
/// zweite Suche ab diesem Anteil am Budget dazu.
const UPPER_BAND: f64 = 0.4;
/// Mehr Bedingungen lehnt die Handelsseite ohne Anmeldung oft als zu komplex ab.
const MAX_STATS: usize = 6;
/// Anteil am mittleren Wurf, den ein Angebot mindestens haben soll.
const MIN_ROLL: f64 = 0.6;
/// Darunter zählt der Preis nicht: sonst gewinnt immer das billigste Mini-Upgrade.
const FREE_DIVINE: f64 = 0.05;
/// Deutlich langsamere Stiefel will niemand kaufen, egal was sie sonst bringen.
const MAX_SPEED_LOSS: f64 = 10.0;
/// Mehr Prozent Schaden oder Überleben darf ein Vorschlag nicht kosten.
const MAX_LOSS: f64 = 5.0;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Suggestion {
    pub slot: String,
    pub seller: String,
    pub name: String,
    pub base: String,
    pub lines: Vec<String>,
    /// Wie der Verkäufer ihn hingeschrieben hat.
    pub price: Price,
    pub price_ex: f64,
    pub price_divine: f64,
    pub score_per_divine: f64,
    pub verdict: Verdict,
    /// Dieselbe Suche auf der Handelsseite.
    pub url: String,
}

#[derive(Debug, Default, Serialize)]
pub struct Plan {
    /// Das meiste Upgrade fürs Geld zuerst.
    pub suggestions: Vec<Suggestion>,
    /// Plätze ohne Ergebnis.
    pub skipped: Vec<Skipped>,
}

#[derive(Debug, Serialize)]
pub struct Skipped {
    pub slot: String,
    /// `None`: es gab schlicht kein Upgrade im Budget.
    #[serde(skip)]
    pub error: Option<CheckError>,
}

/// Zwischenstand, damit die Oberfläche Ergebnisse sofort zeigen kann.
pub enum Step<'a> {
    Searching(&'a str),
    Found(&'a Suggestion),
}

/// Was ein Teil kosten darf.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Budget {
    Divine(f64),
    Exalted(f64),
}

impl Budget {
    fn in_exalted(self, ex_per_divine: f64) -> f64 {
        match self {
            Self::Divine(n) => n * ex_per_divine,
            Self::Exalted(n) => n,
        }
    }
}

/// Für jeden Platz höchstens drei Suchen und zwei Abrufe. Jedes Angebot kommt nur einmal vor, die
/// Gewinne gelten einzeln. `progress` bekommt jeden Zwischenstand.
pub fn plan(
    character: &Character,
    market: &Market,
    rules: Rules,
    budget: Budget,
    slots: &[&str],
    cancel: &AtomicBool,
    mut progress: impl FnMut(Step),
) -> Result<Plan, CheckError> {
    let rates = market.rates()?;
    let mut out = Plan::default();
    let mut taken = HashSet::new();
    for slot in slots {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        progress(Step::Searching(slot));
        let mut skip = |error| {
            out.skipped.push(Skipped {
                slot: (*slot).to_owned(),
                error,
            });
        };
        match best_for_slot(character, market, rules, budget, slot, &rates, &mut taken, cancel) {
            Ok(Some(s)) => {
                progress(Step::Found(&s));
                out.suggestions.push(s);
            }
            Ok(None) => skip(None),
            // Gesperrt oder gedrosselt: weitere Anfragen machen es nur schlimmer.
            Err(e @ CheckError::Market(_)) if out.suggestions.is_empty() => return Err(e),
            Err(e @ CheckError::Market(_)) => {
                skip(Some(e));
                break;
            }
            Err(e) => skip(Some(e)),
        }
    }
    out.suggestions
        .sort_by(|a, b| b.score_per_divine.total_cmp(&a.score_per_divine));
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn best_for_slot(
    character: &Character,
    market: &Market,
    rules: Rules,
    budget: Budget,
    slot: &str,
    rates: &Rates,
    taken: &mut HashSet<String>,
    cancel: &AtomicBool,
) -> Result<Option<Suggestion>, CheckError> {
    let mode = match rules.goal {
        Goal::Damage => "damage",
        Goal::Survival | Goal::Resistances => "defence",
        Goal::Balanced => "both",
    };
    let weights = character.engine.weights(slot, mode).map_err(pob)?;
    let ex_per_divine = rates.rate(Currency::Divine);
    let stats = wanted(&weights, rules.goal);
    // Ohne Kategorie ist der Platz belegt, etwa die zweite Hand neben einem Stab.
    if stats.is_empty() || weights.category.is_empty() {
        return Ok(None);
    }

    // Gab das alte Teil Attribute, die der Build braucht, muss das neue sie auch mitbringen.
    let short = lacking(&character.engine.without(slot).map_err(pob)?);
    let max_ex = budget.in_exalted(ex_per_divine);
    let search = |need: usize, min_ex: f64| {
        let need = need.min(stats.len());
        let body = query(
            &weights.category,
            &stats,
            need,
            short,
            (min_ex, max_ex),
            character.build.level,
        );
        market
            .hits(&body, false, cancel)
            .map(|(_, h)| (h.query_id, h.total, h.ids))
    };
    // (Suche, Angebote daraus)
    let mut offers: Vec<(String, Value)> = Vec::new();
    for need in [3, 2] {
        let (id, total, ids) = search(need, 0.0)?;
        if ids.is_empty() {
            continue;
        }
        let upper = if total > ids.len() {
            Some(search(need, max_ex * UPPER_BAND)?).filter(|(_, _, ids)| !ids.is_empty())
        } else {
            None
        };
        let n = if upper.is_some() { OFFERS / 2 } else { OFFERS };
        for (id, ids) in std::iter::once((id, ids)).chain(upper.map(|(id, _, ids)| (id, ids))) {
            let raw = market.listings(&spread(&ids, n), &id, false, cancel)?;
            offers.extend(raw.into_iter().map(|r| (id.clone(), r)));
        }
        break;
    }
    // Bei Waffen reicht oft eine einzige starke Zeile, etwa „+Stufen für Angriffe“. Solche hat die
    // Suche oben nicht dabei, auch dann nicht, wenn sie gar nichts findet. Klappt es nicht, bleibt es bei dem, was da ist.
    if slot.starts_with("Weapon")
        && let Some(top) = stats.first()
    {
        let body = query(
            &weights.category,
            std::slice::from_ref(top),
            1,
            short,
            (0.0, max_ex),
            character.build.level,
        );
        if let Ok((_, h)) = market.hits(&body, false, cancel)
            && let Ok(raw) = market.listings(&spread(&h.ids, OFFERS / 2), &h.query_id, false, cancel)
        {
            offers.extend(raw.into_iter().map(|r| (h.query_id.clone(), r)));
        }
    }

    let mut best: Option<(f64, Offer, Verdict, f64, String)> = None;
    let (mut calculated, mut failed) = (false, None);
    for (query_id, raw) in offers {
        let Some(o) = offer(&raw).filter(|o| !taken.contains(&o.id)) else {
            continue;
        };
        let price_ex = rates.to_exalted(o.price);
        if price_ex <= 0.0 || price_ex > max_ex * 1.001 {
            continue;
        }
        // Ein Angebot, das PoB nicht versteht, darf den Platz nicht verderben.
        let mut fits = match character.fits(&o.text, &o.needs) {
            Ok(fits) => fits,
            Err(e) => {
                failed = Some(e);
                continue;
            }
        };
        calculated = true;
        fits.retain(|f| f.slot == slot && f.missing.is_empty() && f.change.speed > -MAX_SPEED_LOSS);
        fits.retain(|f| f.change.damage_pct > -MAX_LOSS && f.change.survival_pct > -MAX_LOSS);
        let verdict = judge(Some(&fits), None, rules);
        if !matches!(verdict.kind, VerdictKind::Wear | VerdictKind::Careful) {
            continue;
        }
        let score = verdict.score.unwrap_or(0.0);
        // Ein sauberes Upgrade schlägt eins mit Haken.
        let key = if verdict.kind == VerdictKind::Wear {
            score
        } else {
            score * 0.5
        };
        if best.as_ref().is_none_or(|(k, ..)| key > *k) {
            best = Some((key, o, verdict, price_ex, query_id));
        }
    }
    // Ging kein einziges durch die Rechnung, liegt es nicht am Budget.
    if let Some(e) = failed.filter(|_| !calculated) {
        return Err(e);
    }
    Ok(best.map(|(key, o, verdict, price_ex, query_id)| {
        taken.insert(o.id.clone());
        let price_divine = price_ex / ex_per_divine;
        Suggestion {
            slot: slot.to_owned(),
            seller: o.seller,
            name: o.name,
            base: o.base,
            lines: o.lines,
            price: o.price,
            price_ex,
            price_divine,
            score_per_divine: key / price_divine.max(FREE_DIVINE),
            verdict,
            url: market.url(&query_id),
        }
    }))
}

/// Die wertvollsten Eigenschaften mit einem Mindestwert.
fn wanted(weights: &TradeWeights, goal: Goal) -> Vec<(String, f64)> {
    let mut out = Vec::new();
    if goal == Goal::Resistances {
        out.push(("pseudo.pseudo_total_elemental_resistance".to_owned(), 50.0));
        out.push(("pseudo.pseudo_total_chaos_resistance".to_owned(), 10.0));
    }
    for w in &weights.weights {
        if out.len() == MAX_STATS {
            break;
        }
        // Kennungen mit | gehören zu Zeilen, die nur einzelne Uniques haben („Vermächtnis von …“ am Gürtel).
        if w.weight > 0.0 && w.gain > 0.0 && !w.id.contains('|') {
            // Gewinn / Gewicht ist der mittlere Wurf, mit dem PoB gerechnet hat.
            out.push((w.id.clone(), (w.gain / w.weight * MIN_ROLL).floor().max(1.0)));
        }
    }
    out
}

fn query(
    category: &str,
    stats: &[(String, f64)],
    need: usize,
    attributes: [f64; 3],
    price_ex: (f64, f64),
    level: u32,
) -> Value {
    let filters: Vec<Value> = stats
        .iter()
        .map(|(id, min)| json!({"id": id, "value": {"min": min}}))
        .collect();
    let must: Vec<Value> = ["strength", "dexterity", "intelligence"]
        .iter()
        .zip(attributes)
        .filter(|(_, min)| *min > 0.0)
        .map(|(name, min)| json!({"id": format!("pseudo.pseudo_total_{name}"), "value": {"min": min.ceil()}}))
        .collect();
    json!({
        "query": {
            "status": {"option": "securable"},
            "stats": [
                {"type": "count", "value": {"min": need}, "filters": filters},
                {"type": "and", "filters": must},
            ],
            "filters": {
                "type_filters": {"filters": {
                    "category": {"option": category},
                    "rarity": {"option": "nonunique"}
                }},
                "req_filters": {"filters": {"lvl": {"max": level.max(1)}}},
                // Ohne Währung rechnet die Handelsseite in Exalted um.
                "trade_filters": {"filters": {"price": {"min": price_ex.0.floor(), "max": price_ex.1.ceil()}}}
            }
        },
        "sort": {"price": "asc"}
    })
}

/// `n` Angebote gleichmäßig über die nach Preis sortierte Liste: billige und solche nahe am Budget.
fn spread(ids: &[String], n: usize) -> Vec<String> {
    if ids.len() <= n {
        return ids.to_vec();
    }
    (0..n).map(|i| ids[i * (ids.len() - 1) / (n - 1)].clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spread_covers_both_ends_without_duplicates() {
        let ids: Vec<String> = (0..50).map(|i| i.to_string()).collect();
        let mut s = spread(&ids, 10);
        assert_eq!((s[0].as_str(), s[9].as_str()), ("0", "49"));
        s.dedup();
        assert_eq!(s.len(), 10);
        assert_eq!(spread(&ids[..3], 10).len(), 3);
    }

    /// Gefunden am 28.12.2026: solche Zeilen belegten alle Suchplätze, darum gab es nie einen Gürtel.
    #[test]
    fn lines_only_uniques_have_are_not_searched() {
        let line = |id: &str| valtrix_pobcalc::ModWeight {
            id: id.into(),
            weight: 1.0,
            gain: 10.0,
            ..Default::default()
        };
        let weights = TradeWeights {
            weights: vec![line("explicit.stat_1|7"), line("explicit.stat_2")],
            ..TradeWeights::default()
        };
        assert_eq!(
            wanted(&weights, Goal::Damage),
            [("explicit.stat_2".to_owned(), (10.0 * MIN_ROLL).floor())]
        );
    }

    #[test]
    fn query_respects_budget_and_level() {
        let q = query(
            "accessory.ring",
            &[("explicit.stat_1".into(), 12.0)],
            1,
            [0.0, 6.2, 0.0],
            (239.7, 599.2),
            64,
        );
        let f = &q["query"]["filters"];
        assert_eq!(
            f["trade_filters"]["filters"]["price"],
            json!({"min": 239.0, "max": 600.0})
        );
        assert_eq!(f["req_filters"]["filters"]["lvl"]["max"], 64);
        assert_eq!(q["query"]["stats"][0]["type"], "count");
        assert_eq!(
            q["query"]["stats"][1]["filters"],
            json!([{"id": "pseudo.pseudo_total_dexterity", "value": {"min": 7.0}}])
        );
    }
}
