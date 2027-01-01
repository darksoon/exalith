//! Exalith: Karte im Spiel und Hauptfenster.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cloud;
#[cfg(test)]
mod demo;
mod game;
mod settings;
mod update;
mod view;

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use exalith_core::advice::Ideas;
use exalith_core::build::{self, Build, BuildError};
use exalith_core::catalog::{self, Catalog, Entry, StatEntry};
use exalith_core::check::{Character, CheckError, Checked, Market, MarketError, TreeFit, check};
use exalith_core::choose::Chosen;
use exalith_core::compare::compare;
use exalith_core::files;
use exalith_core::filter;
use exalith_core::guide::{Ahead, Guide, Stages, planner_dir};
use exalith_core::helpers;
use exalith_core::listing::Offer;
use exalith_core::log::{self, Log, Place};
use exalith_core::planner::{SLOTS, Step, Suggestion, plan};
use exalith_core::profile::Profile;
use exalith_core::search::{self, Find};
use exalith_core::stash::{Added, Kept, Stash, is_good};
use exalith_core::tab;
use exalith_core::text::{self, Lang};
use exalith_core::verdict::{Fit, Phase, Rules, judge};
use serde::{Deserialize, Serialize};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, State, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt as _, ShortcutState};
use tauri_plugin_opener::OpenerExt as _;

use crate::settings::Settings;
use crate::view::{
    AdviceView, AdvisorView, CardView, CompareView, FoundView, GuideView, KeptView, OfferLink, ProfileView, RatingView,
    ShopView, StashView, SuggestionView, guide_next,
};

/// Danach fragt der Berater, ob die Ausrüstung noch stimmt.
const STALE_HOURS: u64 = 12;
/// Niedriger wird der Berater nicht.
const ADVISOR_LEAST: f64 = 160.0;

/// Wer auf eine Antwort wartet. Jedes Fenster hat sein eigenes Ereignis: sonst hörten beide mit.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Asker {
    /// Die Taste im Spiel, Antwort auf der Karte.
    Key,
    /// Eingefügter Text, Antwort im Hauptfenster.
    Main,
}

/// Eine Prüfung mit ihrem Abbruchschalter.
#[derive(Clone)]
struct Ask {
    from: Asker,
    /// Damit das Ausblenden einer alten Karte nicht die nächste Prüfung abbricht.
    nr: u32,
    cancel: Arc<AtomicBool>,
}

impl Ask {
    fn off(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    fn answer(&self, handle: &AppHandle, card: CardView) {
        #[derive(Clone, Serialize)]
        struct Answer {
            nr: u32,
            #[serde(flatten)]
            card: CardView,
        }
        if !self.off() {
            let (window, event) = match self.from {
                Asker::Key => ("card", "card"),
                Asker::Main => ("main", "checked"),
            };
            let _ = handle.emit_to(window, event, Answer { nr: self.nr, card });
        }
    }
}

/// Was der Prüf-Thread tun soll.
enum Job {
    Load(Option<Build>),
    /// Ein Item in jeder Client-Sprache.
    Check(String, Ask),
    /// Ein gefundenes Angebot im eigenen Build rechnen.
    Rate(Box<Offer>, Arc<AtomicBool>),
    /// Ein frisch gemerktes Item rechnen und die Karte ergänzen.
    Kept(Added, Kept, Ask),
    /// In der Kiste gibt es etwas zu rechnen.
    Stash,
}

/// Was über den geladenen Charakter ausgerechnet ist.
#[derive(Default)]
struct Advisor {
    ideas: Option<Ideas>,
    profile: Option<Profile>,
    tree: TreeFit,
    failed: bool,
    pending: bool,
}

/// Was der Leser des Spiel-Logs gerade tut.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum LogState {
    #[default]
    Off,
    Missing,
    Reading,
}

/// Was die letzte Suche nach Upgrades gefunden hat, für den Berater im Spiel.
#[derive(Default)]
struct Shop {
    /// Der Schalter der Suche, die hier eintragen darf.
    run: Option<Arc<AtomicBool>>,
    found: Vec<Suggestion>,
    searching: Option<String>,
    done: bool,
    problem: Option<String>,
}

