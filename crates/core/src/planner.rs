//! Upgrade-Planer: je Ausrüstungsplatz Angebote suchen, jedes durch Path of Building
//! rechnen und nach Gewinn pro Divine sortieren.

use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use serde_json::{Value, json};
use valtrix_pobcalc::TradeWeights;
use valtrix_pricecheck::currency::{Currency, Rates};

use crate::check::{Character, CheckError, Market, pob};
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
/// Mehr Bedingungen lehnt die Handelsseite ohne Anmeldung oft als zu komplex ab.
const MAX_STATS: usize = 6;
/// Anteil am mittleren Wurf, den ein Angebot mindestens haben soll.
const MIN_ROLL: f64 = 0.6;
/// Darunter zählt der Preis nicht: sonst gewinnt immer das billigste Mini-Upgrade.
const FREE_DIVINE: f64 = 0.05;
/// Deutlich langsamere Stiefel will niemand kaufen, egal was sie sonst bringen.
const MAX_SPEED_LOSS: f64 = 10.0;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Suggestion {
    pub slot: String,
    pub name: String,
    pub base: String,
    pub lines: Vec<String>,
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

/// Für jeden Platz höchstens zwei Suchen und ein Abruf. `progress` bekommt jeden Zwischenstand.
pub fn plan(
    character: &Character,
    market: &Market,
    rules: Rules,
    budget_divine: f64,
    slots: &[&str],
    cancel: &AtomicBool,
    mut progress: impl FnMut(Step),
) -> Result<Plan, CheckError> {
    let rates = market.rates()?;
    let mut out = Plan::default();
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
        match best_for_slot(character, market, rules, budget_divine, slot, &rates, cancel) {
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

fn best_for_slot(
    character: &Character,
    market: &Market,
    rules: Rules,
    budget_divine: f64,
    slot: &str,
    rates: &Rates,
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
    if stats.is_empty() {
        return Ok(None);
    }

    let mut found = None;
    for need in [3, 2] {
        let body = query(
            &weights.category,
            &stats,
            need.min(stats.len()),
            budget_divine * ex_per_divine,
            character.build.level,
        );
        let (id, _, ids) = market.trade.search_ids(&body, cancel)?;
        if !ids.is_empty() {
            found = Some((id, ids));
            break;
        }
    }
    let Some((query_id, ids)) = found else {
        return Ok(None);
    };

    let mut best: Option<(f64, Offer, Verdict, f64)> = None;
    for raw in market.trade.fetch_raw(&spread(&ids, OFFERS), &query_id, cancel)? {
        let Some(o) = offer(&raw) else { continue };
        let price_ex = rates.to_exalted(o.price);
        if price_ex <= 0.0 || price_ex > budget_divine * ex_per_divine * 1.001 {
            continue;
        }
        // Ein Angebot, das PoB nicht versteht, darf den Platz nicht verderben.
        let Ok(mut fits) = character.fits(&o.text) else {
            continue;
        };
        fits.retain(|f| f.slot == slot && f.change.speed > -MAX_SPEED_LOSS);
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
            best = Some((key, o, verdict, price_ex));
        }
    }
    Ok(best.map(|(key, o, verdict, price_ex)| {
        let price_divine = price_ex / ex_per_divine;
        Suggestion {
            slot: slot.to_owned(),
            name: o.name,
            base: o.base,
            lines: o.lines,
            price_ex,
            price_divine,
            score_per_divine: key / price_divine.max(FREE_DIVINE),
            verdict,
            url: format!(
                "https://www.pathofexile.com/trade2/search/poe2/{}/{query_id}",
                market.league.replace(' ', "%20")
            ),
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
        if w.weight > 0.0 && w.gain > 0.0 {
            // Gewinn / Gewicht ist der mittlere Wurf, mit dem PoB gerechnet hat.
            out.push((w.id.clone(), (w.gain / w.weight * MIN_ROLL).floor().max(1.0)));
        }
    }
    out
}

fn query(category: &str, stats: &[(String, f64)], need: usize, max_ex: f64, level: u32) -> Value {
    let filters: Vec<Value> = stats
        .iter()
        .map(|(id, min)| json!({"id": id, "value": {"min": min}}))
        .collect();
    json!({
        "query": {
            "status": {"option": "securable"},
            "stats": [{"type": "count", "value": {"min": need}, "filters": filters}],
            "filters": {
                "type_filters": {"filters": {
                    "category": {"option": category},
                    "rarity": {"option": "nonunique"}
                }},
                "req_filters": {"filters": {"lvl": {"max": level.max(1)}}},
                // Ohne Währung rechnet die Handelsseite in Exalted um.
                "trade_filters": {"filters": {"price": {"max": max_ex.ceil()}}}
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

    #[test]
    fn query_respects_budget_and_level() {
        let q = query("accessory.ring", &[("explicit.stat_1".into(), 12.0)], 1, 599.2, 64);
        let f = &q["query"]["filters"];
        assert_eq!(f["trade_filters"]["filters"]["price"]["max"], 600.0);
        assert_eq!(f["req_filters"]["filters"]["lvl"]["max"], 64);
        assert_eq!(q["query"]["stats"][0]["type"], "count");
    }
}
