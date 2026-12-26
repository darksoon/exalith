//! Eine Guide-Datei neben dem eigenen Build: was kommt als Nächstes?
//!
//! `.build` ist GGGs eigenes Format für den Build-Planer im Spiel, viele Guide-Seiten bieten es zum
//! Herunterladen an. Darin stehen Passive, Gemmen und Hinweise je Platz, aber keine Itemwerte.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use valtrix_build::data::{GemInfo, Node, NodeKind, gems, passive_tree};
use valtrix_build::pob::parse_xml;

use crate::build::{Build, BuildError};

/// Größer ist kein Guide. Die Datei kommt aus dem Netz.
const MOST_BYTES: usize = 2 << 20;
/// Danach vergleicht man ohnehin neu.
const MOST_GOALS: usize = 6;
const NOTE_CHARS: usize = 240;
const MOST_NOTES: usize = 12;
/// So viele Etappen hat kein Guide.
const MOST_STAGES: usize = 40;
const TOP_LEVEL: u32 = 100;

/// Von dieser bis zu dieser Stufe, beide eingeschlossen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub from: u32,
    pub to: u32,
}

#[derive(Debug, Clone, PartialEq)]
struct Skill {
    name: String,
    supports: Vec<(String, Span)>,
    span: Span,
}

#[derive(Debug, Clone, PartialEq)]
struct Gear {
    /// Platz, wie das Spiel ihn nennt.
    slot: String,
    unique: String,
    notes: Vec<String>,
    span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Guide {
    pub name: String,
    pub author: String,
    /// Name der Aszendenz, sonst leer.
    pub ascendancy: String,
    class_id: u32,
    ascendancy_id: u32,
    points: Vec<(u32, Span)>,
    skills: Vec<Skill>,
    gear: Vec<Gear>,
    /// Passive, die es im heutigen Baum nicht gibt.
    pub unknown: usize,
}

/// Der nächste wichtige Knoten und wie viele Punkte er vom eigenen Baum aus kostet.
#[derive(Debug, Clone, PartialEq)]
pub struct Goal {
    /// Leer: die restlichen kleinen Punkte, an denen kein großer Knoten mehr hängt.
    pub name: String,
    pub points: usize,
    pub from: u32,
    pub ascendancy: bool,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SkillGap {
    pub name: String,
    /// Die Gemme selbst fehlt, nicht nur Unterstützungen.
    pub missing: bool,
    pub supports: Vec<String>,
    pub from: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GearGap {
    pub slot: String,
    pub unique: String,
    /// Freier Text des Autors, oft Basis und Mod-Zeilen in Englisch.
    pub notes: Vec<String>,
    pub from: u32,
}

/// Der Abstand zwischen eigenem Build und Guide.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Ahead {
    pub level: u32,
    pub same_class: bool,
    pub have: usize,
    pub of: usize,
    pub goals: Vec<Goal>,
    /// Gesetzte Punkte, die der Guide nicht hat, und die wichtigen davon beim Namen.
    pub refund: usize,
    pub refund_names: Vec<String>,
    pub skills: Vec<SkillGap>,
    pub gear: Vec<GearGap>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Raw {
    name: String,
    author: Option<String>,
    ascendancy: Option<String>,
    passives: Vec<Value>,
    skills: Vec<Value>,
    inventory_slots: Vec<Value>,
}

/// Ein Eintrag ist nur eine Kennung oder ein Objekt mit `id`.
fn id(v: &Value) -> Option<&str> {
    v.as_str().or_else(|| v.get("id")?.as_str())
}

fn span(v: &Value) -> Span {
    let level = |v: &Value| v.as_u64().and_then(|n| u32::try_from(n).ok()).map(|n| n.min(TOP_LEVEL));
    let raw = v.get("level_interval");
    let (from, to) = match raw {
        Some(Value::Array(a)) => (a.first().and_then(level), a.get(1).and_then(level)),
        Some(one) => (level(one), None),
        None => (None, None),
    };
    Span {
        from: from.unwrap_or(0),
        to: to.unwrap_or(TOP_LEVEL),
    }
}

/// Das Spiel schreibt `<bold>{Text}`: übrig bleibt der Text. Ein einzelnes `<` ist keine Auszeichnung.
fn without_tags(s: &str) -> String {
    let tag = |c: char| c.is_ascii_alphanumeric() || "(),:_- #".contains(c);
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        let after = &rest[c.len_utf8()..];
        let end = after.find('>').filter(|end| {
            let name = &after[..*end];
            c == '<' && name.starts_with(|c: char| c.is_ascii_alphabetic()) && name.chars().all(tag)
        });
        rest = end.map_or(after, |end| &after[end + 1..]);
        if end.is_none() && !matches!(c, '{' | '}') {
            out.push(c);
        }
    }
    out
}

fn plain(s: &str) -> String {
    let text = without_tags(s);
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match text.char_indices().nth(NOTE_CHARS) {
        Some((end, _)) => format!("{} …", text[..end].trim_end()),
        None => text,
    }
}

fn text_of(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).map(plain).unwrap_or_default()
}

/// Zeile für Zeile, ohne die Nummern davor (`1. +40 to maximum Life`).
fn notes_of(v: &Value) -> Vec<String> {
    let text = v.get("additional_text").and_then(Value::as_str).unwrap_or_default();
    let unnumbered = |l: &str| match l.trim().split_once(". ") {
        Some((n, rest)) if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) => plain(rest),
        _ => plain(l),
    };
    let lines = text.lines().map(unnumbered).filter(|l| !l.is_empty());
    lines.take(MOST_NOTES).collect()
}

