//! Zweihandwaffen: was die andere Hand verliert, steht dabei, und der Planer sucht dort nichts.

use exalith_core::build;
use exalith_core::check::Character;
use valtrix_poe_data::item::Requirements;

fn with(weapons: &[&str]) -> Character {
    let items: String = weapons
        .iter()
        .enumerate()
        .map(|(i, w)| {
            format!(
                "<Item id=\"{0}\">\nRarity: RARE\nAlt {0}\n{w}\nItem Level: 80\n</Item>",
                i + 1
            )
        })
        .collect();
    let slots: String = (1..=weapons.len())
        .map(|i| format!("<Slot name=\"Weapon {i}\" itemId=\"{i}\"/>"))
        .collect();
    let xml = format!(
        "<PathOfBuilding2><Build level=\"70\" targetVersion=\"0_1\" className=\"Witch\" ascendClassName=\"None\" \
         mainSocketGroup=\"1\"></Build><Items activeItemSet=\"1\">{items}<ItemSet id=\"1\">{slots}</ItemSet></Items>\
         <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"></SkillSet></Skills><Tree activeSpec=\"1\"><Spec \
         treeVersion=\"1_0\" classId=\"1\" classInternalId=\"1\" ascendClassId=\"0\" nodes=\"44871\"></Spec></Tree>\
         </PathOfBuilding2>"
    );
    Character::new(build::load(&xml).unwrap()).unwrap()
}

fn replaced(c: &Character, base: &str) -> Option<String> {
    let text = format!("Rarity: Rare\nNeu\n{base}\n--------\nItem Level: 80\n--------\n+20 to maximum Mana");
    let fits = c.fits(&text, &Requirements::default()).unwrap();
    fits.into_iter().find(|f| f.slot == "Weapon 1").unwrap().replaces
}

fn calculate(test: fn()) {
    let thread = std::thread::Builder::new().stack_size(exalith_core::STACK_SIZE);
    thread.spawn(test).unwrap().join().unwrap();
}

#[test]
fn a_staff_costs_both_hands() {
    calculate(|| {
        let c = with(&["Bone Wand", "Twig Focus"]);
        let both = replaced(&c, "Ashen Staff").unwrap();
        assert!(both.contains("Alt 1") && both.contains("Alt 2"), "{both}");
        let one = replaced(&c, "Bone Wand").unwrap();
        assert!(one.contains("Alt 1") && !one.contains("Alt 2"), "{one}");
    });
}

#[test]
fn nothing_goes_beside_a_staff() {
    calculate(|| assert_eq!(with(&["Ashen Staff"]).trade_category("Weapon 2"), ""));
}

#[test]
fn a_focus_goes_beside_a_wand() {
    calculate(|| assert_eq!(with(&["Bone Wand"]).trade_category("Weapon 2"), "armour.focus"));
}

#[test]
fn a_second_weapon_goes_beside_a_club() {
    calculate(|| assert_eq!(with(&["Wooden Club"]).trade_category("Weapon 2"), "weapon.one"));
}
