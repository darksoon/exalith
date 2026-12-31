//! Derived numbers from an item's properties block: weapon DPS and defences.
//! Everything is computed from what the game printed; nothing is guessed.

use crate::item::ItemData;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WeaponStats {
    pub physical: Option<(f64, f64)>,
    /// Sum of all elemental damage ranges.
    pub elemental: Option<(f64, f64)>,
    pub chaos: Option<(f64, f64)>,
    pub aps: Option<f64>,
    /// Percent, e.g. 5.0 for 5.00%.
    pub crit: Option<f64>,
    pub physical_dps: f64,
    pub elemental_dps: f64,
    pub chaos_dps: f64,
    /// Physical DPS if the item had 20% quality (only when it has less and is not corrupted).
    pub physical_dps_q20: Option<f64>,
}

impl WeaponStats {
    pub fn total_dps(&self) -> f64 {
        self.physical_dps + self.elemental_dps + self.chaos_dps
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DefenceStats {
    pub armour: Option<f64>,
    pub evasion: Option<f64>,
    pub energy_shield: Option<f64>,
    /// Percent.
    pub block: Option<f64>,
    pub spirit: Option<f64>,
}

impl DefenceStats {
    pub fn is_empty(&self) -> bool {
        self.armour.is_none()
            && self.evasion.is_none()
            && self.energy_shield.is_none()
            && self.block.is_none()
            && self.spirit.is_none()
    }
}

fn number(s: &str) -> Option<f64> {
    let t: String = s
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    t.trim_matches('-').parse().ok()
}

/// All `a-b` ranges in a property value (`27-36 (fire), 9-13 (cold)`).
fn ranges(v: &str) -> Vec<(f64, f64)> {
    v.split(',')
        .filter_map(|part| {
            let part = part.split('(').next()?.trim();
            let (a, b) = part.split_once('-')?;
            Some((number(a)?, number(b)?))
        })
        .collect()
}

fn sum(rs: &[(f64, f64)]) -> Option<(f64, f64)> {
    (!rs.is_empty()).then(|| rs.iter().fold((0.0, 0.0), |acc, r| (acc.0 + r.0, acc.1 + r.1)))
}

impl ItemData {
    fn prop(&self, name: &str) -> Option<&str> {
        self.properties
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(name))
            .and_then(|p| p.value.as_deref())
    }

    /// Weapon numbers, if the item has a physical/elemental damage line and attack speed.
    pub fn weapon_stats(&self) -> Option<WeaponStats> {
        let aps = self.prop("Attacks per Second").and_then(number);
        let physical = self.prop("Physical Damage").map(ranges).and_then(|r| sum(&r));
        let mut ele = self.prop("Elemental Damage").map(ranges).unwrap_or_default();
        for name in ["Fire Damage", "Cold Damage", "Lightning Damage"] {
            ele.extend(self.prop(name).map(ranges).unwrap_or_default());
        }
        let elemental = sum(&ele);
        let chaos = self.prop("Chaos Damage").map(ranges).and_then(|r| sum(&r));
        if physical.is_none() && elemental.is_none() && chaos.is_none() {
            return None;
        }
        let crit = self.prop("Critical Hit Chance").and_then(number);
        let dps = |r: Option<(f64, f64)>| match (r, aps) {
            (Some((a, b)), Some(s)) => (a + b) / 2.0 * s,
            _ => 0.0,
        };
        let physical_dps = dps(physical);

        let physical_dps_q20 = self
            .lift_to_q20()
            .filter(|_| physical_dps > 0.0)
            .map(|lift| physical_dps * lift);

        Some(WeaponStats {
            physical,
            elemental,
            chaos,
            aps,
            crit,
            physical_dps,
            elemental_dps: dps(elemental),
            chaos_dps: dps(chaos),
            physical_dps_q20,
        })
    }

    /// What brings a physical damage or defence number up to 20% quality, when quality can
    /// still be added. It multiplies the finished number, so modifiers do not matter.
    fn lift_to_q20(&self) -> Option<f64> {
        let quality = f64::from(self.quality.unwrap_or(0).max(0));
        let fixed = self.flags.corrupted || self.flags.mirrored || self.flags.sanctified;
        (quality < 20.0 && !fixed).then(|| 1.2 / (1.0 + quality / 100.0))
    }

    /// The numbers the trade site filters by: it counts every item that is not corrupted
    /// with at least 20% quality.
    pub fn trade_weapon_stats(&self) -> Option<WeaponStats> {
        let mut w = self.weapon_stats()?;
        w.physical_dps = w.physical_dps_q20.unwrap_or(w.physical_dps);
        Some(w)
    }

    /// See [`Self::trade_weapon_stats`].
    pub fn trade_defence_stats(&self) -> DefenceStats {
        let mut d = self.defence_stats();
        if let Some(lift) = self.lift_to_q20() {
            for n in [&mut d.armour, &mut d.evasion, &mut d.energy_shield].into_iter().flatten() {
                *n *= lift;
            }
        }
        d
    }

    pub fn defence_stats(&self) -> DefenceStats {
        DefenceStats {
            armour: self.prop("Armour").and_then(number),
            evasion: self.prop("Evasion Rating").and_then(number),
            energy_shield: self.prop("Energy Shield").and_then(number),
            block: self.prop("Block chance").and_then(number),
            spirit: self.prop("Spirit").and_then(number),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::parse_item;

    fn fixture(name: &str) -> crate::ItemData {
        let p = format!(
            "{}/../../tests/fixtures/items/ee2/{name}.txt",
            env!("CARGO_MANIFEST_DIR")
        );
        parse_item(&std::fs::read_to_string(p).unwrap()).unwrap().item
    }

    #[test]
    fn bow_dps() {
        // Physical 36-61, elemental 27-36 + 9-13 + 5-82, 1.20 APS.
        let w = fixture("RareItem").weapon_stats().unwrap();
        assert!((w.physical_dps - 58.2).abs() < 0.01);
        assert!((w.elemental_dps - 103.2).abs() < 0.01);
        assert!((w.total_dps() - 161.4).abs() < 0.01);
        assert_eq!(w.crit, Some(5.0));
        // No quality, no increased physical: Q20 adds 20%.
        assert!((w.physical_dps_q20.unwrap() - 58.2 * 1.2).abs() < 0.01);
    }

    /// Numbers of a listing the trade site gave out itself (31.12.2026): `extended.pdps` was 187.
    #[test]
    fn the_trade_site_counts_with_full_quality() {
        let maul = |more: &str| {
            let text = format!(
                "Item Class: Two Hand Maces\nRarity: Rare\nMiracle Blow\nForge Maul\n--------\nPhysical Damage: 101-182 (augmented)\nCritical Hit Chance: 5.00%\nAttacks per Second: 1.10\n--------\nRequires: Level 25, 23 Str\n--------\nItem Level: 30\n--------\n84% increased Physical Damage\nAdds 33 to 69 Physical Damage{more}"
            );
            parse_item(&text).unwrap().item.trade_weapon_stats().unwrap().physical_dps
        };
        assert!((maul("") - 187.0).abs() < 0.3);
        assert!((maul("\n--------\nCorrupted") - 155.65).abs() < 0.01);
    }

    #[test]
    fn armour_defences() {
        let it = fixture("ArmourHighValueRareItem");
        assert!(it.weapon_stats().is_none());
        assert_eq!(it.defence_stats().armour, Some(3075.0));
        let helm = fixture("BloodMagicHelmet").defence_stats();
        assert_eq!((helm.evasion, helm.energy_shield), (Some(63.0), Some(32.0)));
    }
}
