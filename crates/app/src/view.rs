//! Fertige Texte für die Oberfläche. Das JavaScript rechnet und übersetzt nichts.

use exalith_core::advice::Ideas;
use exalith_core::build::Build;
use exalith_core::check::{CheckError, Checked};
use exalith_core::compare::Compared;
use exalith_core::guide::{Ahead, Guide, short_names};
use exalith_core::planner::Suggestion;
use exalith_core::profile::{Profile, Sheet};
use exalith_core::search::Found;
use exalith_core::stash::{Added, Kept};
use exalith_core::tab::Tab;
use exalith_core::text::{self, Lang};
use exalith_core::verdict::{Element, Fit, Hint, PriceRange, Reason, Rules, Trust, Verdict, VerdictKind, judge};
use serde::{Deserialize, Serialize};

use crate::cloud::CloudView;

#[derive(Debug, Clone, Serialize)]
pub struct Line {
    text: String,
    good: bool,
}

/// Zahl und Münze getrennt, damit die Karte das Symbol zeigen kann.
#[derive(Debug, Clone, Serialize)]
pub struct Coins {
    number: String,
    /// Name des Symbols. `None`: der Text steht für sich.
    coin: Option<&'static str>,
}

impl Coins {
    fn new(text: &str) -> Self {
        let known = [(" Divine", "divine"), (" Exalted", "exalted"), (" Chaos", "chaos")];
        known
            .into_iter()
            .find_map(|(name, coin)| {
                Some(Self {
                    number: text.strip_suffix(name)?.to_owned(),
                    coin: Some(coin),
                })
            })
            .unwrap_or_else(|| Self {
                number: text.to_owned(),
                coin: None,
            })
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PriceView {
    quick: Coins,
    patient: Coins,
    rough: bool,
    /// Ein Kurs, keine Spanne.
    single: bool,
    /// Der schnelle Preis in den kleineren Währungen.
    smaller: Vec<Coins>,
}

/// Ein vergleichbares Angebot in der Karte.
#[derive(Debug, Clone, Serialize)]
pub struct AskedView {
    price: Coins,
    since: String,
    alike: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CardView {
    kind: VerdictKind,
    headline: String,
    item: String,
    reasons: Vec<Line>,
    /// Ein Satz, wenn es keine Gründe zu nennen gibt.
    note: Option<String>,
    slot: Option<String>,
    replaces: Option<String>,
    price: Option<PriceView>,
    /// Der Preis wird noch gesucht.
    pending: bool,
    /// Fürs Merken gibt es keinen Preis.
    kept: bool,
    problems: Vec<String>,
    /// Bild des Items als `data:`-Adresse.
    picture: Option<String>,
    /// So viele Angebote stecken im Preis.
    offers: usize,
    /// Die billigsten davon.
    asks: Vec<AskedView>,
    /// Die Angebote auf der Handelsseite.
    url: Option<String>,
    /// Was sich ankreuzen lässt. Leer: nichts zu wählen.
    choices: Vec<ChoiceView>,
    /// Zählt nur dieselbe Basis? `None`: das steht hier nicht zur Wahl.
    this_base: Option<bool>,
    base: String,
    /// Der Preis gilt für die eigene Auswahl.
    again: bool,
    /// Kennung für den Verlauf, nur bei Waren der Währungsbörse.
    good: Option<&'static str>,
}

/// Ein Wert, der beim Preis zählen kann.
#[derive(Debug, Clone, Serialize)]
pub struct ChoiceView {
    id: String,
    text: String,
    on: bool,
    min: Option<f64>,
    step: f64,
}

fn lines(reasons: &[Reason], lang: Lang) -> Vec<Line> {
    reasons
        .iter()
        .map(|r| Line {
            text: text::reason(r, lang),
            good: r.is_good(),
        })
        .collect()
}

fn slot(v: &Verdict, lang: Lang) -> Option<String> {
    matches!(v.kind, VerdictKind::Wear | VerdictKind::Careful)
        .then(|| v.slot.as_deref().map(|s| text::slot(s, lang)))?
}

impl CardView {
    pub fn new(c: &Checked, lang: Lang, pending: bool) -> Self {
        let v = &c.verdict;
        let slot = slot(v, lang);
        let (kind, headline, reasons, note) = match &c.waystone {
            Some(w) => (
                if w.dangerous() {
                    VerdictKind::Careful
                } else {
                    VerdictKind::Wear
                },
                text::waystone_headline(w, lang),
                text::waystone_lines(w, lang)
                    .into_iter()
                    .map(|(text, good)| Line { text, good })
                    .collect(),
                text::waystone_note(w, lang),
            ),
            None => (
                v.kind,
                text::headline(v.kind, lang),
                lines(&v.reasons, lang),
                if v.hint == Some(Hint::NotGear) && v.price.is_none() && !pending && c.problems.is_empty() {
                    Some(text::no_price(lang))
                } else {
                    text::note(v, lang)
                },
            ),
        };
        let (choices, this_base) = if pending { (Vec::new(), None) } else { c.choices() };
        Self {
            kind,
            headline,
            item: text::base_name(c.item.display_name(), lang),
            reasons,
            note,
            replaces: v.replaces.clone().filter(|_| slot.is_some()),
            slot,
            price: v.price.map(|p| PriceView::new(&p, lang)),
            pending,
            kept: false,
            problems: c.problems.iter().map(|p| text::problem(p, lang)).collect(),
            picture: c.picture.clone(),
            offers: c.priced.offers,
            asks: c
                .priced
                .asks
                .iter()
                .map(|a| AskedView {
                    price: Coins::new(&text::listed(a.price, lang)),
                    since: text::listed_since(a.hours, lang),
                    alike: a.alike,
                })
                .collect(),
            url: c.priced.url.clone(),
            choices: choices
                .into_iter()
                .map(|one| ChoiceView {
                    text: text::choice(&one.what, lang),
                    id: one.id,
                    on: one.on,
                    min: one.min,
                    step: one.step,
                })
                .collect(),
            this_base,
            base: text::base_name(c.item.base_type.as_deref().unwrap_or_default(), lang),
            again: c.is_chosen(),
            good: c.good().filter(|_| !pending),
        }
    }

    pub fn failed(e: &CheckError, lang: Lang) -> Self {
        Self {
            kind: VerdictKind::Unknown,
            headline: text::headline(VerdictKind::Unknown, lang),
            item: String::new(),
            reasons: Vec::new(),
            note: None,
            slot: None,
            replaces: None,
            price: None,
            pending: false,
            kept: false,
            problems: vec![text::problem(e, lang)],
            picture: None,
            offers: 0,
            asks: Vec::new(),
            url: None,
            choices: Vec::new(),
            this_base: None,
            base: String::new(),
            again: false,
            good: None,
        }
    }

    /// F7, und weder ein Item noch die Währungstruhe war zu sehen.
    pub fn nothing_to_keep(lang: Lang) -> Self {
        Self::refused(text::nothing_to_keep(lang), lang)
    }

    pub fn refused(problem: String, lang: Lang) -> Self {
        Self {
            problems: vec![problem],
            ..Self::failed(&CheckError::Nothing, lang)
        }
    }

    /// Das Item ist da, der Build noch nicht.
    pub fn loading(lang: Lang) -> Self {
        let (headline, note) = text::still_loading(lang);
        Self {
            headline,
            note: Some(note),
            pending: true,
            problems: Vec::new(),
            ..Self::failed(&CheckError::Nothing, lang)
        }
    }

    /// Nichts gemerkt, weil kein Platz mehr ist.
    pub fn full(added: Added, lang: Lang) -> Self {
        Self {
            headline: text::kept(added, lang),
            problems: vec![text::stash_full(lang)],
            ..Self::failed(&CheckError::Nothing, lang)
        }
    }

    /// Die offene Währungstruhe ist gelesen.
    pub fn tab(tab: &Tab, lang: Lang) -> Self {
        let read = tab.counts.iter().filter(|(_, n)| *n > 0).count();
        let (headline, note) = text::tab_read(read, tab.unclear.len(), lang);
        Self {
            kind: if tab.unclear.is_empty() {
                VerdictKind::Wear
            } else {
                VerdictKind::Careful
            },
            headline,
            item: text::currency_tab(lang),
            note: Some(note),
            kept: true,
            problems: Vec::new(),
            ..Self::failed(&CheckError::Nothing, lang)
        }
    }

    /// Die Antwort auf die Taste „Merken“: was es im Build bringt und ab wann.
    pub fn kept(added: Added, item: &KeptView, pending: bool, lang: Lang) -> Self {
        Self {
            kind: item.kind.unwrap_or(VerdictKind::Unknown),
            headline: text::kept(added, lang),
            item: item.name.clone(),
            reasons: item.reasons.clone(),
            note: item.when.clone(),
            slot: item.slot.clone(),
            replaces: None,
            price: None,
            pending,
            kept: true,
            problems: Vec::new(),
            picture: None,
            offers: 0,
            asks: Vec::new(),
            url: None,
            choices: Vec::new(),
            this_base: None,
            base: String::new(),
            again: false,
            good: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SuggestionView {
    kind: VerdictKind,
    slot: String,
    title: String,
    base: String,
    price: String,
    reasons: Vec<Line>,
    lines: Vec<String>,
    /// Danach wird sortiert.
    value: f64,
    offer: OfferLink,
}

impl PriceView {
    fn new(p: &PriceRange, lang: Lang) -> Self {
        let [quick, patient] = text::quick_and_patient(p, lang);
        Self {
            quick: Coins::new(&quick),
            patient: Coins::new(&patient),
            rough: p.trust == Trust::Low,
            single: !p.at_least && (p.low_ex - p.high_ex).abs() < f64::EPSILON,
            smaller: text::in_smaller(p, lang).iter().map(|one| Coins::new(one)).collect(),
        }
    }
}

/// Der Reiter „Items“: alles Gemerkte und was es zusammen wert ist.
#[derive(Debug, Clone, Serialize)]
pub struct StashView {
    pub items: Vec<KeptView>,
    pub total: Option<String>,
    pub total_note: String,
    /// So viele Items warten noch auf ihren Preis von heute.
    pub waiting: usize,
    /// Die Preise werden gerade geholt.
    pub pricing: bool,
    pub problem: Option<String>,
    pub site: CloudView,
}

/// Genug, um ein Angebot auf der Handelsseite wiederzufinden.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OfferLink {
    pub seller: String,
    /// Englisch, wie die Handelsseite ihn kennt.
    pub base: String,
    /// Die ganze Suche, falls der Verkäufer fehlt.
    pub search: String,
}

impl SuggestionView {
    pub fn new(s: &Suggestion, lang: Lang) -> Self {
        let base = text::base_name(&s.base, lang);
        Self {
            kind: s.verdict.kind,
            slot: text::slot(&s.slot, lang),
            title: if s.name.is_empty() {
                base.clone()
            } else {
                s.name.clone()
            },
            base,
            price: text::listed(s.price, lang),
            reasons: lines(&s.verdict.reasons, lang),
            lines: s.lines.iter().map(|l| text::mod_line(l, lang)).collect(),
            value: s.score_per_divine,
            offer: OfferLink {
                seller: s.seller.clone(),
                base: s.base.clone(),
                search: s.url.clone(),
            },
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct OfferView {
    id: String,
    title: String,
    base: String,
    price: String,
    price_ex: Option<f64>,
    lines: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FoundView {
    offers: Vec<OfferView>,
    total: usize,
    age_minutes: u64,
    url: String,
    more: bool,
}

impl FoundView {
    pub fn new(f: &Found, lang: Lang) -> Self {
        Self {
            offers: f
                .offers
                .iter()
                .map(|o| {
                    let base = text::base_name(&o.offer.base, lang);
                    OfferView {
                        id: o.offer.id.clone(),
                        title: if o.offer.name.is_empty() {
                            base.clone()
                        } else {
                            text::base_name(&o.offer.name, lang)
                        },
                        base,
                        price: text::listed(o.offer.price, lang),
                        price_ex: o.price_ex,
                        lines: o.offer.lines.iter().map(|l| text::mod_line(l, lang)).collect(),
                    }
                })
                .collect(),
            total: f.total,
            age_minutes: f.age.as_secs() / 60,
            url: f.url.clone(),
            more: f.more,
        }
    }
}

/// Was ein Angebot im eigenen Build bringt.
#[derive(Debug, Clone, Serialize)]
pub struct RatingView {
    id: String,
    kind: VerdictKind,
    slot: Option<String>,
    reasons: Vec<Line>,
    score: f64,
}

impl RatingView {
    pub fn new(id: &str, v: &Verdict, lang: Lang) -> Self {
        Self {
            id: id.to_owned(),
            kind: v.kind,
            slot: slot(v, lang),
            reasons: lines(&v.reasons, lang),
            score: v.score.unwrap_or(0.0),
        }
    }
}

/// Eine Zeile im Berater: was, wie viel, und ein Nachsatz.
#[derive(Debug, Clone, Serialize)]
pub struct Fact {
    label: String,
    value: String,
    rest: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Point {
    x: u32,
    y: f64,
    label: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CurveView {
    name: String,
    /// Wo der Charakter heute steht.
    now: u32,
    points: Vec<Point>,
}

/// Was die lange Rechnung zusätzlich weiß.
#[derive(Debug, Clone, Serialize)]
pub struct ProfileView {
    weapon: Option<String>,
    scaling: Vec<Fact>,
    damage: Option<CurveView>,
    life: Option<CurveView>,
    skills: Vec<Fact>,
    /// Wert, heute, auf Stufe 1 ohne Ausrüstung.
    sheet: Vec<Fact>,
}

/// Kaufvorschläge im Spiel: dieselbe Suche wie im Planer.
#[derive(Debug, Clone, Serialize)]
pub struct ShopView {
    /// Das meiste Upgrade fürs Geld zuerst.
    pub found: Vec<SuggestionView>,
    /// Welcher Platz gerade geprüft wird.
    pub searching: Option<String>,
    /// Es wurde schon gesucht.
    pub done: bool,
    pub problem: Option<String>,
    pub budget: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AdvisorView {
    pub who: Option<String>,
    /// Wann der Build geladen wurde.
    pub loaded: Option<String>,
    /// Der Build ist so alt, dass die Ausrüstung wohl nicht mehr stimmt.
    pub stale: bool,
    /// Warnung zum Gebiet, aus dem Log des Spiels.
    pub place: Option<String>,
    /// Der Passivbaum geht nicht ganz in die Zahlen ein.
    pub tree: Option<String>,
    pub problem: Option<String>,
    /// Es wird noch gerechnet.
    pub pending: bool,
    pub advice: Option<AdviceView>,
    /// Die nächsten Schritte laut Guide.
    pub guide: Vec<Fact>,
    /// Was aus der Kiste jetzt oder bald ins Spiel gehört.
    pub stash: Vec<Fact>,
    pub shop: ShopView,
    /// Was aus der Kiste verkauft werden sollte, das Wertvollste zuerst.
    pub sell: Vec<Fact>,
    pub profile: Option<ProfileView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AdviceView {
    weak: Vec<Fact>,
    steps: Vec<Fact>,
}

impl AdviceView {
    pub fn new(ideas: &Ideas, rules: Rules, lang: Lang) -> Self {
        let advice = ideas.advice(rules);
        Self {
            weak: advice
                .weak
                .iter()
                .map(|w| {
                    let (label, value, rest) = text::weak(w, lang);
                    Fact { label, value, rest }
                })
                .collect(),
            steps: advice
                .steps
                .iter()
                .filter_map(|s| {
                    Some(Fact {
                        label: text::action(&s.action, lang),
                        value: text::reason(&s.change.main_gain()?, lang),
                        rest: text::does(s, lang),
                    })
                })
                .collect(),
        }
    }
}

const WEAPON_LINES: usize = 5;
const SKILLS: usize = 4;

impl ProfileView {
    pub fn new(p: &Profile, lang: Lang) -> Self {
        let points = |list: Vec<(u32, f64)>| {
            list.into_iter()
                .map(|(x, y)| Point {
                    x,
                    y,
                    label: lang.number(y.round()),
                })
                .collect()
        };
        let mut skills: Vec<Fact> = Vec::new();
        for s in &p.skills {
            let label = text::base_name(&s.name, lang);
            // Mit beiden Waffensätzen steht ein Skill doppelt da, der stärkere zuerst.
            if skills.len() < SKILLS && skills.iter().all(|f| f.label != label) {
                skills.push(Fact {
                    label,
                    value: lang.number(s.dps.round()),
                    rest: String::new(),
                });
            }
        }
        Self {
            weapon: p.weapon.clone(),
            scaling: p
                .scaling
                .iter()
                .take(WEAPON_LINES)
                .map(|s| Fact {
                    label: text::mod_line(&s.text, lang),
                    value: text::reason(&Reason::Damage { pct: s.dps_percent }, lang),
                    rest: String::new(),
                })
                .collect(),
            damage: p.damage.as_ref().map(|d| CurveView {
                name: text::base_name(&d.gem, lang),
                now: d.gem_level,
                points: points(d.points.iter().map(|p| (p.gem_level, p.dps)).collect()),
            }),
            life: (p.life.len() > 1).then(|| CurveView {
                name: String::new(),
                now: p.level,
                points: points(p.life.iter().map(|p| (p.level, p.life)).collect()),
            }),
            skills,
            sheet: sheet(p, lang),
        }
    }
}

type Get = fn(&Sheet) -> f64;

fn sheet(p: &Profile, lang: Lang) -> Vec<Fact> {
    let row = |label: String, percent: bool, get: &dyn Fn(&Sheet) -> f64| {
        let show = |s: &Sheet| {
            if percent {
                text::percent(get(s).round(), lang)
            } else {
                lang.number(get(s).round())
            }
        };
        Fact {
            label,
            value: show(&p.now),
            rest: p.start.as_ref().map(show).unwrap_or_default(),
        }
    };
    let names: [(&str, &str, Get); 9] = [
        ("Leben", "Life", |s| s.life),
        ("Energieschild", "Energy Shield", |s| s.energy_shield),
        ("Mana", "Mana", |s| s.mana),
        ("Wille", "Spirit", |s| s.spirit),
        ("Rüstung", "Armour", |s| s.armour),
        ("Ausweichen", "Evasion", |s| s.evasion),
        ("Stärke", "Strength", |s| s.strength),
        ("Geschick", "Dexterity", |s| s.dexterity),
        ("Intelligenz", "Intelligence", |s| s.intelligence),
    ];
    let mut out: Vec<Fact> = names
        .into_iter()
        .map(|(de, en, get)| {
            let name = if lang == Lang::De { de } else { en };
            row(name.to_owned(), false, &get)
        })
        .collect();
    for (i, e) in [Element::Fire, Element::Cold, Element::Lightning, Element::Chaos]
        .into_iter()
        .enumerate()
    {
        out.push(row(text::resistance(e, lang), true, &|s| s.resistances[i]));
    }
    out
}

/// Zwei Builds nebeneinander.
#[derive(Debug, Clone, Serialize)]
pub struct CompareView {
    who: String,
    same_class: bool,
    steps: Vec<Fact>,
    more: usize,
    /// `value` ist dein Wert, `rest` der des anderen.
    numbers: Vec<Fact>,
}

impl CompareView {
    pub fn new(c: &Compared, target: &Build, lang: Lang) -> Self {
        let fact = |(label, value, rest)| Fact { label, value, rest };
        Self {
            who: text::who(&target.class, target.level, lang),
            same_class: c.same_class,
            steps: c.todo.iter().map(|t| fact(text::todo(t, lang))).collect(),
            more: c.more,
            numbers: c.numbers.iter().map(|d| fact(text::number_pair(d, lang))).collect(),
        }
    }
}

fn fact((label, value, rest): (String, String, String)) -> Fact {
    Fact { label, value, rest }
}

/// Ein Guide neben dem eigenen Stand.
#[derive(Debug, Clone, Serialize)]
pub struct GuideView {
    title: String,
    author: String,
    stages: Vec<String>,
    stage: usize,
    /// `None`: kein Build geladen oder nicht lesbar.
    ahead: Option<AheadView>,
}

#[derive(Debug, Clone, Serialize)]
struct AheadView {
    same_class: bool,
    class: String,
    have: usize,
    of: usize,
    goals: Vec<Fact>,
    skills: Vec<Fact>,
    gear: Vec<Fact>,
}

impl GuideView {
    pub fn new(guides: &[Guide], stage: usize, ahead: Option<&Ahead>, lang: Lang) -> Option<Self> {
        let guide = guides.get(stage)?;
        Some(Self {
            title: guide.name.clone(),
            author: guide.author.clone(),
            stages: short_names(guides),
            stage,
            ahead: ahead.map(|a| AheadView {
                same_class: a.same_class,
                class: text::class_name(&guide.ascendancy, lang).to_owned(),
                have: a.have,
                of: a.of,
                goals: a
                    .goals
                    .iter()
                    .map(|g| text::guide_goal(g, lang))
                    .chain(text::guide_refund(a, lang))
                    .map(fact)
                    .collect(),
                skills: a
                    .skills
                    .iter()
                    .map(|s| fact(text::guide_skill(s, a.level, lang)))
                    .collect(),
                gear: a
                    .gear
                    .iter()
                    .map(|g| fact(text::guide_gear(g, a.level, lang)))
                    .collect(),
            }),
        })
    }
}

/// Für das Fenster im Spiel: der nächste Knoten, die nächste Gemme, das nächste Item.
pub fn guide_next(a: &Ahead, lang: Lang) -> Vec<Fact> {
    let goal = a.goals.first().map(|g| text::guide_goal(g, lang));
    let skill = a.skills.first().map(|s| text::guide_skill(s, a.level, lang));
    let gear = a.gear.first().map(|g| text::guide_gear(g, a.level, lang));
    [goal, skill, gear].into_iter().flatten().map(fact).collect()
}

#[derive(Debug, Clone, Serialize)]
pub struct KeptView {
    pub id: u32,
    name: String,
    base: String,
    lines: Vec<String>,
    /// `None`: noch nicht gerechnet oder kein Build.
    kind: Option<VerdictKind>,
    /// Bringt im Build etwas. `None`: noch nicht gerechnet oder kein Build.
    keep: Option<bool>,
    /// Tauschware: wie viele es sind.
    amount: Option<u32>,
    /// `281 Stück, je 1 Exalted`.
    piece: Option<String>,
    /// Passt an keinen Platz oder lässt sich nicht berechnen.
    no_slot: bool,
    slot: Option<String>,
    reasons: Vec<Line>,
    /// `Ab Stufe 45`, sonst sofort.
    when: Option<String>,
    price: Option<PriceView>,
    /// Gesucht, aber nichts Vergleichbares gefunden.
    no_price: bool,
    trend: Option<Line>,
    /// Der eigene Preis, wenn das Item zum Verkauf steht.
    asking: Option<String>,
    /// Zu welchem Preis verkaufen und was dafür zu tun ist.
    sell: Option<Fact>,
    #[serde(skip)]
    pub sell_ex: f64,
    #[serde(skip)]
    order: (u8, u32, f64),
}

impl KeptView {
    pub fn new(kept: &Kept, fits: Option<&[Fit]>, rules: Rules, level: u32, lang: Lang) -> Option<Self> {
        let label = kept.label().ok()?;
        let verdict = fits.filter(|f| !f.is_empty()).map(|f| judge(Some(f), None, rules));
        let kind = verdict.as_ref().map(|v| v.kind);
        let better = matches!(kind, Some(VerdictKind::Wear | VerdictKind::Careful));
        let later = label.level.saturating_sub(level);
        let score = verdict.as_ref().and_then(|v| v.score).unwrap_or(0.0);
        let base = text::base_name(&label.base, lang);
        let name = text::base_name(&label.name, lang);
        Some(Self {
            id: kept.id,
            base: if base == name { String::new() } else { base },
            name,
            lines: label.lines.iter().map(|l| text::mod_line(l, lang)).collect(),
            kind,
            amount: kept.stack().map(|(_, n)| n),
            piece: None,
            keep: fits.map(|_| better),
            no_slot: fits.is_some_and(<[Fit]>::is_empty),
            slot: verdict.as_ref().and_then(|v| slot(v, lang)),
            reasons: verdict.map(|v| lines(&v.reasons, lang)).unwrap_or_default(),
            when: text::wear_from(label.level, level, lang),
            price: None,
            no_price: false,
            trend: None,
            asking: kept.offer.as_ref().map(|o| text::asking(o, lang)),
            sell: None,
            sell_ex: 0.0,
            order: (u8::from(!better), later, -score),
        })
    }

    /// Dazu der Preis in dieser Liga.
    pub fn with_price(mut self, kept: &Kept, league: &str, lang: Lang) -> Self {
        let worth = kept.worth(league);
        self.price = worth.and_then(|w| w.range.as_ref()).map(|p| PriceView::new(p, lang));
        self.piece = worth
            .and_then(|w| w.range.as_ref())
            .zip(self.amount)
            .map(|(p, n)| text::piece(p, n, lang));
        self.no_price = worth.is_some_and(|w| w.range.is_none());
        self.trend = kept.trend(league).map(|t| Line {
            text: text::trend(t, lang),
            good: t.0 > 0.0,
        });
        self
    }

    /// Dazu der Rat zum Verkaufen. Was der Build selbst braucht, bleibt.
    pub fn with_sale(mut self, kept: &Kept, league: &str, worth_from_ex: f64, lang: Lang) -> Self {
        let spare = kept.offer.is_some() || self.keep == Some(false);
        let now = exalith_core::stash::now();
        if let Some(sale) = kept.sale(league, now, worth_from_ex).filter(|_| spare) {
            let (value, rest) = text::sale(&sale, kept.offer.as_ref(), lang);
            self.sell_ex = sale.at_ex;
            self.sell = Some(Fact {
                label: self.name.clone(),
                value,
                rest,
            });
        }
        self
    }

    /// Eine Zeile für den Berater, wenn das Item verkauft werden sollte.
    pub fn sell(&self) -> Option<Fact> {
        self.sell.clone()
    }

    /// Erst was sofort hilft, dann was mit der Stufe kommt, dann der Rest.
    pub fn sort(list: &mut [Self]) {
        list.sort_by(|a, b| {
            let first = |k: &Self| (k.order.0, k.order.1);
            first(a).cmp(&first(b)).then(a.order.2.total_cmp(&b.order.2))
        });
    }

    /// Eine Zeile für den Berater, wenn das Item ein Upgrade ist.
    pub fn next(&self, lang: Lang) -> Option<Fact> {
        let slot = self.slot.as_ref()?;
        Some(Fact {
            label: format!("{slot}: {}", self.name),
            value: self
                .when
                .clone()
                .unwrap_or_else(|| text::wear_now(self.kind == Some(VerdictKind::Careful), lang)),
            rest: self
                .reasons
                .iter()
                .map(|r| r.text.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        })
    }
}
