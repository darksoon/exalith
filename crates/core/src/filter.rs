//! Ein Lootfilter nach Börsenkursen, passend zum Build. Oben stehen die eigenen Regeln, darunter
//! unverändert NeverSink's Filter: im Spiel gewinnt die erste Regel, die passt.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use valtrix_poe_data::l10n;
use valtrix_pricecheck::currency::Currency;

use crate::build::Build;
use crate::files::game_dir;
use crate::rates::{Exchange, RatesError, fetch_hours};
use crate::text::Lang;

const FILE: &str = "Exalith.filter";
/// Eigene Regeln des Spielers. Exalith liest und schreibt sie nie, das Spiel bindet sie ein.
const OWN: &str = "Exalith-eigene.filter";
/// Daran erkennt Exalith seine eigene Datei wieder.
const MARK: &str = "# EXALITH";
/// So viele Stunden Börse zusammen. Eine allein kennt viele Waren nicht.
const HOURS: u64 = 6;
/// Größer sind Stapel am Boden nicht.
const MOST_STACK: f64 = 50.0;
/// Ab hier gelten Karten. Darunter soll ein neuer Charakter noch sehen, was ihm hilft.
const MAPS: &str = "AreaLevel >= 65";
const ACTS: &str = "AreaLevel <= 64";
const ARMOUR: [&str; 4] = ["Body Armours", "Boots", "Gloves", "Helmets"];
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
    /// Für einen Charakter, der noch in den Akten steckt.
    Level,
}

impl Gear {
    /// Wie NeverSink die passende Datei nennt.
    fn file(self) -> &'static str {
        match self {
            Self::Few => "5-UBER-STRICT",
            Self::More => "3-STRICT",
            Self::Level => "1-REGULAR",
        }
    }

    fn bundled(self) -> &'static str {
        match self {
            Self::Few => &FEW,
            Self::More => &MORE,
            Self::Level => &LEVEL,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Wish {
    /// Billigere Waren verschwinden, in Exalted.
    pub least: f64,
    pub gear: Gear,
    /// Währung und Gemmen auch unter der Grenze zeigen, dann unauffälliger.
    pub small: bool,
    /// Teile mit Qualität oder Fassungen zeigen.
    pub salvage: bool,
    /// Englische Namen, die der Spieler immer oder nie sehen will.
    pub always: Vec<String>,
    pub never: Vec<String>,
    /// Ton für die besten Funde: Nummer im Spiel oder eine Datei aus seinem Ordner.
    pub sound: String,
    /// Lautstärke aller Töne in Prozent.
    pub volume: u32,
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
static LEVEL: LazyLock<String> = LazyLock::new(|| unpack(include_bytes!("../data/filter-level.gz")));

/// Alle Namen, die NeverSink nennt. Einen Namen, den das Spiel nicht kennt, lehnt es ab und mit ihm
/// den ganzen Filter. Was hier fehlt, bekommt deshalb keine eigene Regel und fällt nach unten durch.
fn names(base: &str) -> HashSet<&str> {
    let bases = base.lines().filter(|l| l.contains("BaseType"));
    bases.flat_map(|l| l.split('"').skip(1).step_by(2)).collect()
}

/// Namen zum Aussuchen für „immer“ und „nie“: englisch und in der Sprache des Spielers.
pub fn suggest(typed: &str, lang: Lang, most: usize) -> Vec<(&'static str, String)> {
    static ALL: LazyLock<BTreeSet<&str>> = LazyLock::new(|| {
        let bases = names(&MORE).into_iter();
        // Teilnamen wie „Rune“ stehen dort auch, sind aber kein Item.
        bases.filter(|name| l10n::is_name(name)).collect()
    });
    let typed = typed.trim().to_lowercase();
    if typed.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(&str, String)> = ALL
        .iter()
        .map(|name| (*name, label(name, lang)))
        .filter(|(name, label)| {
            [&name.to_lowercase(), &label.to_lowercase()]
                .iter()
                .any(|n| n.contains(&typed))
        })
        .collect();
    found.sort_by_key(|(_, label)| (!label.to_lowercase().starts_with(&typed), label.clone()));
    found.truncate(most);
    found
}

/// Wie ein Item in der Sprache des Spielers heißt.
pub fn label(name: &str, lang: Lang) -> String {
    crate::text::base_name(name, lang)
}

const SOURCE: &str = "https://raw.githubusercontent.com/NeverSinkDev/NeverSink-Filter-for-PoE2/main";

/// NeverSink's Filter von heute. Nach einem Patch heißen Items anders, und mit alten Namen lädt das
/// Spiel gar nichts. Geht der Abruf nicht, bleibt die mitgelieferte Fassung.
fn fresh(gear: Gear) -> Option<String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(20)))
        .user_agent(crate::USER_AGENT)
        .build()
        .into();
    let url = format!("{SOURCE}/NeverSink's%20filter%202%20-%20{}.filter", gear.file());
    let read = agent
        .get(url)
        .call()
        .and_then(|mut r| r.body_mut().with_config().limit(4 << 20).read_to_string());
    match read {
        Ok(text) if sound_base(&text) => Some(text),
        Ok(_) => {
            tracing::warn!("NeverSink's Filter sieht anders aus als erwartet");
            None
        }
        Err(e) => {
            tracing::warn!("NeverSink's Filter: {e}");
            None
        }
    }
}