struct App {
    path: PathBuf,
    settings: Mutex<Settings>,
    market: Mutex<Arc<Market>>,
    build: Mutex<Option<Build>>,
    /// Nur ein Buildwechsel zur Zeit, sonst rechnen Prüfer und Berater mit verschiedenen.
    importing: Mutex<()>,
    jobs: Sender<Job>,
    /// So viele Builds warten noch auf den Prüf-Thread.
    loading: AtomicU32,
    /// Die laufende Prüfung der Taste. Eine neue bricht sie ab.
    checking: Mutex<Option<Ask>>,
    /// Dasselbe für eingefügten Text.
    testing: Mutex<Option<Ask>>,
    planning: Mutex<Option<Arc<AtomicBool>>>,
    shop: Mutex<Shop>,
    /// Holt gerade Preise für die Kiste. Der Schalter bricht ab.
    pricing: Mutex<Option<Arc<AtomicBool>>>,
    pricing_error: Mutex<Option<String>>,
    /// Bricht die laufende Handelssuche ab.
    searching: Mutex<Arc<AtomicBool>>,
    catalog: Mutex<Arc<Catalog>>,
    advisor: Mutex<Advisor>,
    /// Bricht die laufende Rechnung des Beraters ab.
    advising: Mutex<Arc<AtomicBool>>,
    card_at: Mutex<PhysicalPosition<f64>>,
    /// Wo die Karte steht. Wie beim Berater weiß das Fenster es selbst nicht verlässlich.
    card_corner: Mutex<PhysicalPosition<f64>>,
    /// Das zuletzt geprüfte Item der Taste und des Hauptfensters, um den Preis anders zu suchen.
    checked: Mutex<[Option<(u32, Checked)>; 2]>,
    advisor_at: Mutex<PhysicalPosition<f64>>,
    /// Wo der Berater steht. Unter Linux weiß das Fenster es selbst nicht verlässlich.
    advisor_corner: Mutex<PhysicalPosition<f64>>,
    /// Item, Berater, Merken: welche Taste sich nicht belegen ließ.
    key_errors: Mutex<[Option<String>; 3]>,
    guide: Mutex<Stages>,
    stash: Mutex<Stash>,
    /// Was die Items der Kiste im geladenen Build bringen. Fehlt: noch nicht gerechnet.
    stash_fits: Mutex<HashMap<u32, Vec<Fit>>>,
    /// Beendet den Beobachter der Datei von Path of Building.
    watching: Mutex<Arc<AtomicBool>>,
    place: Mutex<Place>,
    log: Mutex<LogState>,
    /// Beendet den Leser des Spiel-Logs.
    logging: Mutex<Arc<AtomicBool>>,
    /// Path of Building konnte den gespeicherten Build nicht laden.
    build_error: Mutex<Option<String>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl App {
    fn next_check(&self, from: Asker) -> Ask {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let new = Ask {
            from,
            nr: COUNT.fetch_add(1, Ordering::Relaxed),
            cancel: Arc::default(),
        };
        self.stop_check(from, None);
        *lock(self.running(from)) = Some(new.clone());
        new
    }

    fn running(&self, from: Asker) -> &Mutex<Option<Ask>> {
        match from {
            Asker::Key => &self.checking,
            Asker::Main => &self.testing,
        }
    }

    /// `nr`: nur diese Prüfung.
    fn stop_check(&self, from: Asker, nr: Option<u32>) {
        if let Some(old) = &*lock(self.running(from))
            && nr.is_none_or(|nr| nr == old.nr)
        {
            old.cancel.store(true, Ordering::Relaxed);
        }
    }

    fn load(&self, build: Option<Build>) {
        self.loading.fetch_add(1, Ordering::Relaxed);
        let _ = self.jobs.send(Job::Load(build));
    }

    fn beside(&self, name: &str) -> PathBuf {
        self.path.with_file_name(name)
    }

    /// Die eigene Stufe: das Log weiß es genauer als der Build.
    fn level(&self) -> u32 {
        let build = lock(&self.build).as_ref().map_or(1, |b| b.level);
        lock(&self.place).level().unwrap_or(0).max(build)
    }

    /// Leer heißt: die neueste Liga, die die Handelsseite nennt.
    /// Gelesen und umgestellt wird unter einer Sperre, sonst gewänne beim Start die alte Einstellung.
    fn use_league(&self, handle: &AppHandle) {
        static ONE: Mutex<()> = Mutex::new(());
        let _one = lock(&ONE);
        let catalog = Arc::clone(&lock(&self.catalog));
        let wanted = lock(&self.settings).league.clone();
        let league = match wanted.as_str() {
            "" => catalog.current_league().unwrap_or_default(),
            chosen => chosen,
        };
        let new = lock(&self.market).with_league_if_other(league);
        if let Some(new) = new {
            self.stop_check(Asker::Key, None);
            self.stop_check(Asker::Main, None);
            renew(&self.searching);
            cancel_plan(self);
            *lock(&self.shop) = Shop::default();
            *lock(&self.market) = Arc::new(new);
            // Wer noch auf eine Antwort wartet, soll wissen, dass keine mehr kommt.
            let _ = handle.emit("stopped", ());
        }
    }
}

/// Ein neuer Abbruchschalter, der alte wird ausgelöst.
fn renew(switch: &Mutex<Arc<AtomicBool>>) -> Arc<AtomicBool> {
    let new = Arc::new(AtomicBool::new(false));
    std::mem::replace(&mut *lock(switch), Arc::clone(&new)).store(true, Ordering::Relaxed);
    new
}

#[derive(Serialize)]
struct BuildInfo {
    who: String,
}

#[derive(Serialize)]
struct Overview {
    settings: Settings,
    build: Option<BuildInfo>,
    league: String,
    leagues: Vec<String>,
    categories: Vec<(&'static str, &'static str)>,
    hotkey_error: Option<String>,
    advisor_key_error: Option<String>,
    keep_key_error: Option<String>,
    build_error: Option<String>,
    log: LogState,
    version: &'static str,
}

fn overview_of(app: &App) -> Overview {
    // Vorab kopieren: im Ausdruck unten bliebe die Sperre bis zum Ende bestehen.
    let settings = Settings {
        // Der Build ist groß und die Oberfläche braucht ihn nicht.
        build: None,
        ..lock(&app.settings).clone()
    };
    let lang = settings.lang;
    let [hotkey_error, advisor_key_error, keep_key_error] = lock(&app.key_errors).clone();
    Overview {
        categories: search::categories(lang),
        settings,
        build: lock(&app.build).as_ref().map(|b| BuildInfo {
            who: text::who(&b.class, b.level, lang),
        }),
        league: lock(&app.market).league.clone(),
        leagues: lock(&app.catalog).leagues.clone(),
        hotkey_error,
        advisor_key_error,
        keep_key_error,
        build_error: lock(&app.build_error).clone(),
        log: *lock(&app.log),
        version: env!("CARGO_PKG_VERSION"),
    }
}

#[tauri::command]
fn overview(app: State<'_, App>) -> Overview {
    overview_of(&app)
}

#[tauri::command]
fn save_settings(handle: AppHandle, app: State<'_, App>, mut settings: Settings) -> Result<Overview, String> {
    if !(settings.budget_divine.is_finite() && settings.budget_divine > 0.0) {
        settings.budget_divine = Settings::default().budget_divine;
    }
    settings.budget_exalted = settings.budget_exalted.filter(|b| b.is_finite() && *b > 0.0);
    if !(settings.worth_selling_ex.is_finite() && settings.worth_selling_ex >= 0.0) {
        settings.worth_selling_ex = Settings::default().worth_selling_ex;
    }
    if !(settings.filter_least.is_finite() && settings.filter_least > 0.0) {
        settings.filter_least = Settings::default().filter_least;
    }
    settings.league = settings.league.trim().to_owned();
    let old = lock(&app.settings).clone();
    let keys = |s: &Settings| (s.hotkey.clone(), s.advisor_key.clone(), s.keep_key.clone());
    let failed = lock(&app.key_errors).iter().any(Option::is_some);
    if keys(&settings) != keys(&old) || failed {
        *lock(&app.key_errors) = register(&handle, &settings);
    }
    lock(&app.market).set_in_person(settings.in_person);
    settings.log_path = settings.log_path.trim().to_owned();
    {
        let mut now = lock(&app.settings);
        // Erst hier übernehmen: inzwischen kann ein Build geladen worden sein.
        settings.build.clone_from(&now.build);
        settings.build_file.clone_from(&now.build_file);
        settings.account.clone_from(&now.account);
        settings.build_since = now.build_since;
        settings.advisor_spot = now.advisor_spot;
        settings.advisor_height = now.advisor_height;
        settings.save(&app.path).map_err(|e| e.to_string())?;
        now.clone_from(&settings);
    }
    if settings.league != old.league {
        app.use_league(&handle);
    }
    let log = |s: &Settings| (s.read_log, s.log_path.clone());
    let restart = log(&settings) != log(&old) || *lock(&app.log) == LogState::Missing;
    if restart {
        follow_log(&handle);
    }
    // Ziel, Phase und Sprache ordnen die Ratschläge neu.
    let _ = handle.emit("advisor", ());
    Ok(overview_of(&app))
}

/// Lädt einen Build aus Code, Link oder XML. Leerer Text entfernt ihn.
#[tauri::command(async)]
fn import_build(handle: AppHandle, app: State<'_, App>, source: String) -> Result<Overview, String> {
    let lang = lock(&app.settings).lang;
    let new = if source.trim().is_empty() {
        None
    } else {
        Some(build::load(&source).map_err(|e| text::build_problem(&e, lang))?)
    };
    renew(&app.watching);
    use_build(&handle, new, Some(""), None).map_err(|e| e.to_string())?;
    Ok(overview_of(&app))
}

/// Alles auf einen anderen Build umstellen. `file`: ab jetzt dieser Datei folgen.
/// Ein abgelöster Beobachter (`stop`) darf nichts mehr ändern.
fn use_build(
    handle: &AppHandle,
    new: Option<Build>,
    file: Option<&str>,
    stop: Option<&AtomicBool>,
) -> std::io::Result<()> {
    let app = handle.state::<App>();
    let _one = lock(&app.importing);
    if stop.is_some_and(|s| s.load(Ordering::Relaxed)) {
        return Ok(());
    }
    {
        let mut s = lock(&app.settings);
        s.build = new.as_ref().map(|b| b.xml.clone());
        s.build_since = exalith_core::stash::now();
        if let Some(file) = file {
            file.clone_into(&mut s.build_file);
            // Neu gewählter Build: die Stufe sagt, ob er noch in den Akten steckt.
            if let Some(b) = &new {
                s.phase = if b.level < 65 { Phase::Campaign } else { Phase::Maps };
            }
        }
        s.save(&app.path)?;
    }
    lock(&app.build).clone_from(&new);
    // Gesucht wurde für den alten Build.
    if cancel_plan(&app) {
        let _ = handle.emit_to("main", "stopped", ());
    }
    *lock(&app.shop) = Shop::default();
    *lock(&app.build_error) = None;
    app.load(new.clone());
    advise(handle, new);
    Ok(())
}

#[derive(Serialize)]
struct SavedBuild {
    path: PathBuf,
    name: String,
    who: String,
}

/// Die zuletzt in Path of Building gespeicherten Builds.
#[tauri::command(async)]
fn pob_builds(app: State<'_, App>) -> Vec<SavedBuild> {
    let lang = lock(&app.settings).lang;
    let newest = files::pob_builds().into_iter().take(6);
    newest
        .map(|b| SavedBuild {
            who: text::who(&b.class, b.level, lang),
            path: b.path,
            name: b.name,
        })
        .collect()
}

/// Lädt einen gespeicherten Build und folgt ihm: Speichern in Path of Building reicht dann.
#[tauri::command(async)]
fn follow_build(handle: AppHandle, app: State<'_, App>, path: PathBuf) -> Result<Overview, String> {
    let lang = lock(&app.settings).lang;
    // Die Oberfläche darf nur nennen, was die Suche selbst gefunden hat.
    if !files::pob_builds().iter().any(|b| b.path == path) {
        return Err(text::build_problem(&BuildError::NotABuild, lang));
    }
    let xml = files::read_build(&path).map_err(|e| e.to_string())?;
    let new = build::load(&xml).map_err(|e| text::build_problem(&e, lang))?;
    renew(&app.watching);
    use_build(&handle, Some(new), path.to_str(), None).map_err(|e| e.to_string())?;
    watch_build(&handle);
    Ok(overview_of(&app))
}

/// Lädt den Build neu, sobald Path of Building seine Datei speichert.
fn watch_build(handle: &AppHandle) {
    let app = handle.state::<App>();
    let stop = renew(&app.watching);
    let path = PathBuf::from(&lock(&app.settings).build_file);
    if path.as_os_str().is_empty() {
        return;
    }
    let for_thread = handle.clone();
    let spawned = std::thread::Builder::new().name("build-datei".into()).spawn(move || {
        let mut seen = None;
        while !stop.load(Ordering::Relaxed) {
            let now = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
            // Eine halb geschriebene Datei ist nicht lesbar: dann beim nächsten Mal wieder versuchen.
            if now.is_some() && now != seen && reload(&for_thread, &path, &stop) {
                seen = now;
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
    if let Err(e) = spawned {
        tracing::error!("Build-Datei: {e}");
    }
}

fn reload(handle: &AppHandle, path: &Path, stop: &AtomicBool) -> bool {
    let Ok(new) = files::read_build(path)
        .map_err(drop)
        .and_then(|xml| build::load(&xml).map_err(drop))
    else {
        return false;
    };
    let same = lock(&handle.state::<App>().build).as_ref() == Some(&new);
    if !same {
        match use_build(handle, Some(new), None, Some(stop)) {
            Ok(()) => {
                let _ = handle.emit_to("main", "reloaded", ());
            }
            Err(e) => tracing::error!("Build-Datei: {e}"),
        }
    }
    true
}

/// Der Guide neben dem eigenen Stand.
#[tauri::command(async)]
fn guide(app: State<'_, App>) -> Option<GuideView> {
    let lang = lock(&app.settings).lang;
    let (guides, stage, ahead) = guide_now(&app)?;
    GuideView::new(&guides, stage, ahead.as_ref(), lang)
}

fn guide_now(app: &App) -> Option<(Vec<Guide>, usize, Option<Ahead>)> {
    let stages = lock(&app.guide).clone();
    let guides = stages.guides();
    let level = app.level();
    let stage = stages.at(&guides, level);
    let mine = lock(&app.build).clone();
    let ahead = mine.and_then(|b| guides.get(stage)?.ahead(&b, level).ok());
    (!guides.is_empty()).then_some((guides, stage, ahead))
}

fn keep_guide(handle: &AppHandle, app: &App, new: Stages) -> Result<(), String> {
    {
        let mut guide = lock(&app.guide);
        files::save_json(&app.beside("guide.json"), &new).map_err(|e| e.to_string())?;
        *guide = new;
    }
    let _ = handle.emit("advisor", ());
    Ok(())
}

/// `.build`-Dateien oder ein ZIP davon, als Bytes: die Oberfläche nennt nie einen Pfad.
/// Ohne Dateien wird der Guide entfernt.
#[tauri::command(async)]
fn load_guide(handle: AppHandle, app: State<'_, App>, files: Vec<Vec<u8>>) -> Result<(), String> {
    let lang = lock(&app.settings).lang;
    let new = if files.is_empty() {
        Stages::default()
    } else {
        Stages::read(&files).map_err(|_| text::no_guide(lang))?
    };
    keep_guide(&handle, &app, new)
}

#[tauri::command(async)]
fn choose_stage(handle: AppHandle, app: State<'_, App>, stage: usize) -> Result<(), String> {
    let mut new = lock(&app.guide).clone();
    new.chosen = Some(stage);
    keep_guide(&handle, &app, new)
}

/// Legt den Guide in den Ordner, aus dem das Spiel ihn selbst anzeigt.
#[tauri::command(async)]
fn guide_to_game(app: State<'_, App>) -> Result<String, String> {
    let stages = lock(&app.guide).clone();
    let done = planner_dir()
        .ok_or_else(|| std::io::ErrorKind::NotFound.into())
        .and_then(|dir| stages.install(&dir));
    text::guide_installed(done, lock(&app.settings).lang)
}

/// Wann der eigene Lootfilter zuletzt geschrieben wurde, in Sekunden seit 1970.
#[tauri::command(async)]
fn filter_written() -> Option<u64> {
    let since = filter::written()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some(since.as_secs())
}

/// Ein Item für die eigenen Listen des Lootfilters.
#[derive(Serialize)]
struct FilterName {
    name: String,
    label: String,
}

#[tauri::command]
fn suggest_filter(app: State<'_, App>, typed: &str) -> Vec<FilterName> {
    let found = filter::suggest(typed, lock(&app.settings).lang, 8).into_iter();
    found
        .map(|(name, label)| FilterName {
            name: name.to_owned(),
            label,
        })
        .collect()
}

#[derive(Serialize)]
struct FilterChoices {
    always: Vec<FilterName>,
    never: Vec<FilterName>,
    /// Tondateien im Ordner des Spiels.
    sounds: Vec<String>,
}

#[tauri::command(async)]
fn filter_choices(app: State<'_, App>) -> FilterChoices {
    let settings = lock(&app.settings).clone();
    let named = |list: Vec<String>| {
        let all = list.into_iter().map(|name| FilterName {
            label: filter::label(&name, settings.lang),
            name,
        });
        all.collect()
    };
    FilterChoices {
        always: named(settings.filter_always),
        never: named(settings.filter_never),
        sounds: filter::sounds(),
    }
}

#[tauri::command(async)]
fn make_filter(app: State<'_, App>) -> Result<String, String> {
    let lang = lock(&app.settings).lang;
    text::filter_installed(write_filter(&app), lang)
}

fn write_filter(app: &App) -> Result<PathBuf, filter::FilterError> {
    let wish = lock(&app.settings).filter();
    let league = lock(&app.market).league.clone();
    let build = lock(&app.build).clone();
    filter::install(&league, build.as_ref(), &wish)
}

/// So alt darf der Lootfilter werden, bevor er neue Kurse bekommt.
const FILTER_HOURS: u64 = 6;

/// Frischt einen vorhandenen Filter auf. Von selbst legt die App nie einen an.
fn refresh_filter(handle: &AppHandle) {
    let app = handle.state::<App>();
    loop {
        // Auch vor dem ersten Mal: Liga und Build müssen erst geladen sein.
        std::thread::sleep(Duration::from_secs(120));
        let old = filter::written()
            .and_then(|at| at.elapsed().ok())
            .is_some_and(|age| age.as_secs() >= FILTER_HOURS * 3600);
        if !old || !lock(&app.settings).filter_fresh || !lock(&app.catalog).complete() {
            continue;
        }
        match guarded(|| write_filter(&app)) {
            Some(Ok(_)) => {
                let _ = handle.emit_to("main", "filter", ());
            }
            Some(Err(e)) => {
                tracing::warn!("Lootfilter: {e}");
                std::thread::sleep(Duration::from_secs(1800));
            }
            None => return,
        }
    }
}

/// Die Kiste, das Nützlichste zuerst.
#[tauri::command(async)]
fn stash(app: State<'_, App>, cloud: State<'_, cloud::Cloud>) -> StashView {
    let lang = lock(&app.settings).lang;
    let league = lock(&app.market).league.clone();
    let items = stash_of(&app);
    let now = exalith_core::stash::now();
    let stash = lock(&app.stash);
    let total = stash.total(&league);
    StashView {
        total: text::stash_total(&total, lang),
        total_note: text::stash_total_note(&total, items.len(), stash.before(&league, now), lang),
        waiting: stash.unpriced(&league, now).count(),
        pricing: lock(&app.pricing).is_some(),
        problem: lock(&app.pricing_error).clone(),
        site: cloud.view(lang),
        items,
    }
}

/// Holt die Preise von heute, eins nach dem anderen. Läuft schon einer, macht der weiter.
#[tauri::command]
fn price_stash(handle: AppHandle, app: State<'_, App>) {
    *lock(&app.pricing_error) = None;
    start_pricing(&handle);
}

#[tauri::command]
fn stop_prices(handle: AppHandle, app: State<'_, App>) {
    if let Some(c) = lock(&app.pricing).take() {
        c.store(true, Ordering::Relaxed);
    }
    let _ = handle.emit("stash", ());
}

fn start_pricing(handle: &AppHandle) {
    let app = handle.state::<App>();
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut pricing = lock(&app.pricing);
        if pricing.is_some() {
            return;
        }
        *pricing = Some(Arc::clone(&cancel));
    }
    let for_thread = handle.clone();
    let spawned = std::thread::Builder::new()
        .name("kiste-preise".into())
        .spawn(move || price_all(&for_thread, &cancel));
    if let Err(e) = spawned {
        tracing::error!("Preise: {e}");
        *lock(&app.pricing) = None;
    }
}

/// So viele Preisabfragen bleiben für die Taste im Spiel frei.
const CHECKS_FOR_THE_GAME: u32 = 2;
/// Scheitern mehr Items nacheinander, liegt es nicht an ihnen.
const MOST_ODD: u32 = 3;

fn price_all(handle: &AppHandle, cancel: &AtomicBool) {
    let app = handle.state::<App>();
    let mut odd: Vec<u32> = Vec::new();
    let mut in_a_row = 0;
    let _ = handle.emit("stash", ());
    while !cancel.load(Ordering::Relaxed) {
        let market = Arc::clone(&lock(&app.market));
        let next = {
            // Beide Sperren: sonst fände ein gerade gemerktes Item weder diesen Lauf noch einen neuen.
            let stash = lock(&app.stash);
            let mut pricing = lock(&app.pricing);
            let next = stash
                .unpriced(&market.league, exalith_core::stash::now())
                .filter(|k| !odd.contains(&k.id))
                .min_by_key(|k| k.worth(&market.league).map_or(0, |w| w.at))
                .cloned();
            if next.is_none() && !cancel.load(Ordering::Relaxed) {
                *pricing = None;
            }
            next
        };
        let Some(kept) = next else { break };
        if market.checks_left() <= CHECKS_FOR_THE_GAME {
            std::thread::sleep(Duration::from_secs(1));
            continue;
        }
        let found = guarded(|| kept.appraise(&market, cancel));
        match found.unwrap_or_else(|| Err(MarketError::BadResponse("Absturz".into()))) {
            Ok(worth) => {
                in_a_row = 0;
                let mut stash = lock(&app.stash);
                stash.price_found(&kept, worth);
                stash.note_total(&market.league, exalith_core::stash::now());
                if let Err(e) = save_stash(&app, &stash) {
                    tracing::error!("Kiste: {e}");
                }
                handle.state::<cloud::Cloud>().changed();
            }
            Err(MarketError::RateLimited { .. }) => std::thread::sleep(Duration::from_secs(5)),
            Err(MarketError::Cancelled) => {}
            // Mit diesem Item kann die Handelsseite nichts anfangen, die anderen sollen trotzdem drankommen.
            Err(MarketError::BadResponse(e)) if in_a_row < MOST_ODD => {
                tracing::warn!("Preis übersprungen: {e}");
                odd.push(kept.id);
                in_a_row += 1;
            }
            Err(e) => {
                tracing::warn!("Preise: {e}");
                let mut pricing = lock(&app.pricing);
                if !cancel.load(Ordering::Relaxed) {
                    let lang = lock(&app.settings).lang;
                    *lock(&app.pricing_error) = Some(text::problem(&CheckError::Market(e), lang));
                    *pricing = None;
                }
                break;
            }
        }
        let _ = handle.emit("stash", ());
    }
    let _ = handle.emit("stash", ());
}

fn save_stash(app: &App, stash: &Stash) -> std::io::Result<()> {
    files::save_json(&app.beside("stash.json"), stash)
}

/// Holt, was man selbst öffentlich zum Verkauf anbietet, in die Kiste.
#[tauri::command(async)]
fn load_offers(handle: AppHandle, app: State<'_, App>, account: &str) -> Result<String, String> {
    let account = account.trim();
    let lang = {
        let mut s = lock(&app.settings);
        let known = account
            .rsplit_once('#')
            .is_some_and(|(name, n)| !name.is_empty() && !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        if !known {
            return Err(text::account_format(s.lang));
        }
        if s.account != account {
            account.clone_into(&mut s.account);
            s.save(&app.path).map_err(|e| e.to_string())?;
        }
        s.lang
    };
    let market = Arc::clone(&lock(&app.market));
    let (found, complete) = market
        .sold_by(account, &AtomicBool::new(false))
        .map_err(|e| text::problem(&CheckError::Market(e), lang))?;
    let new = {
        let mut stash = lock(&app.stash);
        let had = stash.here(&market.league).next().is_some();
        let new = stash.sync(&found, complete, &market.league, account);
        save_stash(&app, &stash).map_err(|e| text::not_saved(&e, lang))?;
        if had && stash.here(&market.league).next().is_none() {
            handle.state::<cloud::Cloud>().emptied(&app);
        }
        new
    };
    let _ = app.jobs.send(Job::Stash);
    handle.state::<cloud::Cloud>().changed();
    *lock(&app.pricing_error) = None;
    start_pricing(&handle);
    let _ = handle.emit("stash", ());
    Ok(text::offers_loaded(found.len(), new, lang))
}

fn stash_of(app: &App) -> Vec<KeptView> {
    let (lang, rules) = {
        let s = lock(&app.settings);
        (s.lang, s.rules())
    };
    let level = app.level();
    let league = lock(&app.market).league.clone();
    let items: Vec<Kept> = lock(&app.stash).here(&league).cloned().collect();
    let fits = lock(&app.stash_fits).clone();
    let views = items.iter().filter_map(|k| {
        let fits = fits.get(&k.id).map(Vec::as_slice);
        let view = KeptView::new(k, fits, rules, level, lang)?.with_price(k, &league, lang);
        Some(view.with_sale(k, &league, rules.worth_selling_ex, lang))
    });
    let mut list: Vec<KeptView> = views.collect();
    KeptView::sort(&mut list);
    list
}

#[tauri::command(async)]
fn keep_item(handle: AppHandle, app: State<'_, App>, item: &str) -> Result<(), String> {
    let lang = lock(&app.settings).lang;
    match keep(&handle, &app, item) {
        Ok((Added::Full, _)) => Err(format!("{}. {}", text::kept(Added::Full, lang), text::stash_full(lang))),
        Ok(_) => Ok(()),
        Err(e) => Err(e),
    }
}

#[tauri::command(async)]
fn drop_item(handle: AppHandle, app: State<'_, App>, id: u32) -> Result<(), String> {
    {
        let (lang, league) = (lock(&app.settings).lang, lock(&app.market).league.clone());
        let mut stash = lock(&app.stash);
        let had = stash.remove(id);
        save_stash(&app, &stash).map_err(|e| text::not_saved(&e, lang))?;
        if had && stash.here(&league).next().is_none() {
            handle.state::<cloud::Cloud>().emptied(&app);
        }
    }
    lock(&app.stash_fits).remove(&id);
    handle.state::<cloud::Cloud>().changed();
    let _ = handle.emit("stash", ());
    Ok(())
}

fn keep(handle: &AppHandle, app: &App, item: &str) -> Result<(Added, Option<Kept>), String> {
    let (lang, league) = (lock(&app.settings).lang, lock(&app.market).league.clone());
    let (added, kept) = {
        let mut stash = lock(&app.stash);
        let added = stash.add(item, &league).map_err(|e| text::problem(&e, lang))?;
        if matches!(added, Added::New | Added::Counted) {
            save_stash(app, &stash).map_err(|e| text::not_saved(&e, lang))?;
        }
        let kept = stash.find(item, &league).cloned();
        (added, kept)
    };
    let _ = app.jobs.send(Job::Stash);
    start_pricing(handle);
    let _ = handle.emit("stash", ());
    Ok((added, kept))
}

/// Der geladene Build neben einem fremden. Der fremde wird nicht gespeichert.
#[tauri::command(async)]
fn compare_build(app: State<'_, App>, source: &str) -> Result<CompareView, String> {
    let lang = lock(&app.settings).lang;
    let mine = lock(&app.build)
        .clone()
        .ok_or_else(|| text::problem(&CheckError::NoBuild, lang))?;
    let problem = |e| text::build_problem(&e, lang);
    let target = build::load(source).map_err(problem)?;
    let compared = compare(&mine, &target).map_err(problem)?;
    Ok(CompareView::new(&compared, &target, lang))
}

#[tauri::command]
fn check_text(app: State<'_, App>, item: String) {
    let ask = app.next_check(Asker::Main);
    let _ = app.jobs.send(Job::Check(item, ask));
}

/// Den Preis noch einmal suchen, nur mit dem, was angekreuzt ist. `nr`: die Karte dazu.
/// Zurück kommt die Nummer der neuen Suche, oder nichts: das Item dazu ist nicht mehr da.
#[tauri::command]
fn price_again(handle: AppHandle, app: State<'_, App>, nr: u32, chosen: Chosen) -> Option<u32> {
    let found = {
        let mut all = lock(&app.checked);
        [Asker::Key, Asker::Main].into_iter().find_map(|from| {
            let (_, checked) = all[from as usize].take_if(|(known, _)| *known == nr)?;
            Some((from, checked))
        })
    };
    let (from, checked) = found?;
    let (lang, rules) = {
        let s = lock(&app.settings);
        (s.lang, s.rules())
    };
    let ask = app.next_check(from);
    let nr = ask.nr;
    price(&handle, checked, Some(chosen), ask, rules, lang);
    Some(nr)
}

/// Was eine Ware in den letzten Tagen gekostet hat: Stunde und Erhabene je Stück. Fragt unsere Website,
/// gesendet wird nur die Kennung der Ware. Leer: dafür gibt es keinen Verlauf.
#[tauri::command(async)]
fn price_history(app: State<'_, App>, good: &str) -> Vec<(u64, f64)> {
    let league = lock(&app.market).league.clone();
    // Für die ewigen Ligen sammelt die Website nichts.
    if ["Standard", "Hardcore"].contains(&league.as_str()) {
        return Vec::new();
    }
    let found = exalith_core::site::history(exalith_core::site::SITE, good, league.starts_with("HC "));
    found.unwrap_or_else(|e| {
        tracing::warn!("Verlauf: {e}");
        Vec::new()
    })
}

#[derive(Serialize)]
struct ItemChoice {
    label: String,
    entry: Entry,
}

#[tauri::command]
fn suggest_items(app: State<'_, App>, typed: &str) -> Vec<ItemChoice> {
    let lang = lock(&app.settings).lang;
    let catalog = Arc::clone(&lock(&app.catalog));
    let found = catalog.items(typed, 8).into_iter();
    found
        .map(|entry| ItemChoice {
            label: entry.label(lang),
            entry,
        })
        .collect()
}

#[tauri::command]
fn suggest_stats(app: State<'_, App>, typed: &str) -> Vec<StatEntry> {
    catalog::stats(typed, lock(&app.settings).lang, 8)
}

/// Eine Seite Angebote. Der Gewinn im eigenen Build kommt danach einzeln als „rated".
#[tauri::command(async)]
fn find_offers(
    app: State<'_, App>,
    mut find: Find,
    wearable: bool,
    from: usize,
    again: bool,
) -> Result<FoundView, String> {
    let lang = lock(&app.settings).lang;
    let has_build = lock(&app.build).is_some();
    find.level = (wearable && has_build).then(|| app.level().max(1));
    let cancel = renew(&app.searching);
    let market = Arc::clone(&lock(&app.market));
    let found = search::search(&market, &find, from, again, &cancel).map_err(|e| text::problem(&e, lang))?;
    if lock(&app.build).is_some() {
        for o in &found.offers {
            let _ = app.jobs.send(Job::Rate(Box::new(o.offer.clone()), Arc::clone(&cancel)));
        }
    }
    Ok(FoundView::new(&found, lang))
}

/// Die Karte kennt ihre Höhe erst nach dem Zeichnen und meldet sie dann.
#[tauri::command]
fn show_card(handle: AppHandle, app: State<'_, App>, width: f64, height: f64, stay: bool) -> tauri::Result<()> {
    let Some(card) = handle.get_webview_window("card") else {
        return Ok(());
    };
    let cursor = *lock(&app.card_at);
    let monitor = handle
        .monitor_from_point(cursor.x, cursor.y)?
        .or(handle.primary_monitor()?);
    if let Some(m) = monitor {
        let size = LogicalSize::new(width, height);
        card.set_size(size)?;
        let size = size.to_physical::<f64>(m.scale_factor());
        let gap = 24.0 * m.scale_factor();
        let (left, top) = (f64::from(m.position().x), f64::from(m.position().y));
        let right = left + f64::from(m.size().width);
        let bottom = top + f64::from(m.size().height);
        // Neben die Maus, und auf die andere Seite, wenn rechts kein Platz ist.
        let old = *lock(&app.card_corner);
        let x = if stay {
            old.x.min(right - size.width)
        } else if cursor.x + gap + size.width <= right {
            cursor.x + gap
        } else {
            cursor.x - gap - size.width
        };
        // Beim Umblättern bleibt der Kopf stehen, sonst rutschen die Knöpfe unter der Maus weg.
        let y = if stay { old.y } else { cursor.y - size.height / 2.0 };
        let corner = PhysicalPosition::new(x.max(left), y.min(bottom - size.height).max(top));
        *lock(&app.card_corner) = corner;
        card.set_position(corner)?;
    }
    card.show()
}

/// `nr`: die Karte, die ausgeblendet wird. Eine neuere Prüfung läuft weiter.
#[tauri::command]
fn hide_card(handle: AppHandle, app: State<'_, App>, nr: Option<u32>) -> tauri::Result<()> {
    if nr.is_some() {
        app.stop_check(Asker::Key, nr);
    }
    handle.get_webview_window("card").map_or(Ok(()), |c| c.hide())
}

#[tauri::command(async)]
fn advisor(app: State<'_, App>) -> AdvisorView {
    let (lang, rules, budget, since, follows) = {
        let s = lock(&app.settings);
        (s.lang, s.rules(), s.budget(), s.build_since, !s.build_file.is_empty())
    };
    // Vor 0.1.8 geladen: das Alter ist unbekannt, neu ist der Build jedenfalls nicht.
    let hours = (since > 0).then(|| exalith_core::stash::now().saturating_sub(since) / 3600);
    let (who, level) = match &*lock(&app.build) {
        Some(b) => (Some(text::who(&b.class, b.level, lang)), b.level),
        None => (None, 0),
    };
    let next = guide_now(&app).and_then(|(_, _, ahead)| ahead);
    let stash = stash_of(&app);
    let mut selling: Vec<_> = stash.iter().filter_map(|k| Some((k.sell_ex, k.sell()?))).collect();
    selling.sort_by(|a, b| b.0.total_cmp(&a.0));
    let shop = {
        let s = lock(&app.shop);
        ShopView {
            found: s.found.iter().take(3).map(|f| SuggestionView::new(f, lang)).collect(),
            searching: s.searching.clone(),
            done: s.done,
            problem: s.problem.clone(),
            budget: text::budget(budget, lang),
        }
    };
    let a = lock(&app.advisor);
    let place = lock(&app.place).too_high().map(|p| text::too_high(p, lang));
    AdvisorView {
        place,
        tree: a.ideas.as_ref().and_then(|_| text::tree_problem(&a.tree, level, lang)),
        loaded: who.as_ref().and(hours).map(|h| text::build_age(h, lang)),
        stale: who.is_some() && !follows && hours.is_none_or(|h| h >= STALE_HOURS),
        problem: match who {
            None => Some(text::problem(&CheckError::NoBuild, lang)),
            Some(_) => a.failed.then(|| text::build_unusable(lang)),
        },
        who,
        pending: a.pending,
        guide: next.map(|a| guide_next(&a, lang)).unwrap_or_default(),
        stash: stash.iter().filter_map(|k| k.next(lang)).take(3).collect(),
        shop,
        sell: selling.into_iter().map(|(_, fact)| fact).take(3).collect(),
        advice: a.ideas.as_ref().map(|i| AdviceView::new(i, rules, lang)),
        profile: a.profile.as_ref().map(|p| ProfileView::new(p, lang)),
    }
}

/// Auf dem Bildschirm, auf dem gespielt wird: rechts am Rand oder da, wohin ihn der Spieler gezogen hat.
#[tauri::command]
fn show_advisor(handle: AppHandle, app: State<'_, App>, width: f64, height: f64) -> tauri::Result<()> {
    let Some(window) = handle.get_webview_window("advisor") else {
        return Ok(());
    };
    let cursor = *lock(&app.advisor_at);
    let monitor = handle
        .monitor_from_point(cursor.x, cursor.y)?
        .or(handle.primary_monitor()?);
    if let Some(m) = monitor {
        let scale = m.scale_factor();
        let screen = m.size().to_logical::<f64>(scale);
        let gap = 16.0;
        let (spot, most) = {
            let s = lock(&app.settings);
            (s.advisor_spot, s.advisor_height)
        };
        // Oben fest: sonst springt das Fenster, sobald ein Abschnitt dazukommt.
        let (x, y) = spot.unwrap_or((screen.width - width - gap, gap));
        // Ein kleinerer Bildschirm als beim Ziehen: ganz sichtbar bleiben.
        let x = x.min(screen.width - width).max(0.0);
        let y = y.min(screen.height - ADVISOR_LEAST - gap).max(0.0);
        let height = height
            .min(most.unwrap_or(f64::MAX).max(ADVISOR_LEAST))
            .min(screen.height - y - gap);
        window.set_size(LogicalSize::new(width, height))?;
        let corner = PhysicalPosition::new(
            f64::from(m.position().x) + x * scale,
            f64::from(m.position().y) + y * scale,
        );
        window.set_position(corner)?;
        *lock(&app.advisor_corner) = corner;
    }
    window.show()
}

/// Was der Spieler gerade mit dem Berater macht.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Moving {
    /// Wo im Fenster er es angefasst hat, bleibt unter der Maus.
    Move {
        x: f64,
        y: f64,
    },
    /// So weit liegt der Griff über dem unteren Rand.
    Size {
        rest: f64,
    },
    Drop,
    Reset,
}

/// Verschieben und Höhe ändern. Das eigene Ziehen von Windows ginge nicht: der Berater bekommt
/// nie den Fokus, damit das Spiel ihn behält.
#[tauri::command]
fn move_advisor(handle: AppHandle, app: State<'_, App>, how: Moving) -> tauri::Result<()> {
    let Some(window) = handle.get_webview_window("advisor") else {
        return Ok(());
    };
    let scale = window.scale_factor()?;
    let mouse = handle.cursor_position()?;
    match how {
        Moving::Move { x, y } => {
            let corner = PhysicalPosition::new(mouse.x - x * scale, mouse.y - y * scale);
            window.set_position(corner)?;
            *lock(&app.advisor_corner) = corner;
        }
        Moving::Size { rest } => {
            let top = lock(&app.advisor_corner).y;
            let height = ((mouse.y - top) / scale + rest).max(ADVISOR_LEAST);
            let width = f64::from(window.inner_size()?.width) / scale;
            window.set_size(LogicalSize::new(width, height))?;
            lock(&app.settings).advisor_height = Some(height);
        }
        Moving::Drop => {
            let corner = *lock(&app.advisor_corner);
            let monitor = handle.monitor_from_point(mouse.x, mouse.y)?;
            let mut s = lock(&app.settings);
            if let Some(m) = monitor {
                let edge = m.position().cast::<f64>();
                s.advisor_spot = Some(((corner.x - edge.x) / scale, (corner.y - edge.y) / scale));
                // Beim nächsten Neuzeichnen auf demselben Bildschirm bleiben.
                *lock(&app.advisor_at) = mouse;
            }
            s.save(&app.path)?;
        }
        Moving::Reset => {
            let mut s = lock(&app.settings);
            s.advisor_spot = None;
            s.advisor_height = None;
            s.save(&app.path)?;
        }
    }
    Ok(())
}

/// `build`: gleich dort, wo man einen Build lädt.
#[tauri::command]
fn open_main(handle: AppHandle, build: Option<bool>) {
    show_main(&handle);
    if build == Some(true) {
        let _ = handle.emit_to("main", "build", ());
    }
}

#[tauri::command]
fn hide_advisor(handle: AppHandle) -> tauri::Result<()> {
    handle.get_webview_window("advisor").map_or(Ok(()), |w| w.hide())
}

/// Verfolgt das Log des Spiels, wenn der Spieler es eingeschaltet hat, sonst endet hier alles.
fn follow_log(handle: &AppHandle) {
    let app = handle.state::<App>();
    let stop = renew(&app.logging);
    *lock(&app.place) = Place::default();
    *lock(&app.log) = LogState::Off;
    let (on, path) = {
        let s = lock(&app.settings);
        (s.read_log, s.log_path.clone())
    };
    if !on {
        return;
    }
    let path = if path.is_empty() {
        log::find()
    } else {
        Some(path.into())
    };
    let Some(mut log) = path.and_then(|p| Log::open(&p).ok()) else {
        *lock(&app.log) = LogState::Missing;
        return;
    };
    *lock(&app.log) = LogState::Reading;
    let for_thread = handle.clone();
    let spawned = std::thread::Builder::new().name("spiel-log".into()).spawn(move || {
        let mut changed = true;
        while !stop.load(Ordering::Relaxed) {
            if changed {
                moved(&for_thread, log.place(), &stop);
            }
            std::thread::sleep(Duration::from_secs(1));
            // Beim Neustart des Spiels fehlt die Datei kurz.
            changed = log.read().unwrap_or(false);
        }
    });
    if let Err(e) = spawned {
        tracing::error!("Spiel-Log: {e}");
        *lock(&app.log) = LogState::Off;
    }
}

/// Neues Gebiet oder neue Stufe: Akte oder Maps umstellen und die Fenster auffrischen.
fn moved(handle: &AppHandle, place: &Place, stop: &AtomicBool) {
    let app = handle.state::<App>();
    {
        let mut now = lock(&app.place);
        // Unter der Sperre prüfen: ein abgelöster Leser darf nichts mehr eintragen.
        if stop.load(Ordering::Relaxed) {
            return;
        }
        now.clone_from(place);
    }
    let switched = place.phase().is_some_and(|phase| {
        let mut s = lock(&app.settings);
        let new = s.phase != phase;
        s.phase = phase;
        new && s.save(&app.path).is_ok()
    });
    if switched {
        let _ = handle.emit_to("main", "settings", ());
    }
    let _ = handle.emit("advisor", ());
}

/// Rechnet Ratschläge und Profil im Voraus, damit sie im Spiel sofort da sind. Eigener Thread
/// mit eigener Rechnung: die Taste für Items soll währenddessen weiter gehen.
fn advise(handle: &AppHandle, build: Option<Build>) {
    let app = handle.state::<App>();
    let cancel = renew(&app.advising);
    *lock(&app.advisor) = Advisor {
        pending: build.is_some(),
        ..Advisor::default()
    };
    let _ = handle.emit("advisor", ());
    let Some(build) = build else { return };
    let for_thread = handle.clone();
    let spawned = std::thread::Builder::new()
        .name("berater".into())
        .stack_size(exalith_core::STACK_SIZE)
        .spawn(move || {
            let handle = for_thread;
            let app = handle.state::<App>();
            // Unter der Sperre prüfen: ein abgelöster Build darf nichts mehr eintragen.
            let update = |change: &dyn Fn(&mut Advisor)| {
                {
                    let mut a = lock(&app.advisor);
                    if cancel.load(Ordering::Relaxed) {
                        return;
                    }
                    change(&mut a);
                }
                let _ = handle.emit("advisor", ());
            };
            let result = calculated(|| {
                let mut character = Character::with_helpers(build, helpers::affordable(free_memory()))?;
                let ideas = character.ideas()?;
                update(&|a| {
                    a.tree = character.tree.clone();
                    a.ideas = Some(ideas.clone());
                });
                if !cancel.load(Ordering::Relaxed) {
                    let profile = character.profile()?;
                    update(&|a| a.profile = Some(profile.clone()));
                }
                Ok(())
            });
            if let Err(e) = &result {
                tracing::error!("Berater: {e}");
            }
            return_memory();
            update(&|a| {
                a.pending = false;
                a.failed = result.is_err() && a.ideas.is_none();
            });
        });
    if let Err(e) = spawned {
        tracing::error!("Berater: {e}");
        let mut a = lock(&app.advisor);
        a.pending = false;
        a.failed = true;
    }
}

#[tauri::command]
fn open_trade(handle: AppHandle, url: String) -> Result<(), String> {
    let known = ["https://pathofexile2.com/trade/", "https://www.pathofexile.com/trade2/"];
    if !known.iter().any(|k| url.starts_with(k)) {
        return Err("unbekannte Adresse".into());
    }
    handle.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// Wo es Path of Building für PoE 2 gibt.
#[tauri::command]
fn open_pob(handle: AppHandle) -> Result<(), String> {
    let url = "https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/releases/latest";
    handle.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// Öffnet genau dieses Angebot. `false`: es ist inzwischen weg.
#[tauri::command]
async fn open_offer(handle: AppHandle, offer: OfferLink) -> Result<bool, String> {
    let market = Arc::clone(&lock(&handle.state::<App>().market));
    let url = tauri::async_runtime::spawn_blocking(move || {
        if offer.seller.is_empty() {
            return Some(offer.search);
        }
        market.offer_url(&offer.seller, &offer.base, &AtomicBool::new(false))
    });
    let Some(url) = url.await.map_err(|e| e.to_string())? else {
        return Ok(false);
    };
    open_trade(handle, url).map(|()| true)
}

#[derive(Clone, Serialize)]
#[serde(tag = "step", rename_all = "snake_case")]
enum PlanEvent {
    Searching {
        slot: String,
        index: usize,
        total: usize,
    },
    Found {
        suggestion: Box<SuggestionView>,
    },
    Done {
        empty: Vec<String>,
        problem: Option<String>,
    },
}

#[tauri::command]
fn start_plan(handle: AppHandle, app: State<'_, App>) -> Result<(), String> {
    let settings = lock(&app.settings).clone();
    let lang = settings.lang;
    let build = lock(&app.build)
        .clone()
        .ok_or_else(|| text::problem(&CheckError::NoBuild, lang))?;
    let market = Arc::clone(&lock(&app.market));
    let cancel = Arc::new(AtomicBool::new(false));
    if let Some(old) = lock(&app.planning).replace(Arc::clone(&cancel)) {
        old.store(true, Ordering::Relaxed);
    }
    *lock(&app.shop) = Shop {
        run: Some(Arc::clone(&cancel)),
        searching: Some(String::new()),
        ..Shop::default()
    };
    let _ = handle.emit("advisor", ());
    // Eigener Thread mit eigener Rechnung: die Taste im Spiel soll währenddessen weiter gehen.
    std::thread::Builder::new()
        .name("planer".into())
        .stack_size(exalith_core::STACK_SIZE)
        .spawn(move || {
            let send = |e: PlanEvent| {
                // Eine abgelöste Suche darf nicht mehr in die Liste der neuen schreiben.
                if !cancel.load(Ordering::Relaxed) {
                    let _ = handle.emit_to("main", "plan", e);
                }
            };
            let note = |change: &dyn Fn(&mut Shop)| {
                {
                    let app = handle.state::<App>();
                    let mut shop = lock(&app.shop);
                    // Neuer Build oder neue Suche: hier gehört nichts mehr hinein.
                    if !shop.run.as_ref().is_some_and(|run| Arc::ptr_eq(run, &cancel)) {
                        return;
                    }
                    change(&mut shop);
                }
                let _ = handle.emit("advisor", ());
            };
            let mut index = 0;
            let done = calculated(|| {
                let c = Character::new(build)?;
                plan(
                    &c,
                    &market,
                    settings.rules(),
                    settings.budget(),
                    &SLOTS,
                    &cancel,
                    |step| match step {
                        Step::Searching(slot) => {
                            index += 1;
                            note(&|s| s.searching = Some(text::slot(slot, lang)));
                            send(PlanEvent::Searching {
                                slot: text::slot(slot, lang),
                                index,
                                total: SLOTS.len(),
                            });
                        }
                        Step::Found(s) => {
                            note(&|shop| {
                                shop.found.push(s.clone());
                                shop.found
                                    .sort_by(|a, b| b.score_per_divine.total_cmp(&a.score_per_divine));
                            });
                            send(PlanEvent::Found {
                                suggestion: Box::new(SuggestionView::new(s, lang)),
                            });
                        }
                    },
                )
            });
            return_memory();
            let stopped = cancel.load(Ordering::Relaxed);
            let problem = match &done {
                Ok(p) => p.skipped.iter().find_map(|s| s.error.as_ref()),
                Err(e) => Some(e),
            };
            let problem = problem.filter(|_| !stopped).map(|e| text::problem(e, lang));
            note(&|s| {
                s.searching = None;
                s.done = !stopped;
                s.problem.clone_from(&problem);
            });
            send(match done {
                Ok(p) => PlanEvent::Done {
                    problem: p
                        .skipped
                        .iter()
                        .find_map(|s| s.error.as_ref())
                        .map(|e| text::problem(e, lang)),
                    empty: {
                        let none = p.skipped.iter().filter(|s| s.error.is_none());
                        none.map(|s| text::slot(&s.slot, lang)).collect()
                    },
                },
                Err(e) => PlanEvent::Done {
                    empty: Vec::new(),
                    problem: Some(text::problem(&e, lang)),
                },
            });
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn stop_plan(app: State<'_, App>) {
    cancel_plan(&app);
}

/// `true`, wenn vorher keiner abgebrochen hatte.
fn cancel_plan(app: &App) -> bool {
    let running = lock(&app.planning).take();
    running.is_some_and(|c| !c.swap(true, Ordering::Relaxed))
}

/// Besitzt Path of Building und arbeitet eine Prüfung nach der anderen ab.
fn worker(handle: &AppHandle, jobs: &Receiver<Job>) {
    let mut character = None;
    loop {
        // Die Kiste rechnet nur, wenn sonst nichts wartet: die Taste im Spiel geht vor.
        let job = match jobs.try_recv() {
            Ok(job) => job,
            Err(TryRecvError::Disconnected) => return,
            Err(TryRecvError::Empty) => {
                if rate_stash(handle, character.as_ref()) {
                    continue;
                }
                let Ok(job) = jobs.recv() else { return };
                job
            }
        };
        let (item, ask) = match job {
            Job::Load(build) => {
                let app = handle.state::<App>();
                let loaded = build.map(|b| calculated(|| Character::new(b)));
                let loaded = loaded.transpose();
                *lock(&app.build_error) = loaded.as_ref().err().map(|e| {
                    tracing::error!("Build: {e}");
                    text::build_unusable(lock(&app.settings).lang)
                });
                character = loaded.ok().flatten();
                app.loading.fetch_sub(1, Ordering::Relaxed);
                lock(&app.stash_fits).clear();
                let _ = handle.emit("stash", ());
                let _ = handle.emit_to("main", "ready", ());
                continue;
            }
            Job::Check(item, ask) => (item, ask),
            Job::Stash => continue,
            Job::Kept(added, kept, ask) => {
                let fits = character.as_ref().map(|c| fits_of(&kept, c));
                kept_card(handle, added, &kept, fits.as_deref(), false, &ask);
                continue;
            }
            Job::Rate(offer, cancel) => {
                if let Some(c) = character.as_ref().filter(|_| !cancel.load(Ordering::Relaxed)) {
                    guarded(|| rate(handle, c, &offer));
                }
                continue;
            }
        };
        let app = handle.state::<App>();
        let (lang, rules) = {
            let s = lock(&app.settings);
            (s.lang, s.rules())
        };
        if ask.off() {
            continue;
        }
        // Erst die sofortige Antwort aus dem Build, dann mit Preis.
        let checked = calculated(|| check(&item, character.as_ref(), None, rules, &ask.cancel));
        match checked {
            Ok(c) => {
                ask.answer(handle, CardView::new(&c, lang, true));
                price(handle, c, None, ask, rules, lang);
            }
            Err(e) => ask.answer(handle, CardView::failed(&e, lang)),
        }
    }
}

/// Der Preis kommt aus dem Netz und darf den Prüf-Thread nicht aufhalten: das nächste Item soll sofort dran sein.
fn price(handle: &AppHandle, mut checked: Checked, chosen: Option<Chosen>, ask: Ask, rules: Rules, lang: Lang) {
    let for_thread = handle.clone();
    let spawned = std::thread::Builder::new()
        .name("preis".into())
        .stack_size(exalith_core::STACK_SIZE)
        .spawn(move || {
            let market = Arc::clone(&lock(&for_thread.state::<App>().market));
            if !ask.off() {
                // Ohne Preis bleibt wenigstens das Urteil stehen.
                guarded(|| match chosen {
                    Some(chosen) => checked.price_again(&market, chosen, rules, &ask.cancel),
                    None => checked.add_price(&market, rules, &ask.cancel),
                });
                let card = CardView::new(&checked, lang, false);
                if !ask.off() {
                    lock(&for_thread.state::<App>().checked)[ask.from as usize] = Some((ask.nr, checked));
                }
                ask.answer(&for_thread, card);
            }
        });
    if let Err(e) = spawned {
        tracing::error!("Preis: {e}");
    }
}

/// Ein Item, an dem die Rechnung zerbricht, darf den Thread nicht mitreißen. `None`: sie ist zerbrochen.
fn guarded<T>(work: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(work)).ok()
}

/// Zerbricht die Rechnung, ist das ein Fehler wie jeder andere: Wer darauf wartet, erfährt davon.
fn calculated<T>(work: impl FnOnce() -> Result<T, CheckError>) -> Result<T, CheckError> {
    guarded(work).unwrap_or_else(|| Err(CheckError::Pob("Absturz".into())))
}

fn fits_of(kept: &Kept, character: &Character) -> Vec<Fit> {
    guarded(|| kept.fits(character).unwrap_or_default()).unwrap_or_default()
}

/// Rechnet ein Item der Kiste. `false`: es ist keins mehr offen.
fn rate_stash(handle: &AppHandle, character: Option<&Character>) -> bool {
    let Some(character) = character else { return false };
    let app = handle.state::<App>();
    let open = |app: &App| {
        let done = lock(&app.stash_fits);
        lock(&app.stash)
            .items()
            .iter()
            .find(|k| !done.contains_key(&k.id))
            .cloned()
    };
    let Some(kept) = open(&app) else { return false };
    let fits = fits_of(&kept, character);
    lock(&app.stash_fits).insert(kept.id, fits);
    // Bei vielen Items nicht nach jedem neu zeichnen.
    let last = open(&app).is_none();
    if last || lock(&app.stash_fits).len().is_multiple_of(10) {
        let _ = handle.emit("stash", ());
    }
    if last {
        handle.state::<cloud::Cloud>().changed();
        let _ = handle.emit("advisor", ());
    }
    true
}

/// Merkt sich das Item sofort. Gerechnet wird danach: der Prüf-Thread lädt vielleicht gerade einen Build.
fn keep_copied(handle: &AppHandle, ask: Ask, pressed: Instant) {
    let app = handle.state::<App>();
    let copied = game::copied_item(pressed).unwrap_or_default();
    let nothing = copied.trim().is_empty();
    let good = is_good(&copied);
    // Ausrüstung liegt nicht in der Währungstruhe, dafür braucht es kein Bild.
    let look = lock(&app.settings).read_tab && (nothing || good);
    let shot = look.then(game::shot).flatten();
    if nothing && read_tab(handle, &app, shot.as_ref(), true, &ask) {
        return;
    }
    match keep(handle, &app, &copied) {
        Ok((added, Some(kept))) => {
            // Tauschware hat im Build keinen Platz, da gibt es nichts zu rechnen.
            let pending = !good && lock(&app.build).is_some();
            kept_card(handle, added, &kept, None, pending, &ask);
            if !good {
                let _ = app.jobs.send(Job::Kept(added, kept, ask.clone()));
            }
        }
        Ok((added, None)) => {
            let lang = lock(&app.settings).lang;
            ask.answer(handle, CardView::full(added, lang));
        }
        Err(e) => {
            let lang = lock(&app.settings).lang;
            let view = if nothing && look {
                CardView::nothing_to_keep(lang)
            } else {
                CardView::refused(e, lang)
            };
            ask.answer(handle, view);
        }
    }
    if good {
        read_tab(handle, &app, shot.as_ref(), false, &ask);
    }
}

/// Übernimmt alle Mengen der offenen Währungstruhe. `false`: sie ist nicht zu sehen.
/// `sure`: der Spieler meint bestimmt die Truhe, da darf die Suche länger dauern.
fn read_tab(handle: &AppHandle, app: &App, shot: Option<&tab::Shot>, sure: bool, ask: &Ask) -> bool {
    /// In dieser Größe war die Truhe zuletzt zu sehen.
    static SIZE: Mutex<Option<f64>> = Mutex::new(None);
    /// Nur das neueste Foto zählt, ein älteres kennt die alten Mengen.
    static NEWEST: AtomicU32 = AtomicU32::new(0);
    let mine = NEWEST.fetch_add(1, Ordering::Relaxed) + 1;
    let old = || NEWEST.load(Ordering::Relaxed) != mine;
    let Some(shot) = shot else { return false };
    let known = *lock(&SIZE);
    let seen = known.and_then(|size| tab::read(shot, Some(size), &old));
    let all = || (sure || known.is_none()).then(|| tab::read(shot, None, &old)).flatten();
    let Some(seen) = seen.or_else(all) else {
        // Abgelöst: das neuere Foto antwortet.
        return old();
    };
    *lock(&SIZE) = Some(seen.size);
    let (lang, league) = (lock(&app.settings).lang, lock(&app.market).league.clone());
    let (changed, saved) = {
        let mut stash = lock(&app.stash);
        if old() {
            return true;
        }
        let had = stash.here(&league).next().is_some();
        let changed = stash.count_tab(&seen.counts, &league);
        let saved = save_stash(app, &stash);
        if had && stash.here(&league).next().is_none() {
            handle.state::<cloud::Cloud>().emptied(app);
        }
        (changed, saved)
    };
    tracing::info!("Währungstruhe: {changed} geändert, {} unklar", seen.unclear.len());
    ask.answer(
        handle,
        match saved {
            Ok(()) => CardView::tab(&seen, lang),
            Err(e) => CardView::refused(text::not_saved(&e, lang), lang),
        },
    );
    if changed > 0 {
        let _ = app.jobs.send(Job::Stash);
        start_pricing(handle);
        handle.state::<cloud::Cloud>().changed();
        let _ = handle.emit("stash", ());
    }
    true
}

fn kept_card(handle: &AppHandle, added: Added, kept: &Kept, fits: Option<&[Fit]>, pending: bool, ask: &Ask) {
    let app = handle.state::<App>();
    let (lang, rules) = {
        let s = lock(&app.settings);
        (s.lang, s.rules())
    };
    if let Some(view) = KeptView::new(kept, fits, rules, app.level(), lang) {
        ask.answer(handle, CardView::kept(added, &view, pending, lang));
    }
}

/// Kopiert sofort, auch wenn der Prüf-Thread noch beschäftigt ist: später läge etwas anderes unter der Maus.
fn check_copied(handle: &AppHandle, ask: Ask, pressed: Instant) {
    let app = handle.state::<App>();
    let item = game::copied_item(pressed).unwrap_or_default();
    if !item.trim().is_empty() && app.loading.load(Ordering::Relaxed) > 0 {
        ask.answer(handle, CardView::loading(lock(&app.settings).lang));
    }
    let _ = app.jobs.send(Job::Check(item, ask));
}

fn rate(handle: &AppHandle, character: &Character, offer: &Offer) {
    let (lang, rules) = {
        let app = handle.state::<App>();
        let s = lock(&app.settings);
        (s.lang, s.rules())
    };
    // Gemmen, Fläschchen und Ähnliches haben keinen Platz: dann gibt es schlicht keine Angabe.
    if let Ok(fits) = character.fits(&offer.text, &offer.needs)
        && !fits.is_empty()
    {
        let view = RatingView::new(&offer.id, &judge(Some(&fits), None, rules), lang);
        let _ = handle.emit_to("main", "rated", view);
    }
}

/// Itemnamen und Ligen laden. Die App ist derweil schon benutzbar.
fn load_catalog(handle: &AppHandle) {
    let Ok(dir) = handle.path().app_cache_dir() else {
        return;
    };
    let app = handle.state::<App>();
    // Am Patchtag fehlen die Listen oft eine Weile: weiter versuchen statt einen Neustart zu verlangen.
    for minutes in [1, 2, 5, 10].into_iter().chain(std::iter::repeat(30)) {
        let catalog = Catalog::load(&dir);
        let complete = catalog.complete();
        *lock(&app.catalog) = Arc::new(catalog);
        app.use_league(handle);
        let _ = handle.emit_to("main", "ready", ());
        if complete {
            break;
        }
        std::thread::sleep(Duration::from_secs(minutes * 60));
    }
}

/// Eine Taste ohne Strg oder Alt wäre in allen Programmen weg, und Strg+C braucht das Kopieren selbst.
fn usable(hotkey: &str) -> bool {
    let parts: Vec<&str> = hotkey.split('+').collect();
    let Some((key, mods)) = parts.split_last() else {
        return false;
    };
    let function_key = key
        .strip_prefix('F')
        .is_some_and(|n| n.parse::<u8>().is_ok_and(|n| (1..=24).contains(&n)));
    let has = |m: &str| mods.contains(&m);
    // Alt+F4 schließt Fenster, Alt+Tab wechselt sie.
    let special =
        matches!(*key, "Escape" | "Backspace" | "Enter" | "Space" | "Tab" | "Delete") || (*key == "F4" && has("Alt"));
    !special && (function_key || has("Ctrl") || has("Alt")) && !(*key == "C" && has("Ctrl"))
}

/// Dieselbe Taste zweimal. Das Wort kennt auch die Oberfläche.
const TAKEN: &str = "taken";

type OnKey = fn(&AppHandle, ShortcutState);

/// Belegt die Tasten für Item, Berater und Merken und meldet für jede, was nicht geklappt hat.
fn register(handle: &AppHandle, settings: &Settings) -> [Option<String>; 3] {
    let shortcuts = handle.global_shortcut();
    let _ = shortcuts.unregister_all();
    let keys: [(&str, OnKey); 3] = [
        (&settings.hotkey, item_key),
        (&settings.advisor_key, advisor_key),
        (&settings.keep_key, keep_key),
    ];
    let bind = |i: usize| {
        let (key, run) = keys[i];
        if !usable(key) {
            return Err("nicht erlaubt".to_owned());
        }
        if keys[..i].iter().any(|(other, _)| *other == key) {
            return Err(TAKEN.to_owned());
        }
        shortcuts
            .on_shortcut(key, move |handle, _, event| run(handle, event.state()))
            .map_err(|e| {
                tracing::warn!("Taste {key}: {e}");
                e.to_string()
            })
    };
    [0, 1, 2].map(|i| bind(i).err())
}

/// Solange ein Tastenfeld den Fokus hat, sind die Tasten frei. Sonst käme eine belegte dort nie an.
#[tauri::command]
fn pause_keys(handle: AppHandle, app: State<'_, App>, on: bool) {
    if on {
        let _ = handle.global_shortcut().unregister_all();
    } else {
        let settings = lock(&app.settings).clone();
        *lock(&app.key_errors) = register(&handle, &settings);
    }
}

fn item_key(handle: &AppHandle, state: ShortcutState) {
    let_go(handle, state, check_copied);
}

fn keep_key(handle: &AppHandle, state: ShortcutState) {
    let_go(handle, state, keep_copied);
}

/// Erst beim Loslassen kopieren: solange die Taste unten ist, leitet X11 alle Tasten
/// hierher um, und das Spiel bekäme vom Strg+C nichts mit.
fn let_go(handle: &AppHandle, state: ShortcutState, run: fn(&AppHandle, Ask, Instant)) {
    let app = handle.state::<App>();
    if state == ShortcutState::Pressed {
        if let Ok(at) = handle.cursor_position() {
            *lock(&app.card_at) = at;
        }
        return;
    }
    let (ask, pressed) = (app.next_check(Asker::Key), Instant::now());
    let for_thread = handle.clone();
    let spawned = std::thread::Builder::new()
        .name("kopieren".into())
        .spawn(move || run(&for_thread, ask, pressed));
    if let Err(e) = spawned {
        tracing::error!("Kopieren: {e}");
    }
}

/// Beim Loslassen, sonst würde eine gehaltene Taste das Fenster flackern lassen.
fn advisor_key(handle: &AppHandle, state: ShortcutState) {
    if state == ShortcutState::Released {
        if let Ok(at) = handle.cursor_position() {
            *lock(&handle.state::<App>().advisor_at) = at;
        }
        let _ = handle.emit_to("advisor", "toggle", ());
    }
}

/// Eine beendete Rechnung hinterlässt mehrere hundert MB freien, aber nicht zurückgegebenen Speicher.
/// Windows gibt ihn von selbst zurück.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
#[allow(unsafe_code)]
fn return_memory() {
    // SAFETY: hat keine Voraussetzungen und darf von jedem Thread aus laufen.
    unsafe { libc::malloc_trim(0) };
}
#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
fn return_memory() {}

/// Freier Speicher in MB: danach richtet sich, wie viele Rechenkerne der Berater startet.
#[cfg(windows)]
#[allow(unsafe_code)]
fn free_memory() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: die Struktur gehört uns, und ihre Größe steht wie verlangt in `dwLength`.
    let known = unsafe { GlobalMemoryStatusEx(&raw mut status) } != 0;
    known.then_some(status.ullAvailPhys / (1024 * 1024))
}
#[cfg(not(windows))]
fn free_memory() -> Option<u64> {
    helpers::free_memory()
}

fn show_main(handle: &AppHandle) {
    if let Some(w) = handle.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn tray(handle: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(handle, "open", "Exalith", true, None::<&str>)?;
    let quit = MenuItem::with_id(handle, "quit", "Beenden / Quit", true, None::<&str>)?;
    let mut tray = TrayIconBuilder::new()
        .tooltip("Exalith")
        .menu(&Menu::with_items(handle, &[&open, &quit])?)
        .on_menu_event(|handle, e| match e.id().as_ref() {
            "open" => show_main(handle),
            "quit" => handle.exit(0),
            _ => {}
        });
    if let Some(icon) = handle.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(handle)?;
    Ok(())
}

/// Wayland erlaubt weder eigene Fensterpositionen noch globale Tasten. Das Spiel läuft über
/// Proton ohnehin als X11-Fenster, also nehmen wir denselben Weg.
#[cfg(target_os = "linux")]
#[allow(unsafe_code)]
fn prefer_x11() {
    let unset = |k| std::env::var_os(k).is_none();
    // SAFETY: läuft als Erstes in main, es gibt noch keine weiteren Threads.
    unsafe {
        if !unset("DISPLAY") && unset("GDK_BACKEND") {
            std::env::set_var("GDK_BACKEND", "x11");
        }
        // Sonst bleibt das Fenster mit manchen Grafiktreibern leer.
        if unset("WEBKIT_DISABLE_DMABUF_RENDERER") {
            std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        }
    }
}

fn main() {
    #[cfg(target_os = "linux")]
    prefer_x11();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "warn,exalith_app=info,exalith_core=info".into()),
        )
        .with_writer(std::io::stderr)
        .init();

    let result = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|handle, _, _| show_main(handle)))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            overview,
            save_settings,
            move_advisor,
            pause_keys,
            import_build,
            compare_build,
            pob_builds,
            follow_build,
            guide,
            load_guide,
            choose_stage,
            guide_to_game,
            filter_written,
            make_filter,
            suggest_filter,
            filter_choices,
            stash,
            keep_item,
            price_stash,
            stop_prices,
            load_offers,
            drop_item,
            cloud::connect_site,
            cloud::disconnect_site,
            cloud::open_site,
            check_text,
            price_again,
            price_history,
            show_card,
            advisor,
            show_advisor,
            hide_advisor,
            open_main,
            hide_card,
            suggest_items,
            suggest_stats,
            find_offers,
            open_trade,
            open_offer,
            start_plan,
            stop_plan,
            update::find_update,
            update::install_update,
            open_pob,
            update::open_releases
        ])
        .manage(update::Newer::default())
        .setup(|app| {
            let handle = app.handle().clone();
            let path = handle.path().app_config_dir()?.join("settings.json");
            let settings = Settings::load(&path);
            let build = settings.build.as_deref().and_then(|xml| build::load(xml).ok());
            let (jobs, inbox) = channel();
            let for_worker = build.clone();
            let for_advisor = build.clone();
            let keys = settings.clone();
            let guide = files::load_json(&path.with_file_name("guide.json"));
            let stash = files::load_json(&path.with_file_name("stash.json"));
            let market = Market::new(&settings.league);
            market.set_in_person(settings.in_person);
            app.manage(App {
                market: Mutex::new(Arc::new(market)),
                build: Mutex::new(build),
                importing: Mutex::default(),
                jobs,
                loading: AtomicU32::new(0),
                checking: Mutex::default(),
                testing: Mutex::default(),
                planning: Mutex::default(),
                shop: Mutex::default(),
                pricing: Mutex::default(),
                pricing_error: Mutex::default(),
                searching: Mutex::default(),
                catalog: Mutex::default(),
                build_error: Mutex::default(),
                advisor: Mutex::default(),
                advising: Mutex::default(),
                card_at: Mutex::new(PhysicalPosition::new(0.0, 0.0)),
                card_corner: Mutex::new(PhysicalPosition::new(0.0, 0.0)),
                checked: Mutex::default(),
                advisor_at: Mutex::new(PhysicalPosition::new(0.0, 0.0)),
                advisor_corner: Mutex::new(PhysicalPosition::new(0.0, 0.0)),
                place: Mutex::default(),
                log: Mutex::default(),
                logging: Mutex::default(),
                key_errors: Mutex::default(),
                guide: Mutex::new(guide),
                stash: Mutex::new(stash),
                stash_fits: Mutex::default(),
                watching: Mutex::default(),
                settings: Mutex::new(settings),
                path,
            });
            let state = handle.state::<App>();
            state.load(for_worker);
            let (wake, changes) = channel();
            app.manage(cloud::Cloud::new(&state, wake));
            // Erst jetzt: Tasten und Fenster rufen Befehle, die all das schon brauchen.
            *lock(&state.key_errors) = register(&handle, &keys);
            for window in &app.config().app.windows {
                tauri::WebviewWindowBuilder::from_config(&handle, window)?.build()?;
            }
            let for_cloud = handle.clone();
            std::thread::Builder::new()
                .name("konto".into())
                .spawn(move || cloud::run(&for_cloud, &changes))?;
            advise(&handle, for_advisor);
            follow_log(&handle);
            watch_build(&handle);
            let for_worker = handle.clone();
            std::thread::Builder::new()
                .name("pruefer".into())
                .stack_size(exalith_core::STACK_SIZE)
                .spawn(move || worker(&for_worker, &inbox))?;
            let for_catalog = handle.clone();
            std::thread::Builder::new()
                .name("katalog".into())
                .spawn(move || load_catalog(&for_catalog))?;
            let for_filter = handle.clone();
            std::thread::Builder::new()
                .name("lootfilter".into())
                .spawn(move || refresh_filter(&for_filter))?;
            // Ohne Infobereich (manche Linux-Desktops) läuft die App trotzdem.
            if let Err(e) = tray(&handle) {
                tracing::warn!("Infobereich: {e}");
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Schließen des Hauptfensters beendet alles: keine unsichtbar weiterlaufende App.
            if window.label() == "main" && matches!(event, WindowEvent::Destroyed) {
                window.app_handle().exit(0);
            }
        })
        .run(tauri::generate_context!());
    if let Err(e) = result {
        tracing::error!("{e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::usable;

    #[test]
    fn a_broken_calculation_is_an_error() {
        assert!(super::calculated(|| Ok(())).is_ok());
        let broken = super::calculated::<()>(|| panic!("zerbrochen"));
        assert!(matches!(broken, Err(super::CheckError::Pob(_))));
    }

    #[test]
    fn keys_that_would_break_typing_or_copying_are_refused() {
        for ok in ["F4", "F12", "Ctrl+D", "Alt+Q", "Ctrl+Shift+C2"] {
            assert!(usable(ok), "{ok}");
        }
        for bad in [
            "A",
            "Shift+A",
            "Ctrl+C",
            "Escape",
            "Ctrl+Enter",
            "Alt+F4",
            "Alt+Tab",
            "F0",
            "F99",
            "",
        ] {
            assert!(!usable(bad), "{bad}");
        }
    }
}
