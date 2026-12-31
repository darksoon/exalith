//! „Meine Kiste“: Items, die sich der Spieler per Taste gemerkt hat, und wann sie im Build etwas bringen.
//!
//! Die Truhe selbst gibt GGG für PoE 2 nicht heraus. Hier steht, was der Spieler einzeln kopiert hat,
//! und auf Wunsch, was er öffentlich anbietet.

use std::collections::HashSet;
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use valtrix_poe_data::{ItemData, client_lang, parse_item};
use valtrix_pricecheck::currency::Currency;

use crate::check::PATIENCE;
use crate::check::{Character, CheckError, Market, MarketError, good};
use crate::listing::{as_in_game, asked};
use crate::verdict::{Fit, PriceRange, Reason, Trust};

/// Jedes Item wird durchgerechnet, irgendwo muss Schluss sein.
const MOST: usize = 300;
const MOST_CHARS: usize = 8000;
/// So viele Tagespreise bleiben je Item stehen.
const MOST_DAYS: usize = 60;
const DAY: u64 = 86_400;
/// Kleinere Schwankungen sind Rauschen.
const TREND_FROM: f64 = 0.1;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub id: u32,
    /// Der kopierte Text, wie ihn das Spiel geliefert hat.
    pub text: String,
    /// Höchstens einer je Tag und Liga, der neueste zuletzt.
    pub prices: Vec<Worth>,
    /// Steht öffentlich zum Verkauf.
    pub offer: Option<Listed>,
    /// Von der offenen Währungstruhe abgelesen. Nur das verschwindet wieder, wenn der Platz leer ist.
    pub from_tab: bool,
    /// Selbst gemerkt und erst danach zum Verkauf eingestellt.
    #[serde(default)]
    pub by_hand: bool,
    /// Tauschware liegt je Liga in einer eigenen Truhe. Leer: noch unbekannt, zählt überall.
    pub league: String,
}

/// Der Preis an einem Tag. Ohne `range` gab es nichts Vergleichbares.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Worth {
    /// Sekunden seit 1970.
    pub at: u64,
    pub league: String,
    pub range: Option<PriceRange>,
}

/// Ein eigenes Angebot auf der Handelsseite.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Listed {
    pub id: String,
    /// Menge und Währung, wie die Handelsseite sie nennt. Leer: ohne Preis.
    pub price: Option<(f64, String)>,
    /// Wo es gefunden wurde. Ein Blick in eine andere Liga sagt über dieses Angebot nichts.
    #[serde(default)]
    pub league: String,
    #[serde(default)]
    pub account: String,
    /// Seit wann dieser Preis zu sehen ist, Sekunden seit 1970. 0: unbekannt.
    #[serde(default)]
    pub since: u64,
}

/// Was beim Verkaufen als Nächstes zu tun ist.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sale {
    pub step: SaleStep,
    /// Zu diesem Preis, in Exalted.
    pub at_ex: f64,
    pub ex_per_divine: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SaleStep {
    /// Einstellen und, wenn es liegen bleibt, auf `then_ex` senken.
    Offer {
        then_ex: Option<f64>,
    },
    /// Teurer als Vergleichbares.
    TooHigh,
    /// Der Preis ist möglich, aber seit einem Tag kauft niemand.
    Waiting,
    TooLow,
}

/// Der Gesamtwert an einem Tag, in Divine: Exalted verlieren in jeder Liga schnell an Wert.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Day {
    pub at: u64,
    pub league: String,
    pub divine: f64,
}

/// Was alles zusammen wert ist, in Exalted.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Total {
    pub low_ex: f64,
    pub high_ex: f64,
    pub ex_per_divine: f64,
    /// So viele Items haben einen Preis.
    pub priced: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stash {
    items: Vec<Kept>,
    /// Gesamtwert, höchstens einer je Tag und Liga.
    days: Vec<Day>,
    /// Kennungen werden nie wieder vergeben, sonst träfe ein altes Ergebnis ein neues Item.
    last_id: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Added {
    New,
    Already,
    /// Dieselbe Tauschware mit anderer Menge.
    Counted,
    Full,
}

/// Was auf einem Item steht, ohne den Build zu fragen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    /// Name, sonst die Basis. Alles im englischen Wortlaut.
    pub name: String,
    pub base: String,
    /// Benötigte Stufe, 0 ohne Anforderung.
    pub level: u32,
    pub lines: Vec<String>,
}

impl Stash {
    pub fn items(&self) -> &[Kept] {
        &self.items
    }

    /// Was in dieser Liga dazugehört.
    pub fn here(&self, league: &str) -> impl Iterator<Item = &Kept> {
        self.items.iter().filter(move |k| k.is_in(league))
    }

