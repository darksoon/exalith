//! Verbindet Item, Build und Markt. Blockiert bei Netz und Rechnung: auf einem eigenen
//! Thread mit [`crate::STACK_SIZE`] benutzen.

use std::collections::{HashMap, HashSet};
use std::io::Write as _;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, TryLockError};
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use flate2::{Compression, GzBuilder};
use serde_json::{Value, json};
pub use valtrix_pobcalc::TreeFit;
use valtrix_pobcalc::{Engine, GroupCalc, SlotCompare, Stats};
use valtrix_poe_data::item::{ModKind, Rarity, Requirements};
use valtrix_poe_data::trade_data::category_for_class;
use valtrix_poe_data::{ItemData, ParseError, client_lang, parse_item};
use valtrix_pricecheck::currency::{Currency, Price, Rates, most_common};
use valtrix_pricecheck::filters::{FilterDefaults, PropFilter, RarityFilter, SearchFilters, StatFilter};
pub use valtrix_pricecheck::market::MarketError;
use valtrix_pricecheck::ratelimit::checks_available;
use valtrix_pricecheck::session::is_unsupported_for_valuation;
use valtrix_pricecheck::trade::TradeMarket;
use valtrix_pricecheck::valuation::{
    Confidence, ScoredListing, StepKind, ValuationConfig, ValuationResult, run_valuation,
};

use crate::build::Build;
use crate::cache::Cache;
use crate::choose::{Choice, Chosen, choices, choose, has_choice};
use crate::helpers::Helpers;
use crate::pictures::Pictures;
use crate::rates::{Exchange, good_id, good_name};
use crate::verdict::{
    Attribute, Change, Fit, Hint, PriceRange, Reason, Rules, Trust, Verdict, VerdictKind, Yours, judge,
};
use crate::waystone::Waystone;

const RATES_FRESH: Duration = Duration::from_secs(3600);
/// Nach einem Fehlschlag nicht bei jedem Tastendruck neu fragen.
const RATES_RETRY: Duration = Duration::from_secs(60);
/// So lange gelten gefundene Angebote. Länger wäre bei Verkauftem und neuen Preisen falsch.
const OFFERS_FRESH: Duration = Duration::from_secs(300);
/// So viele Angebote holt die Handelsseite mit einer Anfrage.
const FETCH_CHUNK: usize = 10;

#[derive(Debug, thiserror::Error)]
pub enum CheckError {
    #[error("nichts kopiert")]
    Nothing,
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
    /// Liga und Suche.
    searches: Arc<Cache<(String, String), Hits>>,
    /// Angebote nach Kennung, gemeinsam für Handelssuche und Planer.
    offers: Arc<Cache<String, Value>>,
    pictures: Arc<Pictures>,
    /// Auch Angebote zeigen, deren Verkäufer man anschreiben muss, nicht nur Sofortkauf.
    in_person: Arc<AtomicBool>,
}

/// Ab so vielen Verkäufern ist der Preis einer eigenen Auswahl kein Zufall mehr.
const ENOUGH: usize = 5;

/// So viele einzelne Angebote zeigt die Karte.
const SHOWN: usize = 5;

/// Ein vergleichbares Angebot, wie es gerade auf der Handelsseite steht.
#[derive(Debug, Clone, PartialEq)]
pub struct Asked {
    pub price: Price,
    /// So lange steht es schon drin.
    pub hours: f32,
    /// Wie ähnlich es ist, in Prozent. `None`, wenn nicht nach Zeilen verglichen wurde.
    pub alike: Option<u32>,
}

/// Was die Karte über den Preis hinaus zeigt, hängt davon ab, wonach verglichen wurde.
#[derive(Clone, Copy, PartialEq)]
enum By {
    Lines,
    Name,
    /// Die Zeilen dürfen ganz andere sein, darum gibt es hier keine Ausreißer.
    Sum,
}

/// Was der Markt zu einem Item sagt.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Priced {
    /// `None`, wenn es keine vergleichbaren Angebote gibt.
    pub range: Option<PriceRange>,
    /// So viele Angebote stecken im Preis. 0 bei einem Kurs der Währungsbörse.
    pub offers: usize,
    /// Die billigsten davon.
    pub asks: Vec<Asked>,
    /// Dieselbe Suche auf der Handelsseite.
    pub url: Option<String>,
    /// Eine Zusatzsuche ist gescheitert: der Preis stimmt nur grob.
    pub cut: Option<MarketError>,
    /// Adresse des Bildes bei GGG.
    icon: Option<String>,
}

impl Priced {
    /// Was schon gefunden ist, gilt weiter, nur weniger sicher.
    fn cut_short(&mut self, why: MarketError) {
        tracing::warn!("Zusatzsuche: {why}");
        if let Some(range) = &mut self.range {
            range.trust = Trust::Low;
        }
        self.cut = Some(why);
    }

    fn at_least(&mut self, (c, weaker): (f64, ValuationResult)) {
        self.range = Some(from_below(c, weaker.rates));
        self.from(&weaker, By::Sum);
    }

    /// Die billigsten zuerst. Was die Schätzung verwirft, zeigt auch die Karte nicht.
    fn from(&mut self, found: &ValuationResult, by: By) {
        let mut all: Vec<_> = found
            .listings
            .iter()
            .filter(|l| by == By::Sum || l.excluded.is_none())
            .collect();
        all.sort_by(|a, b| a.price_ex.total_cmp(&b.price_ex));
        self.offers = all.len();
        self.asks = all
            .into_iter()
            .take(SHOWN)
            .map(|l| Asked {
                price: l.listing.price,
                hours: l.listing.indexed_hours_ago,
                alike: (by == By::Lines).then(|| (l.similarity.score * 100.0).round() as u32),
            })
            .collect();
        self.url.clone_from(&found.web_url);
    }
}

/// Treffer einer Suche, noch ohne Inhalt.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Hits {
    pub query_id: String,
    pub total: usize,
    pub ids: Vec<String>,
}

#[derive(Default)]
struct RatesCache {
    /// Kurse je Liga und ab wann neu gefragt wird.
    known: Mutex<HashMap<String, (Instant, Option<Exchange>)>>,
    /// Es fragt immer nur einer.
    asking: Mutex<()>,
}

impl RatesCache {
    fn get(&self, league: &str) -> Option<Exchange> {
        self.get_with(league, crate::rates::fetch)
    }

    fn get_with<E: std::fmt::Display>(
        &self,
        league: &str,
        fetch: impl FnOnce(&str) -> Result<Exchange, E>,
    ) -> Option<Exchange> {
        let known = || {
            let map = self.known.lock().unwrap_or_else(PoisonError::into_inner);
            map.get(league).map(|(until, r)| (Instant::now() < *until, r.clone()))
        };
        let old = match known() {
            Some((true, rates)) => return rates,
            Some((false, rates)) => rates,
            None => None,
        };
        let _turn = match self.asking.try_lock() {
            Ok(turn) => turn,
            // Ein anderer fragt schon. Alte Kurse sind besser als warten.
            Err(TryLockError::WouldBlock) if old.is_some() => return old,
            Err(_) => self.asking.lock().unwrap_or_else(PoisonError::into_inner),
        };
        if let Some((true, rates)) = known() {
            return rates;
        }
        let (keep, rates) = match fetch(league) {
            Ok(rates) => (RATES_FRESH, Some(rates)),
            Err(e) => {
                tracing::warn!("Kurse: {e}");
                (RATES_RETRY, old)
            }
        };
        let mut map = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        map.insert(league.to_owned(), (Instant::now() + keep, rates.clone()));
        rates
    }
}

impl Market {
    /// `league` leer: die aktuelle Liga.
    pub fn new(league: &str) -> Self {
        let league = valtrix_poe_data::trade_data::resolve_league(league).to_owned();
        let rates = Arc::new(RatesCache::default());
        let provider = Arc::clone(&rates);
        let trade = TradeMarket::new(crate::USER_AGENT, Arc::new(move |l: &str| Some(provider.get(l)?.rates)))
            .with_max_wait(Duration::from_secs(60));
        trade.set_league(&league);
        Self {
            trade: Arc::new(trade),
            league,
            rates,
            searches: Arc::new(Cache::new(OFFERS_FRESH, 200)),
            offers: Arc::new(Cache::new(OFFERS_FRESH, 2000)),
            pictures: Arc::default(),
            in_person: Arc::default(),
        }
    }

    /// Andere Liga, derselbe Anfragezähler: die Handelsseite zählt über Ligen hinweg.
    /// Laufende Suchen bleiben in ihrer Liga.
    pub fn with_league(&self, league: &str) -> Self {
        let league = valtrix_poe_data::trade_data::resolve_league(league).to_owned();
        Self {
            trade: Arc::new(self.trade.for_league(&league)),
            league,
            rates: Arc::clone(&self.rates),
            searches: Arc::clone(&self.searches),
            offers: Arc::clone(&self.offers),
            pictures: Arc::clone(&self.pictures),
            in_person: Arc::clone(&self.in_person),
        }
    }

    /// [`Self::with_league`], aber `None`, wenn es schon diese Liga ist.
    pub fn with_league_if_other(&self, league: &str) -> Option<Self> {
        (valtrix_poe_data::trade_data::resolve_league(league) != self.league).then(|| self.with_league(league))
    }

    /// Gilt für Handelssuche und Planer. Der Preischeck bleibt bei Sofortkauf: dort stehen kaum Lockpreise.
    pub fn set_in_person(&self, on: bool) {
        self.in_person.store(on, Ordering::Relaxed);
    }

    fn asked(&self, body: &Value) -> Value {
        let mut body = body.clone();
        let status = if self.in_person.load(Ordering::Relaxed) {
            "available"
        } else {
            "securable"
        };
        body["query"]["status"] = json!({"option": status});
        body
    }

    /// Treffer und ihr Alter. Dieselbe Suche geht innerhalb von [`OFFERS_FRESH`] nicht noch einmal
    /// ins Netz, außer mit `again`.
    pub fn hits(&self, body: &Value, again: bool, cancel: &AtomicBool) -> Result<(Duration, Hits), MarketError> {
        let body = &self.asked(body);
        let key = (self.league.clone(), body.to_string());
        if !again && let Some(found) = self.searches.get(&key) {
            return Ok(found);
        }
        let (query_id, total, ids) = self.trade.search_ids(body, cancel)?;
        let hits = Hits { query_id, total, ids };
        self.searches.put(key, hits.clone());
        Ok((Duration::ZERO, hits))
    }

