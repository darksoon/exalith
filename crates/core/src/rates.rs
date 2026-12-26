//! Wechselkurse aus GGGs dokumentierter Währungsbörse (stündliche Zusammenfassung).

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use valtrix_pricecheck::currency::{Currency, Rates};

const URL: &str = "https://web.poecdn.com/api/currency-exchange/poe2";
/// Unter diesem gehandelten Gegenwert ist ein Kurs Zufall.
const MIN_VOLUME: f64 = 20.0;

#[derive(Debug, thiserror::Error)]
pub enum RatesError {
    #[error("Währungsbörse nicht erreichbar: {0}")]
    Network(String),
    #[error("unerwartete Antwort der Währungsbörse: {0}")]
    Format(String),
    #[error("keine Kurse für die Liga {0}")]
    League(String),
}

#[derive(Deserialize)]
struct Digest {
    markets: Vec<Market>,
}

#[derive(Deserialize)]
struct Market {
    league: String,
    market_pair: Vec<String>,
    volume_traded: HashMap<String, f64>,
}

fn metadata(c: Currency) -> &'static str {
    match c {
        Currency::Exalted => "CurrencyAddModToRare",
        Currency::Divine => "CurrencyModValues",
        Currency::Chaos => "CurrencyRerollRare",
        Currency::Regal => "CurrencyUpgradeMagicToRare",
        Currency::Alchemy => "CurrencyUpgradeToRare",
        Currency::Vaal => "CurrencyCorrupt",
        Currency::Annulment => "CurrencyRemoveMod",
        Currency::Augmentation => "CurrencyAddModToMagic",
        Currency::Transmutation => "CurrencyUpgradeToMagic",
        Currency::Mirror => "CurrencyDuplicate",
        Currency::Chance => "CurrencyUpgradeRandomly",
    }
}

/// Lädt die letzte volle Stunde. Die Antwort ist rund 4 MB groß: höchstens einmal je Stunde aufrufen.
pub fn fetch(league: &str) -> Result<Rates, RatesError> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| RatesError::Format(e.to_string()))?
        .as_secs();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(30)))
        .user_agent(crate::USER_AGENT)
        .build()
        .into();
    newest(league, |back| {
        agent
            .get(format!("{URL}/{}", (now / 3600 - back) * 3600))
            .call()
            .and_then(|mut r| r.body_mut().with_config().limit(32 << 20).read_to_string())
            .map_err(|e| RatesError::Network(e.to_string()))
    })
}

/// Die jüngste Stunde fehlt manchmal noch, dann tut es auch eine ältere.
fn newest(league: &str, mut load: impl FnMut(u64) -> Result<String, RatesError>) -> Result<Rates, RatesError> {
    let mut last = RatesError::League(league.to_owned());
    for back in 1..=3 {
        match load(back).and_then(|text| parse(&text, league)) {
            Ok(rates) => return Ok(rates),
            Err(e) => last = e,
        }
    }
    Err(last)
}

pub fn parse(json: &str, league: &str) -> Result<Rates, RatesError> {
    let digest: Digest = serde_json::from_str(json).map_err(|e| RatesError::Format(e.to_string()))?;
    let volume = |a: Currency, b: Currency| -> Option<(f64, f64)> {
        let id = |c| format!("Metadata/Items/Currency/{}", metadata(c));
        let (a, b) = (id(a), id(b));
        let m = digest
            .markets
            .iter()
            .find(|m| m.league == league && m.market_pair.contains(&a) && m.market_pair.contains(&b))?;
        let (va, vb) = (*m.volume_traded.get(&a)?, *m.volume_traded.get(&b)?);
        (va > 0.0 && vb > 0.0).then_some((va, vb))
    };
    // Gehandelte Menge gegen gehandelte Menge: der Durchschnittskurs, unempfindlich gegen Lockangebote.
    let ex_per_div = volume(Currency::Exalted, Currency::Divine)
        .filter(|(ex, _)| *ex >= MIN_VOLUME)
        .map(|(ex, div)| ex / div)
        .ok_or_else(|| RatesError::League(league.to_owned()))?;
    let ex_per_chaos = volume(Currency::Exalted, Currency::Chaos).map(|(ex, c)| ex / c);

    let mut ex_per_unit = [0.0; 11];
    for c in Currency::ALL {
        let through = |via: Currency, ex_per_via: f64| {
            volume(via, c)
                .filter(|(v, _)| v * ex_per_via >= MIN_VOLUME)
                .map(|(v, n)| (v * ex_per_via, v * ex_per_via / n))
        };
        ex_per_unit[c.index()] = match c {
            Currency::Exalted => 1.0,
            Currency::Divine => ex_per_div,
            _ => [
                through(Currency::Exalted, 1.0),
                through(Currency::Divine, ex_per_div),
                ex_per_chaos.and_then(|r| through(Currency::Chaos, r)),
            ]
            .into_iter()
            .flatten()
            // Der größte Markt hat den verlässlichsten Kurs.
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(0.0, |(_, rate)| rate),
        };
    }
    Ok(Rates {
        ex_per_unit,
        is_demo: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const EX: &str = "Metadata/Items/Currency/CurrencyAddModToRare";
    const DIV: &str = "Metadata/Items/Currency/CurrencyModValues";
    const CHAOS: &str = "Metadata/Items/Currency/CurrencyRerollRare";

    fn market(a: &str, va: f64, b: &str, vb: f64) -> serde_json::Value {
        serde_json::json!({"league": "L", "market_pair": [a, b], "volume_traded": {a: va, b: vb}})
    }

    #[test]
    fn rates_come_from_traded_volume_and_the_biggest_market() {
        let json = serde_json::json!({"markets": [
            market(EX, 30_000.0, DIV, 100.0),
            market(CHAOS, 100.0, EX, 1_500.0),
            market(CHAOS, 2_400_000.0, DIV, 100_000.0),
        ]})
        .to_string();
        let r = parse(&json, "L").unwrap();
        assert_eq!(r.rate(Currency::Divine), 300.0);
        assert_eq!(r.rate(Currency::Chaos), 12.5);
        assert_eq!(r.rate(Currency::Mirror), 0.0);
        assert!(!r.is_demo);
    }

    #[test]
    fn a_missing_hour_falls_back_to_an_older_one() {
        let json = serde_json::json!({"markets": [market(EX, 300.0, DIV, 1.0)]}).to_string();
        let load = |back| {
            if back < 3 {
                Err(RatesError::Network("404".into()))
            } else {
                Ok(json.clone())
            }
        };
        assert_eq!(newest("L", load).unwrap().rate(Currency::Divine), 300.0);
    }

    #[test]
    fn an_unknown_league_is_an_error() {
        assert!(matches!(parse(r#"{"markets":[]}"#, "L"), Err(RatesError::League(_))));
    }
}