fn gem_name(id: &str) -> Option<String> {
    gems().find(id, "", "").map(|g| g.name.clone())
}

/// Die Ausrüstungsplätze des Spiels: `BodyArmour1`, `Weapon2`, `Ring3`. Die Eins sagt nichts.
fn slot(id: &str) -> Option<&str> {
    let name = id.trim_end_matches(|c: char| c.is_ascii_digit());
    let known = [
        "Weapon",
        "Offhand",
        "Helm",
        "BodyArmour",
        "Gloves",
        "Boots",
        "Amulet",
        "Belt",
        "Ring",
        "Flask",
        "Charm",
    ];
    known.contains(&name).then(|| id.strip_suffix('1').unwrap_or(id))
}

pub fn read(text: &str) -> Result<Guide, BuildError> {
    if text.len() > MOST_BYTES {
        return Err(BuildError::NotABuild);
    }
    let raw: Raw = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| BuildError::NotABuild)?;
    let tree = passive_tree();
    let ascendancy = raw.ascendancy.as_deref().and_then(|a| tree.find_ascendancy(a));
    let mut unknown = 0;
    let mut points = Vec::new();
    for p in &raw.passives {
        match id(p).and_then(|id| tree.by_string_id(id)) {
            Some(node) => points.push((node, span(p))),
            None => unknown += 1,
        }
    }
    let skills: Vec<Skill> = raw
        .skills
        .iter()
        .filter_map(|s| {
            let supports = s.get("support_skills").and_then(Value::as_array);
            Some(Skill {
                name: gem_name(id(s)?)?,
                span: span(s),
                supports: supports
                    .into_iter()
                    .flatten()
                    .filter_map(|x| Some((gem_name(id(x)?)?, span(x))))
                    .collect(),
            })
        })
        .collect();
    let gear: Vec<Gear> = raw
        .inventory_slots
        .iter()
        .filter_map(|s| {
            let made = Gear {
                slot: slot(s.get("inventory_id")?.as_str()?)?.to_owned(),
                unique: text_of(s, "unique_name"),
                notes: notes_of(s),
                span: span(s),
            };
            (!made.unique.is_empty() || !made.notes.is_empty()).then_some(made)
        })
        .collect();
    if points.is_empty() && skills.is_empty() && gear.is_empty() {
        return Err(BuildError::NotABuild);
    }
    Ok(Guide {
        name: plain(&raw.name),
        author: plain(&raw.author.unwrap_or_default()),
        ascendancy: ascendancy.map(|(_, a, _)| a.name.clone()).unwrap_or_default(),
        class_id: ascendancy.map_or(0, |(c, _, _)| c.id),
        ascendancy_id: ascendancy.map_or(0, |(_, _, id)| id),
        points,
        skills,
        gear,
        unknown,
    })
}

/// Die Etappen eines Guides, wie sie der Spieler ausgewählt hat: eine oder mehrere `.build`-Dateien,
/// auch als ZIP. Bleibt als Text erhalten, damit das Spiel genau die Dateien des Autors bekommt.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stages {
    texts: Vec<String>,
    /// Vom Spieler gewählte Etappe, sonst entscheidet die Stufe.
    pub chosen: Option<usize>,
}

/// Ungefähr so viele Punkte im Baum hat man auf dieser Stufe, Quest-Belohnungen mitgezählt.
fn points_at(level: u32) -> usize {
    let level = level.max(1);
    (level - 1 + 24 * level.min(64) / 64) as usize
}

