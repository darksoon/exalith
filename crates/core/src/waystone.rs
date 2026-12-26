//! Wegsteine: was die Eigenschaften der Karte mit dem eigenen Build machen.
//! Path of Building rechnet jede Zeile einmal allein und dann alle zusammen.

use valtrix_pobcalc::{MapMod, Stats};

use crate::check::{Character, CheckError, pob};
use crate::text::Lang;

/// Ab so viel weniger Überleben oder Schaden (Prozent) gilt eine Karte als gefährlich.
const DANGER: f64 = -20.0;
/// Kleinere Verluste sind Rauschen.
const NOTABLE: f64 = -1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Effect {
    MaxResist,
    Damage,
    Extra(&'static str),
    Penetration,
    CritChance,
    CritDamage,
    Speed,
    MonsterResist,
    MonsterLife,
    /// Spürbar, aber nicht in einer Zahl zu fassen.
    Felt,
}
use Effect::*;

/// Alle Zeilen, die dem Spieler gefährlich werden, wie das Spiel sie schreibt.
/// `#` steht für die Zahl.
const LINES: [(&str, &str, Effect); 27] = [
    ("#% increased Monster Damage", "#% erhöhter Monsterschaden", Damage),
    ("#% more Monster Life", "#% mehr Monsterleben", MonsterLife),
    (
        "Monster Damage Penetrates #% Elemental Resistances",
        "Monsterschaden durchdringt #% Elementarwiderstände",
        Penetration,
    ),
    (
        "Monsters Break Armour equal to #% of Physical Damage dealt",
        "Monster zerbrechen Rüstung in Höhe von #% des verursachten physischen Schadens",
        Felt,
    ),
    (
        "Monsters deal #% of Damage as Extra Chaos",
        "Monster verursachen #% des Schadens als extra Chaosschaden",
        Extra("DamageGainAsChaos"),
    ),
    (
        "Monsters deal #% of Damage as Extra Cold",
        "Monster verursachen #% des Schadens als extra Kälteschaden",
        Extra("DamageGainAsCold"),
    ),
    (
        "Monsters deal #% of Damage as Extra Fire",
        "Monster verursachen #% des Schadens als extra Feuerschaden",
        Extra("DamageGainAsFire"),
    ),
    (
        "Monsters deal #% of Damage as Extra Lightning",
        "Monster verursachen #% des Schadens als extra Blitzschaden",
        Extra("DamageGainAsLightning"),
    ),
    (
        "Monsters have #% chance to inflict Bleeding on Hit",
        "Monster haben #% Chance, bei Treffer Bluten zu verursachen",
        Felt,
    ),
    (
        "Monsters have #% chance to Poison on Hit",
        "Monster haben #% Chance, bei Treffer zu vergiften",
        Felt,
    ),
    (
        "Monsters have #% increased Attack, Cast and Movement Speed",
        "Monster haben #% erhöhte Angriffs-, Zauber- und Bewegungsgeschwindigkeit",
        Speed,
    ),
    (
        "Monsters have #% increased Critical Hit Chance",
        "Monster haben #% erhöhte kritische Trefferchance",
        CritChance,
    ),
    (
        "Monsters have +#% Critical Damage Bonus",
        "Monster haben +#% zu Bonus für kritische Treffer",
        CritDamage,
    ),
    (
        "Monsters have #% increased Stun Buildup",
        "Monster haben #% erhöhten Betäubungsaufbau",
        Felt,
    ),
    (
        "#% less effect of Curses on Monsters",
        "#% weniger Wirkung von Flüchen auf Monster",
        Felt,
    ),
    (
        "+#% Monster Elemental Resistances",
        "+#% zu Monster-Elementarwiderständen",
        MonsterResist,
    ),
    (
        "-#% maximum Player Resistances",
        "-#% maximale Spielerwiderstände",
        MaxResist,
    ),
    (
        "Area has patches of Chilled Ground",
        "Gebiet hat stellenweise unterkühlenden Boden",
        Felt,
    ),
    (
        "Area has patches of Ignited Ground",
        "Gebiet hat stellenweise entzündeten Boden",
        Felt,
    ),
    (
        "Area has patches of Shocked Ground",
        "Gebiet hat stellenweise schockenden Boden",
        Felt,
    ),
    (
        "Monster have #% increased Elemental Ailment Application",
        "Monster haben #% erhöhte Anwendung von elementaren Beeinträchtigungen",
        Felt,
    ),
    (
        "Players are periodically Cursed with Elemental Weakness",
        "Spieler werden periodisch verflucht mit Elementarempfindlichkeit",
        Felt,
    ),
    (
        "Players are periodically Cursed with Enfeeble",
        "Spieler werden periodisch verflucht mit Schwächen",
        Felt,
    ),
    (
        "Players are periodically Cursed with Temporal Chains",
        "Spieler werden periodisch verflucht mit Fesseln der Zeit",
        Felt,
    ),
    (
        "Players gain #% reduced Flask Charges",
        "Spieler erhalten #% verringerte Fläschchenfüllungen",
        Felt,
    ),
    (
        "Players have #% less Cooldown Recovery Rate",
        "Spieler haben #% weniger Abklingzeit-Rate",
        Felt,
    ),
    (
        "Players have #% less Recovery Rate of Life and Energy Shield",
        "Spieler haben #% weniger Lebens-, Mana- und Energieschild-Wiederherstellungsrate",
        Felt,
    ),
];

/// Eine erkannte Zeile mit ihrer Zahl.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Read {
    line: usize,
    value: f64,
}

