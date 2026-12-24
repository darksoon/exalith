//! Zwei Builds nebeneinander, mit denselben Testdaten wie der Rechenkern.

use exalith_core::build::{Build, load};
use exalith_core::compare::compare;
use exalith_core::text::{Lang, todo};

const MINE: &str = r#"<PathOfBuilding2><Build level="40" className="Ranger" ascendClassName="Deadeye" mainSocketGroup="1">
<PlayerStat stat="Life" value="900"/><PlayerStat stat="FireResist" value="20"/></Build>
<Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true" mainActiveSkill="1">
<Gem nameSpec="Lightning Arrow" skillId="LightningArrowPlayer" gemId="Metadata/Items/Gems/SkillGemLightningArrow" level="8" quality="0" enabled="true"/>
</Skill></SkillSet></Skills></PathOfBuilding2>"#;

fn target() -> String {
    MINE.replace("level=\"40\"", "level=\"92\"")
        .replace("value=\"900\"", "value=\"2100\"")
        .replace("value=\"20\"", "value=\"75\"")
        .replace("level=\"8\"", "level=\"19\"")
}

fn build(xml: &str) -> Build {
    load(xml).unwrap()
}

#[test]
fn says_what_is_missing() {
    let c = compare(&build(MINE), &build(&target())).unwrap();
    assert!(c.same_class);
    let shown = |lang| c.todo.iter().map(|t| todo(t, lang)).collect::<Vec<_>>();
    let de = shown(Lang::De);
    assert_eq!(de[0].0, "Mehr Feuerresistenz");
    assert_eq!(de[0].1, "20 % → 75 %");
    assert!(
        de.iter()
            .any(|(label, from_to, _)| label == "Mehr Leben" && from_to == "900 → 2.100")
    );
    assert!(
        de.iter()
            .any(|(label, from_to, _)| label == "Charakterstufe" && from_to == "40 → 92")
    );
    let en = shown(Lang::En);
    assert_eq!(en[0].1, "20% → 75%");
    assert!(
        en.iter()
            .any(|(label, from_to, _)| label == "Level of Lightning Arrow" && from_to == "8 → 19")
    );
}

#[test]
fn the_same_build_needs_nothing() {
    let c = compare(&build(MINE), &build(MINE)).unwrap();
    assert!(c.todo.is_empty());
    assert_eq!(c.more, 0);
}

#[test]
fn one_life_is_a_choice() {
    let c = compare(&build(&MINE.replace("value=\"900\"", "value=\"1\"")), &build(&target())).unwrap();
    assert!(c.todo.iter().all(|t| todo(t, Lang::De).0 != "Mehr Leben"));
}

/// Echte Builds aus einem Ordner: `COMPARE=a.xml,b.xml cargo test --test compare -- --ignored --nocapture`
#[test]
#[ignore = "braucht eigene Builds"]
fn show() {
    let files = std::env::var("COMPARE").unwrap();
    let read = |f: &str| build(&std::fs::read_to_string(f).unwrap());
    let (a, b) = files.split_once(',').unwrap();
    let c = compare(&read(a), &read(b)).unwrap();
    for lang in [Lang::De, Lang::En] {
        println!("gleiche Klasse: {}, weitere: {}", c.same_class, c.more);
        for d in &c.numbers {
            println!("  {:?}", exalith_core::text::number_pair(d, lang));
        }
        for t in &c.todo {
            println!("  {:?}", todo(t, lang));
        }
    }
}