impl Stages {
    pub fn read(files: &[Vec<u8>]) -> Result<Self, BuildError> {
        let mut texts = Vec::new();
        for file in files.iter().take(MOST_STAGES) {
            if texts.len() >= MOST_STAGES {
                break;
            }
            if file.starts_with(b"PK") {
                texts.extend(crate::zip::files(file, ".build", MOST_STAGES, MOST_BYTES));
            } else {
                texts.push(file.clone());
            }
        }
        let texts: Vec<String> = texts
            .into_iter()
            .filter_map(|t| String::from_utf8(t).ok())
            .filter(|t| read(t).is_ok())
            .take(MOST_STAGES)
            .collect();
        if texts.is_empty() {
            return Err(BuildError::NotABuild);
        }
        Ok(Self { texts, chosen: None })
    }

    pub fn guides(&self) -> Vec<Guide> {
        self.texts.iter().filter_map(|t| read(t).ok()).collect()
    }

    /// Die gewählte Etappe, sonst die kleinste, deren Baum man auf dieser Stufe noch nicht füllen kann.
    pub fn at(&self, guides: &[Guide], level: u32) -> usize {
        let last = guides.len().saturating_sub(1);
        // Manche Guides nennen einen Knoten mehrmals, für verschiedene Stufen.
        let size = |g: &Guide| {
            let main = g.points.iter().map(|(n, _)| *n).filter(|n| costs(*n) && !ascends(*n));
            main.collect::<HashSet<u32>>().len()
        };
        let by_level = || {
            // Nach Größe, nicht nach Reihenfolge der Dateien: die ist beim Auswählen oft Zufall.
            let sizes = || guides.iter().map(size).enumerate();
            let next = sizes().filter(|(_, n)| *n > points_at(level)).min_by_key(|(_, n)| *n);
            let biggest = || sizes().max_by_key(|(_, n)| *n);
            next.or_else(biggest).map_or(last, |(i, _)| i)
        };
        self.chosen.filter(|c| *c <= last).unwrap_or_else(by_level)
    }

    /// Legt alle Etappen in den Ordner des Spiels.
    pub fn install(&self, dir: &Path) -> std::io::Result<usize> {
        let stages: Vec<(Guide, &String)> = self.texts.iter().filter_map(|t| Some((read(t).ok()?, t))).collect();
        for (i, (guide, text)) in stages.iter().enumerate() {
            // Mit Nummer: gekürzte Namen können gleich sein, und im Ordner stimmt die Reihenfolge.
            let number = (stages.len() > 1).then_some(i + 1);
            install(guide, number, text, dir)?;
        }
        Ok(stages.len())
    }
}

/// Kurze Namen für die Auswahl: der gemeinsame Titel (`Akt 1 - Hexe`, `Akt 2 - Hexe`) fällt weg.
pub fn short_names(guides: &[Guide]) -> Vec<String> {
    const SAME: usize = 8;
    let names: Vec<&str> = guides.iter().map(|g| g.name.as_str()).collect();
    let first = names.first().copied().unwrap_or_default();
    let starts: Vec<usize> = first.char_indices().map(|(i, _)| i).collect();
    let shared = starts
        .windows(SAME + 1)
        .map(|w| &first[w[0]..w[SAME]])
        .find(|part| names.iter().all(|n| n.contains(part)));
    let cut = |name: &str| {
        let short = shared.and_then(|part| name.split(part).next()).unwrap_or(name);
        let short = short.trim_end_matches(|c: char| !c.is_alphanumeric()).trim();
        if short.is_empty() { name } else { short }.to_owned()
    };
    if names.len() < 2 {
        return names.into_iter().map(str::to_owned).collect();
    }
    names.into_iter().map(cut).collect()
}

fn ascends(node: u32) -> bool {
    passive_tree().node(node).is_some_and(|n| n.ascendancy > 0)
}

fn neighbours() -> &'static HashMap<u32, Vec<u32>> {
    static NEAR: OnceLock<HashMap<u32, Vec<u32>>> = OnceLock::new();
    NEAR.get_or_init(|| {
        let mut near: HashMap<u32, Vec<u32>> = HashMap::new();
        for e in &passive_tree().edges {
            near.entry(e.a).or_default().push(e.b);
            near.entry(e.b).or_default().push(e.a);
        }
        near
    })
}

fn is_start(kind: NodeKind) -> bool {
    matches!(kind, NodeKind::ClassStart | NodeKind::AscendancyStart)
}

/// Knoten, die Punkte kosten. Quest-Belohnungen hängen an nichts.
fn costs(node: u32) -> bool {
    neighbours().contains_key(&node) && passive_tree().node(node).is_some_and(|n| !is_start(n.kind))
}

