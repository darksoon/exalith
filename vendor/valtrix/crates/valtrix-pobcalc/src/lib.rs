//! Runs the Path of Building (PoE 2) calculation engine in-process.
//!
//! Path of Building's export only carries numbers for the selected main skill. To show
//! the damage of every skill (and how it splits between damage types), Valtrix runs
//! Path of Building's own Lua code — its `HeadlessWrapper` — on an embedded LuaJIT and
//! asks for each skill group in turn.
//!
//! The Lua code is bundled (`assets/pob.pack`, Path of Building Community, MIT) and runs
//! sandboxed: files come from the pack, writes are dropped, there is no process, C
//! module or network access. Nothing touches the game.
//!
//! Starting the engine takes a couple of seconds and about 160 MB, so callers keep it
//! on a worker thread (with a roomy stack, see [`STACK_SIZE`]): [`Engine::load`] a
//! build, then ask for skill damage, defences, an item's value, passive power, support
//! gems or the calculation options (`src/api.lua`).

mod pack;

use std::sync::{Arc, Mutex, PoisonError, Weak};

use mlua::{Lua, LuaSerdeExt, Value};
use serde::Deserialize;

/// Version of the bundled Path of Building code.
pub const POB_VERSION: &str = "0.28.0";

/// Stack size for the thread that runs the engine.
pub const STACK_SIZE: usize = 16 << 20;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("engine pack: {0}")]
    Pack(&'static str),
    #[error("Path of Building: {0}")]
    Lua(String),
}

impl From<mlua::Error> for Error {
    fn from(e: mlua::Error) -> Self {
        // Keep the message, drop the Lua traceback.
        let text = e.to_string();
        let text = text.split("stack traceback:").next().unwrap_or_default();
        Error::Lua(strip_colors(text.trim()))
    }
}

/// Drops Path of Building's colour codes (`^1`, `^xRRGGBB`).
fn strip_colors(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '^' {
            match chars.peek() {
                Some(d) if d.is_ascii_digit() => {
                    chars.next();
                    continue;
                }
                Some('x') => {
                    chars.next();
                    for _ in 0..6 {
                        chars.next_if(char::is_ascii_hexdigit);
                    }
                    continue;
                }
                _ => {}
            }
        }
        out.push(c);
    }
    out
}

/// Damage types, in Path of Building's order.
pub const DAMAGE_TYPES: [&str; 5] = ["Physical", "Lightning", "Cold", "Fire", "Chaos"];

/// Damage types of [`Defence::max_hit`].
pub const HIT_TYPES: [&str; 5] = ["Physical", "Fire", "Cold", "Lightning", "Chaos"];

/// One `<Skill>` group of the build, calculated as if it were the main skill.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct GroupCalc {
    /// 1-based position among the `<Skill>` elements of the active skill set.
    pub index: usize,
    /// The weapon set (1 or 2, 3 with a third set) the group was calculated with.
    #[serde(rename = "set")]
    pub weapon_set: u8,
    /// Path of Building's label for the group (its main skill's name).
    pub label: String,
    /// The active skill Path of Building calculated.
    pub skill: String,
    /// `TotalDPS`: hit damage per second.
    #[serde(rename = "total")]
    pub hit_dps: f64,
    /// `CombinedDPS`: hits, damage over time and ailments together.
    #[serde(rename = "combined")]
    pub combined_dps: f64,
    /// `TotalDot`: the skill's own damage over time.
    #[serde(rename = "dot")]
    pub dot_dps: f64,
    #[serde(rename = "ignite")]
    pub ignite_dps: f64,
    #[serde(rename = "bleed")]
    pub bleed_dps: f64,
    #[serde(rename = "poison")]
    pub poison_dps: f64,
    /// Minion hit DPS, for skills that summon.
    #[serde(rename = "minion")]
    pub minion_dps: f64,
    /// Average hit per damage type ([`DAMAGE_TYPES`] order).
    pub hit: [f64; 5],
    /// Set when the calculation failed for this group.
    pub error: Option<String>,
    /// The skill's other numbers.
    pub info: SkillInfo,
}