    /// Die Angebote zu `ids` in derselben Reihenfolge. Inzwischen verkaufte fehlen.
    pub fn listings(
        &self,
        ids: &[String],
        query_id: &str,
        again: bool,
        cancel: &AtomicBool,
    ) -> Result<Vec<Value>, MarketError> {
        let mut known: HashMap<&str, Value> = HashMap::new();
        if !again {
            known.extend(ids.iter().filter_map(|id| Some((id.as_str(), self.offers.get(id)?.1))));
        }
        let missing: Vec<String> = ids
            .iter()
            .filter(|id| !known.contains_key(id.as_str()))
            .cloned()
            .collect();
        for chunk in missing.chunks(FETCH_CHUNK) {
            for v in self.trade.fetch_raw(chunk, query_id, cancel)? {
                if let Some(id) = v["id"].as_str().and_then(|id| ids.iter().find(|i| *i == id)) {
                    self.offers.put(id.clone(), v.clone());
                    known.insert(id, v);
                }
            }
        }
        Ok(ids.iter().filter_map(|id| known.remove(id.as_str())).collect())
    }

    /// Führt zu genau diesem Angebot. `None`: es ist inzwischen weg. Nachgesehen wird das nur, wenn
    /// gerade eine Anfrage frei ist, sonst entsteht die Adresse ohne die Handelsseite.
    pub fn offer_url(&self, seller: &str, base: &str, cancel: &AtomicBool) -> Option<String> {
        let query = seller_query(seller, base);
        if self.checks_left() > 0 {
            let body = json!({ "query": query, "sort": { "price": "asc" } });
            match self.hits(&body, true, cancel) {
                Ok((_, hits)) if hits.total == 0 => return None,
                Ok((_, hits)) => return Some(self.url(&hits.query_id)),
                Err(e) => tracing::warn!("Angebot: {e}"),
            }
        }
        Some(self.url(&query_id(&self.asked(&json!({ "query": query }))["query"])))
    }

    /// Dieselbe Suche auf der Handelsseite.
    pub fn url(&self, query_id: &str) -> String {
        format!(
            "https://pathofexile2.com/trade/search/poe2/{}/{query_id}",
            self.league.replace(' ', "%20")
        )
    }

    pub fn rates(&self) -> Result<Rates, MarketError> {
        Ok(self.exchange()?.rates)
    }

    fn exchange(&self) -> Result<Exchange, MarketError> {
        self.rates.get(&self.league).ok_or(MarketError::NoRates)
    }

    pub fn ex_per_divine(&self) -> Result<f64, MarketError> {
        Ok(self.rates()?.rate(Currency::Divine))
    }

    /// So viele Preisabfragen gehen gerade noch, ohne zu warten.
    pub fn checks_left(&self) -> u32 {
        checks_available(&self.trade.limits())
    }

    /// Alles, was ein Konto öffentlich anbietet, und ob das vollständig ist. `account` mit Nummer: `Name#1234`.
    pub fn sold_by(&self, account: &str, cancel: &AtomicBool) -> Result<(Vec<Value>, bool), MarketError> {
        let mut ids: Vec<String> = Vec::new();
        let mut query = String::new();
        let mut complete = false;
        // Je Suche kommen höchstens 50 bis 100 Treffer: einmal von unten, einmal von oben.
        for sort in ["asc", "desc"] {
            let body = json!({
                "query": {
                    "status": {"option": "any"},
                    "stats": [{"type": "and", "filters": []}],
                    "filters": {"trade_filters": {"filters": {
                        "account": {"input": account},
                        "sale_type": {"option": "any"},
                    }}},
                },
                "sort": {"price": sort},
            });
            let (id, total, found) = self.trade.search_ids(&body, cancel)?;
            query = id;
            ids.extend(found);
            let mut seen = HashSet::new();
            ids.retain(|id| seen.insert(id.clone()));
            complete = ids.len() >= total;
            if complete {
                break;
            }
        }
        // Immer frisch: der eigene Preis kann gerade erst geändert worden sein.
        let found = self.listings(&ids, &query, true, cancel)?;
        // Fehlt beim Abruf eins, ist unklar, ob es verkauft ist.
        let complete = complete && found.len() == ids.len();
        Ok((found, complete))
    }

    /// Das Bild zum Item, falls eins zu finden ist.
    pub fn picture(&self, item: &ItemData, priced: &Priced) -> Option<String> {
        match good(item) {
            Some((name, _)) => self.pictures.good(name),
            None => self.pictures.load(priced.icon.as_deref()?),
        }
    }

    pub fn price(&self, item: &ItemData, cancel: &AtomicBool) -> Result<Priced, MarketError> {
        let mut priced = self.price_as_is(item, cancel)?;
        let Some(f) = as_base(item) else {
            return Ok(priced);
        };
        let config = ValuationConfig {
            max_steps: 1,
            ..ValuationConfig::default()
        };
        let found = match run_valuation(&*self.trade, &f, &config, cancel, |_| {}) {
            Err(e) if e != MarketError::Cancelled && priced.range.is_some() => {
                priced.cut_short(e);
                return Ok(priced);
            }
            other => other?,
        };
        let asks: Vec<(&str, f64)> = found
            .listings
            .iter()
            .map(|l| (l.listing.seller.as_str(), l.price_ex))
            .collect();
        // Verkauft wird es als das, was mehr bringt.
        if let Some(c) = ceiling(&asks)
            && priced.range.is_none_or(|r| r.low_ex < c)
        {
            priced.range = Some(by_sum(c, found.rates));
            priced.from(&found, By::Sum);
        }
        Ok(priced)
    }

    fn price_as_is(&self, item: &ItemData, cancel: &AtomicBool) -> Result<Priced, MarketError> {
        if let Some((name, amount)) = good(item) {
            let now = self.exchange()?;
            let range = now.each(name).map(|ex| PriceRange {
                low_ex: ex * f64::from(amount),
                high_ex: ex * f64::from(amount),
                trust: Trust::High,
                ex_per_divine: now.rates.rate(Currency::Divine),
                ex_per_chaos: None,
                chaos_rate: Some(now.rates.rate(Currency::Chaos)),
                at_least: false,
            });
            return Ok(Priced {
                range,
                ..Priced::default()
            });
        }
        if is_unsupported_for_valuation(item) {
            return Ok(Priced::default());
        }
        let (filters, config) = valuation(item);
        let found = match run_valuation(&*self.trade, &filters, &config, cancel, |_| {}) {
            Err(e) if e.too_complex() => {
                let least = self.at_least(item, None, cancel)?;
                let mut priced = Priced::default();
                priced.at_least(least.found.ok_or(e)?);
                if let Some(why) = least.cut {
                    priced.cut_short(why);
                }
                return Ok(priced);
            }
            other => other?,
        };
        // Bilder gibt es je Basis, bei einzigartigen Items je Name, und nach dem wird schon gesucht.
        let icon = found
            .listings
            .iter()
            .find(|l| item.base_type.as_deref() == Some(&l.listing.base_type))
            .and_then(|l| l.listing.icon.clone());
        let mut priced = Priced {
            range: None,
            icon,
            ..Priced::default()
        };
        let by = if filters.unique_name.is_some() {
            By::Name
        } else {
            By::Lines
        };
        priced.from(&found, by);
        let trust = match found.confidence {
            // Zeile für Zeile gleicht dem Item keins. Dann zählt, was in der Summe ebenso gut ist.
            Confidence::Insufficient => {
                if let Some((c, summed)) = self.as_good_a_bit_later(item, cancel)? {
                    priced.range = Some(by_sum(c, found.rates));
                    priced.from(&summed, By::Sum);
                    return Ok(priced);
                }
                let least = self.at_least(item, cheapest(found.listings.iter().filter(|l| l.step == 0)), cancel)?;
                let nothing = least.found.is_none();
                if let Some(found) = least.found {
                    priced.at_least(found);
                }
                match found.cut.or(least.cut) {
                    // Nicht zu Ende gesucht ist etwas anderes als nichts gefunden.
                    Some(why) if nothing => return Err(why),
                    Some(why) => priced.cut_short(why),
                    None => {}
                }
                return Ok(priced);
            }
            Confidence::Low => Trust::Low,
            Confidence::Medium => Trust::Medium,
            Confidence::High => Trust::High,
        };
        let usual = most_common(
            found
                .listings
                .iter()
                .filter(|l| l.excluded.is_none())
                .map(|l| l.listing.price.currency),
        );
        // Die genaue Suche findet nur, was mindestens dieselben Eigenschaften hat.
        let exact = found.steps.first().is_some_and(|s| s.kind == StepKind::Exact);
        let as_good: Vec<(&str, f64)> = found
            .listings
            .iter()
            .filter(|l| exact && l.step == 0 && l.excluded.is_none())
            .map(|l| (l.listing.seller.as_str(), l.price_ex))
            .collect();
        let mut cut = found.cut.clone();
        if trust == Trust::Low && as_good.is_empty() && filters.unique_name.is_none() {
            // Gefunden wurde nur Schwächeres, und davon das Billigste. Was ebenso gut ist, sagt mehr.
            match self.as_good_a_bit_later(item, cancel) {
                Ok(Some((c, summed))) => {
                    priced.range = Some(by_sum(c, found.rates));
                    priced.from(&summed, By::Sum);
                    return Ok(priced);
                }
                Ok(None) => {}
                Err(MarketError::Cancelled) => return Err(MarketError::Cancelled),
                Err(e) => cut = Some(e),
            }
        }
        if trust == Trust::Low || by == By::Name {
            // Ist nur Schwächeres zu haben, sagt dessen Preis, was es mindestens wert ist.
            let few = match (by, ceiling(&as_good)) {
                // Von genau diesem Item mit so hohen Werten gibt es zwei: die zählen, nicht die vielen schwächeren.
                (By::Name, Some(c)) if found.steps.len() > 1 => Some(by_sum(c, found.rates)),
                (_, None) if by == By::Name || as_good.is_empty() => {
                    let weaker = found.listings.iter().filter(|l| l.excluded.is_none());
                    let weaker = weaker.filter(|l| by == By::Name || l.similarity.tier_gap >= 0.0);
                    let weaker: Vec<(&str, f64)> = weaker.map(|l| (l.listing.seller.as_str(), l.price_ex)).collect();
                    let c = floor(&weaker).filter(|c| by == By::Name || found.estimate.is_none_or(|e| *c > e.low_ex));
                    // Nur bei einem einzigen Verkäufer bleibt es bei der Schätzung.
                    c.map(|c| from_below(c, found.rates))
                }
                _ => None,
            };
            if few.is_some() {
                priced.range = few;
                if let Some(why) = cut {
                    priced.cut_short(why);
                }
                return Ok(priced);
            }
        }
        let ceiling = ceiling(&as_good).filter(|_| trust == Trust::Low && filters.unique_name.is_none());
        let summed = match self.as_good_in_sum(item, 0, cancel) {
            Err(e) if e != MarketError::Cancelled && found.estimate.is_some() => {
                cut = Some(e);
                None
            }
            other => other?,
        };
        let ceiling = match summed {
            Some((c, summed)) => {
                // Drückt die Summe den Preis, zeigt die Karte auch die Angebote, an denen das liegt.
                if found.estimate.is_some_and(|e| c < e.low_ex) {
                    priced.from(&summed, By::Sum);
                }
                Some(ceiling.map_or(c, |old| old.min(c)))
            }
            None => ceiling,
        };
        priced.range = found.estimate.map(|e| PriceRange {
            low_ex: ceiling.map_or(e.low_ex, |c| e.low_ex.min(c)),
            high_ex: ceiling.map_or(e.high_ex, |c| e.high_ex.min(c * PATIENCE)),
            trust,
            ex_per_divine: found.rates.rate(Currency::Divine),
            ex_per_chaos: (usual == Some(Currency::Chaos)).then(|| found.rates.rate(Currency::Chaos)),
            chaos_rate: Some(found.rates.rate(Currency::Chaos)),
            at_least: false,
        });
        if let Some(why) = cut {
            priced.cut_short(why);
        }
        Ok(priced)
    }