/// Wie sich eine Zeile auf den Build auswirkt, in Prozent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    read: Read,
    pub survival: f64,
    pub damage: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Waystone {
    /// Das Schlimmste zuerst.
    pub hits: Vec<Hit>,
    felt: Vec<Read>,
    /// Alles zusammen.
    pub survival: f64,
    pub damage: f64,
}

impl Read {
    fn text(self, lang: Lang) -> String {
        let (en, de, _) = LINES[self.line];
        lang.pick(de, en).replace('#', &lang.number(self.value))
    }
}

impl Hit {
    pub fn text(&self, lang: Lang) -> String {
        self.read.text(lang)
    }
}

impl Waystone {
    pub fn dangerous(&self) -> bool {
        self.survival <= DANGER || self.damage <= DANGER
    }

    /// Zeilen, die man kennen sollte, für die es aber keine Zahl gibt.
    pub fn felt(&self, lang: Lang) -> Vec<String> {
        self.felt.iter().map(|r| r.text(lang)).collect()
    }
}

/// Nur Buchstaben zählen: Zahl, Spanne in Klammern und Vorzeichen schreibt das Spiel je nach Ansicht anders.
fn key(line: &str) -> String {
    let mut depth = 0u32;
    line.split('—')
        .next()
        .unwrap_or_default()
        .chars()
        .filter(|c| {
            match c {
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                _ => {}
            }
            depth == 0 && c.is_alphabetic()
        })
        .flat_map(char::to_lowercase)
        .collect()
}

fn number(line: &str) -> f64 {
    line.split(|c: char| !c.is_ascii_digit())
        .find(|n| !n.is_empty())
        .and_then(|n| n.parse().ok())
        .unwrap_or(0.0)
}

/// Jede Eigenschaft einmal: steht sie doppelt da, zählen die Werte zusammen.
fn read(text: &str) -> Vec<Read> {
    let mut out: Vec<Read> = Vec::new();
    for l in text.lines() {
        let wanted = key(l);
        let same = |(en, de, _): &(&str, &str, _)| key(en) == wanted || key(de) == wanted;
        let Some(line) = LINES.iter().position(same) else {
            continue;
        };
        let value = number(l);
        match out.iter_mut().find(|r| r.line == line) {
            Some(r) => r.value += value,
            None => out.push(Read { line, value }),
        }
    }
    out
}