/// Der kürzeste Weg von den eigenen Punkten zu einem Ziel, nur über erlaubte Knoten.
fn way(own: &HashSet<u32>, allowed: &HashSet<u32>, wanted: impl Fn(u32) -> bool) -> Option<Vec<u32>> {
    let mut from: HashMap<u32, u32> = HashMap::new();
    let mut starts: Vec<u32> = own.iter().copied().collect();
    // Bei gleich langen Wegen soll jedes Mal derselbe herauskommen.
    starts.sort_unstable();
    let mut queue: VecDeque<u32> = starts.into();
    while let Some(at) = queue.pop_front() {
        for &next in neighbours().get(&at).into_iter().flatten() {
            if own.contains(&next) || !allowed.contains(&next) || from.contains_key(&next) {
                continue;
            }
            from.insert(next, at);
            if wanted(next) {
                let mut path = vec![next];
                while let Some(&before) = from.get(&path[path.len() - 1]).filter(|n| !own.contains(n)) {
                    path.push(before);
                }
                return Some(path);
            }
            queue.push_back(next);
        }
    }
    None
}

fn needed(gem: Option<&GemInfo>, span: Span) -> u32 {
    let level = gem.and_then(|g| gems().level_req(g, 1)).unwrap_or(0);
    level.max(span.from)
}

impl Guide {
    /// `level`: die eigene Stufe, falls sie höher ist als im geladenen Build.
    pub fn ahead(&self, mine: &Build, level: u32) -> Result<Ahead, BuildError> {
        let me = parse_xml(&mine.xml)?;
        let level = level.max(mine.level).max(1);
        let spec = me.tree.clone().unwrap_or_default();
        let mut out = Ahead {
            level,
            same_class: self.class_id == 0 || self.class_id == spec.class_id,
            ..Ahead::default()
        };
        if out.same_class {
            let own: HashSet<u32> = spec.nodes.iter().copied().collect();
            self.tree(own, spec.ascendancy_id, &mut out);
        }

        let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
        for skill in self.skills.iter().filter(|s| s.span.to >= level) {
            let groups = me.skills.iter().filter(|g| {
                let gems = g.gems.iter();
                gems.clone().any(|m| !m.support && same(&m.name, &skill.name))
            });
            let linked: Vec<&str> = groups
                .clone()
                .flat_map(|g| g.gems.iter().map(|m| m.name.as_str()))
                .collect();
            // Vom Item gewährte Skills stehen nicht in jedem Build bei den Gemmen.
            let granted = me
                .equipment
                .iter()
                .flat_map(|i| &i.mods)
                .any(|(_, line)| line.contains("Grants Skill") && line.ends_with(skill.name.as_str()));
            let missing = groups.count() == 0 && !granted;
            let supports: Vec<String> = skill
                .supports
                .iter()
                .filter(|(name, span)| {
                    span.from <= level.max(skill.span.from) && span.to >= level && !linked.iter().any(|l| same(l, name))
                })
                .map(|(name, _)| name.clone())
                .collect();
            let known = out.skills.iter().any(|s| s.name == skill.name);
            if (missing || !supports.is_empty()) && !known {
                out.skills.push(SkillGap {
                    from: needed(gems().find("", "", &skill.name), skill.span),
                    name: skill.name.clone(),
                    missing,
                    supports,
                });
            }
        }
        out.skills.sort_by_key(|s| s.from.max(level));

        out.gear = self
            .gear
            .iter()
            .filter(|g| g.span.to >= level)
            .filter(|g| {
                let mut worn = me.equipment.iter().chain(&me.flasks);
                g.unique.is_empty() || !worn.any(|i| same(&i.name, &g.unique))
            })
            .map(|g| GearGap {
                slot: g.slot.clone(),
                unique: g.unique.clone(),
                notes: g.notes.clone(),
                from: g.span.from,
            })
            .collect();
        out.gear.sort_by_key(|g| g.from.max(level));
        Ok(out)
    }

    fn first(&self, wanted: &HashMap<u32, Span>) -> Option<u32> {
        let tree = passive_tree();
        let start = start(&tree.class(self.class_id)?.name)?;
        let far = |n: &Node| (n.x - start.x).hypot(n.y - start.y);
        wanted
            .keys()
            .filter_map(|n| tree.node(*n))
            .filter(|n| n.ascendancy == 0)
            .min_by(|a, b| far(a).total_cmp(&far(b)).then(a.id.cmp(&b.id)))
            .map(|n| n.id)
    }