/// What Path of Building shows about a skill besides its damage (0 = not there).
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SkillInfo {
    /// Uses per second.
    pub speed: f64,
    pub crit_chance: f64,
    /// Critical damage multiplier (2.0 = 200%).
    pub crit_multi: f64,
    pub hit_chance: f64,
    /// Average damage of one use.
    pub average: f64,
    pub mana_cost: f64,
    pub life_cost: f64,
    /// Seconds.
    pub cooldown: f64,
    pub duration: f64,
    /// Area radius in metres.
    pub radius: f64,
    pub projectiles: f64,
    /// Chances per hit, %.
    pub ignite: f64,
    pub bleed: f64,
    pub poison: f64,
    pub shock: f64,
    pub freeze: f64,
    pub electrocute: f64,
    /// Stun duration on the enemy, seconds.
    pub stun: f64,
}

/// The numbers compared when something changes: the main skill's damage and the
/// defences.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Stats {
    /// Main skill `CombinedDPS` plus its minions'.
    pub dps: f64,
    /// `FullDPS` when the build counts several skills (else 0).
    pub full_dps: f64,
    pub life: f64,
    pub es: f64,
    pub mana: f64,
    pub spirit: f64,
    pub armour: f64,
    pub evasion: f64,
    /// `TotalEHP`: effective hit pool.
    pub ehp: f64,
    pub fire: f64,
    pub cold: f64,
    pub lightning: f64,
    pub chaos: f64,
    /// Effective block chance, %.
    pub block: f64,
    /// Movement speed multiplier (1.0 = base).
    #[serde(rename = "move")]
    pub move_speed: f64,
    pub str: f64,
    pub dex: f64,
    pub int: f64,
    /// How many charms can be worn.
    pub charms: f64,
    /// The highest requirement of all worn items and gems (0 when not calculated).
    pub need_str: f64,
    pub need_dex: f64,
    pub need_int: f64,
}

/// Defences of the build as saved.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Defence {
    pub stats: Stats,
    /// The biggest hit survived, per [`HIT_TYPES`].
    pub max_hit: [f64; 5],
    /// Physical damage reduction from armour and more, %.
    pub phys_reduction: f64,
    /// Chance to evade, %.
    pub evade: f64,
    pub deflect: f64,
    pub spell_block: f64,
    /// Resistances over the cap: fire, cold, lightning, chaos.
    pub resist_over: [f64; 4],
    pub life_regen: f64,
    pub es_regen: f64,
    pub net_regen: f64,
    pub life_unreserved: f64,
    pub mana_unreserved: f64,
    pub spirit_unreserved: f64,
}

/// How much of the build's passive tree the calculation uses. Nodes of older trees that
/// are gone or no longer connected are left out.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct TreeFit {
    /// The tree the build was made with (`0_4`).
    pub version: String,
    pub outdated: bool,
    pub wanted: u32,
    pub kept: u32,
}

/// An item put into one of the slots it fits.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SlotCompare {
    /// Path of Building's slot name (`Ring 1`, `Weapon 1`, `Jewel 26725`).
    pub slot: String,
    /// The item there now.
    pub replaced: Option<String>,
    /// The build with the new item.
    pub stats: Stats,
    /// Strength, dexterity and intelligence the item gives itself.
    pub own: [f64; 3],
    /// What the item itself requires in this slot, with every multiplier.
    pub needs: [f64; 3],
    /// Lines of the replaced unique that Path of Building leaves out of every number.
    pub uncounted: Vec<String>,
    /// The build with the replaced item at full quality, if it has less.
    pub before: Option<Stats>,
    /// `runes` or `anoint`: carried over from the replaced item for this calculation.
    pub yours: Option<String>,
    /// This very item is worn here.
    pub worn: bool,
}

/// An item against the build's own gear.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ItemCompare {
    pub base: Stats,
    pub slots: Vec<SlotCompare>,
    /// Lines of the item whose condition the build as configured does not meet.
    pub idle: Vec<String>,
    /// Lines of this unique that Path of Building leaves out of every number.
    pub unknown: Vec<String>,
}

