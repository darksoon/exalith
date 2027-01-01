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
    let load = loader()?;
    newest(league, load)
}

/// Mehrere Stunden zusammen: mehr Waren haben einen Kurs, und einzelne Käufe zählen weniger.
pub fn fetch_hours(league: &str, hours: u64) -> Result<Exchange, RatesError> {
    let load = loader()?;
    let mut last = RatesError::League(league.to_owned());
    let mut digests: Vec<Digest> = Vec::new();
    for back in 1..=hours {
        match load(back).and_then(|text| serde_json::from_str(&text).map_err(|e| RatesError::Format(e.to_string()))) {
            Ok(digest) => digests.push(digest),
            Err(e) => last = e,
        }
    }
    let hours: Vec<Hour> = digests.iter().filter_map(|d| Hour::new(d, league)).collect();
    if hours.is_empty() {
        Err(last)
    } else {
        Ok(together(&hours))
    }
}

/// Lädt eine der letzten Stunden, 1 ist die jüngste volle.
fn loader() -> Result<impl Fn(u64) -> Result<String, RatesError>, RatesError> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| RatesError::Format(e.to_string()))?
        .as_secs();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(30)))
        .user_agent(crate::USER_AGENT)
        .build()
        .into();
    Ok(move |back| {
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

/// Die Kennung zu einem Namen von [`good_name`], wie die Website sie kennt: nur das letzte Stück.
pub fn good_id(name: &str) -> Option<&'static str> {
    let [id, ..] = GOODS.iter().find(|[_, en, _]| *en == name)?;
    id.rsplit('/').next()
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

    /// Alle Waren mit Kurs.
    pub fn all(&self) -> impl Iterator<Item = (&'static str, f64)> {
        self.goods.iter().map(|(name, each)| (*name, *each))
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
    let hour = Hour::new(&digest, league).ok_or_else(|| RatesError::League(league.to_owned()))?;
    Ok(together(&[hour]))
}

fn id(c: Currency) -> String {
    format!("Metadata/Items/Currency/{}", metadata(c))
}

/// Was in einer Stunde in einer Liga gehandelt wurde.
struct Hour<'a> {
    traded: HashMap<(&'a str, &'a str), (f64, f64)>,
    /// Womit bezahlt wird und was es in Exalted wert ist.
    coins: Vec<(String, f64)>,
}

impl<'a> Hour<'a> {
    fn new(digest: &'a Digest, league: &str) -> Option<Self> {
        let mut traded: HashMap<(&str, &str), (f64, f64)> = HashMap::new();
        for m in digest.markets.iter().filter(|m| m.league == league) {
            let [a, b] = &m.market_pair[..] else { continue };
            let volume = |id: &str| m.volume_traded.get(id).copied().filter(|v| *v > 0.0);
            if let (Some(va), Some(vb)) = (volume(a), volume(b)) {
                traded.insert((a, b), (va, vb));
                traded.insert((b, a), (vb, va));
            }
        }
        let [ex, div, chaos] = [Currency::Exalted, Currency::Divine, Currency::Chaos].map(id);
        // Gehandelte Menge gegen gehandelte Menge: der Durchschnittskurs, unempfindlich gegen Lockangebote.
        let per = |coin: &str| traded.get(&(ex.as_str(), coin)).copied();
        let ex_per_div = per(&div)
            .filter(|(ex, _)| *ex >= MIN_VOLUME)
            .map(|(ex, div)| ex / div)?;
        let ex_per_chaos = per(&chaos).filter(|(ex, _)| *ex >= MIN_VOLUME).map(|(ex, c)| ex / c);
        let mut coins = vec![(ex, 1.0), (div, ex_per_div)];
        coins.extend(ex_per_chaos.map(|r| (chaos, r)));
        Some(Self { traded, coins })
    }

    /// Gegenwert in Exalted und Stück, je Münze.
    fn markets(&self, good: &str) -> impl Iterator<Item = (f64, f64)> {
        self.coins.iter().filter_map(move |(coin, worth)| {
            let (coins, pieces) = *self.traded.get(&(coin.as_str(), good))?;
            (coins >= MIN_COINS || pieces <= coins).then_some((coins * worth, pieces))
        })
    }
}

/// Die jüngste Stunde zuerst: sie bestimmt den Kurs der Münzen.
fn together(hours: &[Hour]) -> Exchange {
    let each = |good: &str| {
        let coin = hours.first()?.coins.iter().take(2).find(|(coin, _)| coin == good);
        coin.map(|(_, worth)| *worth)
            .or_else(|| middle(hours.iter().flat_map(|h| h.markets(good)).collect()))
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
    Exchange::new(rates, goods.collect())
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
    fn more_hours_give_more_rates() {
        let read = |markets: serde_json::Value| -> Digest {
            serde_json::from_value(serde_json::json!({ "markets": markets })).unwrap()
        };
        let digests = [
            read(serde_json::json!([
                market(EX, 400.0, DIV, 1.0),
                market(RUNE, 6.0, EX, 12.0)
            ])),
            read(serde_json::json!([
                market(EX, 300.0, DIV, 1.0),
                market(RUNE, 5.0, EX, 10.0)
            ])),
        ];
        let hours: Vec<Hour> = digests.iter().filter_map(|d| Hour::new(d, "L")).collect();
        assert_eq!(together(&hours[..1]).each("Lesser Desert Rune"), None);
        let all = together(&hours);
        assert_eq!(all.each("Lesser Desert Rune"), Some(2.0));
        assert_eq!(all.each("Divine Orb"), Some(400.0), "die jüngste Stunde");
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
