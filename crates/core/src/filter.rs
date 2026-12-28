//! Ein Lootfilter nach Börsenkursen, passend zum Build. Oben stehen die eigenen Regeln, darunter
//! unverändert NeverSink's Filter: im Spiel gewinnt die erste Regel, die passt.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use valtrix_pricecheck::currency::Currency;

use crate::build::Build;
use crate::files::game_dir;
use crate::rates::{Exchange, RatesError, fetch_hours};
use crate::text::Lang;

const FILE: &str = "Exalith.filter";
/// Daran erkennt Exalith seine eigene Datei wieder.
const MARK: &str = "# EXALITH";
/// So viele Stunden Börse zusammen. Eine allein kennt viele Waren nicht.
const HOURS: u64 = 6;
/// Größer sind Stapel am Boden nicht.
const MOST_STACK: f64 = 50.0;
/// Ab hier gelten Karten. Darunter soll ein neuer Charakter noch sehen, was ihm hilft.
const MAPS: &str = "AreaLevel >= 65";
/// Einzeln oft unter der Grenze, aber damit wird bezahlt.
const MONEY: &str = "Exalted Orb";
/// Die sollen aus allem anderen herausstechen, egal wie der Kurs steht.
const DREAMS: [&str; 2] = ["Divine Orb", "Mirror of Kalandra"];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gear {
    /// Nur, was sich fast immer lohnt.
    #[default]
    Few,
    More,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wish {
    /// Billigere Waren verschwinden, in Exalted.
    pub least: f64,
    pub gear: Gear,
    pub lang: Lang,
}

#[derive(Debug, thiserror::Error)]
pub enum FilterError {
    #[error(transparent)]
    Rates(#[from] RatesError),
    #[error("Ordner des Spiels nicht gefunden")]
    NoGame,
    #[error("schreiben: {0}")]
    Write(#[from] std::io::Error),
}

fn unpack(packed: &[u8]) -> String {
    let mut text = String::new();
    // Liegt im Programm und wird im Test gelesen.
    if let Err(e) = flate2::read::GzDecoder::new(packed).read_to_string(&mut text) {
        tracing::error!("Lootfilter: {e}");
    }
    text
}

static FEW: LazyLock<String> = LazyLock::new(|| unpack(include_bytes!("../data/filter-few.gz")));
static MORE: LazyLock<String> = LazyLock::new(|| unpack(include_bytes!("../data/filter-more.gz")));

/// Alle Namen, die NeverSink nennt. Einen Namen, den das Spiel nicht kennt, lehnt es ab und mit ihm
/// den ganzen Filter. Was hier fehlt, bekommt deshalb keine eigene Regel und fällt nach unten durch.
static KNOWN: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    let bases = MORE.lines().filter(|l| l.contains("BaseType"));
    bases.flat_map(|l| l.split('"').skip(1).step_by(2)).collect()
});

/// Waffenbasis und wie der Filter ihre Klasse nennt.
static WEAPONS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
    let table = include_str!("../data/weapons.tsv");
    table.lines().filter_map(|l| l.split_once('\t')).collect()
});

/// Wie eine Regel aussieht: je wertvoller, desto lauter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
    Dream,
    Jackpot,
    High,
    Good,
    Plain,
    Money,
    Gold,
    Yours,
    Map,
    Hidden,
}

