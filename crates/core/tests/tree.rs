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
        let second = format!("{}{}{}", &old[..start], &old[start..end].repeat(2), &old[end..])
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