    /// Wie [`Self::as_good_in_sum`]. Gibt es so früh zu wenig davon, zählt auch, was man erst einige
    /// Stufen später tragen kann. Das ist eher billiger, der Preis also vorsichtig geschätzt.
    fn as_good_a_bit_later(
        &self,
        item: &ItemData,
        cancel: &AtomicBool,
    ) -> Result<Option<(f64, ValuationResult)>, MarketError> {
        let early = rare_traits(item, 0).iter().any(|p| p.id == "lvl");
        for later in if early { &LATER[..] } else { &LATER[..1] } {
            let found = self.as_good_in_sum(item, *later, cancel)?;
            if found.is_some() {
                return Ok(found);
            }
        }
        Ok(None)
    }

    /// Was etwas in der Summe ebenso Gutes kostet: gleicher Waffenschaden, gleiche Verteidigung,
    /// gleiches Leben und gleiche Widerstände, egal aus welchen Zeilen. Der zweitbilligste Verkäufer,
    /// und was die Suche gefunden hat.
    fn as_good_in_sum(
        &self,
        item: &ItemData,
        later: u32,
        cancel: &AtomicBool,
    ) -> Result<Option<(f64, ValuationResult)>, MarketError> {
        match sum_filters(item, later) {
            Some(f) => match self.search_once(&f, cancel) {
                // Eine kleinere Suche kann noch klappen.
                Err(e) if e.too_complex() => Ok(None),
                other => other.map(|found| ceiling(&asks(&found)).map(|c| (c, found))),
            },
            None => Ok(None),
        }
    }

    /// Der Preis nach eigener Auswahl. Alles Gefundene kann mindestens, was angekreuzt ist.
    fn price_chosen(&self, item: &ItemData, chosen: &Chosen, cancel: &AtomicBool) -> Result<Priced, MarketError> {
        let mut f = valuation(item).0;
        choose(&mut f, chosen);
        let found = self.search_once(&f, cancel)?;
        let asks = asks(&found);
        let sellers: HashSet<&str> = asks.iter().map(|(seller, _)| *seller).collect();
        let c = ceiling(&asks).or_else(|| cheapest(found.listings.iter()));
        let mut priced = Priced {
            range: c.map(|c| PriceRange {
                trust: if sellers.len() >= ENOUGH {
                    Trust::Medium
                } else {
                    Trust::Low
                },
                ..by_sum(c, found.rates)
            }),
            ..Priced::default()
        };
        priced.from(&found, By::Sum);
        Ok(priced)
    }

    fn search_once(&self, f: &SearchFilters, cancel: &AtomicBool) -> Result<ValuationResult, MarketError> {
        let config = ValuationConfig {
            max_steps: 1,
            ..ValuationConfig::default()
        };
        run_valuation(&*self.trade, f, &config, cancel, |_| {})
    }

    /// Gibt es nichts ebenso Gutes, sagt Schwächeres, was es mindestens wert ist: dasselbe ohne eine
    /// seiner Eigenschaften, sonst nur mit den wichtigsten. Das Item kann alles davon, also zählt der
    /// höchste dieser Preise. `as_good`: was das billigste ebenso Gute kostet, falls es eins gibt.
    /// Der Fehler sagt, dass nicht alles gefragt werden konnte.
    fn at_least(&self, item: &ItemData, as_good: Option<f64>, cancel: &AtomicBool) -> Result<Least, MarketError> {
        let mut least = Least::default();
        if !matches!(item.rarity, Some(Rarity::Magic | Rarity::Rare)) {
            return Ok(least);
        }
        let mut f = sum_filters(item, 0).unwrap_or_else(|| valuation(item).0);
        // Was sich noch verbessern lässt, kostet mehr und sagt nichts über das, was fertig ist.
        if item.rarity == Some(Rarity::Rare) {
            f.rarity = RarityFilter::Rare;
        }
        if item.flags.corrupted {
            f.corrupted = Some(true);
        }
        let mut answered = false;
        for round in weaker(&f) {
            for one in round {
                match self.search_once(&one, cancel) {
                    Ok(found) => {
                        answered = true;
                        if let Some(c) = floor(&asks(&found))
                            && least.found.as_ref().is_none_or(|(old, _)| c > *old)
                        {
                            least.found = Some((c, found));
                        }
                    }
                    Err(MarketError::Cancelled) => return Err(MarketError::Cancelled),
                    Err(e) if e.too_complex() => least.cut = Some(e),
                    Err(e) => {
                        least.cut = Some(e);
                        return Ok(least.capped(as_good));
                    }
                }
            }
            if least.found.is_some() {
                break;
            }
        }
        if answered && least.cut.as_ref().is_some_and(MarketError::too_complex) {
            least.cut = None;
        }
        Ok(least.capped(as_good))
    }
}

/// Was ein Item mindestens wert ist.
#[derive(Default)]
struct Least {
    found: Option<(f64, ValuationResult)>,
    cut: Option<MarketError>,
}

impl Least {
    /// Steht ebenso Gutes für weniger da, zählt das. Ein Lockpreis zählt nicht.
    fn capped(mut self, as_good: Option<f64>) -> Self {
        if let (Some((c, _)), Some(good)) = (&mut self.found, as_good)
            && good * GAP > *c
        {
            *c = c.min(good);
        }
        self
    }
}

fn asks(found: &ValuationResult) -> Vec<(&str, f64)> {
    found
        .listings
        .iter()
        .map(|l| (l.listing.seller.as_str(), l.price_ex))
        .collect()
}

/// Wie [`ceiling`], aber vorsichtig: unter drei Verkäufern zählt der billigste, denn der andere kann
/// etwas viel Besseres haben. Einer allein ist kein Markt.
fn floor(weaker: &[(&str, f64)]) -> Option<f64> {
    let second = ceiling(weaker)?;
    let sellers: HashSet<&str> = weaker.iter().map(|(seller, _)| *seller).collect();
    if sellers.len() >= 3 {
        return Some(second);
    }
    weaker.iter().map(|(_, ex)| *ex).min_by(f64::total_cmp)
}

/// Wonach gesucht wird, wenn nur die Summe zählt. `None`, wenn es dafür nichts Zählbares gibt.
fn sum_filters(item: &ItemData, later: u32) -> Option<SearchFilters> {
    let gear = item.item_class.as_deref().and_then(category_for_class);
    let gear = gear.is_some_and(|c| ["weapon.", "armour.", "accessory."].iter().any(|p| c.starts_with(p)));
    if !gear || item.rarity != Some(Rarity::Rare) {
        return None;
    }
    let single = SearchFilters::from_item(item, &FilterDefaults::default());
    let ticks = valtrix_pricecheck::filters::DefaultTicks::Totals;
    let mut f = SearchFilters::from_item(
        item,
        &FilterDefaults {
            ticks,
            ..FilterDefaults::default()
        },
    );
    f.use_base_type = false;
    let in_props = |t: &str| {
        (item.weapon_stats().is_some()
            && (t.contains("Physical Damage")
                || t.starts_with("Adds #")
                || t.contains("Attack Speed")
                || t.contains("Critical Hit Chance")))
            || ["Armour", "Evasion", "Energy Shield"].iter().any(|d| t.contains(d))
                && f.props
                    .iter()
                    .any(|p| p.enabled && ["ar", "ev", "es"].contains(&p.id.as_str()))
    };
    let summed: Vec<usize> = f
        .totals
        .iter()
        .filter(|t| t.enabled)
        .flat_map(|t| t.parts.clone())
        .collect();
    // Was keine Summe enthält, muss das andere Item selbst haben.
    let keep: Vec<bool> = single
        .stats
        .iter()
        .enumerate()
        .map(|(i, s)| s.enabled && s.weight >= 0.6 && !summed.contains(&i) && !in_props(&s.template))
        .collect();
    for (s, k) in f.stats.iter_mut().zip(keep) {
        s.enabled |= k;
    }
    for p in &mut f.props {
        p.enabled |= p.id == "crit";
    }
    if f.enabled_stats().count() + f.enabled_totals().count() + f.enabled_props().count() == 0 {
        return None;
    }
    f.props.extend(rare_traits(item, later));
    like_state(&mut f, item);
    Some(f)
}

/// Schwächere Suchen in Runden, die nächstliegenden zuerst: die drei wichtigsten Eigenschaften (oder
/// alle bis auf eine), dann zwei, dann eine. Höchstens vier Suchen, denn die Handelsseite erlaubt wenige. Stufe und Fassungen bleiben immer.
fn weaker(f: &SearchFilters) -> Vec<Vec<SearchFilters>> {
    #[derive(Clone, Copy)]
    enum Part {
        Stat(usize),
        Total(usize),
        Prop(usize),
    }
    let stats = f.stats.iter().enumerate().filter(|(_, s)| s.enabled);
    let totals = f.totals.iter().enumerate().filter(|(_, t)| t.enabled);
    let props = f.props.iter().enumerate();
    let props = props.filter(|(_, p)| p.enabled && !["lvl", "rune_sockets"].contains(&p.id.as_str()));
    // Schaden und Verteidigung machen eine Waffe oder Rüstung aus, danach kommen Leben und Widerstände.
    let mut parts: Vec<(f32, Part)> = stats
        .map(|(i, s)| (s.weight, Part::Stat(i)))
        .chain(totals.map(|(i, _)| (0.7, Part::Total(i))))
        .chain(props.map(|(i, p)| (if p.id == "crit" { 0.5 } else { 0.95 }, Part::Prop(i))))
        .collect();
    parts.sort_by(|a, b| b.0.total_cmp(&a.0));
    let only = |keep: &[usize]| {
        let mut one = f.clone();
        for (_, (_, part)) in parts.iter().enumerate().filter(|(i, _)| !keep.contains(i)) {
            match *part {
                Part::Stat(i) => one.stats[i].enabled = false,
                Part::Total(i) => one.totals[i].enabled = false,
                Part::Prop(i) => one.props[i].enabled = false,
            }
        }
        one
    };
    let rounds: &[&[&[usize]]] = match parts.len() {
        0 | 1 => &[],
        2 => &[&[&[0], &[1]]],
        3 => &[&[&[0, 1], &[0, 2]], &[&[0]]],
        _ => &[&[&[0, 1, 2]], &[&[0, 1], &[0, 2]], &[&[0]]],
    };
    rounds
        .iter()
        .map(|round| round.iter().map(|keep| only(keep)).collect())
        .collect()
}