/// Nur Regeln, wie wir sie kennen, und nichts, was auf andere Dateien zeigt.
fn sound_base(text: &str) -> bool {
    let mut blocks = 0;
    let fine = text.lines().map(str::trim).all(|line| {
        let word = line.split_whitespace().next().unwrap_or("#");
        blocks += u32::from(matches!(word, "Show" | "Hide"));
        word.starts_with('#')
            || (word.chars().all(|c| c.is_ascii_alphabetic()) && word != "Import" && !word.starts_with("Custom"))
    });
    fine && blocks > 300 && text.contains("NeverSink") && names(text).contains(MONEY)
}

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
    /// Dasselbe in den Akten, leiser.
    Early,
    Salvage,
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
            Self::Early => &[
                "SetFontSize 38",
                "SetTextColor 150 235 255 255",
                "SetBorderColor 0 210 255 255",
                "SetBackgroundColor 6 40 52 255",
                "MinimapIcon 2 Cyan Hexagon",
            ],
            Self::Salvage => &[
                "SetFontSize 34",
                "SetTextColor 190 225 170 255",
                "SetBorderColor 90 130 70 255",
                "SetBackgroundColor 18 28 14 255",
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

struct Rules<'a> {
    text: String,
    wish: &'a Wish,
}

/// Lautstärke im Filter: 300 ist das Lauteste.
fn loud(of: u32, percent: u32) -> u32 {
    of * percent.min(100) / 100
}

const CURRENCY: &str = "Class == \"Stackable Currency\" \"Omen\"";

/// NeverSink versteckt Kleingeld und Gemmen am Ende seiner Listen. Diese Regeln zeigen sie stattdessen.
fn unhide(base: &str) -> String {
    let mut out = String::with_capacity(base.len());
    let mut lines = base.lines().peekable();
    while let Some(line) = lines.next() {
        let _ = writeln!(out, "{line}");
        if !line.starts_with("Hide") {
            continue;
        }
        let mut block = Vec::new();
        while let Some(line) = lines.next_if(|l| l.starts_with(['\t', ' '])) {
            block.push(line);
        }
        let ours = block.iter().map(|l| l.trim()).any(|l| {
            let class = l.starts_with("Class") && (l.contains("\"Stackable Currency\"") || l.contains("\"Omen\""));
            class || (l.starts_with("BaseType") && l.contains("\"Uncut "))
        });
        if ours {
            out.truncate(out.len() - line.len() - 1);
            let _ = writeln!(out, "Show{}", line.trim_start_matches("Hide"));
            block.retain(|l| !["Set", "Play", "Minimap"].iter().any(|w| l.trim().starts_with(w)));
            block.extend(Look::Money.style());
        }
        for line in block {
            let _ = writeln!(out, "\t{}", line.trim());
        }
    }
    out
}