impl Look {
    fn style(self) -> &'static [&'static str] {
        match self {
            Self::Dream => &[
                "SetFontSize 45",
                "SetTextColor 255 255 255 255",
                "SetBorderColor 255 255 255 255",
                "SetBackgroundColor 255 0 144 255",
                "PlayAlertSound 6 300",
                "PlayEffect Pink",
                "MinimapIcon 0 Pink Star",
            ],
            Self::Jackpot => &[
                "SetFontSize 45",
                "SetTextColor 200 0 0 255",
                "SetBorderColor 255 0 0 255",
                "SetBackgroundColor 255 255 255 255",
                "PlayAlertSound 6 300",
                "PlayEffect Red",
                "MinimapIcon 0 Red Star",
            ],
            Self::High => &[
                "SetFontSize 45",
                "SetTextColor 255 255 255 255",
                "SetBorderColor 255 255 255 255",
                "SetBackgroundColor 214 32 20 255",
                "PlayAlertSound 1 300",
                "PlayEffect Orange",
                "MinimapIcon 0 Orange Diamond",
            ],
            Self::Good => &[
                "SetFontSize 45",
                "SetTextColor 0 0 0 255",
                "SetBorderColor 0 0 0 255",
                "SetBackgroundColor 255 128 32 255",
                "PlayAlertSound 2 300",
                "PlayEffect Yellow",
                "MinimapIcon 1 Yellow Circle",
            ],
            Self::Plain => &[
                "SetFontSize 45",
                "SetTextColor 0 0 0 255",
                "SetBorderColor 0 0 0 255",
                "SetBackgroundColor 255 204 92 255",
                "PlayAlertSound 2 220",
                "PlayEffect White",
                "MinimapIcon 1 White Circle",
            ],
            Self::Money => &[
                "SetFontSize 40",
                "SetTextColor 255 204 92 255",
                "SetBorderColor 255 204 92 255",
                "SetBackgroundColor 48 32 8 255",
            ],
            Self::Gold => &[
                "SetFontSize 34",
                "SetTextColor 255 215 90 255",
                "SetBorderColor 120 100 40 255",
                "SetBackgroundColor 20 18 0 255",
            ],
            Self::Yours => &[
                "SetFontSize 45",
                "SetTextColor 0 0 0 255",
                "SetBorderColor 255 255 255 255",
                "SetBackgroundColor 0 210 255 255",
                "PlayAlertSound 3 300",
                "PlayEffect Cyan",
                "MinimapIcon 0 Cyan Hexagon",
            ],
            Self::Map => &[
                "SetFontSize 45",
                "SetTextColor 255 255 255 255",
                "SetBorderColor 255 255 255 255",
                "SetBackgroundColor 124 48 214 255",
                "PlayAlertSound 5 300",
                "PlayEffect Purple",
                "MinimapIcon 1 Purple Square",
            ],
            Self::Hidden => &[],
        }
    }
}

struct Rules(String);

impl Rules {
    fn add(&mut self, look: Look, note: &str, when: &[String]) {
        let word = if look == Look::Hidden { "Hide" } else { "Show" };
        let _ = writeln!(self.0, "{word} # {note}");
        for line in when.iter().map(String::as_str).chain(look.style().iter().copied()) {
            let _ = writeln!(self.0, "\t{line}");
        }
        self.0.push('\n');
    }
}

fn bases<'a>(names: impl IntoIterator<Item = &'a str>) -> String {
    let sorted: BTreeSet<&str> = names.into_iter().collect();
    sorted.iter().fold("BaseType ==".to_owned(), |mut line, name| {
        let _ = write!(line, " \"{name}\"");
        line
    })
}

/// „Uncut Skill Gem (Level 19)“: die Börse nennt die Stufe im Namen, der Filter fragt sie extra ab.
fn uncut(name: &str) -> Option<(&str, u32)> {
    let (kind, level) = name.strip_suffix(')')?.split_once(" (Level ")?;
    (kind.starts_with("Uncut ")).then_some((kind, level.parse().ok()?))
}

/// Was der Charakter trägt, soweit es für Regeln zählt.
#[derive(Debug, Default, PartialEq, Eq)]
struct Worn {
    /// Klassen von Waffen und dem, was in der zweiten Hand liegt.
    weapons: BTreeSet<&'static str>,
    /// Rüstung, Ausweichen, Energieschild: welche Mischungen er trägt.
    armour: BTreeSet<[bool; 3]>,
}