/// One passive (or the path to it) allocated.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct NodeGain {
    /// Passive skill id (the tree's node id).
    pub id: u32,
    pub name: String,
    /// What it does, in the game's English words.
    pub lines: Vec<String>,
    /// `Normal`, `Notable`, `Keystone`, `Socket`…
    pub kind: String,
    /// Points needed to reach it.
    pub dist: u32,
    /// For a path: every node on it, the target included.
    pub nodes: Vec<u32>,
    pub stats: Stats,
}

/// A share of a long ranking, so that several engines can split it. Together the parts
/// give exactly what [`Part::ALL`] gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    pub index: u32,
    pub of: u32,
}

impl Part {
    pub const ALL: Self = Self { index: 0, of: 1 };
}

/// The build at each asked level, in the order asked for.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Curves {
    pub gem: Vec<Stats>,
    pub char: Vec<Stats>,
}

/// Passive power around the allocated tree.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct NodePower {
    pub base: Stats,
    /// Each node on its own.
    pub nodes: Vec<NodeGain>,
    /// Each node with the whole path to it.
    pub paths: Vec<NodeGain>,
}

/// A support gem and the build with it (or, for a socketed one, without it).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SupportGain {
    pub name: String,
    /// What it does, in the game's English words.
    pub lines: Vec<String>,
    /// A rare lineage support, limited to one per character.
    pub lineage: bool,
    pub stats: Stats,
}

/// Support gems for one skill group.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SupportRank {
    /// The group as the main skill.
    pub base: Stats,
    /// Supports socketed now.
    pub supports: usize,
    /// Each socketed support turned off.
    pub current: Vec<SupportGain>,
    /// Each compatible support added.
    pub candidates: Vec<SupportGain>,
    /// The active gem a level higher and with full quality.
    pub gem: Option<GemUp>,
}

/// The active gem of a skill group, improved.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct GemUp {
    pub name: String,
    pub level: u32,
    pub quality: u32,
    /// One level higher.
    pub level_up: Option<Stats>,
    /// With 20% quality (absent when it has it).
    pub quality_max: Option<Stats>,
}

/// A notable anointed on the amulet.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Anoint {
    pub id: u32,
    pub name: String,
    /// What it does, in the game's English words.
    pub lines: Vec<String>,
    pub stats: Stats,
}

/// Every notable that can be anointed, on the build without its current anoint.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Anoints {
    /// The build without an anoint.
    pub base: Stats,
    /// The build as it is.
    pub with_current: Stats,
    /// The notable anointed now.
    pub current: Option<String>,
    /// An amulet is worn.
    pub amulet: bool,
    pub nodes: Vec<Anoint>,
}

/// A rune in one socket of a worn item.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct RuneGain {
    pub slot: String,
    pub name: String,
    /// What it does, in the game's English words.
    pub lines: Vec<String>,
    /// The rune that would be lost.
    pub replaced: Option<String>,
    pub stats: Stats,
}

/// Every plain rune in every different socket of the worn items.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Runes {
    pub base: Stats,
    pub options: Vec<RuneGain>,
}

/// A passive to allocate (with the path to it) or refund (with what depends on it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize)]
pub struct NodeAction {
    pub id: u32,
    pub alloc: bool,
}

/// The build after a list of [`NodeAction`]s.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct TreeWhatIf {
    pub base: Stats,
    pub stats: Stats,
    /// Every allocated passive afterwards.
    pub nodes: Vec<u32>,
    /// Passive points used before and after.
    pub used_before: u32,
    pub used: u32,
}

/// A modifier behind a number, summed per source.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SourceRow {
    /// `BASE`, `INC` or `MORE`.
    pub kind: String,
    /// `Item`, `Tree`, `Skill`, `Base`, `Config`…
    pub source: String,
    /// The item's, passive's or skill's name.
    pub name: String,
    pub value: f64,
}

/// Where one number of the sheet comes from.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct StatSources {
    /// `Life`, `FireResist`, `Damage`…
    pub key: String,
    pub rows: Vec<SourceRow>,
}

/// A modifier's weight in a weighted trade search.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ModWeight {
    /// Trade stat id (`explicit.stat_…`).
    pub id: String,
    pub text: String,
    /// Per point of the modifier.
    pub weight: f64,
    /// Of a middle roll.
    pub gain: f64,
}