/// Die Handelsseite kennt keine Adresse für ein einzelnes Item, also die Suche nach dieser Basis bei
/// diesem Verkäufer.
fn seller_query(seller: &str, base: &str) -> Value {
    json!({
        "filters": { "trade_filters": { "filters": { "account": { "input": seller } } } },
        "status": { "option": "securable" },
        "type": base,
    })
}

/// Die Kennung in der Adresse einer Suche ist die gepackte Suche selbst.
fn query_id(query: &Value) -> String {
    const UNIX: u8 = 3;
    let mut packed = GzBuilder::new()
        .operating_system(UNIX)
        .write(Vec::new(), Compression::default());
    // In den Speicher zu schreiben kann nicht scheitern.
    let _ = packed.write_all(query.to_string().as_bytes());
    URL_SAFE_NO_PAD.encode(packed.finish().unwrap_or_default())
}

/// Name und Menge, wenn die Währungsbörse es handelt: Währung, Runen, Essenzen, Fragmente.
pub(crate) fn good(item: &ItemData) -> Option<(&'static str, u32)> {
    if matches!(
        item.rarity,
        Some(Rarity::Normal | Rarity::Magic | Rarity::Rare | Rarity::Unique)
    ) {
        return None;
    }
    let names = [Some(item.display_name()), item.base_type.as_deref()];
    let name = names.into_iter().flatten().find_map(good_name)?;
    // `1.204/20`, in jeder Sprache mit eigenem Tausendertrenner.
    let stack = item.properties.iter().find_map(|p| {
        let (now, most) = p.value.as_deref()?.split_once('/')?;
        most.trim().parse::<u32>().ok()?;
        now.replace(|c: char| !c.is_ascii_digit(), "").parse().ok()
    });
    Some((name, stack.unwrap_or(1).max(1)))
}

/// So viel mehr bekommt man mit Geduld höchstens als für das, was es ebenso gut schon gibt.
pub(crate) const PATIENCE: f64 = 1.5;

/// Der Preis, wenn das billigste ebenso Gute `c` kostet.
fn by_sum(c: f64, rates: Rates) -> PriceRange {
    PriceRange {
        low_ex: c,
        high_ex: c * PATIENCE,
        trust: Trust::Low,
        ex_per_divine: rates.rate(Currency::Divine),
        ex_per_chaos: None,
        chaos_rate: Some(rates.rate(Currency::Chaos)),
        at_least: false,
    }
}

/// Der Preis, wenn nur Schwächeres verkauft wird und das `c` kostet.
fn from_below(c: f64, rates: Rates) -> PriceRange {
    PriceRange {
        high_ex: c,
        at_least: true,
        ..by_sum(c, rates)
    }
}

fn cheapest<'a>(listings: impl Iterator<Item = &'a ScoredListing>) -> Option<f64> {
    listings.map(|l| l.price_ex).min_by(f64::total_cmp)
}

/// Niemand zahlt mehr, als ein ebenso gutes Item kostet. Ein einzelner Preis kann ein Lockangebot
/// sein, darum zählt der zweitbilligste Verkäufer. Angebote: Verkäufer und Preis.
fn ceiling(as_good: &[(&str, f64)]) -> Option<f64> {
    let mut sorted = as_good.to_vec();
    sorted.sort_by(|a, b| a.1.total_cmp(&b.1));
    sorted.drain(..decoys(&sorted));
    let first = sorted.first()?.0;
    sorted.iter().find(|(seller, _)| *seller != first).map(|(_, ex)| *ex)
}

/// So viel teurer als der letzte Lockpreis ist mindestens das erste echte Angebot.
const GAP: f64 = 3.0;

/// Wie viele der billigsten Angebote weit unter allen anderen liegen: Lockpreise und Vertipper.
fn decoys(sorted: &[(&str, f64)]) -> usize {
    let middle = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    if sorted.len() < 5 {
        return 0;
    }
    let mut logs: Vec<f64> = sorted.iter().map(|(_, ex)| ex.max(1e-9).ln()).collect();
    let usual = middle(&mut logs);
    let spread = middle(&mut logs.iter().map(|l| (l - usual).abs()).collect());
    // Dieselbe Grenze wie bei der genauen Suche.
    let least = usual - 3.0 * (spread * 1.4826).max(0.25);
    let many = logs.iter().take_while(|l| **l < least).count();
    // Liegt ein Drittel so tief, ist das der Preis.
    if many * 3 >= sorted.len() {
        return 0;
    }
    // Zwischen Lockpreisen und echten klafft eine Lücke. Steigen die Preise Schritt für Schritt, sind
    // auch die billigsten echt.
    (1..=many)
        .rev()
        .find(|k| sorted[*k].1 >= sorted[k - 1].1 * GAP)
        .unwrap_or(0)
}

/// Eigenschaften, für die bei einem einzigartigen Item niemand mehr bezahlt.
const SIDE_ROLLS: [&str; 8] = [
    "to Strength",
    "to Dexterity",
    "to Intelligence",
    "Mana Regeneration",
    "Accuracy",
    "Stun Threshold",
    "Attribute Requirements",
    "Light Radius",
];

/// Bis zu dieser Stufe zahlt man dafür, dass man etwas so früh tragen kann.
const EARLY: u32 = 60;

/// Um so viele Stufen wird weiter gesucht, solange es zu wenig Vergleichbares gibt.
const LATER: [u32; 3] = [0, 10, 20];

/// So viele Fassungen kann jeder nachrüsten. Mehr gibt es nur mit Glück.
fn usual_sockets(category: &str) -> u32 {
    const TWO: [&str; 9] = [
        "armour.chest",
        "weapon.twosword",
        "weapon.twoaxe",
        "weapon.twomace",
        "weapon.warstaff",
        "weapon.talisman",
        "weapon.bow",
        "weapon.crossbow",
        "weapon.staff",
    ];
    if TWO.contains(&category) { 2 } else { 1 }
}

/// Was den Preis vervielfacht und in keiner Zeile steht. Gute Ausrüstung für niedrige Stufen ist viel
/// mehr wert als ebenso gute für hohe, und eine Fassung mehr als üblich kann niemand nachrüsten.
/// Darum zählt zum Vergleich nur, was das auch hat, höchstens `later` Stufen später.
fn rare_traits(item: &ItemData, later: u32) -> Vec<PropFilter> {
    let Some(category) = item.item_class.as_deref().and_then(category_for_class) else {
        return Vec::new();
    };
    let gear = ["weapon.", "armour.", "accessory."]
        .iter()
        .any(|p| category.starts_with(p));
    let crafted = matches!(item.rarity, Some(Rarity::Magic | Rarity::Rare));
    if !gear || !(crafted || item.rarity == Some(Rarity::Unique)) {
        return Vec::new();
    }
    let row = |id: &str, n: u32, least: bool| PropFilter {
        id: id.into(),
        enabled: true,
        value: f64::from(n),
        min: least.then_some(f64::from(n)),
        max: (!least).then_some(f64::from(n)),
    };
    // Ein einzigartiges Item hat immer dieselbe Stufe.
    let level = item.requirements.level.filter(|l| crafted && *l <= EARLY);
    // Verderbtes lässt sich nicht mehr nachrüsten: dort zählt jede Fassung.
    let usual = if item.flags.corrupted {
        0
    } else {
        usual_sockets(category)
    };
    let sockets = item.sockets.filter(|n| *n > usual);
    let level = level.map(|l| row("lvl", l + later, false));
    level
        .into_iter()
        .chain(sockets.map(|n| row("rune_sockets", n, true)))
        .collect()
}

/// Was niemand mehr verbessern kann, ist billiger. Darum wird ein Item nicht mit verderbten,
/// gespiegelten oder geheiligten verglichen, wenn es selbst nichts davon ist.
fn like_state(f: &mut SearchFilters, item: &ItemData) {
    let flags = &item.flags;
    if !item.item_class.as_deref().is_some_and(|c| c.starts_with("Waystone")) && !flags.sanctified {
        f.corrupted = (!flags.corrupted).then_some(false);
        if flags.corrupted && !flags.twice_corrupted {
            f.misc.push(("twice_corrupted".into(), false));
        }
    }
    if matches!(item.rarity, Some(Rarity::Normal | Rarity::Magic | Rarity::Rare)) {
        if !flags.mirrored {
            f.misc.push(("mirrored".into(), false));
        }
        if !flags.sanctified && !flags.corrupted {
            f.misc.push(("sanctified".into(), false));
        }
    }
}

/// Eine gebrochene Zeile bleibt beim Basteln immer stehen. Mit einer guten ist schon die Basis viel
/// wert, egal was sonst darauf steht: gesucht wird dieselbe Basis mit derselben gebrochenen Zeile.
fn as_base(item: &ItemData) -> Option<SearchFilters> {
    let flags = &item.flags;
    let fixed = flags.corrupted || flags.mirrored || flags.sanctified;
    if fixed || !matches!(item.rarity, Some(Rarity::Magic | Rarity::Rare)) {
        return None;
    }
    let mut f = SearchFilters::from_item(item, &FilterDefaults::default());
    f.stats.retain(|s| s.fractured);
    if f.stats.is_empty() {
        return None;
    }
    for s in &mut f.stats {
        s.enabled = true;
        // Etwas Luft, wie bei Exiled Exchange 2.
        s.min = s.item_value.map(|v| if v > 0.0 { v * 0.98 } else { v });
    }
    f.totals.clear();
    f.props.clear();
    f.single_mod = None;
    f.fractured_base = true;
    // Ab hier bringt eine höhere Gegenstandsstufe nichts mehr. Bei Juwelen ist sie egal.
    let class = item.item_class.as_deref().unwrap_or_default();
    let most = if ["Wands", "Staves"].contains(&class) { 81 } else { 82 };
    f.use_item_level = f.item_level_min.is_some() && class != "Jewels";
    f.item_level_min = f.item_level_min.map(|l| l.min(most));
    like_state(&mut f, item);
    Some(f)
}

/// So nah am eigenen Wert muss der eines anderen einzigartigen Items sein: ein Zehntel der Spanne
/// darunter. Hohe Werte kosten mehr, und über der Spanne liegt nur, wer beim Verderben Glück hatte.
fn near_roll(s: &StatFilter) -> Option<f64> {
    let (value, (lo, hi)) = (s.item_value?, s.item_range?);
    let near = value - (hi - lo) * 0.1;
    // Kleine ganze Zahlen sind Stufen: +3 ist nicht 2,8.
    let near = if value.fract() == 0.0 && value < 10.0 {
        near.ceil()
    } else {
        (near * 10.0).floor() / 10.0
    };
    // Weniger wäre hier besser.
    let bad = ["taken", "reduced", "Requirements"]
        .iter()
        .any(|w| s.template.contains(w));
    (!bad && lo > 0.0 && hi > lo && value <= hi * 1.3 && s.min.is_none_or(|m| near > m)).then_some(near)
}

