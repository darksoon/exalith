//! Verbindet Item, Build und Markt. Blockiert bei Netz und Rechnung: auf einem eigenen
//! Thread mit [`crate::STACK_SIZE`] benutzen.

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use valtrix_pobcalc::Engine;
use valtrix_poe_data::{ItemData, ParseError, client_lang, parse_item};
use valtrix_pricecheck::currency::{Currency, Rates};
use valtrix_pricecheck::filters::{FilterDefaults, SearchFilters};
use valtrix_pricecheck::market::MarketError;
use valtrix_pricecheck::session::is_unsupported_for_valuation;
use valtrix_pricecheck::trade::TradeMarket;
use valtrix_pricecheck::valuation::{Confidence, ValuationConfig, run_valuation};

use crate::build::Build;
use crate::verdict::{Change, Fit, PriceRange, Rules, Trust, Verdict, judge};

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
    pub trade: TradeMarket,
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
        Self { trade, league, rates }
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
        let found = run_valuation(&self.trade, &filters, &ValuationConfig::default(), cancel, |_| {})?;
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
}

impl Character {
    pub fn new(build: Build) -> Result<Self, CheckError> {
        let mut engine = Engine::new().map_err(pob)?;
        engine.load(&build.xml, &[]).map_err(pob)?;
        Ok(Self { build, engine })
    }

    /// Das Item (englischer Text) an jedem Platz, an den es passt.
    pub fn fits(&self, english: &str) -> Result<Vec<Fit>, CheckError> {
        let compared = self.engine.item(english).map_err(pob)?;
        Ok(compared
            .slots
            .into_iter()
            .map(|s| Fit {
                change: Change::between(&compared.base, &s.stats),
                slot: s.slot,
                replaces: s.replaced,
            })
            .collect())
    }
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
        .and_then(|c| c.fits(&english).map_err(|e| problems.push(e)).ok());
    let price = market.and_then(|m| match m.price(&item, cancel) {
        Ok(p) => p,
        Err(e) => {
            problems.push(e.into());
            None
        }
    });
    Ok(Checked {
        verdict: judge(fits.as_deref(), price, rules),
        item,
        problems,
    })
}
