//! Ein deutsch kopiertes Item muss dasselbe Urteil bekommen wie das englische.

use std::sync::atomic::AtomicBool;

use exalith_core::build;
use exalith_core::check::{Character, check};
use exalith_core::verdict::{Hint, Reason, Rules, VerdictKind};

const DE: &str = "Gegenstandsklasse: Ringe
Seltenheit: Selten
Runenschleife
Rubinring
--------
Erfordert: Stufe 51
--------
Gegenstandsstufe: 79
--------
+25% zu Feuerwiderstand (implicit)
--------
+57 zu maximalem Leben
+66 zu maximalem Mana
";

const EN: &str = "Item Class: Rings
Rarity: Rare
Rune Loop
Ruby Ring
--------
Requires: Level 51
--------
Item Level: 79
--------
+25% to Fire Resistance (implicit)
--------
+57 to maximum Life
+66 to maximum Mana
";

/// Path of Building braucht einen großen Stack.
fn on_big_stack(f: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(exalith_core::STACK_SIZE)
        .spawn(f)
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn german_and_english_items_get_the_same_verdict() {
    on_big_stack(|| {
        let xml = include_str!("../../../vendor/valtrix/tests/fixtures/build/pob-build.xml");
        let character = Character::new(build::load(xml).unwrap()).unwrap();
        let cancel = AtomicBool::new(false);
        let run = |text: &str| check(text, Some(&character), None, Rules::default(), &cancel).unwrap();
        let (de, en) = (run(DE), run(EN));

        assert_eq!(de.item.base_type.as_deref(), Some("Ruby Ring"));
        assert!(de.problems.is_empty(), "{:?}", de.problems);
        assert_eq!(de.verdict, en.verdict);
        assert!(de.verdict.slot.as_deref().unwrap().starts_with("Ring"));
        // Leben und Mana müssen wirklich in der Rechnung ankommen.
        let without = run(&DE.replace("+57 zu maximalem Leben\n", ""));
        assert!(de.verdict.change.unwrap().survival_pct > without.verdict.change.unwrap().survival_pct);
    });
}

#[test]
fn an_unidentified_item_is_not_judged() {
    on_big_stack(|| {
        let xml = include_str!("../../../vendor/valtrix/tests/fixtures/build/pob-build.xml");
        let item = include_str!("../../../vendor/valtrix/tests/fixtures/items/ee2/UnidentifiedBase.txt");
        let character = Character::new(build::load(xml).unwrap()).unwrap();
        let c = check(item, Some(&character), None, Rules::default(), &AtomicBool::new(false)).unwrap();
        assert_eq!(c.verdict.kind, VerdictKind::Unknown);
    });
}

#[test]
fn other_clipboard_text_is_an_error() {
    assert!(check("hallo", None, None, Rules::default(), &AtomicBool::new(false)).is_err());
}

/// Ein zu hohes Item darf nie glatt "Anziehen" heißen, und Verborgenes wird nicht geschätzt.
#[test]
fn unmet_requirements_and_flasks_are_named() {
    on_big_stack(|| {
        let xml = include_str!("../../../vendor/valtrix/tests/fixtures/build/pob-build.xml");
        let low = xml.replacen("level=\"91\"", "level=\"20\"", 1);
        let character = Character::new(build::load(&low).unwrap()).unwrap();
        let cancel = AtomicBool::new(false);
        let run = |text: &str| {
            check(text, Some(&character), None, Rules::default(), &cancel)
                .unwrap()
                .verdict
        };
        let v = run(&EN.replace("+57 to maximum Life", "+190 to maximum Life"));
        assert_eq!(v.kind, VerdictKind::Careful);
        assert_eq!(v.reasons[0], Reason::NeedsLevel { level: 51 });

        let flask = "Item Class: Life Flasks\nRarity: Normal\nUltimate Life Flask\n--------\nItem Level: 79\n";
        let v = run(flask);
        assert_eq!((v.kind, v.hint), (VerdictKind::Unknown, Some(Hint::NotCalculable)));
    });
}

/// Zwei Zeilen, aber eine Eigenschaft: einzeln kennt sie die Übersetzung nicht.
#[test]
fn a_german_tablet_reads_like_the_english_one() {
    let german = "Gegenstandsklasse: Tafel\nSeltenheit: Normal\nAbgrund-Tafel\n--------\nGegenstandsstufe: 79\n--------\n\
        Fügt einer Karte Abgründe hinzu (implicit)\n10 Nutzungen übrig (implicit)\n--------\n\
        Kann in einem persönlichen Kartenapparat verwendet werden, um einer Karte Modifikatoren hinzuzufügen.\n";
    let checked = check(german, None, None, Rules::default(), &AtomicBool::new(false)).unwrap();
    let lines: Vec<&str> = checked
        .item
        .mods
        .iter()
        .flat_map(|m| &m.lines)
        .map(|l| l.text.as_str())
        .collect();
    assert_eq!(lines, ["Adds Abysses to a Map", "10 uses remaining"]);
    assert_eq!(checked.verdict.hint, Some(Hint::NotGear));
    assert!(checked.problems.is_empty());
}

/// "Außergewöhnliche" (mehr Qualität oder Fassungen) steht vor der Basis und gehört nicht zu ihr.
#[test]
fn an_exceptional_base_is_still_gear() {
    let item = |class: &str, rarity: &str, name: &str| format!("{class}\n{rarity}\n{name}\n--------\n");
    let de = |name: &str| item("Gegenstandsklasse: Handschuhe", "Seltenheit: Normal", name) + "Gegenstandsstufe: 80\n";
    let en = |name: &str| item("Item Class: Gloves", "Rarity: Normal", name) + "Item Level: 80\n";
    for (text, base) in [
        (de("Außergewöhnliche Kalguur-Stulpen"), "Kalguuran Cuffs"),
        (de("Kalguur-Stulpen"), "Kalguuran Cuffs"),
        (
            de("Außergewöhnliche Runengeschmiedete Kalguur-Stulpen"),
            "Runeforged Kalguuran Cuffs",
        ),
        (en("Exceptional Kalguuran Cuffs"), "Kalguuran Cuffs"),
        (en("Superior Kalguuran Cuffs"), "Kalguuran Cuffs"),
    ] {
        let c = check(&text, None, None, Rules::default(), &AtomicBool::new(false)).unwrap();
        assert_eq!(c.item.base_type.as_deref(), Some(base), "{text}");
        assert_ne!(c.verdict.hint, Some(Hint::NotGear), "{text}");
    }
    let unidentified = item(
        "Gegenstandsklasse: Handschuhe",
        "Seltenheit: Selten",
        "Außergewöhnliche Kalguur-Stulpen",
    ) + "Gegenstandsstufe: 80\n--------\nNicht identifiziert\n";
    let c = check(&unidentified, None, None, Rules::default(), &AtomicBool::new(false)).unwrap();
    assert_eq!(c.item.base_type.as_deref(), Some("Kalguuran Cuffs"));
    assert_eq!(c.verdict.hint, Some(Hint::Unidentified));
}