/// Womit verglichen wird. Ein einzigartiges Item gibt es fertig zu kaufen: es kostet, was das
/// billigste mit ebenso guten wichtigen Werten kostet, ohne Aufschlag für den Rest.
fn valuation(item: &ItemData) -> (SearchFilters, ValuationConfig) {
    let mut filters = SearchFilters::from_item(item, &FilterDefaults::default());
    let mut config = ValuationConfig::default();
    if filters.unique_name.is_some() {
        config.similarity.roll_elasticity = 0.0;
        let side = |s: &StatFilter| s.kind == ModKind::Implicit || SIDE_ROLLS.iter().any(|r| s.template.contains(r));
        if filters.enabled_stats().any(|s| !side(s)) {
            for s in filters.stats.iter_mut().filter(|s| side(s)) {
                s.enabled = false;
                s.weight = 0.0;
            }
        }
        for s in filters.stats.iter_mut().filter(|s| s.enabled) {
            s.min = near_roll(s).or(s.min);
        }
    }
    // Juwelen etwa haben weder Leben noch Widerstände: ohne Vorgabe käme irgendein billigstes.
    let searched = filters.enabled_stats().count() + filters.enabled_totals().count() + filters.enabled_props().count();
    let jewel = item.item_class.as_deref() == Some("Jewels");
    if (searched == 0 || jewel) && matches!(item.rarity, Some(Rarity::Magic | Rarity::Rare)) {
        for s in filters.stats.iter_mut().filter(|s| s.item_value.is_some()) {
            s.enabled = true;
        }
    }
    filters.props.extend(rare_traits(item, 0));
    like_state(&mut filters, item);
    (filters, config)
}

/// Path of Building mit geladenem Build. Nicht `Send`.
pub struct Character {
    pub build: Build,
    pub(crate) engine: Engine,
    pub(crate) helpers: Helpers,
    /// Ohne Schaden im Build ist jeder Waffenvergleich sinnlos.
    pub has_damage: bool,
    /// Wie viel vom Passivbaum des Builds in die Rechnung eingeht.
    pub tree: TreeFit,
    /// Der Skill, an dem alles gemessen wird: Nummer in Path of Building und Name.
    pub(crate) main: (usize, String),
}

/// So viel stärker muss ein anderer Skill sein, damit er statt des gespeicherten zählt.
const CLEARLY_STRONGER: f64 = 2.0;

/// Gemessen wird am gespeicherten Hauptskill, außer ein anderer ist klar stärker: oft steht im
/// Build noch der Skill vom Leveln oder ein Hilfsskill, und jedes Urteil wäre falsch.
fn main_skill(engine: &Engine) -> Result<(usize, String), CheckError> {
    let groups = engine.groups().map_err(pob)?;
    let dps = |g: &GroupCalc| g.combined_dps + g.minion_dps;
    let saved = engine.main_group().map_err(pob)?;
    let now = engine.defence().map_err(pob)?.stats.dps;
    let name = |index| {
        let group = groups.iter().find(|g| g.index == index);
        group.map_or(String::new(), |g| {
            if g.skill.is_empty() {
                g.label.clone()
            } else {
                g.skill.clone()
            }
        })
    };
    let best = groups
        .iter()
        .filter(|g| g.error.is_none() && g.index != saved)
        .max_by(|a, b| dps(a).total_cmp(&dps(b)));
    if let Some(best) = best.filter(|b| dps(b) > 0.0 && dps(b) >= now * CLEARLY_STRONGER) {
        engine.choose(Some(best.index)).map_err(pob)?;
        // Skills nur für einen anderen Waffensatz rechnen mit dem getragenen nicht.
        if engine.defence().map_err(pob)?.stats.dps >= now * CLEARLY_STRONGER {
            return Ok((best.index, name(best.index)));
        }
        engine.choose(None).map_err(pob)?;
    }
    Ok((saved, name(saved)))
}

impl Character {
    pub fn new(build: Build) -> Result<Self, CheckError> {
        Self::with_helpers(build, 0)
    }

    /// Mit weiteren Rechenkernen für Ratschläge und Profil. Für einzelne Items lohnen sie nicht.
    pub fn with_helpers(build: Build, many: usize) -> Result<Self, CheckError> {
        let helpers = Helpers::start(&build.xml, many);
        let mut engine = Engine::new().map_err(pob)?;
        engine.load(&build.xml, &[]).map_err(pob)?;
        let main = main_skill(&engine)?;
        let stats = engine.defence().map_err(pob)?.stats;
        Ok(Self {
            build,
            main,
            tree: engine.tree().map_err(pob)?,
            engine,
            helpers,
            has_damage: stats.dps > 0.0 || stats.full_dps > 0.0,
        })
    }

    /// Wonach die Handelsseite für diesen Platz sucht. Leer, wenn dort nichts hinpasst.
    pub fn trade_category(&self, slot: &str) -> String {
        self.engine
            .weights(slot, "both")
            .map_or_else(|_| String::new(), |w| w.category)
    }

    /// Das Item (englischer Text) an jedem Platz, an den es passt.
    pub fn fits(&self, english: &str, needs: &Requirements) -> Result<Vec<Fit>, CheckError> {
        let compared = self.engine.item(english).map_err(pob)?;
        let only_if = compared.idle.into_iter().next();
        // Zwei Wörter sind Zierde wie „Extra blood“.
        let telling = |lines: Vec<String>| lines.into_iter().find(|l| l.split(' ').count() > 2);
        let unknown = telling(compared.unknown);
        Ok(compared
            .slots
            .into_iter()
            .map(|s| Fit {
                change: Change::between(s.before.as_ref().unwrap_or(&compared.base), &s.stats),
                missing: missing(needs, self.build.level, &compared.base, &s),
                only_if: only_if.clone(),
                uncounted: telling(s.uncounted),
                unknown: unknown.clone(),
                yours: s
                    .yours
                    .map(|y| if y == "anoint" { Yours::Anoint } else { Yours::Runes }),
                worn: s.worn,
                slot: s.slot,
                replaces: s.replaced,
            })
            .collect())
    }
}

/// Was zum Tragen fehlt, auch bei dem, was man schon trägt: ein Tausch kann einem anderen Item die
/// Attribute nehmen. Was das neue Item selbst an Attributen gibt, zählt für seine eigene
/// Anforderung nicht.
fn missing(needs: &Requirements, level: u32, before: &Stats, new: &SlotCompare) -> Vec<Reason> {
    let level = needs
        .level
        .filter(|l| *l > level)
        .map(|level| Reason::NeedsLevel { level });
    let written = [needs.str, needs.dex, needs.int].map(|n| f64::from(n.unwrap_or(0)));
    let all = lacking(&new.stats);
    let already = lacking(before);
    let have = [new.stats.str, new.stats.dex, new.stats.int];
    let attributes = [Attribute::Strength, Attribute::Dexterity, Attribute::Intelligence];
    level
        .into_iter()
        .chain(attributes.into_iter().enumerate().filter_map(|(i, attribute)| {
            let item = written[i].max(new.needs[i]) - (have[i] - new.own[i]);
            // Fehlte es vorher schon genauso, liegt es nicht am Tausch.
            let others = if all[i] > already[i] { all[i] } else { 0.0 };
            let missing = item.max(others);
            (missing > 0.0).then_some(Reason::NeedsAttribute { attribute, missing })
        }))
        .collect()
}

/// Stärke, Geschick, Intelligenz: was zur höchsten Anforderung im Build fehlt.
pub(crate) fn lacking(s: &Stats) -> [f64; 3] {
    [
        (s.need_str - s.str).max(0.0),
        (s.need_dex - s.dex).max(0.0),
        (s.need_int - s.int).max(0.0),
    ]
}

pub(crate) fn calculable(slot: &str) -> bool {
    !slot.starts_with("Flask") && !slot.starts_with("Charm")
}

/// Kann man anlegen oder in den Baum setzen.
fn is_gear(item: &ItemData) -> bool {
    let category = item.item_class.as_deref().and_then(category_for_class);
    category.is_some_and(|c| !c.starts_with("map.") && !c.starts_with("sanctum."))
}

pub(crate) fn pob(e: impl std::fmt::Display) -> CheckError {
    CheckError::Pob(e.to_string())
}

#[derive(Debug)]
pub struct Checked {
    pub item: ItemData,
    pub verdict: Verdict,
    /// Nur bei Wegsteinen mit Build: was die Karte mit ihm macht.
    pub waystone: Option<Waystone>,
    /// Was nicht geklappt hat. Das Urteil gilt dann nur für den Rest.
    pub problems: Vec<CheckError>,
    fits: Option<Vec<Fit>>,
    /// Was beim Preis zählen soll, wenn es jemand selbst bestimmt hat.
    chosen: Option<Chosen>,
    /// Woher der Preis kommt, sobald er da ist.
    pub priced: Priced,
    /// Das Bild des Items als `data:`-Adresse.
    pub picture: Option<String>,
}

impl Checked {
    /// Reicht den Preis nach und urteilt neu. Braucht keinen Charakter und darf darum in einem anderen Thread laufen.
    pub fn add_price(&mut self, market: &Market, rules: Rules, cancel: &AtomicBool) {
        // Der Preis der leeren Basis wäre irreführend, der Wert steckt in den verborgenen Eigenschaften.
        if self.item.flags.unidentified {
            return;
        }
        match market.price(&self.item, cancel) {
            Ok(priced) => {
                let price = priced.range;
                self.picture = market.picture(&self.item, &priced);
                self.priced = priced;
                if let (Some(_), Some((_, amount))) = (price, good(&self.item)) {
                    self.verdict.kind = VerdictKind::Trade;
                    self.verdict.hint = Some(Hint::Exchange { amount });
                    self.verdict.price = price;
                    return;
                }
                self.verdict = Verdict {
                    hint: self.verdict.hint,
                    ..judge(self.fits.as_deref(), price, rules)
                }
            }
            Err(e) => self.problems.push(e.into()),
        }
    }

    /// Sucht den Preis neu, nur mit dem, was angekreuzt ist. Geht das nicht, bleibt der alte stehen.
    pub fn price_again(&mut self, market: &Market, chosen: Chosen, rules: Rules, cancel: &AtomicBool) {
        self.problems.retain(|p| !matches!(p, CheckError::Market(_)));
        let found = market.price_chosen(&self.item, &chosen, cancel);
        self.chosen = Some(chosen);
        match found {
            Ok(priced) => {
                self.verdict = Verdict {
                    hint: self.verdict.hint,
                    ..judge(self.fits.as_deref(), priced.range, rules)
                };
                self.priced = priced;
            }
            Err(e) => self.problems.push(e.into()),
        }
    }

