//! Verbindet Item, Build und Markt. Blockiert bei Netz und Rechnung: auf einem eigenen
//! Thread mit [`crate::STACK_SIZE`] benutzen.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
pub use valtrix_pobcalc::TreeFit;
use valtrix_pobcalc::{Engine, GroupCalc, Stats};
use valtrix_poe_data::item::{ModKind, Requirements};
use valtrix_poe_data::{ItemData, ParseError, client_lang, parse_item};
use valtrix_pricecheck::currency::{Currency, Rates, most_common};
use valtrix_pricecheck::filters::{FilterDefaults, SearchFilters, StatFilter};
pub use valtrix_pricecheck::market::MarketError;
use valtrix_pricecheck::ratelimit::checks_available;
use valtrix_pricecheck::session::is_unsupported_for_valuation;
use valtrix_pricecheck::trade::TradeMarket;
use valtrix_pricecheck::valuation::{Confidence, ValuationConfig, run_valuation};

use crate::build::Build;
use crate::cache::Cache;
use crate::verdict::{Attribute, Change, Fit, Hint, PriceRange, Reason, Rules, Trust, Verdict, judge};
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
    /// Auch Angebote zeigen, deren Verkäufer man anschreiben muss, nicht nur Sofortkauf.
    in_person: Arc<AtomicBool>,
}

/// Treffer einer Suche, noch ohne Inhalt.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Hits {
    pub query_id: String,
    pub total: usize,
    pub ids: Vec<String>,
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
            searches: Arc::new(Cache::new(OFFERS_FRESH, 200)),
            offers: Arc::new(Cache::new(OFFERS_FRESH, 2000)),
            in_person: Arc::default(),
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
            searches: Arc::clone(&self.searches),
            offers: Arc::clone(&self.offers),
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

    /// Dieselbe Suche auf der Handelsseite.
    pub fn url(&self, query_id: &str) -> String {
        format!(
            "https://pathofexile2.com/trade/search/poe2/{}/{query_id}",
            self.league.replace(' ', "%20")
        )
    }

    pub fn rates(&self) -> Result<Rates, MarketError> {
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
        let found = self.listings(&ids, &query, false, cancel)?;
        // Fehlt beim Abruf eins, ist unklar, ob es verkauft ist.
        let complete = complete && found.len() == ids.len();
        Ok((found, complete))
    }

    /// `None`, wenn es keine vergleichbaren Angebote gibt.
    pub fn price(&self, item: &ItemData, cancel: &AtomicBool) -> Result<Option<PriceRange>, MarketError> {
        if is_unsupported_for_valuation(item) {
            return Ok(None);
        }
        let (filters, config) = valuation(item);
        let found = run_valuation(&*self.trade, &filters, &config, cancel, |_| {})?;
        let trust = match found.confidence {
            Confidence::Insufficient => return Ok(None),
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
        Ok(found.estimate.map(|e| PriceRange {
            low_ex: e.low_ex,
            high_ex: e.high_ex,
            trust,
            ex_per_divine: found.rates.rate(Currency::Divine),
            ex_per_chaos: (usual == Some(Currency::Chaos)).then(|| found.rates.rate(Currency::Chaos)),
        }))
    }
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
    }
    (filters, config)
}

/// Path of Building mit geladenem Build. Nicht `Send`.
pub struct Character {
    pub build: Build,
    pub(crate) engine: Engine,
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
        let mut engine = Engine::new().map_err(pob)?;
        engine.load(&build.xml, &[]).map_err(pob)?;
        let main = main_skill(&engine)?;
        let stats = engine.defence().map_err(pob)?.stats;
        Ok(Self {
            build,
            main,
            tree: engine.tree().map_err(pob)?,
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

pub(crate) fn calculable(slot: &str) -> bool {
    !slot.starts_with("Flask") && !slot.starts_with("Charm")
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

    let map = item.item_class.as_deref().is_some_and(|c| c.starts_with("Waystone"));
    let waystone = character
        .filter(|_| map)
        .and_then(|c| c.waystone(text).map_err(|e| problems.push(e)).ok()?);
    // Unidentifizierte Items haben keine Werte: PoB würde sie als leer und damit schlecht einstufen.
    let fits = character
        .filter(|_| !item.flags.unidentified && !map)
        .and_then(|c| c.fits(&english, &item.requirements).map_err(|e| problems.push(e)).ok());
    let hint = match (&fits, character) {
        _ if item.flags.unidentified => Some(Hint::Unidentified),
        _ if map => Some(Hint::Waystone),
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
        waystone,
        problems,
    })
}

#[cfg(test)]
mod tests {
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
}