fn mods(read: Read) -> Vec<MapMod> {
    let v = read.value;
    let enemy = |name, kind| vec![MapMod::enemy(name, kind, v)];
    match LINES[read.line].2 {
        MaxResist => ["FireResistMax", "ColdResistMax", "LightningResistMax", "ChaosResistMax"]
            .map(|name| MapMod::player(name, "BASE", -v))
            .to_vec(),
        Damage => enemy("Damage", "INC"),
        Extra(name) => enemy(name, "BASE"),
        Penetration => ["enemyFirePen", "enemyColdPen", "enemyLightningPen"]
            .map(|name| MapMod::input(name, v))
            .to_vec(),
        CritChance => enemy("CritChance", "INC"),
        CritDamage => enemy("CritMultiplier", "BASE"),
        Speed => enemy("Speed", "INC"),
        MonsterResist => enemy("ElementalResist", "BASE"),
        MonsterLife | Felt => Vec::new(),
    }
}

impl Character {
    /// `None`, wenn auf dem Stein nichts Gefährliches steht, das wir kennen.
    pub fn waystone(&self, text: &str) -> Result<Option<Waystone>, CheckError> {
        let lines = read(text);
        if lines.is_empty() {
            return Ok(None);
        }
        let (felt, counted): (Vec<Read>, Vec<Read>) = lines.into_iter().partition(|r| LINES[r.line].2 == Felt);
        let base = self.engine.map(&[]).map_err(pob)?;
        let effect = |reads: &[Read]| -> Result<(f64, f64), CheckError> {
            let all: Vec<MapMod> = reads.iter().copied().flat_map(mods).collect();
            let now = self.engine.map(&all).map_err(pob)?;
            // Mehr Leben der Monster heißt: jeder Kampf dauert entsprechend länger.
            let slower: f64 = reads
                .iter()
                .filter(|r| LINES[r.line].2 == MonsterLife)
                .map(|r| 100.0 / (100.0 + r.value))
                .product();
            Ok(change(&base, &now, slower))
        };
        let mut hits = Vec::new();
        for read in &counted {
            let (survival, damage) = effect(&[*read])?;
            if survival <= NOTABLE || damage <= NOTABLE {
                hits.push(Hit {
                    read: *read,
                    survival,
                    damage,
                });
            }
        }
        hits.sort_by(|a, b| (a.survival + a.damage).total_cmp(&(b.survival + b.damage)));
        let (survival, damage) = effect(&counted)?;
        Ok(Some(Waystone {
            hits,
            felt,
            survival,
            damage,
        }))
    }
}

fn change(old: &Stats, new: &Stats, slower: f64) -> (f64, f64) {
    let pct = |old: f64, new: f64| if old > 0.0 { (new / old - 1.0) * 100.0 } else { 0.0 };
    let dps = |s: &Stats| if old.dps > 0.0 { s.dps } else { s.full_dps };
    (pct(old.ehp, new.ehp), pct(dps(old), dps(new) * slower))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_read_in_both_languages_and_every_view() {
        let one = |line: &str| read(line).first().map(|r| (LINES[r.line].2, r.value));
        assert_eq!(one("-6% maximum Player Resistances"), Some((MaxResist, 6.0)));
        assert_eq!(one("-6% maximale Spielerwiderstände"), Some((MaxResist, 6.0)));
        assert_eq!(one("28(26-30)% increased Monster Damage"), Some((Damage, 28.0)));
        assert_eq!(
            one("Area has patches of Shocked Ground — Unscalable Value"),
            Some((Felt, 0.0))
        );
        assert_eq!(
            one("Monster verursachen 12% des Schadens als extra Kälteschaden"),
            Some((Extra("DamageGainAsCold"), 12.0))
        );
        assert_eq!(one("Map contains 2 additional Shrines"), None);
    }

    #[test]
    fn a_repeated_line_is_one_line() {
        let all = read(&"-6% maximum Player Resistances\n".repeat(3));
        assert_eq!((all.len(), all[0].value), (1, 18.0));
    }

    #[test]
    fn no_two_lines_share_a_key() {
        let mut keys: Vec<String> = LINES.iter().flat_map(|(en, de, _)| [key(en), key(de)]).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), LINES.len() * 2);
    }
}