    /// Was sich beim Preis ankreuzen lässt, und ob nur dieselbe Basis zählt. Ein einzigartiges Item
    /// gibt es nur auf einer. Leer: hier gibt es nichts zu wählen.
    pub fn choices(&self) -> (Vec<Choice>, Option<bool>) {
        if !has_choice(&self.item) {
            return (Vec::new(), None);
        }
        let mut f = valuation(&self.item).0;
        if let Some(chosen) = &self.chosen {
            choose(&mut f, chosen);
        }
        (choices(&f), f.unique_name.is_none().then_some(f.use_base_type))
    }

    /// Ist der Preis nach eigener Auswahl gesucht?
    pub fn is_chosen(&self) -> bool {
        self.chosen.is_some()
    }

    /// Die Kennung der Ware, wenn die Währungsbörse sie handelt.
    pub fn good(&self) -> Option<&'static str> {
        good_id(good(&self.item)?.0)
    }
}

/// Ein kopiertes Item in jeder Client-Sprache prüfen.
pub fn check(
    text: &str,
    character: Option<&Character>,
    market: Option<&Market>,
    rules: Rules,
    cancel: &AtomicBool,
) -> Result<Checked, CheckError> {
    if text.trim().is_empty() {
        return Err(CheckError::Nothing);
    }
    let english = client_lang::to_english(text).map_or_else(|| text.to_owned(), |(t, _)| t);
    let item = parse_item(text)?.item;
    let mut problems = Vec::new();

    let gear = is_gear(&item);
    let map = item.item_class.as_deref().is_some_and(|c| c.starts_with("Waystone"));
    let waystone = character
        .filter(|_| map)
        .and_then(|c| c.waystone(text).map_err(|e| problems.push(e)).ok()?);
    // Unidentifizierte Items haben keine Werte: PoB würde sie als leer und damit schlecht einstufen.
    let fits = character.filter(|_| !item.flags.unidentified && !map).and_then(|c| {
        match c.fits(&english, &item.requirements) {
            Ok(fits) if gear || !fits.is_empty() => Some(fits),
            Err(e) if gear => {
                problems.push(e);
                None
            }
            // Dass Path of Building es nicht kennt, ist hier kein Fehler.
            _ => None,
        }
    });
    let hint = match (&fits, character) {
        _ if item.flags.unidentified => Some(Hint::Unidentified),
        _ if map => Some(Hint::Waystone),
        (None, _) if !gear => Some(Hint::NotGear),
        (Some(f), _) if f.is_empty() => Some(Hint::NoSlot),
        (Some(f), _) if f.iter().any(|f| f.worn) => Some(Hint::Worn),
        (Some(f), _) if !f.iter().any(|f| calculable(&f.slot)) => Some(Hint::NotCalculable),
        (Some(_), Some(c)) if !c.has_damage => Some(Hint::NoDamageSkill),
        _ => None,
    };
    let fits = fits.map(|mut f| {
        f.retain(|f| calculable(&f.slot));
        f
    });
    let mut checked = Checked {
        verdict: Verdict {
            hint,
            ..judge(fits.as_deref(), None, rules)
        },
        item,
        waystone,
        problems,
        fits,
        chosen: None,
        priced: Priced::default(),
        picture: None,
    };
    if let Some(market) = market {
        checked.add_price(market, rules, cancel);
    }
    Ok(checked)
}

#[cfg(test)]
#[path = "../../../vendor/valtrix/crates/valtrix-pricecheck/tests/support/stub_server.rs"]
mod stub;

#[cfg(test)]
mod tests {
    use super::stub::{Canned, StubServer};
    use crate::choose::{Pick, What};
    use std::io::Read as _;

    use flate2::read::GzDecoder;

    use super::*;

    /// Gemeldet am 25.12.2026: 93 statt 65 Exalted, weil auch die Stärke so hoch sein musste.
    #[test]
    fn a_unique_is_compared_by_the_rolls_people_pay_for() {
        let item = parse_item(include_str!("../tests/items/dem-schicksal-zum-trotz.txt"))
            .unwrap()
            .item;
        let (filters, config) = valuation(&item);
        let on: Vec<_> = filters.enabled_stats().map(|s| s.item_value).collect();
        assert_eq!(on, [Some(9.0), Some(21.0)]);
        assert_eq!(config.similarity.roll_elasticity, 0.0);
    }

