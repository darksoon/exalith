//! Der Passivbaum eines Builds muss in die Rechnung eingehen, auch wenn er aus einem alten Patch kommt.

use exalith_core::check::{Character, TreeFit};
use exalith_core::text::{Lang, tree_problem};
use exalith_core::{STACK_SIZE, build};

/// Hexe mit zwei Knoten direkt neben dem Start.
fn build(version: &str, nodes: &str) -> String {
    format!(
        "<PathOfBuilding2><Build level=\"20\" targetVersion=\"0_1\" className=\"Witch\" ascendClassName=\"None\" mainSocketGroup=\"1\"></Build>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"{version}\" classId=\"1\" classInternalId=\"1\" ascendClassId=\"0\" nodes=\"{nodes}\"></Spec></Tree></PathOfBuilding2>"
    )
}

#[test]
fn old_trees_are_converted_and_gaps_are_named() {
    let run = || {
        let load = |xml: &str| Character::new(build::load(xml).unwrap()).unwrap();
        let problem = |c: &Character| tree_problem(&c.tree, 20, Lang::De);
        let near = "44871,56216";
        let c = load(&build("0_4", near));
        assert_eq!((c.tree.wanted, c.tree.kept), (2, 2));
        assert_eq!(problem(&c), None);
        let c = load(&build("0_4", &format!("{near},1")));
        assert!(
            problem(&c)
                .unwrap()
                .starts_with("Dieser Build ist aus Patch 0.4. Nur 2 von 3")
        );
        // Ganz alte Builds nennen Klasse und Aszendenz nur mit Nummern, die heute andere sind.
        let old = build("0_3", "7793")
            .replace("classId=\"1\" classInternalId=\"1\"", "classId=\"4\"")
            .replace("ascendClassName=\"None\"", "ascendClassName=\"Infernalist\"")
            .replace("ascendClassId=\"0\"", "ascendClassId=\"2\"");
        assert_eq!(load(&old).tree.kept, 1);
        // Der Name gilt nur für den aktiven Baum, auch wenn er nicht der erste ist.
        let (start, end) = (old.find("<Spec").unwrap(), old.find("</Tree>").unwrap());
        let second = format!("{}{}{}", &old[..start], old[start..end].repeat(2), &old[end..])
            .replace("activeSpec=\"1\"", "activeSpec=\"2\"");
        assert_eq!(load(&second).tree.kept, 1);
    };
    let thread = std::thread::Builder::new().stack_size(STACK_SIZE).spawn(run).unwrap();
    thread.join().unwrap();
}

#[test]
fn the_warning_fits_the_build() {
    let fit = |outdated, wanted, kept| TreeFit {
        version: "1_0".into(),
        outdated,
        wanted,
        kept,
    };
    let says = |fit: &TreeFit, level| tree_problem(fit, level, Lang::En);
    assert!(
        says(&fit(false, 80, 14), 91)
            .unwrap()
            .starts_with("Only 14 of 80 passives in your build")
    );
    assert!(says(&fit(false, 0, 0), 91).unwrap().contains("no passives"));
    assert_eq!(says(&fit(false, 0, 0), 2), None);
    assert_eq!(says(&fit(false, 80, 80), 91), None);
}

/// Ein Build, wie ihn älteres Path of Building speichert: alter Helmtext, Quest-Belohnungen als
/// Einstellung, und als Hauptskill noch der vom Leveln.
#[test]
fn old_exports_keep_quest_rewards_and_the_helmet_deals_the_damage() {
    const XML: &str = r#"<PathOfBuilding2><Build level="36" targetVersion="0_1" className="Witch" ascendClassName="None" mainSocketGroup="1" characterLevelAutoMode="true"></Build>
<Tree activeSpec="1"><Spec treeVersion="1_0" classId="1" classInternalId="1" ascendClassId="0" nodes="44871,56216"></Spec></Tree>
<Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true" set1="true" set2="true" slot="Weapon 1"><Gem enabled="true" level="1" quality="0" nameSpec="Spark" skillId="SparkPlayer" gemId="Metadata/Items/Gems/SkillGemSpark" variantId="Spark"/></Skill></SkillSet></Skills>
<Items activeItemSet="1"><Item id="1">
Rarity: UNIQUE
Radiant Grief
Lace Hood
Variant: Pre 0.5.0
Variant: Current
Selected Variant: 2
Implicits: 0
90% increased Evasion Rating
+30% to Fire Resistance
30% increased Light Radius
{variant:1}Enemies in your Presence are Ignited as though dealt 100 Base Fire Damage
{variant:2}Enemies in your Presence are Ignited as though dealt 200 Base Fire Damage
</Item><ItemSet id="1"><Slot name="Helmet" itemId="1"/></ItemSet></Items>
<Config activeConfigSet="1"><ConfigSet id="1"><Input name="questAct 1ClearfellBeira" boolean="false"/>
<Input name="questAct 4Halls Of The DeadTawhoa&apos;s Test" string="+5% to Lightning Resistance"/></ConfigSet></Config></PathOfBuilding2>"#;
    let run = || {
        let p = Character::new(build::load(XML).unwrap()).unwrap().profile().unwrap();
        assert_eq!(p.skills[0].name, "Radiance");
        assert_eq!(p.now.dps, p.skills[0].dps);
        assert!(p.skills[0].dot_dps > 30.0, "{:?}", p.skills[0]);
        // Feuer +10 Quest +30 Helm, Kälte abgewählt, Blitz +10 und +5 aus der Wahl.
        assert_eq!(p.now.resistances, [-20.0, -60.0, -45.0, 0.0]);
        assert_eq!(p.now.spirit, 100.0);
        let damage = p.damage.unwrap();
        assert_eq!((damage.gem.as_str(), damage.gem_level), ("Radiance", 10));
        assert!(damage.points[0].dps < damage.points[2].dps);
        assert!(p.life[0].life < p.life[4].life);
        assert_eq!(p.start.unwrap().resistances, [0.0; 4]);
    };
    let thread = std::thread::Builder::new().stack_size(STACK_SIZE).spawn(run).unwrap();
    thread.join().unwrap();
}
