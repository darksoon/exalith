//! Das Urteil über ein Item. Keine Netz- oder PoB-Zugriffe, damit jede Regel testbar bleibt.

use serde::{Deserialize, Serialize};
use valtrix_pobcalc::Stats;

/// Ab diesem Gewinn (Punkte) gilt ein Item als Upgrade. Darunter ist es Rauschen.
pub const UPGRADE_FROM: f64 = 2.0;
/// Verluste ab diesem Prozentwert werden immer genannt.
const NOTABLE_LOSS: f64 = 5.0;
const RESIST_CAP: f64 = 75.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Goal {
    Damage,
    Survival,
    Resistances,
    #[default]
    Balanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Campaign,
    #[default]
    Maps,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Element {
    Fire,
    Cold,
    Lightning,
    Chaos,
}

/// Was sich am Charakter ändert.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Change {
    pub damage_pct: f64,
    pub survival_pct: f64,
    /// Feuer, Kälte, Blitz, Chaos: (vorher, nachher).
    pub resist: [(f64, f64); 4],
    pub spirit: f64,
    /// Prozentpunkte Lauftempo.
    pub speed: f64,
    /// Plätze für Phiolen.
    pub charms: f64,
}

impl Change {
    pub fn between(old: &Stats, new: &Stats) -> Self {
        Self {
            damage_pct: if old.dps > 0.0 {
                pct(old.dps, new.dps)
            } else {
                pct(old.full_dps, new.full_dps)
            },
            survival_pct: pct(old.ehp, new.ehp),
            resist: [
                (old.fire, new.fire),
                (old.cold, new.cold),
                (old.lightning, new.lightning),
                (old.chaos, new.chaos),
            ],
            spirit: new.spirit - old.spirit,
            speed: (new.move_speed - old.move_speed) * 100.0,
            charms: new.charms - old.charms,
        }
    }

    /// Prozentpunkte, um die die Lücken zum Resistenz-Limit kleiner werden (Chaos zählt halb).
    fn resist_gain(&self) -> f64 {
        let gap = |v: f64| (RESIST_CAP - v).max(0.0);
        self.resist
            .iter()
            .zip([1.0, 1.0, 1.0, 0.5])
            .map(|((old, new), w)| (gap(*old) - gap(*new)) * w)
            .sum()
    }

    /// Eine Zahl für "wie viel besser", je nach Ziel und Spielphase.
    pub fn score(&self, goal: Goal, phase: Phase) -> f64 {
        let (damage, survival, resist) = match goal {
            Goal::Damage => (1.0, 0.1, 0.1),
            Goal::Survival => (0.1, 1.0, 0.2),
            Goal::Resistances => (0.1, 0.1, 1.0),
            Goal::Balanced => (0.5, 0.5, 0.2),
        };
        // In den Akten sind Resistenzen knapp und Lauftempo spart die meiste Zeit.
        let (resist, speed) = match phase {
            Phase::Campaign => (resist * 1.5, 0.4),
            Phase::Maps => (resist, 0.2),
        };
        damage * self.damage_pct + survival * self.survival_pct + resist * self.resist_gain() + speed * self.speed
    }

    /// Der größte Verlust zuerst: angezeigt werden nur zwei.
    fn warnings(&self) -> Vec<Reason> {
        let mut out: Vec<(f64, Reason)> = Vec::new();
        for ((old, new), element) in
            self.resist
                .iter()
                .zip([Element::Fire, Element::Cold, Element::Lightning, Element::Chaos])
        {
            let drops = new + 0.5 < *old;
            // Chaos ist selten am Limit: erst ein großer Verlust ist eine Warnung.
            let matters = if element == Element::Chaos {
                old - new >= 20.0
            } else {
                *new < RESIST_CAP
            };
            if drops && matters {
                let weight = if element == Element::Chaos { 0.25 } else { 0.5 };
                let reason = Reason::Resist {
                    element,
                    from: *old,
                    to: *new,
                };
                out.push(((old - new) * weight, reason));
            }
        }
        if self.spirit < -0.5 {
            // Ohne genug Wille geht eine Aura aus.
            out.push((-self.spirit, Reason::Spirit { change: self.spirit }));
        }
        if self.charms < -0.5 {
            out.push((5.0, Reason::Charms { change: self.charms }));
        }
        if self.damage_pct <= -NOTABLE_LOSS {
            out.push((-self.damage_pct, Reason::Damage { pct: self.damage_pct }));
        }
        if self.survival_pct <= -NOTABLE_LOSS {
            out.push((-self.survival_pct, Reason::Survival { pct: self.survival_pct }));
        }
        if self.speed <= -NOTABLE_LOSS {
            out.push((-self.speed, Reason::Speed { change: self.speed }));
        }
        out.sort_by(|a, b| b.0.total_cmp(&a.0));
        out.into_iter().map(|(_, r)| r).collect()
    }