    fn tree(&self, mut own: HashSet<u32>, ascendancy_id: u32, out: &mut Ahead) {
        let tree = passive_tree();
        let level = out.level;
        let wanted: HashMap<u32, Span> = self
            .points
            .iter()
            .copied()
            .filter(|(node, span)| span.to >= level && costs(*node))
            .collect();
        out.of = wanted.len();
        out.have = wanted.keys().filter(|n| own.contains(n)).count();

        let mut extra: Vec<u32> = own
            .iter()
            .copied()
            .filter(|n| costs(*n) && !wanted.contains_key(n))
            .collect();
        extra.sort_unstable();
        out.refund = extra.len();
        out.refund_names = extra
            .iter()
            .filter_map(|n| tree.node(*n))
            .filter(|n| matches!(n.kind, NodeKind::Notable | NodeKind::Keystone))
            .map(|n| tree.name(n).to_owned())
            .collect();

        // Die Aszendenz des Guides, solange man noch keine andere gewählt hat.
        if ascendancy_id == 0 || ascendancy_id == self.ascendancy_id {
            own.extend(
                tree.nodes
                    .iter()
                    .filter(|n| n.kind == NodeKind::AscendancyStart)
                    .filter(|n| tree.ascendancy_name(n).is_some_and(|a| a == self.ascendancy))
                    .map(|n| n.id),
            );
        }
        // Von den eigenen Punkten führt noch nichts in den Guide: es beginnt mit dem Knoten, der dem
        // Start am nächsten liegt. Der Start selbst hat im Baum keine Verbindungen.
        let started = own
            .iter()
            .filter(|n| tree.node(**n).is_some_and(|n| n.ascendancy == 0))
            .any(|n| {
                let near = neighbours().get(n).into_iter().flatten();
                near.chain([n]).any(|n| wanted.contains_key(n))
            });
        let mut first = if started { None } else { self.first(&wanted) };
        own.extend(first);

        // Erst alles, was heute dran ist, dann die späteren Abschnitte des Guides.
        let mut stages: Vec<u32> = wanted.values().map(|s| s.from.max(level)).collect();
        stages.sort_unstable();
        stages.dedup();
        for stage in stages {
            let allowed: HashSet<u32> = wanted
                .iter()
                .filter(|(_, s)| s.from <= stage)
                .map(|(n, _)| *n)
                .collect();
            let big = |n: u32| {
                tree.node(n)
                    .is_some_and(|n| matches!(n.kind, NodeKind::Notable | NodeKind::Keystone | NodeKind::JewelSocket))
            };
            while out.goals.len() < MOST_GOALS {
                let Some(path) = way(&own, &allowed, big) else { break };
                let ascendancy = tree.node(path[0]).is_some_and(|n| n.ascendancy > 0);
                let opening = usize::from(!ascendancy && first.take().is_some());
                if let Some(n) = tree.node(path[0]) {
                    out.goals.push(Goal {
                        name: tree.name(n).to_owned(),
                        points: path.len() + opening,
                        from: if stage > level { stage } else { 0 },
                        ascendancy,
                        lines: tree.stats(n).to_vec(),
                    });
                }
                own.extend(path);
            }
            if out.goals.len() < MOST_GOALS {
                let mut small = usize::from(first.take().is_some());
                while let Some(path) = way(&own, &allowed, |_| true) {
                    small += path.len();
                    own.extend(path);
                }
                if small > 0 {
                    out.goals.push(Goal {
                        name: String::new(),
                        points: small,
                        from: if stage > level { stage } else { 0 },
                        ascendancy: false,
                        lines: Vec::new(),
                    });
                }
            }
        }
    }
}

/// Zwei Klassen teilen sich einen Start, der Knoten trägt nur einen der Namen.
fn start(class: &str) -> Option<&'static Node> {
    let name = match class {
        "Witch" | "Sorceress" => "WITCH",
        "Ranger" | "Huntress" => "RANGER",
        "Duelist" | "Mercenary" => "DUELIST",
        "Shadow" | "Monk" => "SIX",
        "Templar" | "Druid" => "TEMPLAR",
        "Marauder" | "Warrior" => "MARAUDER",
        _ => return None,
    };
    let tree = passive_tree();
    let mut starts = tree.nodes.iter().filter(|n| n.kind == NodeKind::ClassStart);
    starts.find(|n| tree.name(n) == name)
}

const PLANNER: &str = "My Games/Path of Exile 2/BuildPlanner";

/// Der Ordner, aus dem das Spiel Guides liest. Nur, wenn es den Ordner des Spiels schon gibt.
pub fn planner_dir() -> Option<PathBuf> {
    let mut documents: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        documents.extend(crate::files::documents());
    } else {
        // Unter Proton hat jedes Spiel seinen eigenen Windows-Ordner, und Spiele außerhalb von
        // Steam bekommen dort eine zufällige Nummer.
        for library in crate::files::steam_libraries() {
            let prefixes = std::fs::read_dir(library.join("steamapps/compatdata"));
            documents.extend(
                prefixes
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|p| p.path().join("pfx/drive_c/users/steamuser/Documents")),
            );
        }
    }
    documents
        .into_iter()
        .map(|d| d.join(PLANNER))
        .find(|p| p.parent().is_some_and(Path::is_dir))
}

