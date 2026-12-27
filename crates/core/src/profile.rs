//! Der Charakter in Zahlen: Werte, Schaden je Skill, woher er kommt, was die Waffe
//! skaliert und wie er sich mit der Stufe entwickelt. Alles aus Path of Building.

use serde::Serialize;
use valtrix_pobcalc::{Defence, Engine, GroupCalc, StatSources, Stats};

use crate::build::Build;
use crate::check::{Character, CheckError, pob};

/// Stützstellen der Schadenskurve (Gemmenstufe) und der Lebenskurve (Charakterstufe).
const GEM_LEVELS: [u32; 5] = [1, 5, 10, 15, 20];
const LEVELS: [u32; 4] = [1, 30, 60, 100];

/// Eigenschaften, die an der Waffe ausprobiert werden, jeweils ein guter mittlerer Wurf.
const WEAPON_MODS: [&str; 16] = [
    "80% increased Physical Damage",
    "Adds 20 to 35 Physical Damage",
    "Adds 25 to 45 Fire Damage",
    "Adds 25 to 45 Cold Damage",
    "Adds 3 to 80 Lightning Damage",
    "15% increased Attack Speed",
    "+3% to Critical Hit Chance",
    "+25% to Critical Damage Bonus",
    "+3 to Level of all Melee Skills",
    "+3 to Level of all Projectile Skills",
    "+3 to Level of all Spell Skills",
    "+3 to Level of all Minion Skills",
    "45% more Spell Damage",
    "20% increased Cast Speed",
    "60% increased Critical Hit Chance for Spells",
    "Gain 20% of Damage as Extra Fire Damage",
];

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Skill {
    pub name: String,
    pub weapon_set: u8,
    /// Treffer, Schaden über Zeit und Diener zusammen.
    pub dps: f64,
    pub hit_dps: f64,
    pub dot_dps: f64,
    pub minion_dps: f64,
    pub per_second: f64,
    pub crit_chance: f64,
    pub crit_multi: f64,
    /// Anteile in %: physisch, Blitz, Kälte, Feuer, Chaos.
    pub split: [f64; 5],
}

/// Eine zusätzliche Eigenschaft auf der getragenen Waffe.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Scaling {
    /// Englischer Wortlaut wie im Spiel.
    pub text: String,
    /// Mehr Schaden des Hauptskills in %.
    pub dps_percent: f64,
}

/// Schaden des Hauptskills bei einer Gemmenstufe, sonst alles wie heute.
#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub struct DamagePoint {
    pub gem_level: u32,
    pub dps: f64,
}

/// Leben auf einer Charakterstufe mit heutiger Ausrüstung und heutigem Baum.
#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub struct LifePoint {
    pub level: u32,
    pub life: f64,
    pub ehp: f64,
}

