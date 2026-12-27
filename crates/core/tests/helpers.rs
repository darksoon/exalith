//! Abkürzungen beim Rechnen dürfen kein Ergebnis ändern.

use exalith_core::check::Character;
use exalith_core::{STACK_SIZE, build};

fn with_stack(run: fn()) {
    let thread = std::thread::Builder::new().stack_size(STACK_SIZE).spawn(run).unwrap();
    thread.join().unwrap();
}

#[test]
fn helpers_find_the_same_as_one_core_alone() {
    with_stack(|| {
        let build = build::load(include_str!("../../../guides/hexe/build.txt")).unwrap();
        let ideas = |helpers| {
            let mut c = Character::with_helpers(build.clone(), helpers).unwrap();
            format!("{:?}", c.ideas().unwrap())
        };
        let (shared, alone) = (ideas(2), ideas(0));
        assert!(alone.len() > 10_000);
        // Ohne die ganzen Texte in der Meldung.
        assert!(shared == alone, "andere Ratschläge");
    });
}

#[test]
fn curves_match_a_build_really_loaded_at_that_level() {
    with_stack(|| {
        // Radiance kommt vom Stab, seine Stufe steht also am Item.
        let build = build::load(include_str!("../../../guides/radiance/build.txt")).unwrap();
        let profile = Character::with_helpers(build.clone(), 1).unwrap().profile().unwrap();
        let load = |from: &str, to: &str| {
            assert!(build.xml.contains(from), "{from}");
            let xml = build.xml.replace(from, to);
            Character::new(build::load(&xml).unwrap())
                .unwrap()
                .profile()
                .unwrap()
                .now
        };
        let now = load(&format!(" level=\"{}\" ", build.level), " level=\"60\" ");
        let point = profile.life.iter().find(|p| p.level == 60).unwrap();
        assert_eq!((point.life, point.ehp), (now.life, now.ehp));

        let damage = profile.damage.unwrap();
        let grants = |level| format!("Grants Skill: Level {level} {}", damage.gem);
        let now = load(&grants(damage.gem_level), &grants(10));
        let point = damage.points.iter().find(|p| p.gem_level == 10).unwrap();
        assert_eq!(point.dps, now.dps);
        assert!(damage.points[0].dps < point.dps);
    });
}