fn worn(build: &Build) -> Worn {
    let mut out = Worn::default();
    let Ok(doc) = roxmltree::Document::parse(&build.xml) else {
        return out;
    };
    let Some(items) = doc.descendants().find(|n| n.has_tag_name("Items")) else {
        return out;
    };
    let active = items.attribute("activeItemSet");
    let set = items
        .children()
        .filter(|n| n.has_tag_name("ItemSet"))
        .find(|n| active.is_none() || n.attribute("id") == active)
        .unwrap_or(items);
    for slot in set.children().filter(|n| n.has_tag_name("Slot")) {
        let id = slot.attribute("itemId");
        let Some(text) = items
            .children()
            .find(|n| n.has_tag_name("Item") && n.attribute("id") == id)
            .and_then(|n| n.text())
        else {
            continue;
        };
        match slot.attribute("name").unwrap_or_default() {
            "Weapon 1" | "Weapon 2" => {
                // Bei magischen Items steckt die Basis mitten im Namen.
                let head: Vec<&str> = text.trim().lines().take(3).map(str::trim).collect();
                let base = WEAPONS
                    .iter()
                    .filter(|(base, _)| head.iter().any(|l| l.contains(*base)))
                    .max_by_key(|(base, _)| (base.len(), **base));
                out.weapons.extend(base.map(|(_, class)| *class));
            }
            "Body Armour" | "Helmet" | "Gloves" | "Boots" => {
                let kind = ["Armour: ", "Evasion: ", "Energy Shield: "].map(|name| {
                    text.lines()
                        .any(|l| l.trim().strip_prefix(name).is_some_and(|v| v != "0"))
                });
                if kind.contains(&true) {
                    out.armour.insert(kind);
                }
            }
            _ => {}
        }
    }
    out
}