    /// Der größte Vorteil.
    pub fn main_gain(&self) -> Option<Reason> {
        self.gains().into_iter().next()
    }

    fn gains(&self) -> Vec<Reason> {
        let mut out: Vec<(f64, Reason)> = Vec::new();
        if self.damage_pct >= 0.5 {
            out.push((self.damage_pct, Reason::Damage { pct: self.damage_pct }));
        }
        if self.survival_pct >= 0.5 {
            out.push((self.survival_pct, Reason::Survival { pct: self.survival_pct }));
        }
        for ((old, new), element) in
            self.resist
                .iter()
                .zip([Element::Fire, Element::Cold, Element::Lightning, Element::Chaos])
        {
            if new - old >= 1.0 {
                out.push((
                    (new - old) * 0.5,
                    Reason::Resist {
                        element,
                        from: *old,
                        to: *new,
                    },
                ));
            }
        }
        if self.spirit >= 1.0 {
            out.push((self.spirit * 0.2, Reason::Spirit { change: self.spirit }));
        }
        if self.charms >= 0.5 {
            out.push((3.0, Reason::Charms { change: self.charms }));
        }
        if self.speed >= 1.0 {
            out.push((self.speed, Reason::Speed { change: self.speed }));
        }
        out.sort_by(|a, b| b.0.total_cmp(&a.0));
        out.into_iter().map(|(_, r)| r).collect()
    }
}

