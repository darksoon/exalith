//! `check`, `plan`, `find`, `profile` und `tab`: der Kern ohne Oberfläche.

use std::io::Read as _;
use std::sync::atomic::AtomicBool;

use exalith_core::build;
use exalith_core::catalog::{self, Catalog};
use exalith_core::check::{Character, Market, check};
use exalith_core::helpers::{affordable, free_memory};
use exalith_core::planner::{Budget, SLOTS, Step, plan};
use exalith_core::search::{Find, Wanted, search};
use exalith_core::tab;
use exalith_core::text::{self, Lang};
use exalith_core::verdict::{Goal, Phase, Rules};

const HELP: &str = "\
Exalith: ein Item, eine Antwort. / One item, one answer.

  exalith check [ITEM.txt] [--build BUILD] [--offline]
  exalith plan --build BUILD [--budget DIVINE] [--slot \"Ring 1\"]
  exalith find NAME [--stat \"TEXT=MIN\"]... [--budget DIVINE]
  exalith advice --build BUILD       Schwachstellen und beste Schritte als JSON / weak spots and best steps as JSON
  exalith profile --build BUILD      Charakterwerte als JSON / character sheet as JSON
  exalith tab SCREENSHOT.png         Mengen der offenen Währungstruhe / amounts in the open currency tab

  BUILD      PoB-Code, pobb.in-Link oder Datei / PoB code, pobb.in link or file
  ITEM.txt   im Spiel kopierter Text, sonst Standardeingabe / copied item text, else stdin

  --goal damage|survival|resistances|balanced
  --phase campaign|maps
  --league NAME   --lang de|en   --offline   --json

This product isn't affiliated with or endorsed by Grinding Gear Games in any way.";

type Error = Box<dyn std::error::Error + Send + Sync>;

#[derive(Default)]
struct Args {
    command: String,
    file: Option<String>,
    build: Option<String>,
    league: String,
    slot: Option<String>,
    budget: Option<f64>,
    stats: Vec<String>,
    rules: Rules,
    lang: Lang,
    offline: bool,
    json: bool,
}

fn parse(mut raw: impl Iterator<Item = String>) -> Result<Args, Error> {
    let mut a = Args {
        command: raw.next().unwrap_or_default(),
        ..Args::default()
    };
    while let Some(arg) = raw.next() {
        let mut value = || raw.next().ok_or(format!("{arg}: Wert fehlt / missing value"));
        match arg.as_str() {
            "--build" => a.build = Some(value()?),
            "--league" => a.league = value()?,
            "--slot" => a.slot = Some(value()?),
            "--stat" => a.stats.push(value()?),
            "--budget" => {
                let b: f64 = value()?.replace(',', ".").parse()?;
                if !(b.is_finite() && b > 0.0) {
                    return Err("--budget: größer als 0 / must be above 0".into());
                }
                a.budget = Some(b);
            }
            "--goal" => {
                a.rules.goal = match value()?.as_str() {
                    "damage" => Goal::Damage,
                    "survival" => Goal::Survival,
                    "resistances" => Goal::Resistances,
                    "balanced" => Goal::Balanced,
                    other => return Err(format!("--goal: {other}?").into()),
                }
            }
            "--phase" => {
                a.rules.phase = match value()?.as_str() {
                    "campaign" => Phase::Campaign,
                    "maps" => Phase::Maps,
                    other => return Err(format!("--phase: {other}?").into()),
                }
            }
            "--lang" => {
                a.lang = match value()?.as_str() {
                    "de" => Lang::De,
                    "en" => Lang::En,
                    other => return Err(format!("--lang: {other}?").into()),
                }
            }
            "--offline" => a.offline = true,
            "--json" => a.json = true,
            _ if arg.starts_with("--") => return Err(format!("{arg}?\n\n{HELP}").into()),
            _ => a.file = Some(arg),
        }
    }
    Ok(a)
}

fn character(source: &str, lang: Lang, helpers: usize) -> Result<Character, Error> {
    let text = if std::path::Path::new(source).is_file() {
        std::fs::read_to_string(source)?
    } else {
        source.to_owned()
    };
    let made = Character::with_helpers(build::load(&text)?, helpers)?;
    if let Some(problem) = text::tree_problem(&made.tree, made.build.level, lang) {
        eprintln!("{problem}");
    }
    Ok(made)
}

fn run(a: &Args) -> Result<(), Error> {
    let cancel = AtomicBool::new(false);
    match a.command.as_str() {
        "check" => {
            let text = match &a.file {
                Some(path) => std::fs::read_to_string(path)?,
                None => {
                    let mut s = String::new();
                    std::io::stdin().read_to_string(&mut s)?;
                    s
                }
            };
            let character = a.build.as_deref().map(|b| character(b, a.lang, 0)).transpose()?;
            let market = (!a.offline).then(|| Market::new(&a.league));
            let c = check(&text, character.as_ref(), market.as_ref(), a.rules, &cancel)?;
            if a.json {
                println!("{}", serde_json::to_string_pretty(&c.verdict)?);
            } else {
                println!(
                    "{}\n{}",
                    text::base_name(c.item.display_name(), a.lang),
                    text::card(&c.verdict, a.lang)
                );
            }
            for p in &c.problems {
                eprintln!("! {}", text::problem(p, a.lang));
            }
        }
        "plan" => {
            let source = a.build.as_deref().ok_or("--build fehlt / is missing")?;
            let character = character(source, a.lang, 0)?;
            let market = Market::new(&a.league);
            let slots: Vec<&str> = a.slot.as_deref().map_or_else(|| SLOTS.to_vec(), |s| vec![s]);
            let p = plan(
                &character,
                &market,
                a.rules,
                Budget::Divine(a.budget.unwrap_or(1.0)),
                &slots,
                &cancel,
                |step| {
                    if let Step::Searching(s) = step {
                        eprintln!("… {}", text::slot(s, a.lang));
                    }
                },
            )?;
            if a.json {
                println!("{}", serde_json::to_string_pretty(&p)?);
                return Ok(());
            }
            for (i, s) in p.suggestions.iter().enumerate() {
                println!(
                    "\n{}. {}: {} {} · {}",
                    i + 1,
                    text::slot(&s.slot, a.lang),
                    s.name,
                    text::base_name(&s.base, a.lang),
                    text::listed(s.price, a.lang)
                );
                println!("{}\n  {}", text::card(&s.verdict, a.lang), s.url);
            }
            for s in &p.skipped {
                let why = s
                    .error
                    .as_ref()
                    .map_or_else(|| "–".to_owned(), |e| text::problem(e, a.lang));
                eprintln!("- {}: {why}", text::slot(&s.slot, a.lang));
            }
        }
        "advice" => {
            let source = a.build.as_deref().ok_or("--build fehlt / is missing")?;
            println!(
                "{}",
                serde_json::to_string_pretty(
                    &character(source, a.lang, affordable(free_memory()))?
                        .ideas()?
                        .advice(a.rules)
                )?
            );
        }
        "find" => {
            let names = Catalog::load(&std::env::temp_dir().join("exalith"));
            let item = a.file.as_deref().map(|typed| {
                let found = names.items(typed, 1).pop();
                found.ok_or(format!("{typed}: unbekannt / unknown"))
            });
            let mut stats = Vec::new();
            for s in &a.stats {
                let (typed, min) = s.split_once('=').unwrap_or((s, ""));
                let found = catalog::stats(typed, a.lang, 1).pop();
                let stat = found.ok_or(format!("{typed}: unbekannt / unknown"))?;
                eprintln!("{}", stat.label);
                let min = Some(min.trim().replace(',', ".")).filter(|m| !m.is_empty());
                let min = min.map(|m| m.parse().map_err(|_| format!("{s}: Zahl? / number?")));
                stats.push(Wanted {
                    id: stat.id,
                    min: min.transpose()?,
                });
            }
            let wanted = Find {
                item: item.transpose()?,
                stats,
                max_divine: a.budget,
                ..Find::default()
            };
            if wanted.is_empty() {
                return Err(HELP.into());
            }
            let market = Market::new(&a.league);
            let found = search(&market, &wanted, 0, false, &cancel)?;
            println!("{}  {}", found.total, found.url);
            for o in &found.offers {
                let price = text::listed(o.offer.price, a.lang);
                println!(
                    "\n{price}  {} {}",
                    text::base_name(&o.offer.name, a.lang),
                    text::base_name(&o.offer.base, a.lang)
                );
                for l in &o.offer.lines {
                    println!("  {}", text::mod_line(l, a.lang));
                }
            }
        }
        "profile" => {
            let source = a.build.as_deref().ok_or("--build fehlt / is missing")?;
            println!(
                "{}",
                serde_json::to_string_pretty(&character(source, a.lang, affordable(free_memory()))?.profile()?)?
            );
        }
        "tab" => {
            let path = a.file.as_deref().ok_or("Bild fehlt / image is missing")?;
            let image = image::ImageReader::open(path)?
                .with_guessed_format()?
                .decode()?
                .to_rgb8();
            let (width, height) = (image.width() as usize, image.height() as usize);
            let shot = tab::Shot::new(width, height, image.into_raw()).ok_or("Bildgröße / image size")?;
            let seen =
                tab::read(&shot, None, &|| false).ok_or("Keine Währungstruhe zu sehen / no currency tab in sight")?;
            for (name, n) in seen.counts.iter().filter(|(_, n)| *n > 0) {
                println!("{n:>5}  {}", text::base_name(name, a.lang));
            }
            for name in &seen.unclear {
                println!("    ?  {}", text::base_name(name, a.lang));
            }
        }
        "" | "help" | "--help" | "-h" => println!("{HELP}"),
        "--version" | "-V" => println!("exalith {}", env!("CARGO_PKG_VERSION")),
        other => return Err(format!("{other}?\n\n{HELP}").into()),
    }
    Ok(())
}

fn main() -> std::process::ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .init();
    // Path of Building braucht einen großen Stack.
    let done = std::thread::Builder::new()
        .stack_size(exalith_core::STACK_SIZE)
        .spawn(|| parse(std::env::args().skip(1)).and_then(|a| run(&a)));
    match done.map(std::thread::JoinHandle::join) {
        Ok(Ok(Ok(()))) => std::process::ExitCode::SUCCESS,
        Ok(Ok(Err(e))) => {
            eprintln!("{e}");
            std::process::ExitCode::FAILURE
        }
        _ => std::process::ExitCode::FAILURE,
    }
}