/// Der ganze Filter als Text.
pub fn make(rates: &Exchange, league: &str, build: Option<&Build>, wish: Wish) -> String {
    let say = |de: &'static str, en: &'static str| match wish.lang {
        Lang::De => de,
        Lang::En => en,
    };
    let least = wish.least.max(0.01);
    let divine = rates.rates.rate(Currency::Divine);
    // Von laut nach leise. Eine hohe Grenze lässt die leisen Stufen weg.
    let tiers: Vec<(Look, f64)> = [
        (Look::Dream, 10.0 * divine),
        (Look::Jackpot, divine),
        (Look::High, 50.0),
        (Look::Good, 10.0),
        (Look::Plain, 0.0),
    ]
    .map(|(look, from)| (look, from.max(least)))
    .into();
    let look = |each: f64| {
        let hit = tiers.iter().find(|(_, from)| each >= *from);
        hit.map(|(look, _)| *look)
    };

    let mut rules = Rules(String::new());
    let yours = build.map(worn).unwrap_or_default();
    if !yours.weapons.is_empty() {
        let classes: String = yours
            .weapons
            .iter()
            .fold(String::new(), |all, c| format!("{all} \"{c}\""));
        rules.add(
            Look::Yours,
            say("Waffen für deinen Build", "Weapons for your build"),
            &[
                "Rarity Rare".into(),
                format!("Class =={classes}"),
                "ItemLevel >= 80".into(),
                MAPS.into(),
            ],
        );
    }
    for kind in &yours.armour {
        let mut when: Vec<String> = [
            "UnidentifiedItemTier >= 4",
            "Rarity Rare",
            "Class == \"Body Armours\" \"Boots\" \"Gloves\" \"Helmets\"",
            "ItemLevel >= 80",
            MAPS,
        ]
        .map(String::from)
        .into();
        for (name, has) in ["BaseArmour", "BaseEvasion", "BaseEnergyShield"].into_iter().zip(kind) {
            when.push(format!("{name} {}", if *has { "> 0" } else { "0" }));
        }
        rules.add(
            Look::Yours,
            say("Rüstung für deinen Build", "Armour for your build"),
            &when,
        );
    }
    rules.add(
        Look::Map,
        say("Wegsteine ab Stufe 15", "Waystones from tier 15"),
        &["WaystoneTier >= 15".into(), "Class == \"Waystones\"".into()],
    );

    let mut goods: Vec<(&str, f64)> = Vec::new();
    let mut gems: BTreeMap<(&str, u32), f64> = BTreeMap::new();
    for (name, each) in rates.all() {
        if let Some(gem) = uncut(name) {
            gems.insert(gem, each);
        } else if KNOWN.contains(name) {
            goods.push((name, each));
        }
    }
    // In Karten fallen nur hohe Stufen, und nur dafür ist der Kurs verlässlich.
    let in_maps = |kind: &str, level: u32| kind == "Uncut Support Gem" || level >= 17;
    for ((kind, level), each) in gems.iter().rev().filter(|((kind, level), _)| in_maps(kind, *level)) {
        let when = [format!("GemLevel {level}"), format!("BaseType \"{kind}\"")];
        match look(*each) {
            Some(look) => rules.add(look, &format!("{each:.1} Exalted"), &when),
            None => rules.add(
                Look::Hidden,
                &format!("{each:.1} Exalted"),
                &[&when[..], &[MAPS.into()]].concat(),
            ),
        }
    }
    let from = |each: f64| match wish.lang {
        Lang::De => format!("ab {each:.0} Exalted"),
        Lang::En => format!("from {each:.0} Exalted"),
    };
    rules.add(
        Look::Dream,
        say("Göttliche und der Spiegel", "Divine Orbs and the Mirror"),
        &[bases(DREAMS)],
    );
    for (tier, start) in &tiers {
        // Viele billige Stücke sind zusammen auch etwas wert.
        let mut stacks: BTreeMap<u32, Vec<&str>> = BTreeMap::new();
        for (name, each) in goods.iter().filter(|(_, each)| each < start) {
            let need = (start / each - 1e-9).ceil();
            if need <= MOST_STACK {
                stacks.entry(need as u32).or_default().push(name);
            }
        }
        for (need, names) in stacks.into_iter().rev() {
            rules.add(
                *tier,
                &format!("{} ({need}x)", from(*start)),
                &[format!("StackSize >= {need}"), bases(names)],
            );
        }
        let names: Vec<&str> = goods
            .iter()
            .filter(|(_, each)| look(*each) == Some(*tier))
            .map(|(name, _)| *name)
            .collect();
        if !names.is_empty() {
            rules.add(*tier, &from(*start), &[bases(names)]);
        }
    }
    let cheap: Vec<&str> = goods
        .iter()
        .filter(|(name, each)| look(*each).is_none() && *name != MONEY)
        .map(|(name, _)| *name)
        .collect();
    rules.add(
        Look::Money,
        say("Einzelne Erhabene", "Single Exalted Orbs"),
        &[bases([MONEY])],
    );
    if !cheap.is_empty() {
        rules.add(
            Look::Hidden,
            say("Unter deiner Grenze", "Below your limit"),
            &[bases(cheap), MAPS.into()],
        );
    }

    // Größere Haufen hebt NeverSink je nach Gebiet selbst hervor, die kleinen versteckt er sonst ganz.
    for (area, below) in [(65, 650), (35, 400), (17, 250), (0, 100)] {
        rules.add(
            Look::Gold,
            say("Kleine Goldhaufen", "Small piles of gold"),
            &[
                format!("StackSize < {below}"),
                bases(["Gold"]),
                format!("AreaLevel >= {area}"),
            ],
        );
    }

    let base = match wish.gear {
        Gear::Few => &*FEW,
        Gear::More => &*MORE,
    };
    let licence: String = include_str!("../data/NeverSink-LICENSE.txt")
        .lines()
        .fold(String::new(), |all, l| format!("{all}#   {l}\n"));
    let intro = say(
        "# Exalith schreibt diese Datei neu. Eigene Änderungen gehen dabei verloren.\n\
         # Zuerst kommen die Regeln nach Börsenkursen, darunter unverändert NeverSink's Filter:",
        "# Exalith rewrites this file. Your own changes would be lost.\n\
         # First come the rules by exchange rates, below them NeverSink's filter, unchanged:",
    );
    let text = format!(
        "{MARK} {} | {league} | {least} Exalted | 1 Divine = {divine:.0} Exalted\n{intro}\n\
         # https://github.com/NeverSinkDev/NeverSink-Filter-for-PoE2\n\
         # This product isn't affiliated with or endorsed by Grinding Gear Games in any way.\n#\n\
         # NeverSink's filter:\n{licence}\n{}{base}",
        env!("CARGO_PKG_VERSION"),
        rules.0
    );
    text.replace("\r\n", "\n").replace('\n', "\r\n")
}

