//! Freie Handelssuche: Name, Art, Eigenschaften und Höchstpreis.

use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Map, Value, json};
use valtrix_pricecheck::currency::Currency;
use valtrix_pricecheck::trade::required_stats;

use crate::catalog::Entry;
use crate::check::{CheckError, Market};
use crate::listing::{Offer, offer};
use crate::text::Lang;

/// So viele Angebote kommen auf einmal.
pub const PAGE: usize = 10;

/// Arten zum Auswählen: Kennung der Handelsseite, Deutsch, Englisch.
const CATEGORIES: [(&str, &str, &str); 32] = [
    ("weapon", "Alle Waffen", "Any weapon"),
    ("weapon.onemace", "Einhandkolben", "One-handed mace"),
    ("weapon.twomace", "Zweihandkolben", "Two-handed mace"),
    ("weapon.spear", "Speer", "Spear"),
    ("weapon.warstaff", "Kampfstab", "Quarterstaff"),
    ("weapon.bow", "Bogen", "Bow"),
    ("weapon.crossbow", "Armbrust", "Crossbow"),
    ("weapon.wand", "Zauberstab", "Wand"),
    ("weapon.sceptre", "Zepter", "Sceptre"),
    ("weapon.staff", "Stab", "Staff"),
    ("weapon.talisman", "Talisman", "Talisman"),
    ("armour", "Alle Rüstungsteile", "Any armour"),
    ("armour.helmet", "Helm", "Helmet"),
    ("armour.chest", "Körperrüstung", "Body armour"),
    ("armour.gloves", "Handschuhe", "Gloves"),
    ("armour.boots", "Stiefel", "Boots"),
    ("armour.shield", "Schild", "Shield"),
    ("armour.buckler", "Faustschild", "Buckler"),
    ("armour.focus", "Fokus", "Focus"),
    ("armour.quiver", "Köcher", "Quiver"),
    ("accessory", "Aller Schmuck", "Any accessory"),
    ("accessory.amulet", "Amulett", "Amulet"),
    ("accessory.ring", "Ring", "Ring"),
    ("accessory.belt", "Gürtel", "Belt"),
    ("jewel", "Juwel", "Jewel"),
    ("flask.life", "Lebensfläschchen", "Life flask"),
    ("flask.mana", "Manafläschchen", "Mana flask"),
    ("flask.charm", "Phiole", "Charm"),
    ("map.waystone", "Wegstein", "Waystone"),
    ("map.tablet", "Tafel", "Tablet"),
    ("gem", "Gemme", "Gem"),
    ("sanctum.relic", "Relikt", "Relic"),
];

