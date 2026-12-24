//! Ein Wegstein bekommt mit echtem Build ein Urteil, auf Deutsch dasselbe wie auf Englisch.

use std::sync::atomic::AtomicBool;

use exalith_core::build;
use exalith_core::check::{Character, check};
use exalith_core::text::Lang;
use exalith_core::verdict::Rules;

const EN: &str = "Item Class: Waystones
Rarity: Rare
Desolate Route
Waystone (Tier 14)
--------
Item Level: 80
--------
24% increased Monster Damage
Monsters deal 20% of Damage as Extra Fire
Monsters have 200% increased Critical Hit Chance
Monster Damage Penetrates 15% Elemental Resistances
-9% maximum Player Resistances
+40% Monster Elemental Resistances
25% more Monster Life
Players are periodically Cursed with Enfeeble
--------
Can be used in a Map Device, allowing you to enter a Map. Waystones can only be used once.
";

const DE: &str = "Gegenstandsklasse: Wegsteine
Seltenheit: Selten
Öde Route
Wegstein (Level 14)
--------
Gegenstandsstufe: 80
--------
24% erhöhter Monsterschaden
Monster verursachen 20% des Schadens als extra Feuerschaden
Monster haben 200% erhöhte kritische Trefferchance
Monsterschaden durchdringt 15% Elementarwiderstände
-9% maximale Spielerwiderstände
+40% zu Monster-Elementarwiderständen
25% mehr Monsterleben
Spieler werden periodisch verflucht mit Schwächen
";

#[test]
fn a_waystone_is_judged_for_the_build() {
    let run = || {
        let xml = include_str!("../../../vendor/valtrix/tests/fixtures/build/pob-build.xml");
        let character = Character::new(build::load(xml).unwrap()).unwrap();
        let cancel = AtomicBool::new(false);
        let judge = |text: &str| check(text, Some(&character), None, Rules::default(), &cancel).unwrap();
        let (en, de) = (judge(EN), judge(DE));
        let w = en.waystone.expect("Urteil");
        assert_eq!(Some(&w), de.waystone.as_ref());
        assert!(w.dangerous());
        assert!(w.hits.iter().any(|h| h.survival < -5.0), "{w:?}");
        assert!(w.hits.iter().any(|h| h.damage < -5.0), "{w:?}");
        assert_eq!(w.felt(Lang::En), ["Players are periodically Cursed with Enfeeble"]);
        // Danach rechnet Path of Building wieder ohne die Karte.
        assert_eq!(judge(EN).waystone, Some(w));
    };
    std::thread::Builder::new()
        .stack_size(exalith_core::STACK_SIZE)
        .spawn(run)
        .unwrap()
        .join()
        .unwrap();
}