/// `PlayAlertSound 6 300`, leiser gestellt.
fn quieter(line: &str, percent: u32) -> Option<String> {
    let mut parts = line.trim().strip_prefix("PlayAlertSound ")?.split(' ');
    let (id, volume) = (parts.next()?, parts.next()?.trim().parse().ok()?);
    Some(format!("PlayAlertSound {id} {}", loud(volume, percent)))
}

impl Rules<'_> {
    fn add(&mut self, look: Look, note: &str, when: &[String]) {
        let word = if look == Look::Hidden { "Hide" } else { "Show" };
        let _ = writeln!(self.text, "{word} # {note}");
        for line in when {
            let _ = writeln!(self.text, "\t{line}");
        }
        for line in look.style() {
            let sound = line.starts_with("PlayAlertSound");
            if sound && matches!(look, Look::Dream | Look::Jackpot) {
                self.best_sound();
            } else if let Some(line) = quieter(line, self.wish.volume) {
                let _ = writeln!(self.text, "\t{line}");
            } else {
                let _ = writeln!(self.text, "\t{line}");
            }
        }
        self.text.push('\n');
    }

    fn best_sound(&mut self) {
        let volume = loud(300, self.wish.volume);
        let own = self.wish.sound.parse::<u32>().ok().filter(|id| (1..=16).contains(id));
        let _ = writeln!(self.text, "\tPlayAlertSound {} {volume}", own.unwrap_or(6));
        // „Optional“: fehlt die Datei, spielt das Spiel den Ton darüber, statt den Filter abzulehnen.
        if own.is_none() && is_sound(&self.wish.sound) {
            let _ = writeln!(self.text, "\tCustomAlertSoundOptional \"{}\" {volume}", self.wish.sound);
        }
    }
}

fn is_sound(name: &str) -> bool {
    let kind = Path::new(name).extension().and_then(|e| e.to_str()).unwrap_or_default();
    ["mp3", "wav"].iter().any(|k| kind.eq_ignore_ascii_case(k)) && !name.contains(['"', '/', '\\', ';', '\n', '\r'])
}

