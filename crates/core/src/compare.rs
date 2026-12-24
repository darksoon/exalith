//! Der eigene Build neben einem fremden: was fehlt, und was davon zuerst.
//!
//! Beide Seiten nehmen die Zahlen, die Path of Building im Build gespeichert hat.

use valtrix_build::compare::{Comparison, StatDelta, StatKey, Step};
use valtrix_build::data::passive_tree;
use valtrix_build::pob::parse_xml;

use crate::build::{Build, BuildError};

/// Mehr liest keiner, und nach den ersten Schritten vergleicht man ohnehin neu.
const MOST: usize = 12;
/// Sonst füllen zwanzig Knoten die Liste und die fehlende Gemme steht darunter.
const PER_KIND: usize = 3;
const LINES: usize = 3;

#[derive(Debug, Clone, PartialEq)]
pub struct Todo {
    pub step: Step,
    /// Der Name des Knotens, sonst leer.
    pub node: String,
    /// Was er bringt oder was dem Item fehlt, im englischen Wortlaut des Spiels.
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Compared {
    pub same_class: bool,
    pub numbers: Vec<StatDelta>,
    pub todo: Vec<Todo>,
    /// So viele Schritte stehen nicht in der Liste.
    pub more: usize,
}

pub fn compare(mine: &Build, target: &Build) -> Result<Compared, BuildError> {
    let (mine, target) = (parse_xml(&mine.xml)?, parse_xml(&target.xml)?);
    let c = Comparison::new(&mine, &target);
    // Eine andere Klasse startet woanders im Baum: dessen Knoten kann man nicht übernehmen.
    let same_class = c.tree.same_class;
    let steps: Vec<_> = c
        .steps
        .iter()
        .filter(|s| (same_class || !in_tree(&s.step)) && !on_purpose(&s.step))
        .collect();
    let mut kinds = Vec::new();
    let mut todo = Vec::new();
    for s in &steps {
        let kind = std::mem::discriminant(&s.step);
        if todo.len() == MOST || kinds.iter().filter(|k| **k == kind).count() == PER_KIND {
            continue;
        }
        kinds.push(kind);
        todo.push(detail(&s.step, &c));
    }
    Ok(Compared {
        same_class,
        more: steps.len() - todo.len(),
        numbers: c.stats,
        todo,
    })
}

fn in_tree(step: &Step) -> bool {
    matches!(
        step,
        Step::Ascendancy { .. } | Step::Keystone { .. } | Step::Notable { .. } | Step::Passives { .. }
    )
}

/// Ein Leben hat nur, wer dafür gegen Chaos immun ist.
fn on_purpose(step: &Step) -> bool {
    matches!(step, Step::Stat { key: StatKey::Life, mine, .. } if *mine <= 1.0)
}

fn detail(step: &Step, c: &Comparison) -> Todo {
    let (mut node, mut lines) = (String::new(), Vec::new());
    match step {
        Step::Keystone { node: id, .. } | Step::Notable { node: id, .. } => {
            let tree = passive_tree();
            if let Some(n) = tree.node(*id) {
                tree.name(n).clone_into(&mut node);
                lines = tree.stats(n).iter().take(LINES).cloned().collect();
            }
        }
        Step::Gear { slot, .. } => {
            if let Some(d) = c.gear.iter().find(|d| d.slot == *slot) {
                lines = d.missing.iter().take(LINES).map(|m| m.text.clone()).collect();
            }
        }
        _ => {}
    }
    Todo {
        step: step.clone(),
        node,
        lines,
    }
}