fn pct(old: f64, new: f64) -> f64 {
    if old.abs() < 1e-9 || !old.is_finite() || !new.is_finite() {
        0.0
    } else {
        (new / old - 1.0) * 100.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trust {
    Low,
    Medium,
    High,
}

/// Preisspanne in Exalted Orbs. Immer Angebotspreise, nie bestätigte Verkäufe.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PriceRange {
    pub low_ex: f64,
    pub high_ex: f64,
    pub trust: Trust,
    /// Exalted je Divine, für die Anzeige.
    pub ex_per_divine: f64,
    /// Exalted je Chaos, wenn Vergleichbares meist für Chaos angeboten wird.
    pub ex_per_chaos: Option<f64>,
    /// Exalted je Chaos, nur zum Umrechnen. Ältere gemerkte Preise haben es nicht.
    #[serde(default)]
    pub chaos_rate: Option<f64>,
    /// Verkauft wird nur Schwächeres: es ist mindestens so viel wert, und niemand weiß, wie viel mehr.
    #[serde(default)]
    pub at_least: bool,
}

impl PriceRange {
    /// Womit man rechnen darf: bei einer groben Schätzung nur mit dem schnellen Preis.
    pub(crate) fn likely_ex(&self) -> f64 {
        match self.trust {
            Trust::Low => self.low_ex,
            _ => self.high_ex,
        }
    }

    /// Die grobe Schätzung liegt so weit auseinander, dass der obere Preis geraten ist.
    pub(crate) fn guessed(&self) -> bool {
        self.at_least || self.trust == Trust::Low && self.high_ex > self.low_ex * 5.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Attribute {
    Strength,
    Dexterity,
    Intelligence,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Reason {
    /// Der Charakter ist noch nicht auf dieser Stufe.
    NeedsLevel {
        level: u32,
    },
    /// So viel fehlt nach dem Tausch.
    NeedsAttribute {
        attribute: Attribute,
        missing: f64,
    },
    Damage {
        pct: f64,
    },
    Survival {
        pct: f64,
    },
    Resist {
        element: Element,
        from: f64,
        to: f64,
    },
    Spirit {
        change: f64,
    },
    Speed {
        change: f64,
    },
    Charms {
        change: f64,
    },
    /// Das kann das neue Item, und keine Zahl hier enthält es.
    Unknown {
        line: String,
    },
    /// Womit die leeren Plätze des neuen Items gerechnet sind.
    WithYours {
        what: Yours,
    },
    /// Das kann das alte Item, und keine Zahl hier enthält es.
    Uncounted {
        line: String,
    },
    /// Das neue Item kann mehr, wenn eine Bedingung erfüllt ist, die der Build nicht angibt.
    OnlyIf {
        line: String,
    },
}

/// Vom alten Item übernommen, weil man es am neuen genauso machen kann.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Yours {
    Runes,
    Anoint,
}

impl Reason {
    pub fn is_good(&self) -> bool {
        match *self {
            Self::NeedsLevel { .. }
            | Self::NeedsAttribute { .. }
            | Self::Uncounted { .. }
            | Self::Unknown { .. }
            | Self::WithYours { .. }
            | Self::OnlyIf { .. } => false,
            Self::Damage { pct } | Self::Survival { pct } => pct > 0.0,
            Self::Resist { from, to, .. } => to > from,
            Self::Spirit { change } | Self::Speed { change } | Self::Charms { change } => change > 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VerdictKind {
    /// Besser als das Getragene, nichts Wichtiges geht verloren.
    Wear,
    /// Besser, aber etwas Wichtiges leidet.
    Careful,
    /// Nichts für den Build, aber etwas wert.
    Sell,
    /// Währung und anderes, das die Börse handelt.
    Trade,
    /// Nichts für den Build und nichts wert.
    Leave,
    /// Nichts für den Build, der Preis ist unbekannt.
    NoUpgrade,
    /// Zu wenig Daten für eine Empfehlung.
    Unknown,
}

/// Warum die Antwort eingeschränkt ist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Hint {
    /// Keine Ausrüstung: für Karten zählt [`crate::waystone`].
    Waystone,
    /// Die Werte sind noch verborgen.
    Unidentified,
    /// Der Build hat keinen Schadensskill gewählt, Waffen lassen sich nicht vergleichen.
    NoDamageSkill,
    /// Fläschchen und Phiolen ändern an den Zahlen von Path of Building nichts.
    NotCalculable,
    /// Genau dieses Item ist schon angelegt.
    Worn,
    /// Passt an keinen Platz des Builds.
    NoSlot,
    /// Gar keine Ausrüstung: Tafeln, Prüfungsmünzen, Fruchtkeime.
    NotGear,
    /// Die Währungsbörse handelt es, der Preis gilt für den ganzen Stapel.
    Exchange { amount: u32 },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Verdict {
    pub kind: VerdictKind,
    pub hint: Option<Hint>,
    pub score: Option<f64>,
    /// PoB-Name des Platzes, für den das Item am besten passt.
    pub slot: Option<String>,
    pub replaces: Option<String>,
    pub change: Option<Change>,
    pub price: Option<PriceRange>,
    /// Höchstens drei, das Wichtigste zuerst. Danach, was die Rechnung annimmt oder auslässt.
    pub reasons: Vec<Reason>,
}

/// Das Item an einem Platz des Builds.
#[derive(Debug, Clone, PartialEq)]
pub struct Fit {
    pub slot: String,
    pub replaces: Option<String>,
    pub change: Change,
    /// Was zum Tragen fehlt: Stufe oder Attribute.
    pub missing: Vec<Reason>,
    /// Was der Vergleich am alten Item übersieht.
    pub uncounted: Option<String>,
    /// Was der Vergleich am neuen Item übersieht.
    pub unknown: Option<String>,
    /// Zählt nur unter einer Bedingung, die der Build nicht angibt.
    pub only_if: Option<String>,
    pub yours: Option<Yours>,
    pub worn: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rules {
    pub goal: Goal,
    pub phase: Phase,
    /// Ab diesem Preis lohnt sich Verkaufen.
    pub worth_selling_ex: f64,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            goal: Goal::default(),
            phase: Phase::default(),
            worth_selling_ex: 5.0,
        }
    }
}

/// `fits`: `None` ohne Build, leer, wenn das Item an keinen Platz passt.
pub fn judge(fits: Option<&[Fit]>, price: Option<PriceRange>, rules: Rules) -> Verdict {
    let best = fits.unwrap_or_default().iter().max_by(|a, b| {
        // Ein Platz, an dem man es wirklich tragen kann, geht vor.
        let key = |f: &Fit| {
            let score = f.change.score(rules.goal, rules.phase);
            (f.missing.is_empty() && score >= UPGRADE_FROM, score)
        };
        let (a, b) = (key(a), key(b));
        a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
    });
    let score = best.map(|f| f.change.score(rules.goal, rules.phase));
    let upgrade = score.is_some_and(|s| s >= UPGRADE_FROM);
    let warnings: Vec<Reason> = best
        .map(|f| {
            let uncounted = f.uncounted.clone().map(|line| Reason::Uncounted { line });
            [f.missing.clone(), uncounted.into_iter().collect(), f.change.warnings()].concat()
        })
        .unwrap_or_default();

    let kind = match (upgrade, price) {
        (true, _) if warnings.is_empty() => VerdictKind::Wear,
        (true, _) => VerdictKind::Careful,
        (false, Some(p)) if p.likely_ex() >= rules.worth_selling_ex => VerdictKind::Sell,
        // Ein niedriger Mindestpreis heißt nicht wertlos.
        (false, Some(p)) if p.at_least => {
            if best.is_some() {
                VerdictKind::NoUpgrade
            } else {
                VerdictKind::Unknown
            }
        }
        // Ohne Build wissen wir nicht, ob es passt. Wertlos ist es trotzdem.
        (false, Some(_)) => VerdictKind::Leave,
        (false, None) if best.is_some() => VerdictKind::NoUpgrade,
        (false, None) => VerdictKind::Unknown,
    };

    let mut reasons = match kind {
        VerdictKind::Careful => {
            let mut r = warnings;
            // Mindestens ein Grund, warum es trotzdem interessant ist.
            r.truncate(2);
            r.extend(best.map(|f| f.change.gains()).unwrap_or_default().into_iter().take(1));
            r
        }
        VerdictKind::Wear => best.map(|f| f.change.gains()).unwrap_or_default(),
        _ => {
            let only_if = best.and_then(|f| f.only_if.clone());
            let only_if = only_if.map(|line| Reason::OnlyIf { line });
            warnings.into_iter().take(2).chain(only_if).collect()
        }
    };
    reasons.truncate(3);
    if let Some(f) = best.filter(|f| !f.worn) {
        reasons.extend(f.unknown.clone().map(|line| Reason::Unknown { line }));
        reasons.extend(f.yours.map(|what| Reason::WithYours { what }));
    }

    Verdict {
        kind,
        hint: None,
        score,
        slot: best.map(|f| f.slot.clone()),
        replaces: best.and_then(|f| f.replaces.clone()),
        change: best.map(|f| f.change),
        price,
        reasons,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stats() -> Stats {
        Stats {
            dps: 1000.0,
            ehp: 2000.0,
            fire: 75.0,
            cold: 75.0,
            lightning: 60.0,
            chaos: 10.0,
            spirit: 100.0,
            move_speed: 1.1,
            ..Stats::default()
        }
    }

    fn fit(edit: impl FnOnce(&mut Stats)) -> Fit {
        let old = stats();
        let mut new = old;
        edit(&mut new);
        Fit {
            slot: "Ring 1".into(),
            replaces: Some("Alt".into()),
            change: Change::between(&old, &new),
            missing: Vec::new(),
            uncounted: None,
            unknown: None,
            only_if: None,
            yours: None,
            worn: false,
        }
    }

    fn price(low: f64, high: f64) -> Option<PriceRange> {
        Some(PriceRange {
            low_ex: low,
            high_ex: high,
            trust: Trust::High,
            ex_per_divine: 300.0,
            ex_per_chaos: None,
            chaos_rate: None,
            at_least: false,
        })
    }

    #[test]
    fn clear_upgrade_is_worn() {
        let v = judge(Some(&[fit(|s| s.dps = 1140.0)]), None, Rules::default());
        assert_eq!(v.kind, VerdictKind::Wear);
        assert!(matches!(v.reasons[0], Reason::Damage { pct } if (pct - 14.0).abs() < 1e-6));
    }

    #[test]
    fn an_upgrade_you_cannot_equip_yet_is_never_a_plain_yes() {
        let mut f = fit(|s| s.dps = 1400.0);
        f.missing = vec![Reason::NeedsLevel { level: 75 }];
        let v = judge(Some(&[f]), None, Rules::default());
        assert_eq!(v.kind, VerdictKind::Careful);
        assert_eq!(v.reasons[0], Reason::NeedsLevel { level: 75 });
        assert!(v.reasons[1].is_good());
    }

    #[test]
    fn losing_a_capped_resistance_is_never_a_plain_upgrade() {
        let v = judge(
            Some(&[fit(|s| {
                s.dps = 1300.0;
                s.fire = 52.0;
            })]),
            None,
            Rules::default(),
        );
        assert_eq!(v.kind, VerdictKind::Careful);
        assert!(matches!(v.reasons[0], Reason::Resist { element: Element::Fire, to, .. } if to == 52.0));
        assert!(
            v.reasons
                .iter()
                .any(|r| matches!(r, Reason::Damage { pct } if *pct > 0.0))
        );
    }

    #[test]
    fn a_resistance_above_the_cap_may_drop_to_the_cap() {
        let old = Stats { fire: 80.0, ..stats() };
        let new = Stats {
            fire: 75.0,
            dps: 1100.0,
            ..stats()
        };
        let f = Fit {
            slot: "Ring 1".into(),
            replaces: None,
            change: Change::between(&old, &new),
            missing: Vec::new(),
            uncounted: None,
            unknown: None,
            only_if: None,
            yours: None,
            worn: false,
        };
        assert_eq!(judge(Some(&[f]), None, Rules::default()).kind, VerdictKind::Wear);
    }

    #[test]
    fn a_condition_is_named_when_the_item_brings_nothing() {
        let line = "19% increased Damage against Enemies with Fully Broken Armour".to_owned();
        let f = Fit {
            only_if: Some(line.clone()),
            ..fit(|_| {})
        };
        let v = judge(Some(&[f]), None, Rules::default());
        assert_eq!(v.kind, VerdictKind::NoUpgrade);
        assert_eq!(v.reasons, [Reason::OnlyIf { line }]);
    }

    #[test]
    fn an_upgrade_that_costs_an_uncounted_effect_has_a_catch() {
        let line = "Recover 25% of Missing Life before being Hit by an Enemy".to_owned();
        let f = Fit {
            uncounted: Some(line.clone()),
            ..fit(|s| s.ehp = 2600.0)
        };
        let v = judge(Some(&[f]), None, Rules::default());
        assert_eq!(v.kind, VerdictKind::Careful);
        assert_eq!(v.reasons[0], Reason::Uncounted { line });
        assert!(v.reasons[1].is_good());
    }

    #[test]
    fn valuable_but_useless_is_sold_and_junk_is_left() {
        let worse = [fit(|s| s.dps = 900.0)];
        assert_eq!(
            judge(Some(&worse), price(200.0, 400.0), Rules::default()).kind,
            VerdictKind::Sell
        );
        let rough = price(0.3, 72.0).map(|p| PriceRange { trust: Trust::Low, ..p });
        assert_eq!(judge(Some(&worse), rough, Rules::default()).kind, VerdictKind::Leave);
        assert_eq!(
            judge(Some(&worse), price(1.0, 2.0), Rules::default()).kind,
            VerdictKind::Leave
        );
        // Mindestens 1 heißt nicht wertlos.
        let least = |ex| {
            price(ex, ex).map(|p| PriceRange {
                at_least: true,
                trust: Trust::Low,
                ..p
            })
        };
        assert_eq!(
            judge(Some(&worse), least(1.0), Rules::default()).kind,
            VerdictKind::NoUpgrade
        );
        assert_eq!(judge(None, least(1.0), Rules::default()).kind, VerdictKind::Unknown);
        assert_eq!(judge(None, least(50.0), Rules::default()).kind, VerdictKind::Sell);
    }

    #[test]
    fn without_price_and_upgrade_it_admits_not_knowing() {
        assert_eq!(judge(None, None, Rules::default()).kind, VerdictKind::Unknown);
        assert_eq!(judge(Some(&[]), None, Rules::default()).kind, VerdictKind::Unknown);
        let worse = [fit(|s| s.dps = 900.0)];
        assert_eq!(judge(Some(&worse), None, Rules::default()).kind, VerdictKind::NoUpgrade);
    }

    #[test]
    fn the_better_ring_slot_wins() {
        let a = fit(|s| s.dps = 1050.0);
        let mut b = fit(|s| s.dps = 1200.0);
        b.slot = "Ring 2".into();
        assert_eq!(
            judge(Some(&[a, b]), None, Rules::default()).slot.as_deref(),
            Some("Ring 2")
        );
    }

    #[test]
    fn goal_changes_what_counts() {
        let c = fit(|s| s.ehp = 2400.0).change;
        assert!(c.score(Goal::Survival, Phase::Maps) > 5.0 * c.score(Goal::Damage, Phase::Maps));
        let speed = fit(|s| s.move_speed = 1.3).change;
        assert!(speed.score(Goal::Balanced, Phase::Campaign) > speed.score(Goal::Balanced, Phase::Maps));
    }

    #[test]
    fn a_build_without_damage_does_not_divide_by_zero() {
        let c = Change::between(&Stats::default(), &stats());
        assert!(c.score(Goal::Balanced, Phase::Maps).is_finite());
    }
}
