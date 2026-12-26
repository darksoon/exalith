//! Attribute: was ein Item selbst gibt, zählt nicht für seine eigene Anforderung, und ein Tausch darf
//! keinem anderen Item die Attribute nehmen.

use exalith_core::build;
use exalith_core::check::Character;
use exalith_core::verdict::{Attribute, Reason};
use valtrix_poe_data::item::Requirements;

const RING: &str = "Rarity: RARE\nAlt\nIron Ring\nItem Level: 80\n+120 to Strength";
/// Braucht mehr Stärke, als die Figur ohne den Ring hat.
const SWORD: &str = "Rarity: RARE\nSchwer\nGreatsword\nItem Level: 80";

fn character() -> Character {
    let xml = format!(
        "<PathOfBuilding2><Build level=\"90\" targetVersion=\"0_1\" className=\"Witch\" ascendClassName=\"None\" \
         mainSocketGroup=\"1\"></Build><Items activeItemSet=\"1\"><Item id=\"1\">\n{RING}\n</Item><Item id=\"2\">\n{SWORD}\n\
         </Item><ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/><Slot name=\"Weapon 1\" itemId=\"2\"/></ItemSet></Items>\
         <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"></SkillSet></Skills><Tree activeSpec=\"1\"><Spec \
         treeVersion=\"1_0\" classId=\"1\" classInternalId=\"1\" ascendClassId=\"0\" nodes=\"44871\"></Spec></Tree>\
         </PathOfBuilding2>"
    );
    Character::new(build::load(&xml).unwrap()).unwrap()
}

/// Was fehlt, wenn dieses Item an den Platz kommt.
fn missing(c: &Character, base: &str, line: &str, slot: &str, needs: &Requirements) -> Vec<(Attribute, f64)> {
    let text = format!("Rarity: Rare\nNeu\n{base}\n--------\nItem Level: 80\n--------\n{line}");
    let fits = c.fits(&text, needs).unwrap();
    let fit = fits.into_iter().find(|f| f.slot == slot).unwrap();
    fit.missing
        .into_iter()
        .filter_map(|r| match r {
            Reason::NeedsAttribute { attribute, missing } => Some((attribute, missing)),
            _ => None,
        })
        .collect()
}

#[test]
fn swaps_keep_everything_wearable() {
    let test = || {
        let c = character();
        let none = Requirements::default();
        let with = |line| missing(&c, "Iron Ring", line, "Ring 1", &none);
        // Das Schwert verliert die Stärke des alten Rings.
        let lost = with("+20 to maximum Mana");
        assert!(matches!(lost[..], [(Attribute::Strength, m)] if m > 0.0), "{lost:?}");
        assert_eq!(with("+120 to Strength"), []);

        // Der eigene Bonus hilft nicht beim Anlegen.
        let needs = Requirements { dex: Some(20), ..none };
        let own = missing(&c, "Iron Ring", "+40 to Dexterity", "Ring 2", &needs);
        assert!(matches!(own[..], [(Attribute::Dexterity, m)] if m > 0.0), "{own:?}");
    };
    let thread = std::thread::Builder::new().stack_size(exalith_core::STACK_SIZE);
    thread.spawn(test).unwrap().join().unwrap();
}
