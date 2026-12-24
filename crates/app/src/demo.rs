//! Nimmt echte Antworten der App auf, für die Beispiele zum Durchklicken auf der Website.
//! `DEMO_BUILD=build.xml DEMO_OUT=site/demo cargo test -p exalith-app record -- --ignored --nocapture`

use std::sync::atomic::AtomicBool;
use std::time::Duration;

use exalith_core::build;
use exalith_core::catalog::{self, Catalog};
use exalith_core::check::{Character, CheckError, Market, MarketError, check};
use exalith_core::planner::{SLOTS, plan};
use exalith_core::search::{self, Find, Wanted};
use exalith_core::text::{self, Lang};
use exalith_core::verdict::{Goal, Phase, Rules, judge};
use serde_json::{Map, Value, json};

use crate::settings::Settings;
use crate::view::{AdviceView, CardView, FoundView, ProfileView, RatingView, SuggestionView};

const BUDGET: f64 = 5.0;
/// Was man im Beispiel suchen kann: Name oder Art, dazu Eigenschaft und Mindestwert.
const SEARCHES: [(&str, &str, &str, f64); 4] = [
    ("Ruby Ring", "", "increased cast speed", 10.0),
    ("Sapphire Ring", "", "to maximum energy shield", 30.0),
    ("", "armour.boots", "increased movement speed", 30.0),
    ("", "weapon.staff", "increased spell damage", 80.0),
];

fn list<T: serde::Serialize>(all: impl IntoIterator<Item = T>) -> Value {
    json!(all.into_iter().collect::<Vec<_>>())
}

/// Bremst die Handelsseite, wird die genannte Zeit ganz abgewartet.
fn patient<T>(mut ask: impl FnMut() -> Result<T, CheckError>) -> T {
    loop {
        match ask() {
            Ok(v) => return v,
            Err(CheckError::Market(MarketError::RateLimited { retry_after_secs })) => {
                eprintln!("warten: {retry_after_secs} s");
                std::thread::sleep(Duration::from_secs(retry_after_secs + 5));
            }
            Err(e) => panic!("{e}"),
        }
    }
}

#[test]
#[ignore = "fragt die Handelsseite und rechnet minutenlang"]
fn record() {
    std::thread::Builder::new()
        .stack_size(exalith_core::STACK_SIZE)
        .spawn(run)
        .unwrap()
        .join()
        .unwrap();
}

fn run() {
    let cancel = AtomicBool::new(false);
    let source = std::fs::read_to_string(std::env::var("DEMO_BUILD").unwrap()).unwrap();
    let build = build::load(&source).unwrap();
    let mut character = Character::new(build.clone()).unwrap();
    let catalog = Catalog::load(&std::env::temp_dir().join("exalith-demo"));
    let market = Market::new(catalog.current_league().unwrap());
    let langs = [Lang::De, Lang::En];
    let mut out = [Map::new(), Map::new()];
    let goals = [Goal::Damage, Goal::Survival, Goal::Resistances, Goal::Balanced];
    let rules = |goal| Rules {
        goal,
        phase: Phase::Maps,
        ..Rules::default()
    };

    let ideas = character.ideas().unwrap();
    let profile = character.profile().unwrap();
    for (lang, out) in langs.into_iter().zip(&mut out) {
        let who = text::who(&build.class, build.level, lang);
        let settings = Settings {
            lang,
            budget_divine: BUDGET,
            ..Settings::default()
        };
        out.insert(
            "overview".into(),
            json!({
                "settings": settings, "build": {"who": who}, "league": market.league, "leagues": catalog.leagues,
                "categories": search::categories(lang), "log": "off", "version": env!("CARGO_PKG_VERSION"),
            }),
        );
        out.insert("profile".into(), json!(ProfileView::new(&profile, lang)));
        for goal in goals {
            out.insert(
                format!("advice-{}", json!(goal).as_str().unwrap()),
                json!(AdviceView::new(&ideas, rules(goal), lang)),
            );
        }
    }

    for goal in goals {
        eprintln!("plan {goal:?}");
        // Jeder Platz einzeln: nach einer Bremse geht es dort weiter, wo es aufhörte.
        let mut found = Vec::new();
        for slot in SLOTS {
            let made = patient(|| plan(&character, &market, rules(goal), BUDGET, &[slot], &cancel, |_| {}));
            found.extend(made.suggestions);
        }
        found.sort_by(|a, b| b.score_per_divine.total_cmp(&a.score_per_divine));
        for (lang, out) in langs.into_iter().zip(&mut out) {
            let views = found.iter().map(|s| {
                let mut view = json!(SuggestionView::new(s, lang));
                view["divine"] = json!(s.price_divine);
                view
            });
            let key = format!("plan-{}", json!(goal).as_str().unwrap());
            out.insert(
                key,
                json!({
                    "slots": list(SLOTS.iter().map(|s| text::slot(s, lang))), "found": list(views),
                }),
            );
        }
    }

    let mut cards: [Vec<Value>; 2] = Default::default();
    let mut finds: [Vec<Value>; 2] = Default::default();
    for (name, category, stat, min) in SEARCHES {
        eprintln!("find {name}{category}");
        let item = catalog.items(name, 1).into_iter().next().filter(|_| !name.is_empty());
        let stat_id = catalog::stats(stat, Lang::En, 1).remove(0).id;
        let find = Find {
            item: item.clone(),
            category: item.is_none().then(|| category.to_owned()),
            stats: vec![Wanted {
                id: stat_id.clone(),
                min: Some(min),
            }],
            max_divine: Some(BUDGET),
            level: Some(build.level),
        };
        let found = patient(|| search::search(&market, &find, 0, false, &cancel));
        for (lang, finds) in langs.into_iter().zip(&mut finds) {
            let rated = found.offers.iter().filter_map(|o| {
                let fits = character
                    .fits(&o.offer.text, &o.offer.needs)
                    .ok()
                    .filter(|f| !f.is_empty())?;
                Some(RatingView::new(
                    &o.offer.id,
                    &judge(Some(&fits), None, rules(Goal::Balanced)),
                    lang,
                ))
            });
            finds.push(json!({
                "item": item.as_ref().map(|e| json!({"label": e.label(lang), "entry": e})), "category": category, "min": min,
                "stat": {"id": stat_id, "label": text::mod_line(&catalog::stats(stat, Lang::En, 1).remove(0).label, lang)},
                "found": FoundView::new(&found, lang), "rated": list(rated),
            }));
        }
        // Aus denselben Angeboten werden die Items, die im Beispiel am Boden liegen.
        for o in found.offers.iter().step_by(4).take(3) {
            let rules = rules(Goal::Balanced);
            let look = |market| patient(|| check(&o.offer.text, Some(&character), market, rules, &cancel));
            let (first, last) = (look(None), look(Some(&market)));
            for (lang, cards) in langs.into_iter().zip(&mut cards) {
                cards.push(json!({
                    "base": text::base_name(&o.offer.base, lang), "lines": list(o.offer.lines.iter().map(|l| text::mod_line(l, lang))),
                    "asked": o.price_ex, "text": o.offer.text,
                    "first": CardView::new(&first, lang, true), "last": CardView::new(&last, lang, false),
                }));
            }
        }
    }
    let to = std::env::var("DEMO_OUT").unwrap();
    for (((mut out, finds), cards), name) in out.into_iter().zip(finds).zip(cards).zip(["de", "en"]) {
        out.insert("finds".into(), json!(finds));
        out.insert("cards".into(), json!(cards));
        std::fs::write(format!("{to}/{name}.json"), serde_json::to_string(&out).unwrap()).unwrap();
    }
}