/// Tondateien, die der Spieler in den Ordner des Spiels gelegt hat.
pub fn sounds() -> Vec<String> {
    let files = game_dir().and_then(|dir| std::fs::read_dir(dir).ok());
    let mut found: Vec<String> = files
        .into_iter()
        .flatten()
        .filter_map(|f| f.ok()?.file_name().into_string().ok())
        .filter(|name| is_sound(name))
        .collect();
    found.sort();
    found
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
/// `base`: NeverSink's Filter darunter. `own_rules`: der Spieler hat eine Datei mit eigenen Regeln.
pub fn make(rates: &Exchange, league: &str, build: Option<&Build>, wish: &Wish, base: &str, own_rules: bool) -> String {
    let known = names(base);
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

    let mut rules = Rules {
        text: String::new(),
        wish,
    };
    if own_rules {
        let _ = writeln!(rules.text, "Import \"{OWN}\" Optional\n");
    }
    let listed = |list: &'_ [String]| {
        let fine: Vec<&str> = list
            .iter()
            .filter_map(|name| known.get(name.as_str()).copied())
            .collect();
        (!fine.is_empty()).then(|| bases(fine))
    };
    if let Some(names) = listed(&wish.always) {
        rules.add(
            Look::Yours,
            say("Deine Liste: immer zeigen", "Your list: always show"),
            &[names],
        );
    }
    if let Some(names) = listed(&wish.never) {
        rules.add(
            Look::Hidden,
            say("Deine Liste: nie zeigen", "Your list: never show"),
            &[names],
        );
    }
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
        rules.add(
            Look::Early,
            say("Akte: Waffen für deinen Build", "Campaign: weapons for your build"),
            &["Rarity Magic Rare".into(), format!("Class =={classes}"), ACTS.into()],
        );
    }
    for kind in &yours.armour {
        let armour = "Class == \"Body Armours\" \"Boots\" \"Gloves\" \"Helmets\"";
        let kinds = ["BaseArmour", "BaseEvasion", "BaseEnergyShield"].into_iter().zip(kind);
        let kinds: Vec<String> = kinds
            .map(|(name, has)| format!("{name} {}", if *has { "> 0" } else { "0" }))
            .collect();
        let with = |first: &[&str]| -> Vec<String> {
            let first = first.iter().map(|l| (*l).to_owned());
            first.chain(kinds.iter().cloned()).collect()
        };
        rules.add(
            Look::Yours,
            say("Rüstung für deinen Build", "Armour for your build"),
            &with(&[
                "UnidentifiedItemTier >= 4",
                "Rarity Rare",
                armour,
                "ItemLevel >= 80",
                MAPS,
            ]),
        );
        rules.add(
            Look::Early,
            say("Akte: Rüstung für deinen Build", "Campaign: armour for your build"),
            &with(&["Rarity Rare", armour, ACTS]),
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
        } else if known.contains(name) {
            goods.push((name, each));
        }
    }
    // In Karten fallen nur hohe Stufen, und nur dafür ist der Kurs verlässlich.
    let in_maps = |kind: &str, level: u32| kind == "Uncut Support Gem" || level >= 17;
    for ((kind, level), each) in gems.iter().rev().filter(|((kind, level), _)| in_maps(kind, *level)) {
        let when = [format!("GemLevel {level}"), format!("BaseType \"{kind}\"")];
        match look(*each).or(wish.small.then_some(Look::Money)) {
            Some(look) => rules.add(look, &format!("{each:.1} Exalted"), &when),
            None => rules.add(
                Look::Hidden,
                &format!("{each:.1} Exalted"),
                &[&when[..], &[MAPS.into()]].concat(),
            ),
        }
    }
    rules.add(
        if wish.small { Look::Money } else { Look::Hidden },
        say("Niedrige Gemmen", "Low gems"),
        &[
            "GemLevel <= 16".into(),
            "BaseType \"Uncut Skill Gem\" \"Uncut Spirit Gem\"".into(),
            MAPS.into(),
        ],
    );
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
        if wish.small {
            rules.add(
                Look::Money,
                say("Währung unter deiner Grenze", "Currency below your limit"),
                &[CURRENCY.into(), bases(cheap.iter().copied())],
            );
        }
        rules.add(
            Look::Hidden,
            say("Unter deiner Grenze", "Below your limit"),
            &[bases(cheap), MAPS.into()],
        );
    }

    if wish.salvage {
        let gear: BTreeSet<&str> = WEAPONS.values().copied().chain(ARMOUR).collect();
        let classes = gear.iter().fold(String::new(), |all, c| format!("{all} \"{c}\""));
        for more in ["Quality >= 10", "Sockets >= 2"] {
            rules.add(
                Look::Salvage,
                say("Zum Zerlegen", "To salvage"),
                &[
                    more.into(),
                    "Rarity Normal Magic".into(),
                    format!("Class =={classes}"),
                    MAPS.into(),
                ],
            );
        }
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

    let shown = wish.small.then(|| unhide(base));
    let base = shown.as_deref().unwrap_or(base);
    // Leiser gestellt gilt auch für NeverSink's Töne.
    let base: String = base.lines().fold(String::with_capacity(base.len()), |mut all, line| {
        let quiet = (wish.volume < 100).then(|| quieter(line, wish.volume)).flatten();
        let _ = match quiet {
            Some(line) => writeln!(all, "\t{line}"),
            None => writeln!(all, "{line}"),
        };
        all
    });
    let licence: String = include_str!("../data/NeverSink-LICENSE.txt")
        .lines()
        .fold(String::new(), |all, l| format!("{all}#   {l}\n"));
    let intro = say(
        "# Exalith schreibt diese Datei neu. Eigene Änderungen gehen dabei verloren.\n\
         # Eigene Regeln gehören in „Exalith-eigene.filter“ daneben, sie gelten dann zuerst.\n\
         # Zuerst kommen die Regeln nach Börsenkursen, darunter NeverSink's Filter:",
        "# Exalith rewrites this file. Your own changes would be lost.\n\
         # Put your own rules in “Exalith-eigene.filter” next to it, they then come first.\n\
         # First come the rules by exchange rates, below them NeverSink's filter:",
    );
    let text = format!(
        "{MARK} {} | {league} | {least} Exalted | 1 Divine = {divine:.0} Exalted\n{intro}\n\
         # https://github.com/NeverSinkDev/NeverSink-Filter-for-PoE2\n\
         # This product isn't affiliated with or endorsed by Grinding Gear Games in any way.\n#\n\
         # NeverSink's filter:\n{licence}\n{}{base}",
        env!("CARGO_PKG_VERSION"),
        rules.text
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
pub fn install(league: &str, build: Option<&Build>, wish: &Wish) -> Result<PathBuf, FilterError> {
    // Knopf und Auffrischung sollen sich nicht in die Quere kommen.
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    // Erst der Ordner: ohne ihn wären die Kurse umsonst geladen.
    let dir = game_dir().ok_or(FilterError::NoGame)?;
    let rates = fetch_hours(league, HOURS)?;
    let base = fresh(wish.gear);
    let base = base.as_deref().unwrap_or_else(|| wish.gear.bundled());
    let text = make(&rates, league, build, wish, base, dir.join(OWN).is_file());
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
            small: false,
            salvage: false,
            always: Vec::new(),
            never: Vec::new(),
            sound: "6".into(),
            volume: 100,
            lang: Lang::De,
        }
    }

    fn written_for(build: Option<&Build>, wish: &Wish) -> String {
        make(&rates(), "L", build, wish, wish.gear.bundled(), false)
    }

    const COIN: (&str, &str) = ("Class", "Stackable Currency");
    const MAP: (&str, &str) = ("AreaLevel", "80");

    #[test]
    fn prices_decide_what_you_see() {
        let filter = written_for(None, &wish(2.0));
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
        assert_eq!((gem("9"), gem("18"), gem("19")), (None, None, Some(45)));
        let early = [COIN, ("AreaLevel", "20"), ("BaseType", "Regal Orb")];
        assert!(seen(&filter, &early).is_some(), "beim Leveln hilft sie noch");
    }

    #[test]
    fn gold_is_never_hidden() {
        let filter = written_for(None, &wish(1000.0));
        for area in ["5", "20", "40", "80"] {
            for pile in ["1", "99", "100", "249", "399", "649", "650", "9000"] {
                let gold = [COIN, ("AreaLevel", area), ("BaseType", "Gold"), ("StackSize", pile)];
                assert!(seen(&filter, &gold).is_some(), "{pile} in {area}");
            }
        }
    }

    #[test]
    fn a_high_limit_hides_more() {
        let filter = written_for(None, &wish(100.0));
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

        let with = written_for(Some(&build), &wish(2.0));
        let without = written_for(None, &wish(2.0));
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
        let filter = written_for(None, &wish(2.0));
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
        assert!(DREAMS.iter().chain([&MONEY]).all(|name| names(&FEW).contains(*name)));
        assert!(FEW.len() > 200_000 && MORE.len() > 200_000);
    }

    #[test]
    fn your_own_lists_beat_every_price() {
        let mut mine = wish(2.0);
        mine.always = vec!["Regal Orb".into(), "Gibt es nicht".into()];
        mine.never = vec!["Vaal Orb".into()];
        let filter = written_for(None, &mine);
        let see = |name: &str| seen(&filter, &[COIN, MAP, ("BaseType", name)]);
        assert_eq!((see("Regal Orb"), see("Vaal Orb")), (Some(45), None));
        assert!(
            !filter.contains("Gibt es nicht"),
            "sonst lädt das Spiel den Filter nicht"
        );
        let found = suggest("vaal o", Lang::En, 5);
        assert_eq!(found.first().map(|f| f.0), Some("Vaal Orb"));
        let german = label("Divine Orb", Lang::De);
        assert_eq!(suggest(&german, Lang::De, 5).first().map(|f| f.0), Some("Divine Orb"));
    }

    #[test]
    fn sounds_can_be_changed_and_turned_down() {
        let mut mine = wish(2.0);
        mine.volume = 50;
        mine.sound = "plog.mp3".into();
        let filter = written_for(None, &mine);
        assert!(filter.contains("PlayAlertSound 6 150\r\n\tCustomAlertSoundOptional \"plog.mp3\" 150"));
        let still_loud = |l: &str| l.starts_with("\tPlayAlertSound") && l.ends_with(" 300");
        assert!(!filter.lines().any(still_loud), "auch NeverSink's Töne");
        for bad in ["../x.mp3", "a\"b.mp3", "x.exe", "", "99"] {
            mine.sound = bad.into();
            assert!(!written_for(None, &mine).contains("CustomAlertSound"), "{bad}");
        }
        mine.sound = "2".into();
        assert!(written_for(None, &mine).contains("PlayAlertSound 2 150"));
    }

    #[test]
    fn currency_and_gems_can_always_be_shown() {
        let mut mine = wish(2.0);
        let regal = [COIN, MAP, ("BaseType", "Regal Orb")];
        let scrap = [COIN, MAP, ("BaseType", "Armourer's Scrap")];
        let gem = [
            MAP,
            ("Class", "Skill Gems"),
            ("BaseType", "Uncut Skill Gem"),
            ("GemLevel", "9"),
        ];
        let bow = [MAP, ("Class", "Bows"), ("BaseType", "Crude Bow"), ("Rarity", "Normal")];
        for gear in [Gear::Few, Gear::More, Gear::Level] {
            mine.gear = gear;
            mine.small = true;
            let filter = written_for(None, &mine);
            for item in [&regal[..], &scrap, &gem] {
                assert!(seen(&filter, item).is_some_and(|size| size >= 34), "{gear:?} {item:?}");
            }
            assert_eq!(seen(&filter, &bow).is_some(), {
                mine.small = false;
                seen(&written_for(None, &mine), &bow).is_some()
            });
        }
    }

    #[test]
    fn salvage_and_levelling() {
        let mut mine = wish(2.0);
        let bow = [
            MAP,
            ("Class", "Bows"),
            ("BaseType", "Crude Bow"),
            ("Rarity", "Normal"),
            ("Quality", "15"),
        ];
        assert_eq!(seen(&written_for(None, &mine), &bow), None);
        mine.salvage = true;
        assert_eq!(seen(&written_for(None, &mine), &bow), Some(34));
        assert!(LEVEL.len() > 200_000);
    }

    #[test]
    fn only_a_sane_base_is_taken_from_the_net() {
        for gear in [Gear::Few, Gear::More, Gear::Level] {
            assert!(sound_base(gear.bundled()), "{gear:?}");
        }
        for bad in ["", "404: Not Found", "<!DOCTYPE html>"] {
            assert!(!sound_base(bad));
        }
        assert!(!sound_base(&format!("{}\nImport \"x.filter\"\n", *FEW)));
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
        let path = {
            let mut wish = wish(std::env::var("LEAST").map_or(2.0, |l| l.parse().unwrap()));
            wish.small = std::env::var("SMALL").is_ok();
            install(&league, build.as_ref(), &wish).unwrap()
        };
        println!("{}", path.display());
        assert!(written().is_some());
    }
}