/// Wie sich der Hauptskill mit seiner Gemme entwickelt.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DamageCurve {
    pub gem: String,
    pub gem_level: u32,
    pub points: Vec<DamagePoint>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Source {
    pub stat: String,
    /// `BASE`, `INC` oder `MORE`.
    pub kind: String,
    /// `Item`, `Tree`, `Skill`…
    pub from: String,
    pub name: String,
    pub value: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Sheet {
    pub dps: f64,
    pub life: f64,
    pub energy_shield: f64,
    pub mana: f64,
    pub spirit: f64,
    pub armour: f64,
    pub evasion: f64,
    pub ehp: f64,
    pub strength: f64,
    pub dexterity: f64,
    pub intelligence: f64,
    /// Feuer, Kälte, Blitz, Chaos.
    pub resistances: [f64; 4],
    /// Bewegungstempo in % gegenüber dem Grundwert.
    pub move_speed: f64,
}

impl From<&Stats> for Sheet {
    fn from(s: &Stats) -> Self {
        Self {
            dps: s.dps,
            life: s.life,
            energy_shield: s.es,
            mana: s.mana,
            spirit: s.spirit,
            armour: s.armour,
            evasion: s.evasion,
            ehp: s.ehp,
            strength: s.str,
            dexterity: s.dex,
            intelligence: s.int,
            resistances: [s.fire, s.cold, s.lightning, s.chaos],
            move_speed: (s.move_speed - 1.0) * 100.0,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Profile {
    pub class: String,
    pub level: u32,
    pub now: Sheet,
    /// Dieselbe Klasse auf Stufe 1, ohne Ausrüstung und Baum.
    pub start: Option<Sheet>,
    /// Größter überlebter Treffer: physisch, Feuer, Kälte, Blitz, Chaos.
    pub max_hit: [f64; 5],
    /// Der stärkste zuerst.
    pub skills: Vec<Skill>,
    pub weapon: Option<String>,
    pub scaling: Vec<Scaling>,
    pub damage: Option<DamageCurve>,
    pub life: Vec<LifePoint>,
    pub sources: Vec<Source>,
}

impl Character {
    pub fn profile(&mut self) -> Result<Profile, CheckError> {
        let groups = self.engine.groups().map_err(pob)?;
        let defence: Defence = self.engine.defence().map_err(pob)?;
        let sources = self.engine.breakdown().map_err(pob)?;
        let (weapon, scaling) = match weapon_text(&self.build.xml) {
            Some(text) => (item_name(&text), self.scaling(&text)?),
            None => (None, Vec::new()),
        };
        let build = self.build.clone();
        // Nur Zugabe: ohne Startwerte bleibt das Profil brauchbar.
        let start = self.helpers.submit(naked(&build.xml).map(|xml| {
            move |engine: &mut Engine| {
                stats(engine, &xml)
                    .inspect_err(|e| tracing::warn!("Startwerte: {e}"))
                    .ok()
                    .map(|s| Sheet::from(&s))
            }
        }));
        let development = development(&mut self.engine, &build, &self.main);
        let start = self.helpers.finish(&mut self.engine, start);
        // Danach muss wieder der echte Build geladen sein, auch nach einem Fehler.
        self.engine.load(&build.xml, &[]).map_err(pob)?;
        let (damage, life) = development?;
        let start = start?.into_iter().flatten().next();
        Ok(Profile {
            class: build.class,
            level: build.level,
            now: Sheet::from(&defence.stats),
            start,
            max_hit: defence.max_hit,
            skills: skills(groups),
            weapon,
            scaling,
            damage,
            life,
            sources: flatten(sources),
        })
    }

    fn scaling(&self, weapon: &str) -> Result<Vec<Scaling>, CheckError> {
        let dps = |text: &str| -> Result<Option<f64>, CheckError> {
            let compared = self.engine.item(text).map_err(pob)?;
            Ok(compared
                .slots
                .iter()
                .find(|s| s.slot == "Weapon 1")
                .map(|s| s.stats.dps))
        };
        let Some(base) = dps(weapon)?.filter(|d| *d > 0.0) else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for line in WEAPON_MODS {
            if let Some(with) = dps(&format!("{weapon}\n{line}"))? {
                let gain = (with / base - 1.0) * 100.0;
                if gain >= 0.1 {
                    out.push(Scaling {
                        text: line.to_owned(),
                        dps_percent: gain,
                    });
                }
            }
        }
        out.sort_by(|a, b| b.dps_percent.total_cmp(&a.dps_percent));
        Ok(out)
    }
}

type Development = (Option<DamageCurve>, Vec<LifePoint>);

fn stats(engine: &mut Engine, xml: &str) -> Result<Stats, CheckError> {
    engine.load(xml, &[]).map_err(pob)?;
    Ok(engine.defence().map_err(pob)?.stats)
}

fn development(engine: &mut Engine, build: &Build, main: &(usize, String)) -> Result<Development, CheckError> {
    let gem = main_gem(&build.xml, main.0).or_else(|| item_skill(&build.xml, &main.1, 0));
    let gem_levels = gem.as_ref().map_or(Vec::new(), |g| {
        steps(&GEM_LEVELS, &[g.level, g.level.saturating_add(1)])
    });
    let levels = steps(&LEVELS, &[build.level]);
    let curves = engine.curves(main.0, &gem_levels, &levels).map_err(pob)?;
    let damage = match gem {
        Some(gem) => {
            let dps = if curves.gem.is_empty() {
                // Die Stufe steht am Item, also muss es neu gelesen werden.
                let mut at = |level: &u32| stats(engine, &replaced(&build.xml, gem.at, *level)).map(|s| s.dps);
                gem_levels.iter().map(&mut at).collect::<Result<Vec<_>, _>>()?
            } else {
                curves.gem.iter().map(|s| s.dps).collect()
            };
            let point = |(gem_level, dps)| DamagePoint { gem_level, dps };
            Some(DamageCurve {
                gem: gem.name,
                gem_level: gem.level,
                points: gem_levels.into_iter().zip(dps).map(point).collect(),
            })
        }
        None => None,
    };
    let life = levels.into_iter().zip(&curves.char).map(|(level, s)| LifePoint {
        level,
        life: s.life,
        ehp: s.ehp,
    });
    let life = life.collect();
    Ok((damage, life))
}

fn steps(fixed: &[u32], own: &[u32]) -> Vec<u32> {
    let mut all = [fixed, own].concat();
    all.sort_unstable();
    all.dedup();
    all
}

fn skills(groups: Vec<GroupCalc>) -> Vec<Skill> {
    let mut out: Vec<Skill> = groups
        .into_iter()
        .filter(|g| g.error.is_none())
        .map(|g| {
            let total: f64 = g.hit.iter().sum();
            Skill {
                name: if g.skill.is_empty() { g.label } else { g.skill },
                weapon_set: g.weapon_set,
                dps: g.combined_dps + g.minion_dps,
                hit_dps: g.hit_dps,
                dot_dps: g.dot_dps + g.ignite_dps + g.bleed_dps + g.poison_dps,
                minion_dps: g.minion_dps,
                per_second: g.info.speed,
                crit_chance: g.info.crit_chance,
                crit_multi: g.info.crit_multi * 100.0,
                split: g.hit.map(|h| if total > 0.0 { h / total * 100.0 } else { 0.0 }),
            }
        })
        .filter(|s| s.dps > 0.0)
        .collect();
    out.sort_by(|a, b| b.dps.total_cmp(&a.dps));
    out
}

fn flatten(sources: Vec<StatSources>) -> Vec<Source> {
    sources
        .into_iter()
        .flat_map(|s| {
            s.rows.into_iter().map(move |r| Source {
                stat: s.key.clone(),
                kind: r.kind,
                from: r.source,
                name: r.name,
                value: r.value,
            })
        })
        .collect()
}

/// Der Wert eines Attributs im Tag, das mit `tag` beginnt: (Anfang, Ende) im Text.
fn attribute(xml: &str, tag: &str, name: &str) -> Option<(usize, usize)> {
    let start = xml.find(tag)?;
    let end = start + xml[start..].find('>')?;
    let key = format!(" {name}=\"");
    let from = start + xml[start..end].find(&key)? + key.len();
    let to = from + xml[from..end].find('"')?;
    Some((from, to))
}

fn replaced(xml: &str, (from, to): (usize, usize), value: u32) -> String {
    format!("{}{value}{}", &xml[..from], &xml[to..])
}

struct MainGem {
    name: String,
    level: u32,
    /// Wo die Stufe im Build steht.
    at: (usize, usize),
}

/// Die aktive Gemme der Hauptgruppe oder die Stufe des Skills am Item, das ihn gewährt.
fn main_gem(xml: &str, main: usize) -> Option<MainGem> {
    let value = |tag, name| attribute(xml, tag, name).map(|(a, b)| &xml[a..b]);
    let set = value("<Skills ", "activeSkillSet").unwrap_or("1");
    let from = xml
        .match_indices("<SkillSet ")
        .map(|(i, _)| i)
        .find(|i| attribute(&xml[*i..], "<SkillSet ", "id").is_some_and(|(a, b)| &xml[i + a..i + b] == set))
        .or_else(|| xml.find("<Skills "))?;
    let to = from
        + xml[from..]
            .find("</SkillSet>")
            .or_else(|| xml[from..].find("</Skills>"))?;
    let group = from + xml[from..to].match_indices("<Skill ").nth(main.checked_sub(1)?)?.0;
    let end = group + xml[group..to].find("</Skill>")?;
    let gem = xml[group..end]
        .match_indices("<Gem ")
        .map(|(i, _)| group + i)
        .find(|i| {
            attribute(&xml[*i..end], "<Gem ", "skillId").is_some_and(|(a, b)| !xml[i + a..i + b].starts_with("Support"))
        })?;
    let (a, b) = attribute(&xml[gem..end], "<Gem ", "level")?;
    let at = (gem + a, gem + b);
    let (a, b) = attribute(&xml[gem..end], "<Gem ", "nameSpec")?;
    let name = xml[gem + a..gem + b].to_owned();
    let level = xml[at.0..at.1].parse().ok()?;
    // Skills aus Items folgen dem Item, die Gemme daneben ist nur eine Kopie.
    if attribute(&xml[group..end], "<Skill ", "source").is_some() {
        return item_skill(xml, &name, level);
    }
    Some(MainGem { name, level, at })
}

/// Ein von einem Item gewährter Skill. `level` gilt, wenn das Item nur einen Bereich nennt.
fn item_skill(xml: &str, name: &str, level: u32) -> Option<MainGem> {
    if name.is_empty() {
        return None;
    }
    let key = "Grants Skill: Level ";
    xml.match_indices(key).find_map(|(i, _)| {
        let from = i + key.len();
        let line = xml[from..].lines().next()?;
        let to = line.strip_suffix(name)?.trim_end().len();
        let own = line[..to].parse().unwrap_or(level);
        (own > 0).then(|| MainGem {
            name: name.to_owned(),
            level: own,
            at: (from, from + to),
        })
    })
}

fn naked(xml: &str) -> Option<String> {
    let value = |tag, name| attribute(xml, tag, name).map(|(a, b)| &xml[a..b]);
    let class = value("<Build ", "className")?;
    let version = value("<Build ", "targetVersion").unwrap_or("0_1");
    let tree = value("<Spec ", "treeVersion")?;
    let id = value("<Spec ", "classId")?;
    let internal = value("<Spec ", "classInternalId").map_or(String::new(), |v| format!(" classInternalId=\"{v}\""));
    Some(format!(
        "<PathOfBuilding2><Build level=\"1\" targetVersion=\"{version}\" className=\"{class}\" \
         ascendClassName=\"None\" mainSocketGroup=\"1\" characterLevelAutoMode=\"false\" viewMode=\"TREE\"></Build>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"{tree}\" classId=\"{id}\"{internal} ascendClassId=\"0\" nodes=\"\">\
         </Spec></Tree><Config activeConfigSet=\"1\"><ConfigSet id=\"1\"><Input name=\"resistancePenalty\" number=\"0\"/>\
         </ConfigSet></Config></PathOfBuilding2>"
    ))
}

/// Item-Text der getragenen Hauptwaffe aus dem Build.
fn weapon_text(xml: &str) -> Option<String> {
    let items = &xml[xml.find("<Items ")?..];
    let set = attribute(items, "<Items ", "activeItemSet").map_or("1", |(a, b)| &items[a..b]);
    // Ohne passenden Satz (alte Builds) gilt der erste Platz.
    let slots = items
        .match_indices("<ItemSet ")
        .map(|(i, _)| &items[i..])
        .find(|s| attribute(s, "<ItemSet ", "id").is_some_and(|(a, b)| &s[a..b] == set))
        .unwrap_or(items);
    let slot = slots
        .match_indices("<Slot ")
        .map(|(i, _)| &slots[i..])
        .find(|s| attribute(s, "<Slot ", "name").is_some_and(|(a, b)| &s[a..b] == "Weapon 1"))?;
    let (a, b) = attribute(slot, "<Slot ", "itemId")?;
    let id = &slot[a..b];
    let item = items
        .match_indices("<Item ")
        .map(|(i, _)| &items[i..])
        .find(|s| attribute(s, "<Item ", "id").is_some_and(|(a, b)| &s[a..b] == id))?;
    let body = &item[item.find('>')? + 1..];
    let body = &body[..body.find("</Item>")?];
    let text: Vec<&str> = body
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('<'))
        .collect();
    Some(
        text.join("\n")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&apos;", "'")
            .replace("&amp;", "&"),
    )
}

fn item_name(text: &str) -> Option<String> {
    text.lines().nth(1).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<PathOfBuilding2><Build level="12" className="Witch"/><Items activeItemSet="2">
        <Item id="1">
          Rarity: RARE
          Wrong
        </Item><Item id="7">
          Rarity: RARE
          Doom &amp; Gloom
          Chiming Staff
          <ModRange id="1" range="0.5"/>
        </Item>
        <ItemSet id="1"><Slot name="Weapon 1" itemId="1"/></ItemSet>
        <ItemSet id="2"><Slot name="Weapon 2" itemId="1"/><Slot name="Weapon 1" itemId="7"/></ItemSet>
        </Items></PathOfBuilding2>"#;

    #[test]
    fn the_weapon_comes_from_the_active_item_set() {
        let text = weapon_text(XML).unwrap();
        assert_eq!(text, "Rarity: RARE\nDoom & Gloom\nChiming Staff");
        assert_eq!(item_name(&text).unwrap(), "Doom & Gloom");
    }

    #[test]
    fn only_the_character_level_changes() {
        let at = attribute(XML, "<Build ", "level").unwrap();
        assert_eq!(replaced(XML, at, 90), XML.replace("level=\"12\"", "level=\"90\""));
    }

    #[test]
    fn the_main_gem_skips_supports_and_other_groups() {
        let xml = r#"<Build mainSocketGroup="2"/><Skills activeSkillSet="2">
            <SkillSet id="1"><Skill enabled="true"><Gem nameSpec="A" skillId="APlayer" level="3"/></Skill></SkillSet>
            <SkillSet id="2"><Skill enabled="true"><Gem nameSpec="B" skillId="BPlayer" level="4"/></Skill>
            <Skill enabled="true"><Gem nameSpec="S" skillId="SupportX" level="1"/><Gem nameSpec="C" skillId="CPlayer" level="5"/></Skill>
            </SkillSet></Skills>"#;
        let gem = main_gem(xml, 2).unwrap();
        assert_eq!((gem.name.as_str(), gem.level), ("C", 5));
        assert_eq!(&xml[gem.at.0..gem.at.1], "5");
        assert!(main_gem(xml, 9).is_none());
    }

    #[test]
    fn skills_from_items_follow_the_item() {
        let xml = "<Item id=\"5\">\nRadiant Grief\nGrants Skill: Level 12 Radiance\n{range:0.5}Grants Skill: Level (1-20) Solar Orb\n</Item>\
            <SkillSet id=\"1\"><Skill source=\"Item:5:Radiant Grief\"><Gem skillId=\"RadiancePlayer\" nameSpec=\"Radiance\" level=\"3\"/></Skill></SkillSet>";
        let gem = main_gem(xml, 1).unwrap();
        assert_eq!((gem.name.as_str(), gem.level), ("Radiance", 12));
        assert!(replaced(xml, gem.at, 20).contains("Grants Skill: Level 20 Radiance"));
        let range = item_skill(xml, "Solar Orb", 6).unwrap();
        assert_eq!(range.level, 6);
        assert!(replaced(xml, range.at, 7).contains("Grants Skill: Level 7 Solar Orb"));
        assert!(item_skill(xml, "Orb", 6).is_none_or(|g| g.name == "Orb"));
        assert!(item_skill(xml, "", 6).is_none());
    }
}
