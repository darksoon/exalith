//! Fertige Texte für die Oberfläche. Das JavaScript rechnet und übersetzt nichts.

use lootwaage_core::check::{CheckError, Checked};
use lootwaage_core::planner::Suggestion;
use lootwaage_core::search::Found;
use lootwaage_core::text::{self, Lang};
use lootwaage_core::verdict::{Reason, Trust, Verdict, VerdictKind};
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
        Self {
            kind: v.kind,
            headline: text::headline(v.kind, lang),
            item: c.item.display_name().to_owned(),
            reasons: lines(&v.reasons, lang),
            note: text::note(v, lang),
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
