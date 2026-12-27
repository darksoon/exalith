//! Ratschläge ohne Item: wo der Charakter schwach ist und welcher nächste Schritt am meisten
//! bringt. Die Schwachstellen sind reine Logik, die Schritte rechnet Path of Building durch.

use serde::Serialize;
use valtrix_pobcalc::{Anoints, Defence, Engine, GemUp, NodeGain, Part, Runes, Stats, SupportRank};

use crate::check::{Character, CheckError, lacking, pob};
use crate::verdict::{Change, Element, Phase, Rules};

const RESIST_CAP: f64 = 75.0;
/// So viele Schwachstellen und Schritte höchstens.
const MOST: usize = 3;
/// Die Kampagne verschenkt keine Salbung: vorher lohnt der Rat nicht.
const ANOINT_LEVEL: u32 = 60;
/// Soweit wird im Baum gesucht: Punkte bis zum Ziel.
const PATH: u32 = 4;
/// Darunter lohnt kein Ratschlag.
const MIN_SCORE: f64 = 0.5;
/// Hält man von einer Schadensart weniger als diesen Anteil des Üblichen aus, ist das eine Lücke.
const WEAK_HIT: f64 = 0.6;
/// Mehr Unterstützungen nimmt eine Gemme nicht auf.
const SOCKETS: usize = 5;
/// Ab so viel freiem Willen passt meist noch etwas hinein.
const SPARE_SPIRIT: f64 = 30.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HitKind {
    Physical,
    Fire,
    Cold,
    Lightning,
    Chaos,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Weak {
    /// Ohne Schadensskill gibt es keine Schadensratschläge.
    NoDamageSkill,
    Resist {
        element: Element,
        value: f64,
    },
    /// Größter überlebter Treffer dieser Art und was von den anderen Arten üblich ist.
    Hit {
        hit: HitKind,
        survives: f64,
        usual: f64,
    },
    Spirit {
        free: f64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    Passive {
        name: String,
        points: u32,
    },
    GemLevel {
        gem: String,
        level: u32,
    },
    GemQuality {
        gem: String,
    },
    AddSupport {
        name: String,
    },
    /// Salbung fürs Amulett, die eine vorhandene ersetzt.
    Anoint {
        name: String,
    },
    Rune {
        name: String,
        slot: String,
        replaced: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Step {
    pub action: Action,
    /// Was er tut, im englischen Wortlaut des Spiels.
    pub does: Vec<String>,
    pub change: Change,
    /// Nutzen nach Ziel und Phase, bei passiven Fertigkeiten je Punkt.
    pub value: f64,
}

/// Ein möglicher Schritt, noch ohne Wertung.
#[derive(Debug, Clone, PartialEq)]
struct Idea {
    action: Action,
    /// Was er tut, im englischen Wortlaut des Spiels. Path of Building rechnet gegen einen Boss
    /// und kennt nicht jeden Nachteil, darum gehört das zum Rat dazu.
    does: Vec<String>,
    change: Change,
}

/// Alles einmal durchgerechnet. Ziel und Phase ordnen danach nur noch neu.
#[derive(Debug, Clone, Default)]
pub struct Ideas {
    defence: Defence,
    has_damage: bool,
    options: Vec<Idea>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Advice {
    /// Das Schlimmste zuerst.
    pub weak: Vec<Weak>,
    /// Der beste Schritt zuerst.
    pub steps: Vec<Step>,
}

/// Ein Stück der Suche, damit mehrere Rechenkerne sie sich teilen können.
#[derive(Debug, Clone, Copy)]
enum Job {
    Passives(Part),
    Gems(Part),
    Anoints(Part),
    Runes(Part),
}

fn split(of: u32, job: fn(Part) -> Job) -> impl Iterator<Item = Job> {
    (0..of).map(move |index| job(Part { index, of }))
}

impl Job {
    /// Path of Building nennt die Funde in zufälliger Folge. Bei Gleichstand entscheidet sie,
    /// was geraten wird, darum wird hier sortiert.
    fn run(self, engine: &Engine, main: usize, base: &Stats) -> Result<Vec<Idea>, CheckError> {
        Ok(match self {
            Self::Passives(part) => {
                let mut found = engine.nodes(PATH, PATH, part).map_err(pob)?;
                found.paths.sort_by_key(|n| n.id);
                passives(&found.paths, base)
            }
            Self::Gems(part) => {
                let mut found = engine.supports(main, part).map_err(pob)?;
                found
                    .candidates
                    .sort_by(|a, b| a.name.cmp(&b.name).then(b.stats.dps.total_cmp(&a.stats.dps)));
                gems(&found)
            }
            // Beides nur Zugabe: ohne sie bleiben die übrigen Ratschläge brauchbar.
            Self::Anoints(part) => extra(engine.anoints(part).map(|mut a| {
                a.nodes.sort_by_key(|n| n.id);
                anoints(&a)
            })),
            Self::Runes(part) => extra(engine.runes(part).map(|mut r| {
                for option in &mut r.options {
                    in_order(&mut option.lines);
                }
                r.options
                    .sort_by(|a, b| (&a.slot, &a.name, &a.replaced).cmp(&(&b.slot, &b.name, &b.replaced)));
                runes(&r)
            })),
        })
    }
}

impl Character {
    pub fn ideas(&mut self) -> Result<Ideas, CheckError> {
        let defence = self.engine.defence().map_err(pob)?;
        let mut jobs: Vec<Job> = split(8, Job::Passives).collect();
        if self.build.level >= ANOINT_LEVEL {
            jobs.extend(split(6, Job::Anoints));
        }
        jobs.extend(split(4, Job::Runes));
        if self.has_damage {
            jobs.extend(split(3, Job::Gems));
        }
        let (main, base) = (self.main.0, defence.stats);
        let pending = self.helpers.submit(jobs.into_iter().map(|job| {
            move |engine: &mut Engine| {
                // Ein Helfer kennt nur den gespeicherten Hauptskill.
                if engine.main_group().map_err(pob)? != main {
                    engine.choose(Some(main)).map_err(pob)?;
                }
                job.run(engine, main, &base)
            }
        }));
        let found = self.helpers.finish(&mut self.engine, pending)?;
        self.engine.collect();
        let found = found.into_iter().collect::<Result<Vec<_>, _>>()?;
        Ok(Ideas {
            defence,
            has_damage: self.has_damage,
            options: found.into_iter().flatten().collect(),
        })
    }
}

impl Ideas {
    pub fn advice(&self, rules: Rules) -> Advice {
        let steps = self.options.iter().map(|i| Step {
            value: i.change.score(rules.goal, rules.phase) / f64::from(i.action.points()),
            change: i.change,
            action: i.action.clone(),
            does: i.does.clone(),
        });
        Advice {
            weak: weak(&self.defence, self.has_damage, rules.phase),
            steps: best(steps.collect()),
        }
    }
}

impl Action {
    fn points(&self) -> u32 {
        match self {
            Self::Passive { points, .. } => (*points).max(1),
            _ => 1,
        }
    }
}

fn weak(d: &Defence, has_damage: bool, phase: Phase) -> Vec<Weak> {
    let s = &d.stats;
    let mut out: Vec<(f64, Weak)> = Vec::new();
    if !has_damage {
        out.push((f64::MAX, Weak::NoDamageSkill));
    }
    // Chaosschaden ist seltener, und in den Akten kaum ein Thema.
    let chaos = match phase {
        Phase::Campaign => 0.1,
        Phase::Maps => 0.4,
    };
    for (element, value, weight) in [
        (Element::Fire, s.fire, 1.0),
        (Element::Cold, s.cold, 1.0),
        (Element::Lightning, s.lightning, 1.0),
        (Element::Chaos, s.chaos, chaos),
    ] {
        let gap = (RESIST_CAP - value) * weight;
        if gap >= 5.0 {
            out.push((gap, Weak::Resist { element, value }));
        }
    }
    let mut sorted = d.max_hit;
    sorted.sort_by(f64::total_cmp);
    let usual = sorted[2];
    let kinds = [
        HitKind::Physical,
        HitKind::Fire,
        HitKind::Cold,
        HitKind::Lightning,
        HitKind::Chaos,
    ];
    for (hit, survives) in kinds.into_iter().zip(d.max_hit) {
        // Eine offene Resistenz erklärt den schwachen Treffer schon.
        let explained = out.iter().any(|(_, w)| match w {
            Weak::Resist { element, .. } => same(*element, hit),
            _ => false,
        });
        if usual > 0.0 && survives < usual * WEAK_HIT && !explained {
            out.push(((1.0 - survives / usual) * 60.0, Weak::Hit { hit, survives, usual }));
        }
    }
    if d.spirit_unreserved >= SPARE_SPIRIT {
        out.push((
            10.0,
            Weak::Spirit {
                free: d.spirit_unreserved,
            },
        ));
    }
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    out.into_iter().take(MOST).map(|(_, w)| w).collect()
}

fn same(element: Element, hit: HitKind) -> bool {
    matches!(
        (element, hit),
        (Element::Fire, HitKind::Fire)
            | (Element::Cold, HitKind::Cold)
            | (Element::Lightning, HitKind::Lightning)
            | (Element::Chaos, HitKind::Chaos)
    )
}

fn passives(paths: &[NodeGain], base: &Stats) -> Vec<Idea> {
    paths
        .iter()
        // Juwelenplätze sind leer wertlos, und kleine Knoten haben keine merkbaren Namen.
        .filter(|n| matches!(n.kind.as_str(), "Notable" | "Keystone") && works(&n.lines, &n.stats) && !risky(&n.lines))
        .map(|n| Idea {
            action: Action::Passive {
                name: n.name.clone(),
                points: n.dist,
            },
            does: n.lines.clone(),
            change: Change::between(base, &n.stats),
        })
        .collect()
}

/// Auch die Zeilen einer Rune kommen in zufälliger Folge. Was nur Schamanen nützt („Bonded“), steht hinten.
fn in_order(lines: &mut [String]) {
    lines.sort_by(|a, b| (a.starts_with("Bonded:"), a).cmp(&(b.starts_with("Bonded:"), b)));
}

fn extra(found: Result<Vec<Idea>, valtrix_pobcalc::Error>) -> Vec<Idea> {
    found
        .inspect_err(|e| tracing::warn!("Ratschläge: {e}"))
        .unwrap_or_default()
}

/// Ohne Mana, etwa mit Blutmagie, gilt man im Spiel als bei wenig Mana. Path of Building rechnet
/// Boni „nicht bei wenig Mana“ trotzdem ein.
fn works(lines: &[String], after: &Stats) -> bool {
    after.mana >= 1.0 || !lines.iter().any(|l| l.contains("not on Low Mana"))
}

/// Nimmt Fläschchen und Regeneration weg, wie Vaal-Pakt. Den Schaden rechnet Path of Building vor,
/// den Preis nicht: ohne Umbau stirbt man damit, darum ist das kein nächster Schritt.
fn risky(lines: &[String]) -> bool {
    lines.iter().any(|l| l.contains("Cannot Recover Life"))
}

/// Nach dem Tausch muss alles Getragene noch passen.
fn wearable(before: &Stats, after: &Stats) -> bool {
    lacking(after).iter().zip(lacking(before)).all(|(new, old)| *new <= old)
}

fn anoints(a: &Anoints) -> Vec<Idea> {
    if !a.amulet {
        return Vec::new();
    }
    a.nodes
        .iter()
        .filter(|n| works(&n.lines, &n.stats))
        // Verglichen mit heute: die jetzige Salbung geht dabei verloren.
        .map(|n| Idea {
            action: Action::Anoint { name: n.name.clone() },
            does: n.lines.clone(),
            change: Change::between(&a.with_current, &n.stats),
        })
        .collect()
}

fn runes(r: &Runes) -> Vec<Idea> {
    r.options
        .iter()
        .filter(|o| wearable(&r.base, &o.stats))
        .map(|o| Idea {
            action: Action::Rune {
                name: o.name.clone(),
                slot: o.slot.clone(),
                replaced: o.replaced.clone(),
            },
            does: o.lines.clone(),
            change: Change::between(&r.base, &o.stats),
        })
        .collect()
}

fn gems(rank: &SupportRank) -> Vec<Idea> {
    // Path of Building rechnet hier nur den Schaden, die übrigen Werte sind leer.
    let change = |s: &Stats| {
        let with = Stats {
            dps: s.dps,
            full_dps: s.full_dps,
            ..rank.base
        };
        Change::between(&rank.base, &with)
    };
    let mut out = Vec::new();
    if rank.supports < SOCKETS {
        // Abstammungsgemmen sind selten und teuer, das ist kein nächster Schritt.
        for c in rank.candidates.iter().filter(|c| !c.lineage) {
            out.push(Idea {
                action: Action::AddSupport { name: c.name.clone() },
                does: c.lines.clone(),
                change: change(&c.stats),
            });
        }
    }
    if let Some(GemUp {
        name,
        level,
        level_up,
        quality_max,
        ..
    }) = &rank.gem
    {
        if let Some(s) = level_up {
            let action = Action::GemLevel {
                gem: name.clone(),
                level: level + 1,
            };
            out.push(Idea {
                action,
                does: Vec::new(),
                change: change(s),
            });
        }
        if let Some(s) = quality_max {
            out.push(Idea {
                action: Action::GemQuality { gem: name.clone() },
                does: Vec::new(),
                change: change(s),
            });
        }
    }
    out
}

/// Von jeder Sorte nur der beste Schritt: drei Passive nebeneinander helfen niemandem.
fn best(mut steps: Vec<Step>) -> Vec<Step> {
    steps.retain(|s| s.value >= MIN_SCORE);
    steps.sort_by(|a, b| b.value.total_cmp(&a.value));
    let mut kinds = Vec::new();
    steps.retain(|s| {
        let kind = std::mem::discriminant(&s.action);
        let new = !kinds.contains(&kind);
        kinds.push(kind);
        new
    });
    steps.truncate(MOST);
    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defence() -> Defence {
        Defence {
            stats: Stats {
                fire: 75.0,
                cold: 75.0,
                lightning: 75.0,
                chaos: 75.0,
                ..Stats::default()
            },
            max_hit: [5000.0; 5],
            ..Defence::default()
        }
    }

    #[test]
    fn a_solid_character_has_no_weak_spots() {
        assert_eq!(weak(&defence(), true, Phase::Maps), []);
    }

    #[test]
    fn the_worst_gap_comes_first_and_chaos_counts_less() {
        let mut d = defence();
        d.stats.fire = 40.0;
        d.stats.chaos = 0.0;
        let w = weak(&d, true, Phase::Maps);
        let elements: Vec<_> = w
            .iter()
            .map(|w| match w {
                Weak::Resist { element, .. } => *element,
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(elements, [Element::Fire, Element::Chaos]);
    }

    #[test]
    fn lines_of_a_rune_always_stand_in_the_same_order() {
        let sorted = [
            "+12 to Intelligence",
            "+5 to Spirit",
            "Bonded: +50 to maximum Energy Shield",
        ]
        .map(String::from);
        for order in [[0, 1, 2], [2, 1, 0], [1, 2, 0]] {
            let mut lines = order.map(|i: usize| sorted[i].clone());
            in_order(&mut lines);
            assert_eq!(lines, sorted);
        }
    }

    #[test]
    fn losing_flasks_and_regeneration_is_no_next_step() {
        let node = |line: &str| NodeGain {
            name: "X".into(),
            kind: "Keystone".into(),
            lines: vec![line.into()],
            ..NodeGain::default()
        };
        let found = [
            node("Cannot Recover Life other than from Leech"),
            node("+10 to Strength"),
        ];
        assert_eq!(passives(&found, &Stats::default()).len(), 1);
    }

    #[test]
    fn a_weak_hit_is_named_only_when_no_resistance_explains_it() {
        let mut d = defence();
        d.max_hit = [2000.0, 1500.0, 5000.0, 5000.0, 5000.0];
        d.stats.fire = 20.0;
        let w = weak(&d, true, Phase::Maps);
        assert_eq!(w.len(), 2);
        assert!(
            matches!(
                w[1],
                Weak::Hit {
                    hit: HitKind::Physical,
                    ..
                }
            ),
            "{w:?}"
        );
    }

    #[test]
    fn full_sockets_and_lineage_gems_are_no_advice() {
        let stats = |dps| Stats {
            dps,
            ehp: 0.0,
            ..Stats::default()
        };
        let gem = |name: &str, lineage| valtrix_pobcalc::SupportGain {
            name: name.into(),
            lineage,
            lines: Vec::new(),
            stats: stats(120.0),
        };
        let mut rank = SupportRank {
            base: Stats {
                ehp: 5000.0,
                ..stats(100.0)
            },
            supports: 4,
            candidates: vec![gem("A", false), gem("B", true)],
            ..SupportRank::default()
        };
        let out = gems(&rank);
        assert_eq!(out.len(), 1);
        assert!((out[0].change.damage_pct - 20.0).abs() < 1e-9);
        assert_eq!(out[0].change.survival_pct, 0.0);
        rank.supports = SOCKETS;
        assert!(gems(&rank).is_empty());
    }

    #[test]
    fn each_kind_of_step_appears_once() {
        let s = |action, value| Step {
            action,
            does: Vec::new(),
            value,
            change: Change::between(&Stats::default(), &Stats::default()),
        };
        let p = |name: &str| Action::Passive {
            name: name.into(),
            points: 1,
        };
        let out = best(vec![
            s(p("A"), 1.0),
            s(p("B"), 3.0),
            s(Action::GemQuality { gem: "G".into() }, 2.0),
            s(Action::AddSupport { name: "X".into() }, 0.1),
        ]);
        let values: Vec<f64> = out.iter().map(|s| s.value).collect();
        assert_eq!(values, [3.0, 2.0]);
    }
}