/// A weighted trade search for a slot of the build.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct TradeWeights {
    /// Trade category (`accessory.ring`).
    pub category: String,
    /// Minimum weighted sum: half of what the worn item's modifiers are worth.
    pub min: f64,
    /// The best first.
    pub weights: Vec<ModWeight>,
}

/// A choice of a list option.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ConfigChoice {
    pub val: String,
    pub label: String,
}

/// A calculation option Path of Building shows for the build.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ConfigOption {
    /// Path of Building's variable (`enemyIsBoss`, `conditionEnemyShocked`).
    pub var: String,
    /// English label.
    pub label: String,
    pub section: String,
    /// `check` or `list`.
    pub kind: String,
    /// A `check`'s state.
    pub on: bool,
    /// A `list`'s value.
    pub value: String,
    pub options: Vec<ConfigChoice>,
}

/// A calculation option's new value.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ConfigValue {
    Check(bool),
    List(String),
}

/// One modifier of a map, by Path of Building's internal name.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct MapMod {
    on: &'static str,
    name: &'static str,
    kind: &'static str,
    value: f64,
}

impl MapMod {
    pub fn player(name: &'static str, kind: &'static str, value: f64) -> Self {
        Self {
            on: "player",
            name,
            kind,
            value,
        }
    }

    pub fn enemy(name: &'static str, kind: &'static str, value: f64) -> Self {
        Self {
            on: "enemy",
            name,
            kind,
            value,
        }
    }

    /// Added to a number in the configuration.
    pub fn input(name: &'static str, value: f64) -> Self {
        Self {
            on: "input",
            name,
            kind: "",
            value,
        }
    }
}

/// A started Path of Building. Not `Send`: create it on the thread that uses it.
pub struct Engine {
    lua: Lua,
    /// Hash of the loaded build and its option changes.
    loaded: Option<u64>,
}

impl Engine {
    /// Starts Path of Building (about two seconds).
    pub fn new() -> Result<Self, Error> {
        let files = files()?;

        let lua = Lua::new();
        let vfs_read = lua.create_function(move |lua, path: mlua::String| {
            let path = path.to_str()?;
            match pack::resolve(&path).and_then(|p| files.get(&p)) {
                Some(data) => Ok(Value::String(lua.create_string(data)?)),
                None => Ok(Value::Nil),
            }
        })?;
        let log = lua.create_function(|_, line: mlua::String| {
            tracing::trace!(target: "pob", "{}", line.to_string_lossy());
            Ok(())
        })?;
        lua.load(include_str!("boot.lua"))
            .set_name("@valtrix/boot.lua")
            .call::<()>((vfs_read, log))?;
        lua.load(include_str!("api.lua")).set_name("@valtrix/api.lua").exec()?;
        Ok(Engine { lua, loaded: None })
    }

    /// Loads a build (Path of Building XML) with calculation option changes. Does
    /// nothing when the same build with the same changes is loaded already.
    pub fn load(&mut self, xml: &str, config: &[(String, ConfigValue)]) -> Result<(), Error> {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        xml.hash(&mut h);
        config.hash(&mut h);
        let key = h.finish();
        if self.loaded == Some(key) {
            return Ok(());
        }
        self.loaded = None;
        let changes = self.changes(config)?;
        self.vx("load")?.call::<()>((xml, changes))?;
        self.loaded = Some(key);
        let _ = self.lua.gc_collect();
        Ok(())
    }

    /// Every skill group, as if it were the main skill, per weapon set it is used in.
    pub fn groups(&self) -> Result<Vec<GroupCalc>, Error> {
        self.ask("groups", ())
    }

    /// Measures everything by this skill group ([`GroupCalc::index`]) from now on, also in
    /// builds loaded later; `None`: by the one the build was saved with.
    pub fn choose(&self, index: Option<usize>) -> Result<(), Error> {
        Ok(self.vx("choose")?.call::<()>(index)?)
    }

    /// The skill group everything is measured by.
    pub fn main_group(&self) -> Result<usize, Error> {
        self.ask("main_group", ())
    }

    /// How well the build's passives fit the bundled tree.
    pub fn tree(&self) -> Result<TreeFit, Error> {
        self.ask("tree", ())
    }

