//! Wechselkurse aus GGGs dokumentierter Währungsbörse (stündliche Zusammenfassung).

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use valtrix_pricecheck::currency::{Currency, Rates};

const URL: &str = "https://web.poecdn.com/api/currency-exchange/poe2";
/// Unter diesem gehandelten Gegenwert ist ein Kurs Zufall.
const MIN_VOLUME: f64 = 20.0;
/// Ein, zwei teure Sphären für mehrere billige Stücke sind oft vertippt: 1 Göttliche für 5 Scherben.
const MIN_COINS: f64 = 3.0;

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
pub fn fetch(league: &str) -> Result<Exchange, RatesError> {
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
fn newest(league: &str, mut load: impl FnMut(u64) -> Result<String, RatesError>) -> Result<Exchange, RatesError> {
    let mut last = RatesError::League(league.to_owned());
    for back in 1..=3 {
        match load(back).and_then(|text| parse(&text, league)) {
            Ok(rates) => return Ok(rates),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Kennung der Börse, englischer und deutscher Name, gebaut von `web/tools/items.py`.
static GOODS: LazyLock<Vec<[&str; 3]>> = LazyLock::new(|| {
    let table = include_str!("../data/goods.tsv");
    let row = |l: &'static str| l.split('\t').collect::<Vec<_>>().try_into().ok();
    table.lines().filter_map(row).collect()
});
static NAMES: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
    // Englisch zuletzt: es gewinnt, falls ein deutscher Name so lautet.
    let german = GOODS.iter().map(|[_, en, de]| (*de, *en));
    german.chain(GOODS.iter().map(|[_, en, _]| (*en, *en))).collect()
});

/// Der englische Name, wenn die Währungsbörse es handelt. Auch die deutschen Namen: neue Items kennt
/// die Übersetzung des Textes noch nicht.
pub fn good_name(name: &str) -> Option<&'static str> {
    NAMES.get(name).copied().filter(|_| !name.is_empty())
}

/// Die Kurse einer Stunde.
#[derive(Debug, Clone)]
pub struct Exchange {
    pub rates: Rates,
    /// Exalted je Stück nach englischem Namen. Was kaum gehandelt wurde, fehlt.
    goods: Arc<HashMap<&'static str, f64>>,
}

impl Exchange {
    pub fn new(rates: Rates, goods: HashMap<&'static str, f64>) -> Self {
        Self {
            rates,
            goods: Arc::new(goods),
        }
    }

    pub fn each(&self, name: &str) -> Option<f64> {
        self.goods.get(name).copied()
    }
}

/// Der Kurs, zu dem das mittlere Stück den Besitzer wechselte. Nach Stück und nicht nach Geld, sonst
/// bestimmt den Kurs, wer einmal viel zu viel zahlt.
fn middle(mut markets: Vec<(f64, f64)>) -> Option<f64> {
    if markets.iter().map(|(ex, _)| ex).sum::<f64>() < MIN_VOLUME {
        return None;
    }
    markets.sort_by(|a, b| (a.0 / a.1).total_cmp(&(b.0 / b.1)));
    let half = markets.iter().map(|(_, pieces)| pieces).sum::<f64>() / 2.0;
    let mut seen = 0.0;
    markets.into_iter().find_map(|(ex, pieces)| {
        seen += pieces;
        (seen >= half).then_some(ex / pieces)
    })
}

pub fn parse(json: &str, league: &str) -> Result<Exchange, RatesError> {
    let digest: Digest = serde_json::from_str(json).map_err(|e| RatesError::Format(e.to_string()))?;
    let mut traded: HashMap<(&str, &str), (f64, f64)> = HashMap::new();
    for m in digest.markets.iter().filter(|m| m.league == league) {
        let [a, b] = &m.market_pair[..] else { continue };
        let volume = |id: &str| m.volume_traded.get(id).copied().filter(|v| *v > 0.0);
        if let (Some(va), Some(vb)) = (volume(a), volume(b)) {
            traded.insert((a, b), (va, vb));
            traded.insert((b, a), (vb, va));
        }
    }
    let id = |c| format!("Metadata/Items/Currency/{}", metadata(c));
    let [ex, div, chaos] = [Currency::Exalted, Currency::Divine, Currency::Chaos].map(id);
    let volume = |a: &str, b: &str| traded.get(&(a, b)).copied();
    // Gehandelte Menge gegen gehandelte Menge: der Durchschnittskurs, unempfindlich gegen Lockangebote.
    let ex_per_div = volume(&ex, &div)
        .filter(|(ex, _)| *ex >= MIN_VOLUME)
        .map(|(ex, div)| ex / div)
        .ok_or_else(|| RatesError::League(league.to_owned()))?;
    let ex_per_chaos = volume(&ex, &chaos).map(|(ex, c)| ex / c);
    let each = |good: &str| {
        let through = |via: &str, ex_per_via: f64| {
            volume(via, good)
                .filter(|(coins, pieces)| *coins >= MIN_COINS || pieces <= coins)
                .map(|(coins, pieces)| (coins * ex_per_via, pieces))
        };
        if good == ex {
            return Some(1.0);
        }
        if good == div {
            return Some(ex_per_div);
        }
        let markets = [
            through(&ex, 1.0),
            through(&div, ex_per_div),
            ex_per_chaos.and_then(|r| through(&chaos, r)),
        ];
        middle(markets.into_iter().flatten().collect())
    };

    let mut ex_per_unit = [0.0; 11];
    for c in Currency::ALL {
        ex_per_unit[c.index()] = each(&id(c)).unwrap_or(0.0);
    }
    let rates = Rates {
        ex_per_unit,
        is_demo: false,
    };
    let goods = GOODS.iter().filter_map(|[id, name, _]| Some((*name, each(id)?)));
    Ok(Exchange::new(rates, goods.collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EX: &str = "Metadata/Items/Currency/CurrencyAddModToRare";
    const DIV: &str = "Metadata/Items/Currency/CurrencyModValues";
    const CHAOS: &str = "Metadata/Items/Currency/CurrencyRerollRare";

    const RUNE: &str = "Metadata/Items/SoulCores/RuneFireLesser";
    const FAINT: &str = "Metadata/Items/SoulCores/RuneColdLesser";

    fn market(a: &str, va: f64, b: &str, vb: f64) -> serde_json::Value {
        serde_json::json!({"league": "L", "market_pair": [a, b], "volume_traded": {a: va, b: vb}})
    }

    #[test]
    fn rates_come_from_traded_volume() {
        let json = serde_json::json!({"markets": [
            market(EX, 30_000.0, DIV, 100.0),
            market(CHAOS, 100.0, EX, 1_500.0),
            market(CHAOS, 2_400_000.0, DIV, 100_000.0),
            market(RUNE, 30.0, DIV, 3.0),
            market(FAINT, 10.0, EX, 1.0),
        ]})
        .to_string();
        let all = parse(&json, "L").unwrap();
        assert_eq!(all.each("Lesser Desert Rune"), Some(30.0));
        assert_eq!(all.each("Exalted Orb"), Some(1.0));
        assert_eq!(all.each("Lesser Glacial Rune"), None, "zu wenig gehandelt");
        assert_eq!(good_name("Lesser Glacial Rune"), Some("Lesser Glacial Rune"));
        assert_eq!(good_name("Erhabene Sphäre"), Some("Exalted Orb"));
        assert_eq!(good_name("Ruby Ring"), None);
        let r = all.rates;
        assert_eq!(r.rate(Currency::Divine), 300.0);
        assert_eq!(r.rate(Currency::Chaos), 12.5);
        assert_eq!(r.rate(Currency::Mirror), 0.0);
        assert!(!r.is_demo);
    }

    /// Gefunden am 28.12.2026: die Hoheitliche Scherbe stand mit 70 Exalted in der Kiste.
    #[test]
    fn one_silly_purchase_makes_no_rate() {
        let json = serde_json::json!({"markets": [
            market(EX, 30_000.0, DIV, 100.0),
            market(FAINT, 5.0, DIV, 1.0),
            market(RUNE, 100.0, EX, 50.0),
            market(RUNE, 12.0, DIV, 4.0),
        ]})
        .to_string();
        let all = parse(&json, "L").unwrap();
        assert_eq!(all.each("Lesser Glacial Rune"), None);
        assert_eq!(all.each("Lesser Desert Rune"), Some(0.5));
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
        assert_eq!(newest("L", load).unwrap().rates.rate(Currency::Divine), 300.0);
    }

    #[test]
    fn an_unknown_league_is_an_error() {
        assert!(matches!(parse(r#"{"markets":[]}"#, "L"), Err(RatesError::League(_))));
    }
}
