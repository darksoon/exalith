//! Fertige Texte für die Oberfläche. Das JavaScript rechnet und übersetzt nichts.

use exalith_core::advice::Ideas;
use exalith_core::build::Build;
use exalith_core::check::{CheckError, Checked};
use exalith_core::compare::Compared;
use exalith_core::planner::Suggestion;
use exalith_core::profile::{Profile, Sheet};
use exalith_core::search::Found;
use exalith_core::text::{self, Lang};
use exalith_core::verdict::{Element, Reason, Rules, Trust, Verdict, VerdictKind};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Line {
    text: String,
    good: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PriceView {
    quick: String,
    patient: String,
    rough: bool,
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
    problems: Vec<String>,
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
                text::note(v, lang),
            ),
        };
        Self {
            kind,
            headline,
            item: c.item.display_name().to_owned(),
            reasons,
            note,
            replaces: v.replaces.clone().filter(|_| slot.is_some()),
            slot,
            price: v.price.map(|p| PriceView {
                quick: text::amount(p.low_ex, p.ex_per_divine, lang),
                patient: text::amount(p.high_ex, p.ex_per_divine, lang),
                rough: p.trust == Trust::Low,
            }),
            pending,
            problems: c.problems.iter().map(|p| text::problem(p, lang)).collect(),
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
            problems: vec![text::problem(e, lang)],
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
    url: String,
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
            price: text::amount(s.price_ex, s.price_ex / s.price_divine, lang),
            reasons: lines(&s.verdict.reasons, lang),
            lines: s.lines.iter().map(|l| text::mod_line(l, lang)).collect(),
            value: s.score_per_divine,
            url: s.url.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct OfferView {
    id: String,
    title: String,
    base: String,
    price: String,
    price_ex: f64,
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
                        price: text::amount(o.price_ex, f.ex_per_divine, lang),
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

#[derive(Debug, Clone, Serialize)]
pub struct AdvisorView {
    pub who: Option<String>,
    /// Warnung zum Gebiet, aus dem Log des Spiels.
    pub place: Option<String>,
    /// Der Passivbaum geht nicht ganz in die Zahlen ein.
    pub tree: Option<String>,
    pub problem: Option<String>,
    /// Es wird noch gerechnet.
    pub pending: bool,
    pub advice: Option<AdviceView>,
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