/// Legt die Datei unverändert in den Ordner des Spiels. Eigener Name, damit nichts Fremdes überschrieben wird.
fn install(guide: &Guide, number: Option<usize>, text: &str, dir: &Path) -> std::io::Result<PathBuf> {
    let name: String = guide
        .name
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .take(60)
        .collect();
    let name = name.trim();
    let name = if name.is_empty() { "Guide" } else { name };
    std::fs::create_dir_all(dir)?;
    let number = number.map(|n| format!("{n:02} ")).unwrap_or_default();
    let path = dir.join(format!("Exalith - {number}{name}.build"));
    std::fs::write(&path, text)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn string_id(name: &str) -> String {
        let tree = passive_tree();
        let node = tree.nodes.iter().find(|n| tree.name(n) == name && costs(n.id)).unwrap();
        node.string_id.clone()
    }

    #[test]
    fn a_level_range_may_be_one_number_two_or_nothing() {
        let read = |v: &str| {
            let s = span(&serde_json::from_str(v).unwrap());
            (s.from, s.to)
        };
        assert_eq!(read(r#"{"level_interval":[12,40]}"#), (12, 40));
        assert_eq!(read(r#"{"level_interval":31}"#), (31, 100));
        assert_eq!(read("{}"), (0, 100));
        assert_eq!(read(r#""strength89""#), (0, 100));
    }

    #[test]
    fn other_files_are_no_guides() {
        for text in [
            "",
            "{}",
            "[]",
            "{\"name\":\"x\"}",
            "{\"passives\":[\"gibtsnicht\"]}",
            "<PathOfBuilding2/>",
        ] {
            assert!(read(text).is_err(), "{text}");
        }
        assert!(read(&format!("{{\"name\":\"{}\"}}", "x".repeat(MOST_BYTES))).is_err());
    }

    #[test]
    fn notes_lose_their_markup_and_stay_short() {
        let text = format!(
            r#"{{"name":"<b>{{Mein}} Guide","passives":["{}"],"inventory_slots":[{{"inventory_id":"Ring2","additional_text":"{}"}},{{"inventory_id":"Quatsch"}}]}}"#,
            string_id("Cremation"),
            "ä".repeat(400)
        );
        let g = read(&text).unwrap();
        assert_eq!(g.name, "Mein Guide");
        assert_eq!((g.gear.len(), g.gear[0].slot.as_str()), (1, "Ring2"));
        assert!(g.gear[0].notes[0].chars().count() <= NOTE_CHARS + 2);
    }

    #[test]
    fn every_class_finds_its_start() {
        let tree = passive_tree();
        for class in tree.classes.iter().filter(|c| !c.ascendancies.is_empty()) {
            assert!(start(&class.name).is_some(), "{}", class.name);
        }
    }

    #[test]
    fn a_guide_is_stored_under_a_safe_name() {
        let dir = std::env::temp_dir().join(format!("exalith-guide-{}", std::process::id()));
        let text = format!(
            r#"{{"name":"../../böse: <x>/Hexe","passives":["{}"]}}"#,
            string_id("Cremation")
        );
        let path = install(&read(&text).unwrap(), None, &text, &dir).unwrap();
        assert_eq!(path.parent(), Some(dir.as_path()));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Hexe mit diesen Punkten.
    fn witch(level: u32, nodes: &[u32], ascendancy: u32) -> Build {
        let nodes: Vec<String> = nodes.iter().map(u32::to_string).collect();
        let xml = format!(
            "<PathOfBuilding2><Build level=\"{level}\" className=\"Witch\" ascendClassName=\"None\" mainSocketGroup=\"1\"></Build>\
             <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"><Skill enabled=\"true\" mainActiveSkill=\"1\">\
             <Gem nameSpec=\"Fireball\" skillId=\"FireballPlayer\" gemId=\"Metadata/Items/Gems/SkillGemFireball\" level=\"3\" quality=\"0\" enabled=\"true\"/>\
             </Skill></SkillSet></Skills>\
             <Tree activeSpec=\"1\"><Spec treeVersion=\"1_0\" classId=\"1\" classInternalId=\"1\" ascendClassId=\"{ascendancy}\" nodes=\"{}\"></Spec></Tree></PathOfBuilding2>",
            nodes.join(",")
        );
        crate::build::load(&xml).unwrap()
    }

    /// Der kürzeste Weg von zwei Punkten neben dem Start zu „Cremation“, Ziel zuerst.
    fn path() -> Vec<u32> {
        let tree = passive_tree();
        let all: HashSet<u32> = tree.nodes.iter().filter(|n| n.ascendancy == 0).map(|n| n.id).collect();
        way(&HashSet::from([44871, 56216]), &all, |n| {
            tree.node(n).is_some_and(|n| tree.name(n) == "Cremation")
        })
        .unwrap()
    }

    fn guide(points: &[(u32, u32)], rest: &str) -> Guide {
        let points: Vec<String> = points
            .iter()
            .map(|(n, from)| {
                let id = &passive_tree().node(*n).unwrap().string_id;
                format!(r#"{{"id":"{id}","level_interval":[{from},100]}}"#)
            })
            .collect();
        read(&format!(
            r#"{{"name":"Test","ascendancy":"Witch2","passives":[{}]{rest}}}"#,
            points.join(",")
        ))
        .unwrap()
    }

    #[test]
    fn names_the_next_node_and_its_price() {
        let path = path();
        let points: Vec<(u32, u32)> = path.iter().map(|n| (*n, 0)).chain([(44871, 0), (56216, 0)]).collect();
        let g = guide(&points, "");
        let a = g.ahead(&witch(12, &[44871, 56216], 0), 0).unwrap();
        assert!(a.same_class);
        assert_eq!((a.have, a.of, a.refund), (2, path.len() + 2, 0));
        let last = a.goals.last().unwrap();
        assert_eq!(last.name, "Cremation");
        assert_eq!(a.goals.iter().map(|g| g.points).sum::<usize>(), path.len());

        // Ganz am Anfang zählt auch der erste Punkt am Start mit.
        let fresh = g.ahead(&witch(2, &[], 0), 0).unwrap();
        assert!(fresh.goals.iter().map(|g| g.points).sum::<usize>() > path.len());

        let all: Vec<u32> = points.iter().map(|p| p.0).collect();
        let done = g.ahead(&witch(40, &all, 0), 0).unwrap();
        assert_eq!((done.have, done.goals.len(), done.refund), (done.of, 0, 0));
    }

    #[test]
    fn small_nodes_count_until_the_tree_is_finished() {
        let small: Vec<(u32, u32)> = path()[1..]
            .iter()
            .map(|n| (*n, 0))
            .chain([(44871, 0), (56216, 0)])
            .collect();
        let a = guide(&small, "").ahead(&witch(12, &[44871, 56216], 0), 0).unwrap();
        assert_eq!(a.goals.iter().map(|g| g.points).sum::<usize>(), a.of - a.have);
        assert!(!a.goals.is_empty());
    }

    #[test]
    fn a_tree_that_never_meets_the_guide_starts_over() {
        let path = path();
        let points: Vec<(u32, u32)> = path.iter().take(2).map(|n| (*n, 0)).collect();
        let far = passive_tree().nodes.iter().find(|n| {
            let near = neighbours().get(&n.id).into_iter().flatten();
            n.ascendancy == 0 && costs(n.id) && !near.chain([&n.id]).any(|n| points.iter().any(|p| p.0 == *n))
        });
        let a = guide(&points, "").ahead(&witch(12, &[far.unwrap().id], 0), 0).unwrap();
        assert_eq!((a.have, a.refund), (0, 1));
        assert_eq!(a.goals.iter().map(|g| g.points).sum::<usize>(), 2);
    }

    #[test]
    fn stages_with_the_same_name_all_reach_the_game() {
        let dir = std::env::temp_dir().join(format!("exalith-etappen-{}", std::process::id()));
        let stage = |node: &str| {
            json!({"name": "Hexe", "passives": [string_id(node)]})
                .to_string()
                .into_bytes()
        };
        let s = Stages::read(&[stage("Cremation"), stage("Mystic Attunement")]).unwrap();
        assert_eq!(s.install(&dir).unwrap(), 2);
        for (i, text) in s.texts.iter().enumerate() {
            let path = dir.join(format!("Exalith - 0{} Hexe.build", i + 1));
            assert_eq!(&std::fs::read_to_string(path).unwrap(), text);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn nodes_named_twice_count_once() {
        let twice: Vec<(u32, u32)> = path().iter().flat_map(|n| [(*n, 0), (*n, 40)]).collect();
        let once = twice.len() / 2;
        let level = (1..100).find(|l| points_at(*l) >= once).unwrap();
        let guides = [guide(&twice, ""), guide(&twice, "")];
        assert_eq!(Stages::default().at(&guides, level), 1);
    }

    #[test]
    fn later_parts_of_the_guide_say_when() {
        let points: Vec<(u32, u32)> = path().iter().map(|n| (*n, 30)).chain([(44871, 0)]).collect();
        let g = guide(&points, "");
        let me = witch(12, &[44871, 56216], 0);
        assert_eq!(g.ahead(&me, 0).unwrap().goals.last().unwrap().from, 30);
        assert_eq!(g.ahead(&me, 35).unwrap().goals.last().unwrap().from, 0);
    }

    #[test]
    fn gems_and_uniques_that_are_missing() {
        let rest = r#","skills":[
            {"id":"Metadata/Items/Gems/SkillGemFireball","support_skills":[{"id":"Metadata/Items/Gems/SupportGemIgnitionThree","level_interval":[60,100]},"Metadata/Items/Gems/SupportGemFireMastery"]},
            {"id":"Metadata/Items/Gem/SkillGemBlasphemy"},
            {"id":"Metadata/Items/Gem/SkillGemBlasphemy"},
            {"id":"Metadata/Items/Gems/SkillGemFirebolt","level_interval":[1,8]},
            {"id":"Metadata/Items/Gems/GibtEsNicht"}],
            "inventory_slots":[{"inventory_id":"Amulet1","unique_name":"Fireflower","level_interval":52}]"#;
        let a = guide(&[(44871, 0)], rest)
            .ahead(&witch(12, &[44871, 56216], 0), 0)
            .unwrap();
        assert_eq!(a.refund, 1);
        let names: Vec<_> = a.skills.iter().map(|s| (s.name.as_str(), s.missing)).collect();
        assert_eq!(names, [("Fireball", false), ("Blasphemy", true)]);
        assert_eq!(a.skills[0].supports, ["Fire Mastery"]);
        assert_eq!((a.gear[0].unique.as_str(), a.gear[0].from), ("Fireflower", 52));
    }

    #[test]
    fn another_class_gets_no_tree() {
        let g = guide(&[(44871, 0)], "");
        let monk = witch(12, &[44871], 0);
        let monk = Build {
            xml: monk.xml.replace("classId=\"1\"", "classId=\"10\""),
            ..monk
        };
        let a = g.ahead(&monk, 0).unwrap();
        assert!(!a.same_class && a.goals.is_empty() && a.of == 0);
    }

    #[test]
    fn stages_are_named_and_chosen_by_level() {
        let tree = passive_tree();
        let plain: Vec<&str> = tree
            .nodes
            .iter()
            .filter(|n| costs(n.id) && n.ascendancy == 0)
            .map(|n| n.string_id.as_str())
            .collect();
        let stage = |name: &str, n: usize| {
            json!({"name": format!("{name} - [1.0] Radiant Grief"), "passives": &plain[..n]})
                .to_string()
                .into_bytes()
        };
        let s = Stages::read(&[
            stage("Act 1", 30),
            stage("Act 3 - 6", 80),
            stage("Maps", 120),
            b"kein Guide".to_vec(),
        ])
        .unwrap();
        let guides = s.guides();
        assert_eq!(short_names(&guides), ["Act 1", "Act 3 - 6", "Maps"]);
        assert_eq!([1, 43, 70, 95].map(|l| s.at(&guides, l)), [0, 1, 2, 2]);
        // Die Reihenfolge der Dateien ist egal.
        let mixed = [guides[2].clone(), guides[0].clone(), guides[1].clone()];
        assert_eq!([1, 43, 70, 95].map(|l| s.at(&mixed, l)), [1, 2, 0, 0]);
        let chosen = Stages {
            chosen: Some(0),
            ..s.clone()
        };
        assert_eq!(chosen.at(&guides, 95), 0);
        assert!(Stages::read(&[b"PK kaputt".to_vec()]).is_err());
        assert!(Stages::read(&[]).is_err());
    }

    #[test]
    fn a_lone_angle_bracket_swallows_nothing() {
        assert_eq!(plain("Life < 50% then > swap"), "Life < 50% then > swap");
        assert_eq!(plain("<rgb(255,0,0)>{Rot} <bold>{x <3 y}"), "Rot x <3 y");
    }

    #[test]
    fn notes_are_split_into_lines() {
        let v = json!({"additional_text": "Bastard Sword\n1. 40% increased Physical Damage\n\n2. +30 to <red>{maximum Life}"});
        let want = ["Bastard Sword", "40% increased Physical Damage", "+30 to maximum Life"];
        assert_eq!(notes_of(&v), want);
        assert_eq!(
            [slot("Weapon1"), slot("Ring3"), slot("Quatsch1")],
            [Some("Weapon"), Some("Ring3"), None]
        );
    }
}