    /// Gemeldet am 31.12.2026: 0,2 Exalted für einen Hammer ab Stufe 25, den es so nicht unter 2 Divine
    /// gab. Verglichen wurde mit ebenso starken Hämmern für Stufe 60 und mehr.
    #[test]
    fn a_strong_early_weapon_is_compared_with_early_ones() {
        // Unter Windows checkt Git die Datei mit `\r\n` aus.
        let hammer = &include_str!("../tests/items/chimaeren-zerscheller.txt").replace('\r', "");
        let seen = |text: &str| {
            let server = StubServer::start(|_| Canned::json(200, r#"{"id":"q","total":0,"result":[]}"#));
            let item = parse_item(text).unwrap().item;
            let mut market = stand_in(&server.base, "A");
            let api = format!("{}/api/trade2", server.base);
            market.trade =
                Arc::new(TradeMarket::new("test", Arc::new(|_: &str| Some(Rates::DEMO))).with_api_base(&api));
            market.price(&item, &AtomicBool::new(false)).unwrap();
            let asked = server.seen().into_iter().filter(|q| q.path.contains("/search/"));
            asked
                .map(|q| {
                    let body: Value = serde_json::from_str(&q.body).unwrap();
                    body["query"]["filters"]["req_filters"]["filters"]["lvl"].clone()
                })
                .collect::<Vec<_>>()
        };
        let early = seen(hammer);
        assert!(early.len() >= 2, "{early:?}");
        // Findet sich nichts, sucht es bis 10 und bis 20 Stufen weiter, zuletzt nach Schwächerem ab hier.
        let (wider, same): (Vec<_>, Vec<_>) = early.iter().cloned().partition(|l| l["max"] != 25.0);
        assert!(
            same.len() >= 2 && same.iter().all(|l| *l == json!({ "max": 25.0 })),
            "{early:?}"
        );
        assert_eq!(wider, [json!({ "max": 35.0 }), json!({ "max": 45.0 })]);
        // Drei Fassungen hat ein Hammer nur mit Glück, zwei jeder. Am verderbten zählen auch die zwei.
        let clean = hammer.replace("--------\nVerderbt\n", "");
        assert_ne!(clean, *hammer);
        let sockets = |text: &str, n: &str| {
            let text = text.replace(
                "Gegenstandsstufe",
                &format!("Fassungen: {n}\n--------\nGegenstandsstufe"),
            );
            let traits = rare_traits(&parse_item(&text).unwrap().item, 0);
            traits.iter().find(|p| p.id == "rune_sockets").and_then(|p| p.min)
        };
        assert_eq!((sockets(&clean, "S S"), sockets(&clean, "S S S")), (None, Some(3.0)));
        assert_eq!(sockets(hammer, "S S"), Some(2.0));
        let state = |text: &str| {
            let mut f = SearchFilters::from_item(&parse_item(text).unwrap().item, &FilterDefaults::default());
            like_state(&mut f, &parse_item(text).unwrap().item);
            let misc: Vec<_> = f.misc.into_iter().map(|(id, _)| id).collect();
            (f.corrupted, misc.join(" "))
        };
        assert_eq!(state(hammer), (None, "twice_corrupted mirrored".into()));
        assert_eq!(state(&clean), (Some(false), "mirrored sanctified".into()));
        for (word, all) in [
            ("Doppelt verderbt", (None, "mirrored")),
            ("Gespiegelt", (Some(false), "sanctified")),
            ("Geheiligt", (None, "mirrored")),
        ] {
            let text = hammer.replace("Verderbt", word);
            assert_eq!(state(&text), (all.0, all.1.into()), "{word}");
        }
        let late = seen(&hammer.replace("Stufe 25", "Stufe 72"));
        assert!(!late.is_empty() && late.iter().all(Value::is_null), "{late:?}");
    }

    #[test]
    fn a_price_can_be_searched_by_chosen_lines_only() {
        let server = StubServer::start(|q| {
            if q.path.contains("/search/") {
                return Canned::json(200, r#"{"id":"q","total":2,"result":["a","b"]}"#);
            }
            let offer = |id: &str| {
                format!(
                    r#"{{"id":"{id}","listing":{{"indexed":"2026-12-31T12:00:00Z","account":{{"name":"{id}"}},"price":{{"type":"~price","amount":10,"currency":"exalted"}}}},"item":{{"rarity":"Rare","name":"N","typeLine":"Ruby Ring","baseType":"Ruby Ring","ilvl":79,"explicitMods":["+60 to maximum Life"]}}}}"#
                )
            };
            Canned::json(200, &format!(r#"{{"result":[{},{}]}}"#, offer("a"), offer("b")))
        });
        let mut market = stand_in(&server.base, "A");
        let api = format!("{}/api/trade2", server.base);
        market.trade = Arc::new(TradeMarket::new("test", Arc::new(|_: &str| Some(Rates::DEMO))).with_api_base(&api));
        let ring = "Item Class: Rings\nRarity: Rare\nRune Loop\nRuby Ring\n--------\nItem Level: 79\n--------\n+60 to maximum Life\n+40% to Cold Resistance";
        let (rules, off) = (Rules::default(), AtomicBool::new(false));
        let mut checked = check(ring, None, None, rules, &off).unwrap();
        let (all, _) = checked.choices();
        let life = all
            .iter()
            .find(|c| c.what == What::Line("+60 to maximum Life".into()))
            .unwrap();
        let pick = Pick {
            id: life.id.clone(),
            min: Some(42.0),
        };
        for this_base in [true, false] {
            let chosen = Chosen {
                picks: vec![pick.clone()],
                this_base,
            };
            checked.price_again(&market, chosen, rules, &off);
            assert!(checked.problems.is_empty(), "{:?}", checked.problems);
            assert_eq!(checked.priced.range.map(|r| r.low_ex), Some(10.0));
            // Die Auswahl bleibt, wie sie war.
            let (now, base) = checked.choices();
            let on: Vec<_> = now.iter().filter(|c| c.on).map(|c| (c.id.clone(), c.min)).collect();
            assert_eq!((on, base), (vec![(pick.id.clone(), pick.min)], Some(this_base)));
        }
        let asked: Vec<Value> = server
            .seen()
            .iter()
            .filter(|q| q.path.contains("/search/"))
            .map(|q| serde_json::from_str(&q.body).unwrap())
            .collect();
        assert_eq!(asked.len(), 2);
        for q in &asked {
            let stats = q["query"]["stats"][0]["filters"].as_array().unwrap();
            assert_eq!(stats.len(), 1, "{q}");
            assert_eq!(stats[0]["value"]["min"], json!(42.0));
        }
        assert_eq!(asked[0]["query"]["type"], json!("Ruby Ring"));
        assert!(asked[1]["query"]["type"].is_null(), "{}", asked[1]);
    }

    /// Gefunden am 31.12.2026: ist eine Suche der Handelsseite zu groß, gab es gar keinen Preis.
    #[test]
    fn a_failed_extra_search_keeps_the_price() {
        let server = StubServer::start(|q| {
            // Die Suche nach der gebrochenen Basis scheitert, alles andere klappt.
            if q.body.contains("fractured.stat_") {
                return Canned::json(500, "{}");
            }
            if q.path.contains("/search/") {
                return Canned::json(200, r#"{"id":"q","total":4,"result":["a","b","c","d"]}"#);
            }
            let offer = |id: &str| {
                format!(
                    r#"{{"id":"{id}","listing":{{"indexed":"2026-12-31T12:00:00Z","account":{{"name":"{id}"}},"price":{{"type":"~price","amount":10,"currency":"exalted"}}}},"item":{{"rarity":"Rare","name":"N","typeLine":"Ruby Ring","baseType":"Ruby Ring","ilvl":79,"explicitMods":["+60 to maximum Life","+40% to Cold Resistance"]}}}}"#
                )
            };
            let all: Vec<String> = ["a", "b", "c", "d"].map(offer).into();
            Canned::json(200, &format!(r#"{{"result":[{}]}}"#, all.join(",")))
        });
        let mut market = stand_in(&server.base, "A");
        let api = format!("{}/api/trade2", server.base);
        market.trade = Arc::new(TradeMarket::new("test", Arc::new(|_: &str| Some(Rates::DEMO))).with_api_base(&api));
        let ring = "Item Class: Rings\nRarity: Rare\nRune Loop\nRuby Ring\n--------\nItem Level: 79\n--------\n+60 to maximum Life (fractured)\n+40% to Cold Resistance";
        let priced = market
            .price(&parse_item(ring).unwrap().item, &AtomicBool::new(false))
            .unwrap();
        assert!(priced.cut.is_some(), "{priced:?}");
        assert_eq!(priced.range.map(|r| r.trust), Some(Trust::Low), "{priced:?}");
    }

    /// Gemeldet am 31.12.2026: „Keine Aussage“ für einen Zauberstab, zu dem es 251 etwas schwächere gab.
    #[test]
    fn without_equals_weaker_ones_tell_the_least_it_is_worth() {
        let wand = "Item Class: Wands\nRarity: Rare\nDoom Song\nBone Wand\n--------\nRequires: Level 28, 50 Int\n--------\nItem Level: 34\n--------\n62% increased Spell Damage\n+2 to Level of all Chaos Spell Skills\n18% increased Cast Speed";
        let priced = |fails: bool| {
            let server = StubServer::start(move |q| {
                if q.path.contains("/search/") {
                    let body: Value = serde_json::from_str(&q.body).unwrap();
                    let lines = body["query"]["stats"].to_string().matches("\"id\"").count();
                    // Mit allen drei Eigenschaften gibt es keinen, mit zweien schon.
                    let two = lines == 2 && body["query"]["filters"]["req_filters"]["filters"]["lvl"]["max"] == 28.0;
                    let speed = q.body.contains("2891184298");
                    if two && !speed && fails {
                        return Canned::json(500, "{}");
                    }
                    let ids = if !two {
                        "[]"
                    } else if speed {
                        r#"["a40","b50","e70"]"#
                    } else {
                        r#"["c90","d99","f120"]"#
                    };
                    return Canned::json(200, &format!(r#"{{"id":"q","total":3,"result":{ids}}}"#));
                }
                let offer = |id: &str| {
                    format!(
                        r#"{{"id":"{id}","listing":{{"indexed":"2026-12-31T12:00:00Z","account":{{"name":"{id}"}},"price":{{"type":"~price","amount":{},"currency":"exalted"}}}},"item":{{"rarity":"Rare","name":"N","typeLine":"Bone Wand","baseType":"Bone Wand","ilvl":30,"explicitMods":["+5 to Accuracy Rating"]}}}}"#,
                        &id[1..]
                    )
                };
                let all: Vec<String> = ["a40", "b50", "e70", "c90", "d99", "f120"]
                    .into_iter()
                    .filter(|id| q.path.contains(id))
                    .map(offer)
                    .collect();
                Canned::json(200, &format!(r#"{{"result":[{}]}}"#, all.join(",")))
            });
            let mut market = stand_in(&server.base, "A");
            let api = format!("{}/api/trade2", server.base);
            market.trade =
                Arc::new(TradeMarket::new("test", Arc::new(|_: &str| Some(Rates::DEMO))).with_api_base(&api));
            market
                .price(&parse_item(wand).unwrap().item, &AtomicBool::new(false))
                .unwrap()
        };
        // Er kann alles davon, also zählt das teurere der beiden.
        let range = priced(false).range.unwrap();
        assert_eq!((range.low_ex, range.at_least), (99.0, true));
        // Scheitert die zweite Suche, gilt, was die erste gefunden hat.
        let half = priced(true);
        assert_eq!((half.range.map(|r| r.low_ex), half.cut.is_some()), (Some(50.0), true));
        assert_eq!(
            crate::text::quick_and_patient(&range, crate::text::Lang::De)[1],
            "unklar"
        );
        assert!(crate::text::price(&range, crate::text::Lang::De).contains("mind. "));
    }

    /// Gemeldet am 31.12.2026: 54 statt 70 bis 90 Exalted für 158 % Rüstung, weil auch 142 % zählten.
    #[test]
    fn a_high_roll_of_a_unique_is_compared_with_high_ones() {
        let one = |value: f64, range| {
            let text = format!(
                "Item Class: Body Armours\nRarity: Unique\nIrongrasp\nKnight Armour\n--------\nItem Level: 81\n--------\n{{ Unique Modifier }}\n{value}({range})% increased Armour and Evasion"
            );
            let (f, _) = valuation(&parse_item(&text).unwrap().item);
            f.enabled_stats().next().and_then(|s| s.min)
        };
        assert_eq!(one(158.0, "100-150"), Some(153.0));
        assert_eq!(one(120.0, "100-150"), Some(115.0));
        assert_eq!(one(100.0, "100-150"), Some(95.0));
        assert_eq!(one(3.0, "2-3"), Some(3.0));
    }

    /// Zwei ebenso gute für 80 und 90 zählen mehr als viele schwächere für 54. Gibt es nur schwächere,
    /// ist deren Preis das Mindeste.
    #[test]
    fn few_equal_uniques_count_more_than_many_weaker_ones() {
        let priced = |equal: bool| {
            let server = StubServer::start(move |q| {
                let offer = |id: &str| {
                    let (roll, ex) = id[1..].split_once('x').unwrap();
                    format!(
                        r#"{{"id":"{id}","listing":{{"indexed":"2026-12-31T12:00:00Z","account":{{"name":"{id}"}},"price":{{"type":"~price","amount":{ex},"currency":"exalted"}}}},"item":{{"rarity":"Unique","name":"Irongrasp","typeLine":"Knight Armour","baseType":"Knight Armour","ilvl":80,"explicitMods":["{roll}% increased Armour and Evasion"]}}}}"#
                    )
                };
                let high = ["a158x80", "b155x90"];
                let low = ["c140x54", "d141x54", "e142x54", "f143x55"];
                if q.path.contains("/search/") {
                    let near = q.body.contains("153");
                    let ids: Vec<&str> = match (near, equal) {
                        (true, true) => high.to_vec(),
                        (true, false) => vec![],
                        (false, true) => low.into_iter().chain(high).collect(),
                        (false, false) => low.to_vec(),
                    };
                    let body = json!({ "id": "q", "total": ids.len(), "result": ids });
                    return Canned::json(200, &body.to_string());
                }
                let all = high.into_iter().chain(low).filter(|id| q.path.contains(id));
                Canned::json(
                    200,
                    &format!(r#"{{"result":[{}]}}"#, all.map(offer).collect::<Vec<_>>().join(",")),
                )
            });
            let mut market = stand_in(&server.base, "A");
            let api = format!("{}/api/trade2", server.base);
            market.trade =
                Arc::new(TradeMarket::new("test", Arc::new(|_: &str| Some(Rates::DEMO))).with_api_base(&api));
            let text = "Item Class: Body Armours\nRarity: Unique\nIrongrasp\nKnight Armour\n--------\nItem Level: 81\n--------\n{ Unique Modifier }\n158(100-150)% increased Armour and Evasion";
            let item = parse_item(text).unwrap().item;
            market.price(&item, &AtomicBool::new(false)).unwrap().range.unwrap()
        };
        let range = priced(true);
        assert_eq!((range.low_ex, range.at_least), (90.0, false));
        let range = priced(false);
        assert_eq!((range.low_ex, range.at_least), (54.0, true));
    }

    #[test]
    fn a_floor_is_careful() {
        assert_eq!(floor(&[("a", 5.0), ("b", 500.0)]), Some(5.0));
        assert_eq!(floor(&[("a", 5.0), ("b", 7.0), ("c", 9.0)]), Some(7.0));
        assert_eq!(floor(&[("a", 5.0), ("a", 7.0)]), None);
    }

    #[test]
    fn weaker_searches_drop_the_least_important_first() {
        let item = |lines: &str| {
            parse_item(&format!(
                "Item Class: Rings\nRarity: Rare\nRune Loop\nRuby Ring\n--------\nRequires: Level 40\n--------\nItem Level: 79\n--------\n{lines}"
            ))
            .unwrap()
            .item
        };
        let f = sum_filters(
            &item("+60 to maximum Life\n+40% to Cold Resistance\n20% increased Cast Speed"),
            0,
        )
        .unwrap();
        let on = |f: &SearchFilters| f.enabled_stats().count() + f.enabled_totals().count();
        let rounds = weaker(&f);
        let many: Vec<Vec<usize>> = rounds.iter().map(|r| r.iter().map(on).collect()).collect();
        assert_eq!((on(&f), many), (3, vec![vec![2, 2], vec![1]]));
        assert!(
            rounds[0].iter().all(|w| w.enabled_stats().count() == 1),
            "Zaubertempo zählt am meisten"
        );
        for w in rounds.iter().flatten() {
            assert!(w.enabled_props().any(|p| p.id == "lvl" && p.max == Some(40.0)));
        }
        let single = sum_filters(&item("+60 to maximum Life"), 0).unwrap();
        assert!(weaker(&single).is_empty());
    }

    #[test]
    fn a_search_that_is_too_complex_is_asked_more_simply() {
        let server = StubServer::start(|q| {
            if q.body.contains("corrupted") {
                let why =
                    r#"{"error":{"code":2,"message":"Query is too complex. Please reduce the amount of filters."}}"#;
                return Canned::json(400, why);
            }
            Canned::json(200, r#"{"id":"q","total":0,"result":[]}"#)
        });
        let mut market = stand_in(&server.base, "A");
        let api = format!("{}/api/trade2", server.base);
        market.trade = Arc::new(TradeMarket::new("test", Arc::new(|_: &str| Some(Rates::DEMO))).with_api_base(&api));
        let ring = "Item Class: Rings\nRarity: Rare\nRune Loop\nRuby Ring\n--------\nItem Level: 79\n--------\n+60 to maximum Life\n+40% to Cold Resistance";
        let priced = market.price(&parse_item(ring).unwrap().item, &AtomicBool::new(false));
        assert!(priced.is_ok(), "{priced:?}");
        assert!(
            server
                .seen()
                .iter()
                .any(|q| q.path.contains("/search/") && !q.body.contains("corrupted"))
        );
    }

    /// Echte Angebote vom 31.12.2026: zwei Ringe zu 18 galten als Lockpreis, geschätzt wurden 89.
    #[test]
    fn prices_that_rise_step_by_step_are_no_decoys() {
        let asks = [5.0, 18.0, 18.0, 36.0, 72.0, 89.0, 90.0, 99.0, 125.0, 126.0];
        let names: Vec<String> = (0..asks.len()).map(|i| i.to_string()).collect();
        let asks: Vec<(&str, f64)> = names.iter().map(String::as_str).zip(asks).collect();
        assert_eq!(ceiling(&asks), Some(18.0));
    }

    /// Wie Exiled Exchange 2: dieselbe Basis mit derselben gebrochenen Zeile, sonst ist alles egal.
    #[test]
    fn a_fractured_line_is_also_priced_as_a_base() {
        let bow = include_str!("../../../vendor/valtrix/tests/fixtures/items/ee2/FracturedItem.txt");
        let server = StubServer::start(|_| Canned::json(200, r#"{"id":"q","total":0,"result":[]}"#));
        let mut market = stand_in(&server.base, "A");
        let api = format!("{}/api/trade2", server.base);
        market.trade = Arc::new(TradeMarket::new("test", Arc::new(|_: &str| Some(Rates::DEMO))).with_api_base(&api));
        market
            .price(&parse_item(bow).unwrap().item, &AtomicBool::new(false))
            .unwrap();
        let asked = server.seen();
        let last = asked.iter().rfind(|q| q.path.contains("/search/")).unwrap();
        let query = serde_json::from_str::<Value>(&last.body).unwrap()["query"].clone();
        assert_eq!(query["type"], "Obliterator Bow");
        assert_eq!(query["filters"]["type_filters"]["filters"]["ilvl"]["min"], 81);
        assert_eq!(
            query["filters"]["misc_filters"]["filters"]["corrupted"]["option"],
            "false"
        );
        let stats = query["stats"].to_string();
        assert_eq!(stats.matches("fractured.stat_").count(), 1, "{stats}");
        assert!(!stats.contains("explicit."), "{stats}");
        // Verderbt lässt sich nichts mehr daraus machen.
        assert!(as_base(&parse_item(&format!("{bow}\n--------\nCorrupted")).unwrap().item).is_none());
    }

    /// Gefunden am 28.12.2026: 2 Exalted für einen Ring, den sonst niemand unter 90 verkauft.
    #[test]
    fn two_decoys_do_not_make_the_price() {
        let names = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"];
        let asks = |prices: &[f64]| ceiling(&names.iter().copied().zip(prices.iter().copied()).collect::<Vec<_>>());
        assert_eq!(
            asks(&[1.0, 2.0, 90.0, 92.0, 95.0, 99.0, 100.0, 110.0, 120.0, 130.0]),
            Some(92.0)
        );
        // Steigen die Preise gleichmäßig oder liegen viele tief, ist nichts davon ein Lockpreis.
        assert_eq!(asks(&[1.0, 2.0, 3.0, 5.0, 8.0, 12.0, 20.0, 30.0]), Some(2.0));
        assert_eq!(asks(&[2.0, 2.0, 3.0, 3.0, 90.0, 95.0, 99.0, 99.0]), Some(2.0));
        assert_eq!(asks(&[1.0, 90.0]), Some(90.0));
    }

    /// Gefunden am 26.12.2026: ein Schwert für 1 Divine galt als bis zu 10 Divine wert.
    #[test]
    fn as_good_for_less_caps_the_price() {
        let asks = [("c", 3019.0), ("a", 377.0), ("b", 380.0), ("d", 13962.0)];
        assert_eq!(ceiling(&asks), Some(380.0));
        // Zweimal derselbe Verkäufer ist noch kein Markt.
        assert_eq!(ceiling(&[("a", 1.0), ("a", 2.0), ("b", 400.0)]), Some(400.0));
        assert_eq!(ceiling(&[("a", 1.0)]), None);
        assert_eq!(ceiling(&[]), None);
    }

    #[test]
    fn stacks_are_counted_in_any_language() {
        let amount = |text: &str| {
            let item = parse_item(text).unwrap().item;
            good(&item).map(|(name, n)| (name.to_owned(), n))
        };
        let german = "Gegenstandsklasse: Stapelbare Währung\nSeltenheit: Währung\nErhabene Sphäre\n--------\nStapelgröße: 1.281/20\n--------\nText";
        assert_eq!(amount(german), Some(("Exalted Orb".into(), 1281)));
        let one = "Item Class: Augment\nRarity: Currency\nLesser Desert Rune\n--------\nText";
        assert_eq!(amount(one), Some(("Lesser Desert Rune".into(), 1)));
        assert_eq!(
            amount("Item Class: Rings\nRarity: Rare\nEmber Loop\nRuby Ring\n--------\nItem Level: 80"),
            None
        );
    }

    fn stand_in(base: &str, league: &str) -> Market {
        let mut market = Market::new(league);
        let trade = TradeMarket::new("test", Arc::new(|_: &str| None)).with_api_base(&format!("{base}/api/trade2"));
        trade.set_league(league);
        market.trade = Arc::new(trade);
        market.league = league.into();
        market
    }

    /// Gefunden am 26.12.2026: der zweite Teil der Suche lief in der neuen Liga, und alles Verkaufte „fehlte“.
    #[test]
    fn a_running_request_stays_in_its_league() {
        let server = StubServer::start(|q| {
            if q.path.contains("/search/poe2/A") {
                let ids = if q.body.contains("asc") {
                    r#"["1","2"]"#
                } else {
                    r#"["3","2"]"#
                };
                Canned::json(200, &format!(r#"{{"id":"q","total":3,"result":{ids}}}"#))
                    .delay(Duration::from_millis(400))
            } else if q.path.contains("/search/") {
                Canned::json(200, r#"{"id":"q","total":0,"result":[]}"#)
            } else {
                Canned::json(200, r#"{"result":[{"id":"1"},{"id":"2"},{"id":"3"}]}"#)
            }
        });
        let old = stand_in(&server.base, "A");
        let on = AtomicBool::new(false);
        let (found, complete) = std::thread::scope(|s| {
            let running = s.spawn(|| old.sold_by("Ich#1", &on));
            std::thread::sleep(Duration::from_millis(150));
            let new = old.with_league("B");
            assert_eq!(new.league, "B");
            running.join().unwrap().unwrap()
        });
        assert_eq!((found.len(), complete), (3, true));
        assert!(server.seen().iter().all(|q| !q.path.contains("/poe2/B")));
    }

    #[test]
    fn old_rates_help_out_but_are_asked_for_again_soon() {
        let cache = RatesCache::default();
        let ago = Instant::now();
        let put = |r| cache.known.lock().unwrap().insert("A".into(), (ago, r));
        let demo = || Some(Exchange::new(Rates::DEMO, HashMap::new()));
        put(demo());
        assert!(cache.get_with("A", |_| Err("aus")).is_some());
        let until = cache.known.lock().unwrap()["A"].0;
        assert!(until <= Instant::now() + RATES_RETRY);
        // Während einer fragt, bekommen andere sofort die alten.
        put(demo());
        let _busy = cache.asking.lock().unwrap();
        assert!(
            cache
                .get_with("A", |_| -> Result<Exchange, &str> { panic!("doppelt gefragt") })
                .is_some()
        );
    }

    #[test]
    fn the_kind_of_sale_goes_into_every_search_and_survives_a_new_league() {
        let market = Market::new("Standard");
        let body = json!({"query": {"status": {"option": "securable"}, "stats": []}, "sort": {"price": "asc"}});
        assert_eq!(market.asked(&body), body);
        market.set_in_person(true);
        let asked = market.with_league("Hardcore").asked(&body);
        assert_eq!(asked["query"]["status"]["option"], "available");
        assert_eq!(asked["sort"], body["sort"]);
    }

    /// Von der Handelsseite selbst vergeben (26.12.2026).
    #[test]
    fn the_id_of_a_search_holds_the_same_as_the_one_from_the_trade_site() {
        let unpacked = |id: &str| {
            let mut out = String::new();
            let packed = URL_SAFE_NO_PAD.decode(id).unwrap();
            GzDecoder::new(packed.as_slice()).read_to_string(&mut out).unwrap();
            serde_json::from_str::<Value>(&out).unwrap()
        };
        for (seller, base, id) in [
            (
                "Exalith#0000",
                "Ornate Mitts",
                "H4sIAAAAAAAAA02KMQrDQAwEvxKUNkXq9CmNnxCUs4wFx91xWkGM8d8tp_JUw-xuNGuGdKPXRug8yecSLsopVS84VUvzEHr_OCuW-zOgPXiQgeH_f23QWuJlkrzzNwvFjrVJtLEXhtwGBYz2A51stDOEAAAA",
            ),
            (
                "Jemand#1234",
                "Pearlescent Amulet",
                "H4sIAAAAAAAAA02Kuw4CMQwEfwWZloZHRUdLxR8gk1ukSDknStYFOt2_Y6huq9HsLPLOhehDrouw64TnRmxQU6pu_GG25gFyx6w27Y-n80XW2EEGlf7Pa2OuFtFA8q6vAomfn4ZwD2gvGAnG3W32Asr6BfStOyeJAAAA",
            ),
            (
                "Müßiggang#9876",
                "Prismatic Ring",
                "H4sIAAAAAAAAA02LvQoCQQyEX0Via3GVf-8giLUgMZddAmd22U0KOe7dzVndFMPHN8wMSSbj1uE6gzUc-bURG0Si4morilYPgNvThyHR2mOSnFHz_nI-HWGJHKAbmv-_pZoUjUdn8obviSF2-1YOd2_SP2hCu4dohuUHrFUPZJIAAAA",
            ),
        ] {
            let own = query_id(&seller_query(seller, base));
            assert_eq!(unpacked(&own), unpacked(id));
            // Auch der Kopf mit Betriebssystem und Zeit.
            assert_eq!(own[..13], id[..13]);
        }
    }

    #[test]
    fn a_jewel_is_searched_by_its_own_lines() {
        let jewel = "Item Class: Jewels\nRarity: Rare\nTumult Stone\nRuby\n--------\nItem Level: 79\n--------\n\
            17% increased Totem Placement speed\n19% increased Damage against Enemies with Fully Broken Armour\n";
        let (filters, _) = valuation(&parse_item(jewel).unwrap().item);
        assert_eq!(filters.enabled_stats().count(), 2);
    }
}