    /// Defences of the build as saved.
    pub fn defence(&self) -> Result<Defence, Error> {
        self.ask("defence", ())
    }

    /// An item (game text, English) in each slot of the build it fits.
    pub fn item(&self, text: &str) -> Result<ItemCompare, Error> {
        self.ask("item", text)
    }

    /// The build with nothing in `slot`.
    pub fn without(&self, slot: &str) -> Result<Stats, Error> {
        self.ask("without", slot)
    }

    /// Passive power: each unallocated node up to `max_depth` points away on its own,
    /// and the whole path to nodes up to `path_depth` points away.
    pub fn nodes(&self, max_depth: u32, path_depth: u32, part: Part) -> Result<NodePower, Error> {
        let out = self.ask("nodes", (max_depth, path_depth, part.index, part.of));
        self.tidy(part);
        out
    }

    /// Support gems for skill group `index` (1-based, [`GroupCalc::index`]).
    /// The socketed supports and the gem itself come with the first part.
    pub fn supports(&self, index: usize, part: Part) -> Result<SupportRank, Error> {
        let out = self.ask("supports", (index, part.index, part.of));
        self.tidy(part);
        out
    }

    /// The calculation options Path of Building shows for the build.
    pub fn config(&self) -> Result<Vec<ConfigOption>, Error> {
        self.ask("config", ())
    }

    /// Every number of the character sheet, by Path of Building's name.
    pub fn sheet(&self) -> Result<Vec<(String, f64)>, Error> {
        #[derive(Deserialize)]
        struct Kv {
            k: String,
            v: f64,
        }
        let rows: Vec<Kv> = self.ask("sheet", ())?;
        Ok(rows.into_iter().map(|r| (r.k, r.v)).collect())
    }

    /// Every notable that can be anointed on the amulet.
    pub fn anoints(&self, part: Part) -> Result<Anoints, Error> {
        let out = self.ask("anoints", (part.index, part.of));
        self.tidy(part);
        out
    }

    /// The build at other levels of the main gem of group `index` and of the character. The
    /// gem's list stays empty when an item grants the skill.
    pub fn curves(&self, index: usize, gem: &[u32], character: &[u32]) -> Result<Curves, Error> {
        let out = self.ask("curves", (index, gem.to_vec(), character.to_vec()));
        let _ = self.lua.gc_collect();
        out
    }

    /// The build's numbers with a map's modifiers.
    pub fn map(&self, mods: &[MapMod]) -> Result<Stats, Error> {
        self.ask("map", self.lua.to_value(mods)?)
    }

    /// Every plain rune in the sockets of the worn items.
    pub fn runes(&self, part: Part) -> Result<Runes, Error> {
        let out = self.ask("runes", (part.index, part.of));
        self.tidy(part);
        out
    }

    /// The build with passives allocated and refunded (the loaded build is not changed).
    pub fn tree_whatif(&self, actions: &[NodeAction]) -> Result<TreeWhatIf, Error> {
        let arg = self.lua.to_value(&actions)?;
        let out = self.ask("tree_whatif", arg);
        let _ = self.lua.gc_collect();
        out
    }

    /// Where the sheet's numbers come from.
    pub fn breakdown(&self) -> Result<Vec<StatSources>, Error> {
        self.ask("breakdown", ())
    }

    /// Modifier weights for a weighted trade search of the item in `slot` (Path of
    /// Building's slot name); `mode`: `damage`, `defence` or `both`.
    pub fn weights(&self, slot: &str, mode: &str) -> Result<TradeWeights, Error> {
        let out = self.ask("weights", (slot, mode));
        let _ = self.lua.gc_collect();
        out
    }

    /// Frees what a long ranking left behind. Not after every share of one: a full collection
    /// takes as long as the share itself, and Lua frees memory on its own as it goes.
    fn tidy(&self, part: Part) {
        if part.of <= 1 {
            self.collect();
        }
    }

    /// Frees everything unused now, for engines that stay around.
    pub fn collect(&self) {
        let _ = self.lua.gc_collect();
    }

    fn vx(&self, name: &str) -> Result<mlua::Function, Error> {
        let vx: mlua::Table = self.lua.globals().get("VX")?;
        Ok(vx.get(name)?)
    }