pub fn categories(lang: Lang) -> Vec<(&'static str, &'static str)> {
    CATEGORIES
        .iter()
        .map(|(id, de, en)| (*id, if lang == Lang::De { *de } else { *en }))
        .collect()
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Wanted {
    /// `explicit.stat_123`
    pub id: String,
    pub min: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Find {
    pub item: Option<Entry>,
    pub category: Option<String>,
    pub stats: Vec<Wanted>,
    pub max_divine: Option<f64>,
    /// Höchste Stufe, die das Item verlangen darf.
    pub level: Option<u32>,
}

impl Find {
    /// Ohne Name, Art oder Eigenschaft fände die Suche den ganzen Markt.
    pub fn is_empty(&self) -> bool {
        self.item.is_none() && self.category.is_none() && self.stats.is_empty()
    }

    fn query(&self, ex_per_divine: f64) -> Value {
        let mut query = Map::new();
        query.insert("status".into(), json!({"option": "securable"}));
        let mut filters = Map::new();
        if let Some(e) = &self.item {
            query.insert("type".into(), json!(e.base));
            if let Some(n) = &e.name {
                query.insert("name".into(), json!(n));
            }
        } else if let Some(c) = &self.category {
            filters.insert("type_filters".into(), json!({"filters": {"category": {"option": c}}}));
        }
        let stats: Vec<Value> = self
            .stats
            .iter()
            .map(|s| match s.min {
                Some(min) => json!({"id": s.id, "value": {"min": min}}),
                None => json!({"id": s.id}),
            })
            .collect();
        query.insert("stats".into(), Value::Array(required_stats(stats)));
        if let Some(level) = self.level {
            filters.insert("req_filters".into(), json!({"filters": {"lvl": {"max": level}}}));
        }
        if let Some(d) = self.max_divine {
            // Ohne Währung rechnet die Handelsseite in Exalted um.
            let max = (d * ex_per_divine).ceil();
            filters.insert("trade_filters".into(), json!({"filters": {"price": {"max": max}}}));
        }
        query.insert("filters".into(), Value::Object(filters));
        json!({"query": query, "sort": {"price": "asc"}})
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub offers: Vec<PricedOffer>,
    pub total: usize,
    /// So alt ist die Antwort, falls sie aus dem Zwischenspeicher kommt.
    pub age: Duration,
    pub url: String,
    pub ex_per_divine: f64,
    /// Mit einem größeren `from` gibt es noch mehr.
    pub more: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PricedOffer {
    pub offer: Offer,
    /// Leer, wenn es für die Währung keinen Kurs gibt.
    pub price_ex: Option<f64>,
}

/// Eine Seite Angebote ab Treffer `from`, billigste zuerst. `again` fragt auf jeden Fall neu.
pub fn search(
    market: &Market,
    find: &Find,
    from: usize,
    again: bool,
    cancel: &AtomicBool,
) -> Result<Found, CheckError> {
    let rates = market.rates()?;
    let ex_per_divine = rates.rate(Currency::Divine);
    let (age, hits) = market.hits(&find.query(ex_per_divine), again, cancel)?;
    let end = (from + PAGE).min(hits.ids.len());
    let ids = &hits.ids[from.min(end)..end];
    let offers = market
        .listings(ids, &hits.query_id, again, cancel)?
        .iter()
        .filter_map(offer)
        .map(|offer| PricedOffer {
            price_ex: Some(rates.to_exalted(offer.price)).filter(|ex| *ex > 0.0),
            offer,
        })
        .collect();
    Ok(Found {
        offers,
        total: hits.total,
        age,
        url: market.url(&hits.query_id),
        ex_per_divine,
        more: end < hits.ids.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_query_holds_only_what_was_asked_for() {
        let q = Find {
            item: Some(Entry {
                name: Some("Headhunter".into()),
                base: "Heavy Belt".into(),
            }),
            category: Some("accessory.ring".into()),
            max_divine: Some(1.5),
            ..Find::default()
        }
        .query(301.0);
        assert_eq!(q["query"]["name"], "Headhunter");
        let f = &q["query"]["filters"];
        // Der Name legt die Art schon fest.
        assert!(f["type_filters"].is_null());
        assert_eq!(f["trade_filters"]["filters"]["price"]["max"], 452.0);
        assert!(f["req_filters"].is_null());
    }

    #[test]
    fn an_empty_search_is_recognised() {
        assert!(
            Find {
                max_divine: Some(1.0),
                ..Find::default()
            }
            .is_empty()
        );
        let stat = Wanted {
            id: "explicit.stat_1".into(),
            min: None,
        };
        let f = Find {
            stats: vec![stat],
            ..Find::default()
        };
        assert!(!f.is_empty());
        assert!(f.query(1.0)["query"]["stats"][0]["filters"][0]["value"].is_null());
    }

    #[test]
    fn stats_with_several_ids_match_any_of_them() {
        let min = |id: &str, min| Wanted {
            id: id.into(),
            min: Some(min),
        };
        let f = Find {
            stats: vec![
                min("explicit.stat_586295982", 20.0),
                min("explicit.stat_3299347043", 50.0),
            ],
            ..Find::default()
        };
        let q = f.query(1.0);
        let groups = q["query"]["stats"].as_array().unwrap();
        assert_eq!(groups.len(), 2);
        assert_eq!(
            groups[0]["filters"],
            json!([{"id": "explicit.stat_3299347043", "value": {"min": 50.0}}])
        );
        assert_eq!(
            (&groups[1]["type"], &groups[1]["value"]["min"]),
            (&json!("count"), &json!(1))
        );
        let ids: Vec<_> = groups[1]["filters"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| &f["id"])
            .collect();
        assert_eq!(ids.len(), 3);
        assert!(ids.contains(&&json!("explicit.stat_2886964002")), "{ids:?}");
    }
}