/// Zwei Wegsteine zum Ausprobieren: erdachte Steine mit Zeilen aus dem Spiel, echt gerechnet.
const STONES: [[&str; 2]; 2] = [
    [
        "Gegenstandsklasse: Wegsteine\nSeltenheit: Selten\nPfad der Asche\nWegstein (Level 15)\n--------\nGegenstandsstufe: 80\n--------\n24% erhöhter Monsterschaden\nMonsterschaden durchdringt 15% Elementarwiderstände\n-9% maximale Spielerwiderstände\n30% mehr Monsterleben\nSpieler werden periodisch verflucht mit Schwächen\n",
        "Item Class: Waystones\nRarity: Rare\nAshen Path\nWaystone (Tier 15)\n--------\nItem Level: 80\n--------\n24% increased Monster Damage\nMonster Damage Penetrates 15% Elemental Resistances\n-9% maximum Player Resistances\n30% more Monster Life\nPlayers are periodically Cursed with Enfeeble\n",
    ],
    [
        "Gegenstandsklasse: Wegsteine\nSeltenheit: Selten\nStille Senke\nWegstein (Level 15)\n--------\nGegenstandsstufe: 80\n--------\nMonster haben 90% erhöhte kritische Trefferchance\nMonster verursachen 6% des Schadens als extra Feuerschaden\nMonster haben 20% erhöhte Treffgenauigkeit\nGebiet hat stellenweise unterkühlenden Boden\n",
        "Item Class: Waystones\nRarity: Rare\nSilent Hollow\nWaystone (Tier 15)\n--------\nItem Level: 80\n--------\nMonsters have 90% increased Critical Hit Chance\nMonsters deal 6% of Damage as Extra Fire\nMonsters have 20% increased Accuracy Rating\nArea has patches of Chilled Ground\n",
    ],
];

#[test]
#[ignore = "schreibt Dateien für die Website und fragt nach zwei Preisen"]
fn record_stones() {
    let run = || {
        let cancel = AtomicBool::new(false);
        let source = std::fs::read_to_string(std::env::var("DEMO_BUILD").unwrap()).unwrap();
        let character = Character::new(build::load(&source).unwrap()).unwrap();
        let market = Market::new("");
        let rules = Rules::default();
        for (i, (lang, name)) in [(Lang::De, "de"), (Lang::En, "en")].into_iter().enumerate() {
            let stones = STONES.map(|stone| {
                let text = stone[i];
                let look = |market| patient(|| check(text, Some(&character), market, rules, &cancel));
                let (first, last) = (look(None), look(Some(&market)));
                let lines: Vec<&str> = text.lines().skip(7).collect();
                json!({
                    "base": text.lines().nth(3), "lines": lines, "text": text,
                    "first": CardView::new(&first, lang, true), "last": CardView::new(&last, lang, false),
                })
            });
            let to = std::env::var("DEMO_OUT").unwrap();
            std::fs::write(
                format!("{to}/stones-{name}.json"),
                serde_json::to_string(&stones).unwrap(),
            )
            .unwrap();
        }
    };
    std::thread::Builder::new()
        .stack_size(exalith_core::STACK_SIZE)
        .spawn(run)
        .unwrap()
        .join()
        .unwrap();
}