    fn ask<A: mlua::IntoLuaMulti, T: serde::de::DeserializeOwned>(&self, name: &str, args: A) -> Result<T, Error> {
        if self.loaded.is_none() {
            return Err(Error::Lua("no build is loaded".into()));
        }
        let v: Value = self.vx(name)?.call(args)?;
        Ok(self.lua.from_value(v)?)
    }

    fn changes(&self, config: &[(String, ConfigValue)]) -> Result<mlua::Table, Error> {
        let t = self.lua.create_table()?;
        for (var, value) in config {
            match value {
                ConfigValue::Check(b) => t.set(var.as_str(), *b)?,
                ConfigValue::List(s) => t.set(var.as_str(), s.as_str())?,
            }
        }
        Ok(t)
    }
}

/// The unpacked files, shared by all running engines and freed with the last one.
fn files() -> Result<Arc<pack::Files>, Error> {
    static SHARED: Mutex<Weak<pack::Files>> = Mutex::new(Weak::new());
    let mut shared = SHARED.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(files) = shared.upgrade() {
        return Ok(files);
    }
    let mut files = pack::unpack(pack::PACK)?;
    // Makes Path of Building run in its "development" mode: no update checks.
    files.insert(
        "src/manifest.xml".to_owned(),
        format!("<PoBVersion><Version number=\"{POB_VERSION}\"/></PoBVersion>").into_bytes(),
    );
    let files = Arc::new(files);
    *shared = Arc::downgrade(&files);
    Ok(files)
}

/// Starts an engine, calculates one build and drops the engine.
pub fn calc(xml: &str) -> Result<Vec<GroupCalc>, Error> {
    let mut e = Engine::new()?;
    e.load(xml, &[])?;
    e.groups()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs on a thread with the stack the engine needs.
    fn engine(test: impl FnOnce(Engine) + Send + 'static) {
        std::thread::Builder::new()
            .stack_size(STACK_SIZE)
            .spawn(|| test(Engine::new().expect("engine")))
            .expect("thread")
            .join()
            .expect("test");
    }

    /// Path of Building itself parses all of them at start: the same must come out one by one.
    #[test]
    fn a_unique_parsed_on_demand_is_the_one_parsed_at_start() {
        engine(|e| {
            let checked: u32 = e
                .lua
                .load(
                    r#"
                    local list, seen = {}, 0
                    -- What Path of Building's own loop does.
                    for _, raws in pairs(data.uniques) do
                        for _, raw in pairs(raws) do
                            local item = new("Item"):Item(raw, "UNIQUE", true)
                            if item.base then
                                itemLib.addRuneforgingBaseVariants(item)
                                list[item.name] = item
                            end
                        end
                    end
                    for name, item in pairs(list) do
                        local now = main.uniqueDB.list[name]
                        assert(now, "missing: " .. name)
                        assert(now:BuildRaw() == item:BuildRaw(), "different: " .. name)
                        assert(now.requirements.naturalLevel == item.requirements.naturalLevel, "level: " .. name)
                        assert(now.requirements.level == item.requirements.level, "level: " .. name)
                        seen = seen + 1
                    end
                    assert(main.uniqueDB.list["No Such Thing, Ruby Ring"] == nil)
                    return seen
                    "#,
                )
                .eval()
                .expect("uniques");
            assert!(checked > 300, "{checked}");
        });
    }

    #[test]
    fn a_rune_still_knows_its_modifiers() {
        engine(|e| {
            let found: (u32, String) = e
                .lua
                .load(
                    r#"
                    local item = new("Item"):Item("Rarity: NORMAL\nVile Robe")
                    local many, source = 0, ""
                    for _, rune in ipairs(build.itemsTab:GetValidRunesForItem(item)) do
                        local mods = type(rune.mods) == "function" and rune.mods() or rune.mods
                        for _, mod in ipairs(mods) do
                            many = many + 1
                            assert(mod.source == "Rune:" .. rune.name, mod.source)
                            source = mod.source
                        end
                    end
                    return many, source
                    "#,
                )
                .eval()
                .expect("runes");
            assert!(found.0 > 10, "{found:?}");
        });
    }
}
