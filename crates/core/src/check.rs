//! Verbindet Item, Build und Markt. Blockiert bei Netz und Rechnung: auf einem eigenen
//! Thread mit [`crate::STACK_SIZE`] benutzen.

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use valtrix_pobcalc::{Engine, Stats};
use valtrix_poe_data::item::Requirements;
use valtrix_poe_data::{ItemData, ParseError, client_lang, parse_item};
use valtrix_pricecheck::currency::{Currency, Rates};
use valtrix_pricecheck::filters::{FilterDefaults, SearchFilters};
use valtrix_pricecheck::market::MarketError;
use valtrix_pricecheck::session::is_unsupported_for_valuation;
use valtrix_pricecheck::trade::TradeMarket;
use valtrix_pricecheck::valuation::{Confidence, ValuationConfig, run_valuation};

use crate::build::Build;
use crate::verdict::{Attribute, Change, Fit, Hint, PriceRange, Reason, Rules, Trust, Verdict, judge};

const RATES_FRESH: Duration = Duration::from_secs(3600);
/// Nach einem Fehlschlag nicht bei jedem Tastendruck neu fragen.
const RATES_RETRY: Duration = Duration::from_secs(60);

#[derive(Debug, thiserror::Error)]
pub enum CheckError {
    #[error(transparent)]
    Item(#[from] ParseError),
    #[error("Path of Building: {0}")]
    Pob(String),
    #[error("Markt: {0}")]
    Market(#[from] MarketError),
    #[error("dafür wird ein Build gebraucht")]
    NoBuild,
}

/// Der Markt mit Kursen aus GGGs Währungsbörse. Eine Instanz für die ganze Laufzeit, damit
/// das Anfragelimit der Handelsseite eingehalten wird.
pub struct Market {
    pub trade: Arc<TradeMarket>,
    pub league: String,
    rates: Arc<RatesCache>,
}

#[derive(Default)]
struct RatesCache(Mutex<HashMap<String, (Instant, Option<Rates>)>>);

impl RatesCache {
    fn get(&self, league: &str) -> Option<Rates> {
        let mut map = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((at, rates)) = map.get(league) {
            let keep = if rates.is_some() { RATES_FRESH } else { RATES_RETRY };
            if at.elapsed() < keep {
                return *rates;
            }
        }
        let fresh = crate::rates::fetch(league)
            .inspect_err(|e| tracing::warn!("Kurse: {e}"))
            .ok()
            // Alte Kurse sind besser als keine.
            .or_else(|| map.get(league).and_then(|(_, r)| *r));
        map.insert(league.to_owned(), (Instant::now(), fresh));
        fresh
    }
}

impl Market {
    /// `league` leer: die aktuelle Liga.
    pub fn new(league: &str) -> Self {
        let league = valtrix_poe_data::trade_data::resolve_league(league).to_owned();
        let rates = Arc::new(RatesCache::default());
        let provider = Arc::clone(&rates);
        let trade = TradeMarket::new(crate::USER_AGENT, Arc::new(move |l: &str| provider.get(l)))
            .with_max_wait(Duration::from_secs(60));
        trade.set_league(&league);
        Self {
            trade: Arc::new(trade),
            league,
            rates,
        }
    }

    /// Andere Liga, derselbe Anfragezähler: die Handelsseite zählt über Ligen hinweg.
    /// Laufende Suchen vorher abbrechen, sie würden sonst in der neuen Liga weitersuchen.
    pub fn with_league(&self, league: &str) -> Self {
        let league = valtrix_poe_data::trade_data::resolve_league(league).to_owned();
        self.trade.set_league(&league);
        Self {
            trade: Arc::clone(&self.trade),
            league,
            rates: Arc::clone(&self.rates),
        }
    }

    pub fn rates(&self) -> Result<Rates, MarketError> {
        self.rates.get(&self.league).ok_or(MarketError::NoRates)
    }

    pub fn ex_per_divine(&self) -> Result<f64, MarketError> {
        Ok(self.rates()?.rate(Currency::Divine))
    }

    /// `None`, wenn es keine vergleichbaren Angebote gibt.
    pub fn price(&self, item: &ItemData, cancel: &AtomicBool) -> Result<Option<PriceRange>, MarketError> {
        if is_unsupported_for_valuation(item) {
            return Ok(None);
        }
        let filters = SearchFilters::from_item(item, &FilterDefaults::default());
        let found = run_valuation(&*self.trade, &filters, &ValuationConfig::default(), cancel, |_| {})?;
        let trust = match found.confidence {
            Confidence::Insufficient => return Ok(None),
            Confidence::Low => Trust::Low,
            Confidence::Medium => Trust::Medium,
            Confidence::High => Trust::High,
        };
        Ok(found.estimate.map(|e| PriceRange {
            low_ex: e.low_ex,
            high_ex: e.high_ex,
            trust,
            ex_per_divine: found.rates.rate(Currency::Divine),
        }))
    }
}

/// Path of Building mit geladenem Build. Nicht `Send`.
pub struct Character {
    pub build: Build,
    pub(crate) engine: Engine,
    /// Ohne Schaden im Build ist jeder Waffenvergleich sinnlos.
    pub has_damage: bool,
}

impl Character {
    pub fn new(build: Build) -> Result<Self, CheckError> {
        let mut engine = Engine::new().map_err(pob)?;
        engine.load(&build.xml, &[]).map_err(pob)?;
        let stats = engine.defence().map_err(pob)?.stats;
        Ok(Self {
            build,
            engine,
            has_damage: stats.dps > 0.0 || stats.full_dps > 0.0,
        })
    }

    /// Das Item (englischer Text) an jedem Platz, an den es passt.
    pub fn fits(&self, english: &str, needs: &Requirements) -> Result<Vec<Fit>, CheckError> {
        let compared = self.engine.item(english).map_err(pob)?;
        Ok(compared
            .slots
            .into_iter()
            .map(|s| Fit {
                change: Change::between(&compared.base, &s.stats),
                missing: missing(needs, self.build.level, &s.stats),
                slot: s.slot,
                replaces: s.replaced,
            })
            .collect())
    }
}

fn missing(needs: &Requirements, level: u32, after: &Stats) -> Vec<Reason> {
    let level = needs
        .level
        .filter(|l| *l > level)
        .map(|level| Reason::NeedsLevel { level });
    let attributes = [
        (Attribute::Strength, needs.str, after.str),
        (Attribute::Dexterity, needs.dex, after.dex),
        (Attribute::Intelligence, needs.int, after.int),
    ];
    level
        .into_iter()
        .chain(attributes.into_iter().filter_map(|(attribute, need, have)| {
            let missing = f64::from(need?) - have;
            (missing > 0.0).then_some(Reason::NeedsAttribute { attribute, missing })
        }))
        .collect()
}

fn calculable(slot: &str) -> bool {
    !slot.starts_with("Flask") && !slot.starts_with("Charm")
}

pub(crate) fn pob(e: impl std::fmt::Display) -> CheckError {
    CheckError::Pob(e.to_string())
}

#[derive(Debug)]
pub struct Checked {
    pub item: ItemData,
    pub verdict: Verdict,
    /// Was nicht geklappt hat. Das Urteil gilt dann nur für den Rest.
    pub problems: Vec<CheckError>,
}

/// Ein kopiertes Item in jeder Client-Sprache prüfen.
pub fn check(
    text: &str,
    character: Option<&Character>,
    market: Option<&Market>,
    rules: Rules,
    cancel: &AtomicBool,
) -> Result<Checked, CheckError> {
    let english = client_lang::to_english(text).map_or_else(|| text.to_owned(), |(t, _)| t);
    let item = parse_item(text)?.item;
    let mut problems = Vec::new();

    // Unidentifizierte Items haben keine Werte: PoB würde sie als leer und damit schlecht einstufen.
    let fits = character
        .filter(|_| !item.flags.unidentified)
        .and_then(|c| c.fits(&english, &item.requirements).map_err(|e| problems.push(e)).ok());
    let hint = match (&fits, character) {
        _ if item.flags.unidentified => Some(Hint::Unidentified),
        (Some(f), _) if f.is_empty() => Some(Hint::NoSlot),
        (Some(f), _) if !f.iter().any(|f| calculable(&f.slot)) => Some(Hint::NotCalculable),
        (Some(_), Some(c)) if !c.has_damage => Some(Hint::NoDamageSkill),
        _ => None,
    };
    let fits = fits.map(|mut f| {
        f.retain(|f| calculable(&f.slot));
        f
    });
    // Der Preis der leeren Basis wäre irreführend, der Wert steckt in den verborgenen Eigenschaften.
    let price = market
        .filter(|_| !item.flags.unidentified)
        .and_then(|m| match m.price(&item, cancel) {
            Ok(p) => p,
            Err(e) => {
                problems.push(e.into());
                None
            }
        });
    Ok(Checked {
        verdict: Verdict {
            hint,
            ..judge(fits.as_deref(), price, rules)
        },
        item,
        problems,
    })
}