    pub fn add(&mut self, text: &str, league: &str) -> Result<Added, CheckError> {
        let mut keys = self.keys();
        self.add_to(text, league, &mut keys)
    }

    /// Dasselbe Item, auch in anderer Sprache oder Schreibweise kopiert.
    pub fn find(&self, text: &str, league: &str) -> Option<&Kept> {
        let text = text.trim();
        self.here(league).find(|k| k.text == text).or_else(|| {
            let wanted = key_of(text)?;
            self.here(league).find(|k| key_of(&k.text).as_ref() == Some(&wanted))
        })
    }

    fn keys(&self) -> Vec<Option<Key>> {
        self.items.iter().map(|k| key_of(&k.text)).collect()
    }

    /// `keys` gehören zu `items`, damit beim Abgleich nicht jedes Mal alles neu gelesen wird.
    fn add_to(&mut self, text: &str, league: &str, keys: &mut Vec<Option<Key>>) -> Result<Added, CheckError> {
        let text = text.trim();
        if text.is_empty() || text.len() > MOST_CHARS {
            return Err(CheckError::Nothing);
        }
        let item = parse_item(text)?.item;
        let ware = good(&item);
        if let Some((name, amount)) = ware
            && let Some((known, before)) = self.items.iter_mut().filter(|k| k.is_in(league)).find_map(|k| {
                let n = k.stack().filter(|(known, _)| known == name)?.1;
                Some((k, n))
            })
        {
            if known.league.is_empty() {
                league.clone_into(&mut known.league);
            }
            if known.text == text {
                return Ok(Added::Already);
            }
            text.clone_into(&mut known.text);
            // Die Preise gelten für den ganzen Stapel. Mehr Stück sind keine Wertsteigerung.
            for worth in &mut known.prices {
                worth.recount(before, amount);
            }
            return Ok(Added::Counted);
        }
        let key = key(&item);
        let same = |k: &Kept| k.text == text && k.is_in(league);
        if self.items.iter().any(same) || (key.is_some() && keys.contains(&key)) {
            return Ok(Added::Already);
        }
        // Tauschware gibt es nur in wenigen Sorten und muss nicht im Build gerechnet werden.
        if ware.is_none() && self.items.len() >= MOST {
            return Ok(Added::Full);
        }
        self.last_id = self.last_id.wrapping_add(1);
        let id = self.last_id;
        self.items.push(Kept {
            id,
            text: text.to_owned(),
            league: if ware.is_some() {
                league.to_owned()
            } else {
                String::new()
            },
            ..Kept::default()
        });
        keys.push(key);
        Ok(Added::New)
    }