/// Wann der eigene Filter zuletzt geschrieben wurde. `None`: es gibt keinen.
pub fn written() -> Option<std::time::SystemTime> {
    written_in(&game_dir()?)
}

fn written_in(dir: &Path) -> Option<std::time::SystemTime> {
    let path = dir.join(FILE);
    let mut start = [0; MARK.len()];
    std::fs::File::open(&path).ok()?.read_exact(&mut start).ok()?;
    (start == *MARK.as_bytes())
        .then(|| std::fs::metadata(&path).ok()?.modified().ok())
        .flatten()
}

/// Holt die Kurse und legt den Filter in den Ordner des Spiels.
pub fn install(league: &str, build: Option<&Build>, wish: Wish) -> Result<PathBuf, FilterError> {
    // Knopf und Auffrischung sollen sich nicht in die Quere kommen.
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    // Erst der Ordner: ohne ihn wären die Kurse umsonst geladen.
    let dir = game_dir().ok_or(FilterError::NoGame)?;
    let text = make(&fetch_hours(league, HOURS)?, league, build, wish);
    Ok(store(&dir, &text)?)
}

/// Eine fremde Datei gleichen Namens bleibt daneben liegen.
fn store(dir: &Path, text: &str) -> std::io::Result<PathBuf> {
    let path = dir.join(FILE);
    if path.exists() && written_in(dir).is_none() {
        std::fs::rename(&path, dir.join(format!("Exalith-{}.filter", crate::stash::now())))?;
    }
    // Erst daneben schreiben: das Spiel soll nie einen halben Filter laden.
    let tmp = dir.join("Exalith.filter.neu");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, &path)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use valtrix_pricecheck::currency::Rates;

    /// Ein Item am Boden: Text je Bedingung, Zahlen auch als Text.
    type Drop<'a> = &'a [(&'a str, &'a str)];

    fn holds(line: &str, item: Drop) -> bool {
        let (key, rest) = line.split_once(' ').unwrap();
        let (op, rest) = match rest.split_once(' ') {
            Some((op, more)) if op.starts_with(['=', '<', '>']) => (op, more),
            _ => ("", rest),
        };
        let has = item.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
        let values: Vec<&str> = if rest.contains('"') {
            rest.split('"').skip(1).step_by(2).collect()
        } else {
            rest.split(' ').collect()
        };
        if matches!(key, "BaseType" | "Class") {
            let has = has.unwrap_or_default();
            return values
                .iter()
                .any(|v| if op == "==" { has == *v } else { has.contains(v) });
        }
        if key == "Rarity" {
            assert_eq!(op, "", "{line}");
            return has.is_some_and(|has| values.contains(&has));
        }
        if matches!(values[0], "True" | "False") {
            return has.unwrap_or("False") == values[0];
        }
        if key == "HasExplicitMod" {
            return false;
        }
        let has: i64 = has.map_or(i64::from(key == "StackSize"), |v| v.parse().unwrap());
        values.iter().map(|v| v.parse::<i64>().unwrap()).any(|v| match op {
            ">=" => has >= v,
            "<=" => has <= v,
            ">" => has > v,
            "<" => has < v,
            _ => has == v,
        })
    }

    /// Liest den Filter wie das Spiel. Zurück kommt, ob man das Item sieht und wie groß.
    fn seen(filter: &str, item: Drop) -> Option<u32> {
        let mut size = 32;
        let mut block: Option<(bool, bool, bool, Option<u32>)> = None;
        for line in filter.lines().map(str::trim).chain(["Show"]) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let word = line.split(' ').next().unwrap();
            if matches!(word, "Show" | "Hide") {
                if let Some((show, true, go_on, font)) = block {
                    size = font.unwrap_or(size);
                    if !go_on {
                        return show.then_some(size);
                    }
                }
                block = Some((word == "Show", true, false, None));
                continue;
            }
            let (_, fits, go_on, font) = block.as_mut().unwrap();
            match word {
                "Continue" => *go_on = true,
                "SetFontSize" => *font = line[12..].parse().ok(),
                _ if ["Set", "Play", "Minimap", "Disable"]
                    .iter()
                    .any(|a| word.starts_with(a)) => {}
                _ => *fits &= holds(line, item),
            }
        }
        Some(size)
    }

    fn rates() -> Exchange {
        let mut units = Rates::DEMO;
        units.ex_per_unit[Currency::Divine.index()] = 350.0;
        let goods = [
            ("Divine Orb", 350.0),
            ("Chaos Orb", 19.0),
            ("Exalted Orb", 1.0),
            ("Vaal Orb", 3.8),
            ("Regal Orb", 0.9),
            ("Scroll of Wisdom", 0.01),
            ("Origin Core", 967.0),
            ("Uncut Skill Gem (Level 19)", 15.0),
            ("Uncut Skill Gem (Level 18)", 0.1),
        ];
        Exchange::new(units, goods.into())
    }

    fn wish(least: f64) -> Wish {
        Wish {
            least,
            gear: Gear::Few,
            lang: Lang::De,
        }
    }

    const COIN: (&str, &str) = ("Class", "Stackable Currency");
    const MAP: (&str, &str) = ("AreaLevel", "80");

    #[test]
    fn prices_decide_what_you_see() {
        let filter = make(&rates(), "L", None, wish(2.0));
        let see = |name: &str, stack: &str| seen(&filter, &[COIN, MAP, ("BaseType", name), ("StackSize", stack)]);
        assert_eq!(see("Divine Orb", "1"), Some(45));
        assert!(see("Mirror of Kalandra", "1").is_some());
        assert_eq!(see("Chaos Orb", "1"), Some(45));
        assert_eq!(see("Vaal Orb", "1"), Some(45));
        assert_eq!(see("Exalted Orb", "1"), Some(40), "leiser, aber da");
        assert_eq!((see("Regal Orb", "2"), see("Regal Orb", "3")), (None, Some(45)));
        assert_eq!(see("Vaal Orb", "20"), Some(45), "ein Stapel zählt zusammen");
        assert_eq!(see("Scroll of Wisdom", "40"), None);
        assert_eq!(see("Etwas ganz Neues", "1"), Some(45), "Unbekanntes bleibt sichtbar");
        assert!(see("Origin Core", "1").is_some());
        let gem = |level: &str| {
            seen(
                &filter,
                &[
                    MAP,
                    ("Class", "Uncut Skill Gems"),
                    ("BaseType", "Uncut Skill Gem"),
                    ("GemLevel", level),
                ],
            )
        };
        assert_eq!((gem("18"), gem("19")), (None, Some(45)));
        let early = [COIN, ("AreaLevel", "20"), ("BaseType", "Regal Orb")];
        assert!(seen(&filter, &early).is_some(), "beim Leveln hilft sie noch");
    }

    #[test]
    fn gold_is_never_hidden() {
        let filter = make(&rates(), "L", None, wish(1000.0));
        for area in ["5", "20", "40", "80"] {
            for pile in ["1", "99", "100", "249", "399", "649", "650", "9000"] {
                let gold = [COIN, ("AreaLevel", area), ("BaseType", "Gold"), ("StackSize", pile)];
                assert!(seen(&filter, &gold).is_some(), "{pile} in {area}");
            }
        }
    }

    #[test]
    fn a_high_limit_hides_more() {
        let filter = make(&rates(), "L", None, wish(100.0));
        let see = |name: &str| seen(&filter, &[COIN, MAP, ("BaseType", name)]);
        assert_eq!(
            (see("Divine Orb"), see("Chaos Orb"), see("Vaal Orb")),
            (Some(45), None, None)
        );
        assert!(see("Exalted Orb").is_some());
    }

    #[test]
    fn the_build_decides_which_gear_stands_out() {
        let item = |id: u32, text: &str| format!("<Item id=\"{id}\">\n{text}\n</Item>");
        let xml = format!(
            "<PathOfBuilding2><Items activeItemSet=\"2\">{}{}<ItemSet id=\"1\"/><ItemSet id=\"2\">\
             <Slot name=\"Weapon 1\" itemId=\"1\"/><Slot name=\"Boots\" itemId=\"2\"/></ItemSet></Items></PathOfBuilding2>",
            item(1, "Rarity: RARE\nDragon Edge\nGreatsword\nQuality: 20"),
            item(2, "Rarity: RARE\nX\nY\nArmour: 300\nEvasion: 0"),
        );
        let build = Build {
            xml,
            class: "Duelist".into(),
            level: 90,
        };
        let found = worn(&build);
        assert_eq!(found.weapons, BTreeSet::from(["Two Hand Swords"]));
        assert_eq!(found.armour, BTreeSet::from([[true, false, false]]));

        let with = make(&rates(), "L", Some(&build), wish(2.0));
        let without = make(&rates(), "L", None, wish(2.0));
        let sword = [
            MAP,
            ("Class", "Two Hand Swords"),
            ("BaseType", "Commander Sword"),
            ("Rarity", "Rare"),
            ("ItemLevel", "81"),
        ];
        assert_eq!((seen(&with, &sword), seen(&without, &sword)), (Some(45), None));
        let boots = |shield: &'static str| {
            [
                MAP,
                ("Class", "Boots"),
                ("BaseType", "Bold Sabatons"),
                ("Rarity", "Rare"),
                ("ItemLevel", "81"),
                ("BaseArmour", "120"),
                ("BaseEnergyShield", shield),
                ("UnidentifiedItemTier", "4"),
            ]
        };
        assert_eq!(seen(&with, &boots("0")), Some(45));
        assert_ne!(seen(&with, &boots("30")), Some(45));
    }

    /// Ein unbekannter Name oder ein Wort zu viel, und das Spiel lädt den Filter gar nicht.
    #[test]
    fn nothing_the_game_would_refuse() {
        let filter = make(&rates(), "L", None, wish(2.0));
        assert!(!filter.contains("Origin Core"), "nicht in NeverSink's Liste");
        assert!(filter.starts_with(MARK) && filter.contains("Copyright (c)"));
        assert!(!filter.replace("\r\n", "").contains(['\r', '\n']));
        let words = |text: &str| -> HashSet<String> {
            text.lines()
                .map(|l| l.trim_start_matches(['#', ' ', '\t']))
                .filter_map(|l| l.split(' ').next())
                .map(str::to_owned)
                .collect()
        };
        let known = words(&MORE);
        let (own, _) = filter.split_once("# NeverSink's Indepth").unwrap();
        for line in own.lines().filter(|l| l.starts_with('\t')) {
            let word = line.trim().split(' ').next().unwrap();
            assert!(known.contains(word), "{line}");
        }
        assert!(DREAMS.iter().chain([&MONEY]).all(|name| KNOWN.contains(name)));
        assert!(FEW.len() > 200_000 && MORE.len() > 200_000);
    }

    #[test]
    fn a_foreign_file_is_kept() {
        let dir = std::env::temp_dir().join(format!("exalith-filter-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(FILE), "Show\n").unwrap();
        assert_eq!(written_in(&dir), None);
        store(&dir, &format!("{MARK} 1")).unwrap();
        store(&dir, &format!("{MARK} 2")).unwrap();
        assert!(written_in(&dir).is_some());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "die fremde und unsere");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Der ganze Weg mit echten Kursen, `HOME` mit einem nachgebauten Spielordner:
    /// `HOME=… LEAGUE=… BUILD=… cargo test -p exalith-core live_filter -- --ignored`
    #[test]
    #[ignore = "fragt die Währungsbörse"]
    fn live_filter() {
        let league = std::env::var("LEAGUE").unwrap();
        let build = std::env::var("BUILD").ok().map(|p| Build {
            xml: std::fs::read_to_string(p).unwrap(),
            class: String::new(),
            level: 90,
        });
        println!("{:?}", build.as_ref().map(worn));
        let path = install(&league, build.as_ref(), wish(2.0)).unwrap();
        println!("{}", path.display());
        assert!(written().is_some());
    }
}
