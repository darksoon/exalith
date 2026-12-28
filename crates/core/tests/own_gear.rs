//! Ein neues Item wird mit dem getragenen unter gleichen Bedingungen verglichen.

use exalith_core::build;
use exalith_core::check::Character;
use exalith_core::verdict::{Fit, Yours};
use valtrix_poe_data::client_lang::to_english;
use valtrix_poe_data::item::Requirements;

const ARMOUR: &str = "Rarity: Rare\nAlt\nRusted Cuirass\n--------\nQuality: +0%\n--------\nSockets: S\n--------\nItem Level: 80\n--------\n80% increased Armour\n+50 to maximum Life";
const RING: &str = "Rarity: Rare\nAlt\nRuby Ring\n--------\nItem Level: 80\n--------\n+57 to maximum Life";
const AMULET: &str = "Rarity: Rare\nAlt\nAmber Amulet\n--------\nItem Level: 80\n--------\n+30 to maximum Life";
const BELT: &str = "Rarity: Rare\nAlt\nRawhide Belt\n--------\nItem Level: 80\n--------\nHas 1 Charm Slot (implicit)\n--------\n+30 to maximum Life";

/// Eine Hexe, die alle vier trägt. In der Rüstung steckt eine Rune, das Amulett ist gesalbt.
fn witch() -> Character {
    let worn = [
        (
            "Body Armour",
            "Rarity: RARE\nAlt\nRusted Cuirass\nQuality: 0\nSockets: S\nRune: Body Rune\nItem Level: 80\nImplicits: 1\n{rune}+30 to maximum Life\n80% increased Armour\n+50 to maximum Life",
        ),
        (
            "Ring 1",
            "Rarity: RARE\nAlt\nRuby Ring\nItem Level: 80\nImplicits: 0\n+57 to maximum Life",
        ),
        (
            "Amulet",
            "Rarity: RARE\nAlt\nAmber Amulet\nItem Level: 80\nImplicits: 1\n{enchant}Allocates Heavy Contact\n+30 to maximum Life",
        ),
        (
            "Belt",
            "Rarity: RARE\nAlt\nRawhide Belt\nItem Level: 80\nImplicits: 1\nHas 1 Charm Slot\n+30 to maximum Life",
        ),
    ];
    let (mut items, mut slots) = (String::new(), String::new());
    for (id, (slot, text)) in (1..).zip(worn) {
        items += &format!("<Item id=\"{id}\">\n{text}\n</Item>");
        slots += &format!("<Slot name=\"{slot}\" itemId=\"{id}\"/>");
    }
    let xml = format!(
        "<PathOfBuilding2><Build level=\"70\" targetVersion=\"0_1\" className=\"Witch\" ascendClassName=\"None\" \
         mainSocketGroup=\"1\"></Build><Items activeItemSet=\"1\">{items}<ItemSet id=\"1\">{slots}</ItemSet></Items>\
         <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"></SkillSet></Skills><Tree activeSpec=\"1\"><Spec \
         treeVersion=\"1_0\" classId=\"1\" classInternalId=\"1\" ascendClassId=\"0\" nodes=\"44871\"></Spec></Tree>\
         </PathOfBuilding2>"
    );
    Character::new(build::load(&xml).unwrap()).unwrap()
}

fn fits(c: &Character, text: &str) -> Vec<Fit> {
    c.fits(text, &Requirements::default()).unwrap()
}

#[test]
fn like_is_compared_with_like() {
    let test = || {
        let c = witch();
        for own in [ARMOUR, RING, AMULET, BELT] {
            let found = fits(&c, own);
            assert_eq!(found.len(), 1, "nur der eigene Platz: {found:?}");
            assert!(found[0].worn);
            assert!(
                found[0].change.survival_pct.abs() < 0.01,
                "{own}: {:?}",
                found[0].change
            );
        }

        let better = fits(&c, &ARMOUR.replace("+50", "+90")).remove(0);
        assert_eq!((better.worn, better.yours), (false, Some(Yours::Runes)));
        assert!(better.change.survival_pct > 0.5, "{:?}", better.change);
        let none = fits(&c, &ARMOUR.replace("+50", "+90").replace("Sockets: S\n--------\n", "")).remove(0);
        assert_eq!(none.yours, None);
        assert!(none.change.survival_pct < better.change.survival_pct);

        let amulet = fits(&c, &AMULET.replace("+30", "+40")).remove(0);
        assert_eq!(amulet.yours, Some(Yours::Anoint));
        assert_eq!(
            fits(&c, &RING.replace("+57", "+58")).len(),
            2,
            "ein anderer Ring passt an beide Finger"
        );
        let belt = fits(&c, &BELT.replace("1 Charm Slot", "3 Charm Slots")).remove(0);
        assert!(belt.change.charms > 1.5, "{:?}", belt.change);
    };
    let thread = std::thread::Builder::new().stack_size(exalith_core::STACK_SIZE);
    thread.spawn(test).unwrap().join().unwrap();
}

#[test]
fn every_german_base_is_known() {
    let english = |class: &str, base: &str, needs: &str| {
        let text = format!(
            "Gegenstandsklasse: {class}\nSeltenheit: Selten\nAlt\n{base}\n--------\nErfordert: {needs}\n--------\nGegenstandsstufe: 80"
        );
        to_english(&text).unwrap().0
    };
    let khanda = english("Zweihandschwerter", "Khanda", "Stufe 45");
    assert!(khanda.starts_with("Item Class: Two Hand Swords\n"), "{khanda}");
    assert!(english("Stäbe", "Dunkler Stab", "Stufe 45").contains("\nDark Staff\n"));
    let sword = |needs| english("Zweihandschwerter", "Verziertes Langschwert", needs);
    assert!(sword("Stufe 60, 39 Str, 29 Ges").contains("Flourished Longsword"));
    assert!(sword("Stufe 74, 93 Str, 66 Ges").contains("Ornate Longsword"));
    let hammer = english("Zweihandstreitkolben", "Schmiedehammer", "Stufe 48, 86 Str");
    assert!(
        hammer.contains("Two Hand Maces") && hammer.contains("Blacksmith Maul"),
        "{hammer}"
    );
}