    /// Übernimmt, was die offene Währungstruhe zeigt, und nennt, wie viele Mengen sich geändert haben.
    /// Mengen aus anderen Ligen bleiben, wie sie sind.
    pub fn count_tab(&mut self, counts: &[(&'static str, u32)], league: &str) -> usize {
        let stack = |k: &Kept| k.is_in(league).then(|| k.stack()).flatten();
        let mut stacks: Vec<Option<(String, u32)>> = self.items.iter().map(stack).collect();
        let mut changed = 0;
        for &(name, amount) in counts {
            let known = stacks.iter().position(|s| s.as_ref().is_some_and(|(n, _)| n == name));
            if amount == 0 {
                if let Some(at) = known.filter(|at| self.items[*at].from_tab) {
                    self.items.remove(at);
                    stacks.remove(at);
                    changed += 1;
                }
                continue;
            }
            if let Some(at) = known {
                self.items[at].from_tab = true;
                league.clone_into(&mut self.items[at].league);
                if stacks[at].as_ref().is_some_and(|(_, n)| *n == amount) {
                    continue;
                }
            }
            let text = format!(
                "Item Class: Stackable Currency\nRarity: Currency\n{name}\n--------\nStack Size: {amount}/{amount}"
            );
            // Tauschware wird am Namen erkannt, die Schlüssel der Ausrüstung braucht es nicht.
            match self.add_to(&text, league, &mut Vec::new()) {
                Ok(Added::New) => {
                    if let Some(new) = self.items.last_mut() {
                        new.from_tab = true;
                    }
                    stacks.push(Some((name.to_owned(), amount)));
                    changed += 1;
                }
                Ok(Added::Counted) => changed += 1,
                _ => {}
            }
        }
        changed
    }

    /// Gleicht die Kiste mit den eigenen Angeboten ab und nennt, wie viele neu sind.
    /// `complete`: was dieses Konto in dieser Liga nicht mehr anbietet, verschwindet.
    pub fn sync(&mut self, listings: &[Value], complete: bool, league: &str, account: &str) -> usize {
        let seen: HashSet<&str> = listings.iter().filter_map(|v| v["id"].as_str()).collect();
        let mut keys = self.keys();
        let mut new = 0;
        for v in listings {
            let Some(id) = v["id"].as_str() else { continue };
            let Some(text) = as_in_game(v) else { continue };
            let offer = Listed {
                id: id.to_owned(),
                price: asked(v).map(|p| (p.amount, p.currency.trade_id().to_owned())),
                league: league.to_owned(),
                account: account.to_lowercase(),
                since: now(),
            };
            let same = |k: &Kept| k.offer.as_ref().is_some_and(|o| o.id == id);
            if let Some(known) = self.items.iter_mut().find(|k| same(k)) {
                let since = known.offer.take().filter(|o| o.price == offer.price).map(|o| o.since);
                known.offer = Some(Listed {
                    since: since.filter(|s| *s > 0).unwrap_or(offer.since),
                    ..offer
                });
                continue;
            }
            match self.add_to(&text, league, &mut keys) {
                Ok(Added::New) => {
                    if let Some(added) = self.items.last_mut() {
                        added.offer = Some(offer);
                        new += 1;
                    }
                }
                Ok(Added::Already) => {
                    // Neu eingestellt hat dasselbe Item eine neue Kennung, ein selbst gemerktes noch keine.
                    let wanted = key_of(&text);
                    let gone = |k: &Kept| k.offer.as_ref().is_none_or(|o| !seen.contains(o.id.as_str()));
                    let same = |k: &Kept, key: &Option<Key>| k.text == text || (key.is_some() && *key == wanted);
                    let mut both = self.items.iter_mut().zip(&keys);
                    if let Some((known, _)) = both.find(|(k, key)| gone(k) && same(k, key)) {
                        known.by_hand |= known.offer.is_none();
                        known.offer = Some(offer);
                    }
                }
                _ => {}
            }
        }
        if complete {
            let account = account.to_lowercase();
            let here = |o: &Listed| o.league == league && o.account == account;
            let over = |k: &Kept| {
                let offer = k.offer.as_ref();
                offer.is_some_and(|o| here(o) && !seen.contains(o.id.as_str()))
            };
            // Selbst Gemerktes bleibt: Vielleicht ist nur das Angebot zurückgezogen.
            for k in self.items.iter_mut().filter(|k| k.by_hand && over(k)) {
                k.offer = None;
            }
            self.items.retain(|k| !over(k));
        }
        new
    }

    /// Die Items ohne Preis von heute.
    pub fn unpriced(&self, league: &str, now: u64) -> impl Iterator<Item = &Kept> {
        self.here(league)
            .filter(move |k| k.worth(league).is_none_or(|w| w.at / DAY < now / DAY))
    }

    /// Trägt den Preis für `priced` ein. Hat sich die Menge inzwischen geändert, wird er umgerechnet.
    pub fn price_found(&mut self, priced: &Kept, mut worth: Worth) {
        let now = self.items.iter().find(|k| k.id == priced.id).and_then(Kept::stack);
        if let Some(((_, before), (_, now))) = priced.stack().zip(now) {
            worth.recount(before, now);
        }
        self.set_price(priced.id, worth);
    }

    pub fn set_price(&mut self, id: u32, worth: Worth) {
        if let Some(k) = self.items.iter_mut().find(|k| k.id == id) {
            k.prices
                .retain(|w| w.league != worth.league || w.at / DAY != worth.at / DAY);
            k.prices.push(worth);
            let old = k.prices.len().saturating_sub(MOST_DAYS);
            k.prices.drain(..old);
        }
    }

    /// Hält den Gesamtwert von heute fest.
    pub fn note_total(&mut self, league: &str, now: u64) {
        let t = self.total(league);
        if t.priced == 0 || t.ex_per_divine <= 0.0 {
            return;
        }
        self.days.retain(|d| d.league != league || d.at / DAY != now / DAY);
        self.days.push(Day {
            at: now,
            league: league.to_owned(),
            divine: t.high_ex / t.ex_per_divine,
        });
        let old = self.days.len().saturating_sub(MOST_DAYS * 4);
        self.days.drain(..old);
    }

    /// Der Gesamtwert vom letzten Tag vor heute und wie viele Tage der her ist.
    pub fn before(&self, league: &str, now: u64) -> Option<(f64, u64)> {
        let earlier = |d: &&Day| d.league == league && d.at / DAY < now / DAY;
        let d = self.days.iter().rev().find(earlier)?;
        Some((d.divine, now / DAY - d.at / DAY))
    }

    /// Tage seit 1970 und Gesamtwert in Divine, die ältesten zuerst.
    pub fn history(&self, league: &str) -> impl Iterator<Item = (u64, f64)> {
        self.days
            .iter()
            .filter(move |d| d.league == league)
            .map(|d| (d.at / DAY, d.divine))
    }

    pub fn total(&self, league: &str) -> Total {
        let worths = || {
            let latest = self.here(league).filter_map(|k| k.worth(league));
            latest.filter_map(|w| Some((w.at, w.range?)))
        };
        let rated = worths().filter(|(_, r)| r.ex_per_divine > 0.0);
        let today = rated.max_by_key(|(at, _)| *at).map_or(0.0, |(_, r)| r.ex_per_divine);
        let mut out = Total {
            ex_per_divine: today,
            ..Total::default()
        };
        for (_, r) in worths() {
            // Ein Preis von gestern zählt in Divine: Exalted sind heute weniger wert.
            let then = if r.ex_per_divine > 0.0 {
                today / r.ex_per_divine
            } else {
                1.0
            };
            out.low_ex += r.low_ex * then;
            out.high_ex += r.likely_ex() * then;
            out.priced += 1;
        }
        out
    }

    /// `true`, wenn es das Item gab.
    pub fn remove(&mut self, id: u32) -> bool {
        let before = self.items.len();
        self.items.retain(|k| k.id != id);
        self.items.len() < before
    }
}

/// Etwas, das in der Währungstruhe liegen kann.
pub fn is_good(text: &str) -> bool {
    parse_item(text).is_ok_and(|p| good(&p.item).is_some())
}

/// Sekunden seit 1970.
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Worth {
    /// Der Preis gilt für den ganzen Stapel.
    fn recount(&mut self, before: u32, now: u32) {
        if let Some(range) = &mut self.range
            && before > 0
        {
            let factor = f64::from(now) / f64::from(before);
            range.low_ex *= factor;
            range.high_ex *= factor;
        }
    }
}

impl Kept {
    fn is_in(&self, league: &str) -> bool {
        self.league.is_empty() || league.is_empty() || self.league == league
    }

    /// Fragt den Markt. Ohne lesbares Item oder ohne Vergleich bleibt der Preis leer.
    pub fn appraise(&self, market: &Market, cancel: &AtomicBool) -> Result<Worth, MarketError> {
        let range = match parse_item(&self.text) {
            Ok(parsed) if !parsed.item.flags.unidentified => {
                let priced = market.price(&parsed.item, cancel)?;
                // Hier drängt nichts: lieber gleich noch einmal als einen Tag lang ein halber Preis.
                if let Some(why) = priced.cut {
                    return Err(why);
                }
                priced.range
            }
            _ => None,
        };
        Ok(Worth {
            at: now(),
            league: market.league.clone(),
            range,
        })
    }

    /// Der neueste Preis in dieser Liga.
    pub fn worth(&self, league: &str) -> Option<&Worth> {
        self.prices.iter().rev().find(|w| w.league == league)
    }

    /// Änderung zum vorigen Preis in Divine und wie viele Tage der her ist. Grobe Schätzungen
    /// springen von allein, sie zählen nicht.
    pub fn trend(&self, league: &str) -> Option<(f64, u64)> {
        let mut sure = self.sure(league).rev();
        let (now, new) = sure.next()?;
        if self.worth(league)?.at != now {
            return None;
        }
        let (then, old) = sure.next()?;
        let change = new / old - 1.0;
        (change.is_finite() && change.abs() >= TREND_FROM).then_some((change, (now / DAY).saturating_sub(then / DAY)))
    }

    /// Die verlässlichen Preise mit ihrem Zeitpunkt, in Divine, die ältesten zuerst.
    fn sure(&self, league: &str) -> impl DoubleEndedIterator<Item = (u64, f64)> {
        self.prices.iter().filter(move |w| w.league == league).filter_map(|w| {
            let r = w.range.filter(|r| r.trust != Trust::Low && r.ex_per_divine > 0.0)?;
            Some((w.at, r.likely_ex() / r.ex_per_divine))
        })
    }

    /// Wie [`Stash::history`], nur für dieses Item.
    pub fn history(&self, league: &str) -> impl Iterator<Item = (u64, f64)> {
        self.sure(league).map(|(at, divine)| (at / DAY, divine))
    }

    /// `None`: nichts zu tun, zu wenig wert oder kein Preis von heute oder gestern.
    pub fn sale(&self, league: &str, now: u64, worth_from_ex: f64) -> Option<Sale> {
        let worth = self.worth(league).filter(|w| now.saturating_sub(w.at) < 2 * DAY)?;
        let range = worth.range?;
        if range.likely_ex() < worth_from_ex || self.stack().is_some() {
            return None;
        }
        let low = range.low_ex;
        let high = match range {
            // Mehr ist möglich: erst höher anfangen.
            _ if range.at_least => low * PATIENCE,
            _ if range.guessed() => low,
            _ => range.high_ex,
        };
        let (step, at_ex) = match &self.offer {
            None => {
                let then_ex = (low < high * 0.9).then_some(low);
                (SaleStep::Offer { then_ex }, high)
            }
            Some(o) => {
                let (amount, currency) = o.price.as_ref().filter(|_| o.league == league)?;
                let asked = amount
                    * match Currency::from_trade_id(currency)? {
                        Currency::Exalted => 1.0,
                        Currency::Divine => range.ex_per_divine,
                        Currency::Chaos => range.ex_per_chaos?,
                        _ => return None,
                    };
                let waited = o.since > 0 && now.saturating_sub(o.since) >= DAY;
                if range.at_least && asked > low * 0.8 {
                    // Über dem Mindestpreis weiß niemand, was zu viel ist.
                    return None;
                } else if asked > high * 1.25 {
                    (SaleStep::TooHigh, high)
                } else if waited && asked > low * 1.1 {
                    (SaleStep::Waiting, low)
                } else if range.trust != Trust::Low && asked < low * 0.8 {
                    (SaleStep::TooLow, low)
                } else {
                    return None;
                }
            }
        };
        Some(Sale {
            step,
            at_ex,
            ex_per_divine: range.ex_per_divine,
        })
    }

    /// Englischer Name und Menge, wenn die Währungsbörse es handelt.
    pub fn stack(&self) -> Option<(String, u32)> {
        let item = parse_item(&self.text).ok()?.item;
        good(&item).map(|(name, amount)| (name.to_owned(), amount))
    }

    pub fn label(&self) -> Result<Label, CheckError> {
        Ok(label(&parse_item(&self.text)?.item))
    }

    /// Was das Item im Build brächte, wenn man die Stufe dafür hätte. Leer: passt an keinen Platz.
    pub fn fits(&self, character: &Character) -> Result<Vec<Fit>, CheckError> {
        let item = parse_item(&self.text)?.item;
        if item.flags.unidentified {
            return Ok(Vec::new());
        }
        let english = client_lang::to_english(&self.text).map(|(t, _)| t);
        let mut fits = character.fits(english.as_deref().unwrap_or(&self.text), &item.requirements)?;
        fits.retain(|f| crate::check::calculable(&f.slot));
        for f in &mut fits {
            f.missing.retain(|m| !matches!(m, Reason::NeedsLevel { .. }));
        }
        Ok(fits)
    }
}

/// Basis, Gegenstandsstufe und Eigenschaften im englischen Wortlaut. Der Name fehlt: das Spiel
/// übersetzt ihn, die Handelsseite nicht.
type Key = (String, Option<u32>, Vec<String>);

/// `None` ohne Eigenschaften: zwei leere Basen sind nicht dasselbe Item.
fn key(item: &ItemData) -> Option<Key> {
    let mut lines: Vec<String> = item
        .mods
        .iter()
        .flat_map(|m| &m.lines)
        .map(|l| l.text.clone())
        .collect();
    lines.sort_unstable();
    let base = item.base_type.clone()?;
    (!lines.is_empty()).then_some((base, item.item_level, lines))
}

fn key_of(text: &str) -> Option<Key> {
    key(&parse_item(text).ok()?.item)
}

fn label(item: &ItemData) -> Label {
    let lines = item.mods.iter().flat_map(|m| &m.lines);
    Label {
        name: item.display_name().to_owned(),
        base: item.base_type.clone().unwrap_or_default(),
        level: item.requirements.level.unwrap_or(0),
        lines: lines.map(|l| l.text.clone()).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::{load_json, save_json};

    const ITEM: &str = include_str!("../tests/items/dem-schicksal-zum-trotz.txt");

    fn worth(day: u64, league: &str, ex: f64, trust: Trust) -> Worth {
        Worth {
            at: day * DAY + 5,
            league: league.into(),
            range: Some(PriceRange {
                low_ex: ex / 2.0,
                high_ex: ex,
                trust,
                ex_per_divine: 100.0,
                ex_per_chaos: None,
                chaos_rate: None,
                at_least: false,
            }),
        }
    }

    #[test]
    fn currency_is_kept_once_with_its_amount() {
        let orbs = |n| {
            format!(
                "Item Class: Stackable Currency\nRarity: Currency\nExalted Orb\n--------\nStack Size: {n}/20\n--------\nText"
            )
        };
        let mut s = Stash::default();
        assert_eq!(s.add(&orbs(100), "A").unwrap(), Added::New);
        s.set_price(1, worth(3, "A", 100.0, Trust::High));
        assert_eq!(s.add(&orbs(100), "A").unwrap(), Added::Already);
        assert_eq!(s.add(&orbs(300), "A").unwrap(), Added::Counted);
        assert_eq!(s.items().len(), 1);
        assert_eq!(s.items()[0].stack(), Some(("Exalted Orb".into(), 300)));
        assert_eq!(s.total("A").high_ex, 300.0);
        assert_eq!(s.items()[0].sale("A", 3 * DAY + 9, 5.0), None);
    }

    #[test]
    fn the_open_tab_updates_amounts_and_removes_only_its_own() {
        let mut s = Stash::default();
        let divine = "Item Class: Stackable Currency\nRarity: Currency\nDivine Orb\n--------\nStack Size: 27/10";
        s.add(divine, "A").unwrap();
        assert_eq!(
            s.count_tab(&[("Exalted Orb", 287), ("Divine Orb", 0), ("Chaos Orb", 33)], "A"),
            2
        );
        let stacks = |s: &Stash| s.items().iter().filter_map(Kept::stack).collect::<Vec<_>>();
        let have = |n: &str, a| (n.to_owned(), a);
        assert_eq!(
            stacks(&s),
            [have("Divine Orb", 27), have("Exalted Orb", 287), have("Chaos Orb", 33)],
            "die Göttlichen liegen in einem anderen Fach"
        );
        s.set_price(2, worth(3, "A", 287.0, Trust::High));
        assert_eq!(s.count_tab(&[("Exalted Orb", 99), ("Chaos Orb", 0)], "A"), 2);
        assert_eq!(stacks(&s), [have("Divine Orb", 27), have("Exalted Orb", 99)]);
        assert_eq!(s.total("A").high_ex, 99.0);
        assert_eq!(s.count_tab(&[("Exalted Orb", 99), ("Chaos Orb", 0)], "A"), 0);
    }

    #[test]
    fn each_league_has_its_own_currency() {
        let mut s = Stash::default();
        s.count_tab(&[("Divine Orb", 50), ("Chaos Orb", 9)], "A");
        s.set_price(1, worth(3, "A", 5000.0, Trust::High));
        assert_eq!(s.count_tab(&[("Divine Orb", 1), ("Chaos Orb", 0)], "B"), 1);
        assert_eq!(s.total("A").high_ex, 5000.0);
        assert_eq!((s.here("A").count(), s.here("B").count()), (2, 1));
        let divine = "Item Class: Stackable Currency\nRarity: Currency\nDivine Orb\n--------\nStack Size: 2/10";
        assert_eq!(s.add(divine, "B").unwrap(), Added::Counted);
        assert_eq!(s.find(divine, "B").unwrap().id, 3);
        assert_eq!(s.here("A").next().unwrap().stack(), Some(("Divine Orb".into(), 50)));

        // Aus 0.1.12 fehlt die Liga: die nächste Zählung trägt sie ein.
        s.items[0].league.clear();
        s.count_tab(&[("Divine Orb", 50)], "A");
        assert_eq!(s.items[0].league, "A");
    }

    #[test]
    fn a_price_for_the_old_amount_is_converted() {
        let mut s = Stash::default();
        s.count_tab(&[("Exalted Orb", 10)], "A");
        let asked = s.items()[0].clone();
        s.count_tab(&[("Exalted Orb", 287)], "A");
        s.price_found(&asked, worth(3, "A", 10.0, Trust::High));
        assert_eq!(s.total("A").high_ex, 287.0);
    }

    #[test]
    fn currency_fits_into_a_full_stash() {
        let mut s = Stash {
            items: vec![Kept::default(); MOST],
            ..Stash::default()
        };
        assert_eq!(s.count_tab(&[("Exalted Orb", 10)], "A"), 1);
    }

    #[test]
    fn selling_starts_high_and_comes_down() {
        let day = |d: u64| d * DAY + 10;
        let mut k = Kept {
            prices: vec![worth(5, "A", 200.0, Trust::High)],
            ..Kept::default()
        };
        let step = |k: &Kept, at| k.sale("A", at, 5.0).map(|s| (s.step, s.at_ex));
        assert_eq!(
            step(&k, day(5)),
            Some((SaleStep::Offer { then_ex: Some(100.0) }, 200.0))
        );
        assert_eq!(k.sale("A", day(5), 500.0), None, "lohnt nicht");
        assert_eq!(step(&k, day(8)), None, "der Preis ist zu alt");
        assert_eq!(k.sale("B", day(5), 5.0), None);

        let mut ask = |amount: f64, currency: &str, since| {
            k.offer = Some(Listed {
                id: "x".into(),
                price: Some((amount, currency.into())),
                league: "A".into(),
                account: String::new(),
                since,
            });
            step(&k, day(6))
        };
        assert_eq!(ask(8.0, "divine", day(6)), Some((SaleStep::TooHigh, 200.0)));
        assert_eq!(ask(2.0, "divine", day(6)), None);
        assert_eq!(ask(2.0, "divine", day(5)), Some((SaleStep::Waiting, 100.0)));
        assert_eq!(ask(50.0, "exalted", day(6)), Some((SaleStep::TooLow, 100.0)));
        assert_eq!(ask(50.0, "chaos", day(6)), None, "ohne Kurs kein Rat");

        // Eine geratene Obergrenze ist kein Preis zum Einstellen.
        k.offer = None;
        k.prices[0].range = k.prices[0].range.map(|r| PriceRange {
            low_ex: 12.0,
            high_ex: 3774.0,
            trust: Trust::Low,
            ..r
        });
        assert_eq!(step(&k, day(5)), Some((SaleStep::Offer { then_ex: None }, 12.0)));
        // Ein Mindestpreis ist keine Obergrenze: höher anfangen, und wer mehr verlangt, wird nicht gedrückt.
        k.prices[0].range = k.prices[0].range.map(|r| PriceRange {
            low_ex: 40.0,
            high_ex: 40.0,
            at_least: true,
            ..r
        });
        assert_eq!(step(&k, day(5)), Some((SaleStep::Offer { then_ex: Some(40.0) }, 60.0)));
        k.offer = Some(Listed {
            id: "x".into(),
            price: Some((100.0, "exalted".into())),
            league: "A".into(),
            account: String::new(),
            since: day(3),
        });
        assert_eq!(step(&k, day(5)), None);
    }

    #[test]
    fn prices_stay_one_per_day_and_show_a_trend() {
        let mut s = Stash::default();
        s.add(ITEM, "A").unwrap();
        assert_eq!(s.unpriced("A", DAY).count(), 1);
        s.set_price(1, worth(3, "A", 100.0, Trust::High));
        s.set_price(1, worth(3, "A", 200.0, Trust::High));
        assert_eq!(s.items()[0].prices.len(), 1);
        assert!(s.unpriced("A", 3 * DAY + 9).next().is_none() && s.unpriced("B", 3 * DAY).next().is_some());
        assert!(s.unpriced("A", 4 * DAY).next().is_some());
        assert_eq!(s.items()[0].trend("A"), None);
        s.set_price(1, worth(5, "A", 300.0, Trust::High));
        s.set_price(1, worth(5, "B", 1.0, Trust::High));
        assert_eq!(s.items()[0].trend("A"), Some((0.5, 2)));
        let t = s.total("A");
        assert_eq!((t.low_ex, t.high_ex, t.priced), (150.0, 300.0, 1));
        s.note_total("A", 5 * DAY);
        assert_eq!(
            (s.before("A", 5 * DAY + 9), s.before("A", 7 * DAY)),
            (None, Some((3.0, 2)))
        );
        // Eine grobe Schätzung zählt nur mit dem schnellen Preis und nie als Trend.
        s.set_price(1, worth(6, "A", 900.0, Trust::Low));
        assert_eq!((s.total("A").high_ex, s.items()[0].trend("A")), (450.0, None));
        for day in 10..200 {
            s.set_price(1, worth(day, "A", 1.0, Trust::High));
        }
        assert_eq!(s.items()[0].prices.len(), MOST_DAYS);
    }

    #[test]
    fn old_files_without_prices_still_load() {
        let old = r#"{"items":[{"id":4,"text":"x"}],"last_id":4}"#;
        assert_eq!(serde_json::from_str::<Stash>(old).unwrap().items()[0].id, 4);
    }

    #[test]
    fn own_listings_come_and_go() {
        let ring = |id: &str, life: u32, price: Value| {
            serde_json::json!({"id": id, "listing": {"price": price}, "item": {"name": "Hate Grip",
                "typeLine": "Ruby Ring", "baseType": "Ruby Ring", "rarity": "Rare", "ilvl": 41, "identified": true,
                "requirements": [{"name": "Level", "values": [["36", 0]]}],
                "explicitMods": [{"description": format!("+{life} to maximum Life")}]}})
        };
        let mut s = Stash::default();
        s.add(ITEM, "A").unwrap();
        let a = ring("a", 50, serde_json::json!({"amount": 3, "currency": "divine"}));
        assert_eq!(s.sync(&[a.clone(), ring("b", 60, Value::Null)], true, "L", "Ich#1"), 2);
        assert_eq!(s.items()[1].label().unwrap().level, 36);
        assert_eq!(s.items()[1].offer.as_ref().unwrap().price, Some((3.0, "divine".into())));
        assert_eq!(s.items()[2].offer.as_ref().unwrap().price, None);
        assert_eq!(
            (s.sync(std::slice::from_ref(&a), false, "L", "Ich#1"), s.items().len()),
            (0, 3)
        );
        // Verkauft: weg. Selbst gemerkt: bleibt.
        assert_eq!((s.sync(&[a], true, "L", "ich#1"), s.items().len()), (0, 2));
        // Andere Liga, anderes Konto oder ein unlesbares Angebot: sagt nichts über den Verkauf.
        assert_eq!((s.sync(&[], true, "M", "Ich#1"), s.items().len()), (0, 2));
        assert_eq!((s.sync(&[], true, "L", "Du#2"), s.items().len()), (0, 2));
        let odd = serde_json::json!({"id": "a"});
        assert_eq!((s.sync(&[odd], true, "L", "Ich#1"), s.items().len()), (0, 2));
        assert_eq!((s.sync(&[], true, "L", "Ich#1"), s.items().len()), (0, 1));
    }

    #[test]
    fn a_total_over_days_counts_in_divine() {
        let mut s = Stash::default();
        s.add(ITEM, "A").unwrap();
        s.add("Item Class: Rings\nRarity: Rare\nHate Grip\nRuby Ring\n--------\nItem Level: 41\n--------\n+50 to maximum Life", "A")
            .unwrap();
        // Gestern 100 je Divine, heute 200: beide Items sind je einen Divine wert.
        s.set_price(1, worth(3, "A", 100.0, Trust::High));
        let mut today = worth(4, "A", 200.0, Trust::High);
        today.range.as_mut().unwrap().ex_per_divine = 200.0;
        s.set_price(2, today);
        let t = s.total("A");
        assert_eq!((t.high_ex, t.ex_per_divine, t.priced), (400.0, 200.0, 2));
        // Die Uhr wurde zurückgestellt.
        s.set_price(2, worth(1, "A", 900.0, Trust::High));
        assert_eq!(s.items()[1].trend("A").unwrap().1, 0);
    }

    #[test]
    fn the_same_item_counts_once_in_every_language() {
        let line = |t: &str| serde_json::json!({"description": t});
        let listed = |id: &str| {
            serde_json::json!({"id": id, "item": {"name": "Defiance of Destiny", "typeLine": "Jade Amulet",
                "baseType": "Jade Amulet", "rarity": "Unique", "ilvl": 81, "identified": true,
                "implicitMods": [line("+14 to Dexterity")],
                "explicitMods": [line("9% increased maximum Life"), line("+20 to Strength"),
                    line("31% increased Mana Regeneration Rate"),
                    line("Recover 21% of Missing Life before being Hit by an Enemy")]}})
        };
        let mut s = Stash::default();
        s.add(ITEM, "A").unwrap();
        let english = as_in_game(&listed("a")).unwrap();
        assert_eq!(key_of(ITEM), key_of(&english));
        assert_eq!((s.sync(&[listed("a")], true, "L", "Ich#1"), s.items().len()), (0, 1));
        assert_eq!(s.find(&english, "A").unwrap().id, 1);
        // Erst gemerkt, dann eingestellt: Das Angebot gehört dazu. Endet es, bleibt das Item.
        assert_eq!(s.items()[0].offer.as_ref().unwrap().id, "a");
        assert_eq!((s.sync(&[], true, "L", "Ich#1"), s.items().len()), (0, 1));
        assert!(s.items()[0].offer.is_none());

        // Neu eingestellt: neue Kennung, dasselbe Item.
        let mut s = Stash::default();
        s.sync(&[listed("a")], true, "L", "Ich#1");
        assert_eq!((s.sync(&[listed("b")], true, "L", "Ich#1"), s.items().len()), (0, 1));
        assert_eq!(s.items()[0].offer.as_ref().unwrap().id, "b");
    }

    #[test]
    fn items_are_kept_once_and_survive_a_restart() {
        let mut s = Stash::default();
        assert_eq!(s.add(ITEM, "A").unwrap(), Added::New);
        assert_eq!(s.add(&format!("{ITEM}\n"), "A").unwrap(), Added::Already);
        assert!(s.add("Hallo", "A").is_err());
        let label = s.items()[0].label().unwrap();
        assert!(
            !label.name.is_empty() && label.level > 0 && !label.lines.is_empty(),
            "{label:?}"
        );

        let dir = std::env::temp_dir().join(format!("exalith-kiste-{}", std::process::id()));
        let path = dir.join("stash.json");
        save_json(&path, &s).unwrap();
        assert_eq!(load_json::<Stash>(&path), s);
        std::fs::write(&path, "{kaputt").unwrap();
        assert_eq!(load_json::<Stash>(&path), Stash::default());
        assert!(path.with_extension("json.defekt").exists());
        std::fs::remove_dir_all(dir).unwrap();

        assert!(s.remove(1) && !s.remove(1));
        s.add(ITEM, "A").unwrap();
        assert_eq!(s.items()[0].id, 2);
    }
}
