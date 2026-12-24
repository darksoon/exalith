//! Lootwaage: Karte im Spiel und Hauptfenster.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod game;
mod settings;
mod view;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use lootwaage_core::build::{self, Build};
use lootwaage_core::catalog::{self, Catalog, Entry, StatEntry};
use lootwaage_core::check::{Character, CheckError, Market, check};
use lootwaage_core::listing::Offer;
use lootwaage_core::planner::{SLOTS, Step, plan};
use lootwaage_core::search::{self, Find};
use lootwaage_core::text;
use lootwaage_core::verdict::judge;
use serde::Serialize;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, State, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt as _, ShortcutState};
use tauri_plugin_opener::OpenerExt as _;

use crate::settings::Settings;
use crate::view::{CardView, FoundView, RatingView, SuggestionView};

/// Was der Prüf-Thread tun soll.
enum Job {
    Load(Option<Build>),
    /// Item unter der Maus, Ergebnis auf der Karte.
    Hotkey(Arc<AtomicBool>),
    /// Eingefügter Text, Ergebnis im Hauptfenster.
    Text(String, Arc<AtomicBool>),
    /// Ein gefundenes Angebot im eigenen Build rechnen.
    Rate(Box<Offer>, Arc<AtomicBool>),
}

struct App {
    path: PathBuf,
    settings: Mutex<Settings>,
    market: Mutex<Arc<Market>>,
    build: Mutex<Option<Build>>,
    jobs: Sender<Job>,
    /// Bricht die laufende Prüfung ab, wenn eine neue kommt.
    checking: Mutex<Arc<AtomicBool>>,
    planning: Mutex<Option<Arc<AtomicBool>>>,
    /// Bricht die laufende Handelssuche ab.
    searching: Mutex<Arc<AtomicBool>>,
    catalog: Mutex<Arc<Catalog>>,
    card_at: Mutex<PhysicalPosition<f64>>,
    hotkey_error: Mutex<Option<String>>,
    /// Path of Building konnte den gespeicherten Build nicht laden.
    build_error: Mutex<Option<String>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl App {
    fn next_check(&self) -> Arc<AtomicBool> {
        renew(&self.checking)
    }

    /// Leer heißt: die neueste Liga, die die Handelsseite nennt.
    fn use_league(&self, wanted: &str) {
        let catalog = Arc::clone(&lock(&self.catalog));
        let league = match wanted {
            "" => catalog.current_league().unwrap_or_default(),
            chosen => chosen,
        };
        let new = lock(&self.market).with_league_if_other(league);
        if let Some(new) = new {
            self.next_check();
            renew(&self.searching);
            cancel_plan(self);
            *lock(&self.market) = Arc::new(new);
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
    class: String,
    level: u32,
}

#[derive(Serialize)]
struct Overview {
    settings: Settings,
    build: Option<BuildInfo>,
    league: String,
    leagues: Vec<String>,
    categories: Vec<(&'static str, &'static str)>,
    hotkey_error: Option<String>,
    build_error: Option<String>,
    version: &'static str,
}

fn overview_of(app: &App) -> Overview {
    // Vorab kopieren: im Ausdruck unten bliebe die Sperre bis zum Ende bestehen.
    let settings = Settings {
        // Der Build ist groß und die Oberfläche braucht ihn nicht.
        build: None,
        ..lock(&app.settings).clone()
    };
    Overview {
        categories: search::categories(settings.lang),
        settings,
        build: lock(&app.build).as_ref().map(|b| BuildInfo {
            class: b.class.clone(),
            level: b.level,
        }),
        league: lock(&app.market).league.clone(),
        leagues: lock(&app.catalog).leagues.clone(),
        hotkey_error: lock(&app.hotkey_error).clone(),
        build_error: lock(&app.build_error).clone(),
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
    if !(settings.worth_selling_ex.is_finite() && settings.worth_selling_ex >= 0.0) {
        settings.worth_selling_ex = Settings::default().worth_selling_ex;
    }
    settings.league = settings.league.trim().to_owned();
    let old = lock(&app.settings).clone();
    settings.build = old.build;
    if settings.hotkey != old.hotkey || lock(&app.hotkey_error).is_some() {
        *lock(&app.hotkey_error) = register(&handle, &settings.hotkey).err();
    }
    if settings.league != old.league {
        app.use_league(&settings.league);
    }
    settings.save(&app.path).map_err(|e| e.to_string())?;
    *lock(&app.settings) = settings;
    Ok(overview_of(&app))
}

/// Lädt einen Build aus Code, Link oder XML. Leerer Text entfernt ihn.
#[tauri::command(async)]
fn import_build(app: State<'_, App>, source: String) -> Result<Overview, String> {
    let lang = lock(&app.settings).lang;
    let new = if source.trim().is_empty() {
        None
    } else {
        Some(build::load(&source).map_err(|e| text::build_problem(&e, lang))?)
    };
    {
        let mut s = lock(&app.settings);
        s.build = new.as_ref().map(|b| b.xml.clone());
        s.save(&app.path).map_err(|e| e.to_string())?;
    }
    lock(&app.build).clone_from(&new);
    let _ = app.jobs.send(Job::Load(new));
    Ok(overview_of(&app))
}

#[tauri::command]
fn check_text(app: State<'_, App>, item: String) {
    let cancel = app.next_check();
    let _ = app.jobs.send(Job::Text(item, cancel));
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
    find.level = lock(&app.build).as_ref().filter(|_| wearable).map(|b| b.level.max(1));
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
fn show_card(handle: AppHandle, app: State<'_, App>, width: f64, height: f64) -> tauri::Result<()> {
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
        let x = if cursor.x + gap + size.width <= right {
            cursor.x + gap
        } else {
            cursor.x - gap - size.width
        };
        let y = (cursor.y - size.height / 2.0).min(bottom - size.height);
        card.set_position(PhysicalPosition::new(x.max(left), y.max(top)))?;
    }
    card.show()
}

#[tauri::command]
fn hide_card(handle: AppHandle, app: State<'_, App>) -> tauri::Result<()> {
    lock(&app.checking).store(true, Ordering::Relaxed);
    handle.get_webview_window("card").map_or(Ok(()), |c| c.hide())
}

#[tauri::command]
fn open_trade(handle: AppHandle, url: String) -> Result<(), String> {
    if !url.starts_with("https://www.pathofexile.com/trade2/") {
        return Err("unbekannte Adresse".into());
    }
    handle.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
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
    // Eigener Thread mit eigener Rechnung: die Taste im Spiel soll währenddessen weiter gehen.
    std::thread::Builder::new()
        .name("planer".into())
        .stack_size(lootwaage_core::STACK_SIZE)
        .spawn(move || {
            let send = |e: PlanEvent| {
                // Eine abgelöste Suche darf nicht mehr in die Liste der neuen schreiben.
                if !cancel.load(Ordering::Relaxed) {
                    let _ = handle.emit_to("main", "plan", e);
                }
            };
            let mut index = 0;
            let done = Character::new(build).and_then(|c| {
                plan(
                    &c,
                    &market,
                    settings.rules(),
                    settings.budget_divine,
                    &SLOTS,
                    &cancel,
                    |step| match step {
                        Step::Searching(slot) => {
                            index += 1;
                            send(PlanEvent::Searching {
                                slot: text::slot(slot, lang),
                                index,
                                total: SLOTS.len(),
                            });
                        }
                        Step::Found(s) => send(PlanEvent::Found {
                            suggestion: Box::new(SuggestionView::new(s, lang)),
                        }),
                    },
                )
            });
            send(match done {
                Ok(p) => PlanEvent::Done {
                    problem: p
                        .skipped
                        .iter()
                        .find_map(|s| s.error.as_ref().filter(|e| matches!(e, CheckError::Market(_))))
                        .map(|e| text::problem(e, lang)),
                    empty: p.skipped.iter().map(|s| text::slot(&s.slot, lang)).collect(),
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

fn cancel_plan(app: &App) {
    if let Some(c) = lock(&app.planning).take() {
        c.store(true, Ordering::Relaxed);
    }
}

/// Besitzt Path of Building und arbeitet eine Prüfung nach der anderen ab.
fn worker(handle: &AppHandle, jobs: &Receiver<Job>) {
    let mut character = None;
    while let Ok(job) = jobs.recv() {
        let (window, item, cancel) = match job {
            Job::Load(build) => {
                let app = handle.state::<App>();
                let loaded = build.map(Character::new).transpose();
                *lock(&app.build_error) = loaded.as_ref().err().map(|e| {
                    tracing::error!("Build: {e}");
                    text::build_unusable(lock(&app.settings).lang)
                });
                character = loaded.ok().flatten();
                let _ = handle.emit_to("main", "ready", ());
                continue;
            }
            Job::Hotkey(cancel) => {
                if cancel.load(Ordering::Relaxed) {
                    continue;
                }
                ("card", game::copied_item().unwrap_or_default(), cancel)
            }
            Job::Text(item, cancel) => ("main", item, cancel),
            Job::Rate(offer, cancel) => {
                if let Some(c) = character.as_ref().filter(|_| !cancel.load(Ordering::Relaxed)) {
                    rate(handle, c, &offer);
                }
                continue;
            }
        };
        let app = handle.state::<App>();
        let (lang, rules) = {
            let s = lock(&app.settings);
            (s.lang, s.rules())
        };
        let market = Arc::clone(&lock(&app.market));
        let send = |card: CardView| {
            if !cancel.load(Ordering::Relaxed) {
                let _ = handle.emit_to(window, "card", card);
            }
        };
        // Erst die sofortige Antwort aus dem Build, dann mit Preis.
        for market in [None, Some(&*market)] {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            match check(&item, character.as_ref(), market, rules, &cancel) {
                Ok(c) => send(CardView::new(&c, lang, market.is_none())),
                Err(e) => {
                    send(CardView::failed(&e, lang));
                    break;
                }
            }
        }
    }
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
    let catalog = Catalog::load(&dir);
    let app = handle.state::<App>();
    *lock(&app.catalog) = Arc::new(catalog);
    let wanted = lock(&app.settings).league.clone();
    app.use_league(&wanted);
    let _ = handle.emit_to("main", "ready", ());
}

/// Eine Taste ohne Strg oder Alt wäre in allen Programmen weg, und Strg+C braucht das Kopieren selbst.
fn usable(hotkey: &str) -> bool {
    let parts: Vec<&str> = hotkey.split('+').collect();
    let Some((key, mods)) = parts.split_last() else {
        return false;
    };
    let function_key = key.strip_prefix('F').is_some_and(|n| n.parse::<u8>().is_ok());
    let special = matches!(*key, "Escape" | "Backspace" | "Enter" | "Space");
    let has = |m: &str| mods.contains(&m);
    !special && (function_key || has("Ctrl") || has("Alt")) && !(*key == "C" && has("Ctrl"))
}

fn register(handle: &AppHandle, hotkey: &str) -> Result<(), String> {
    if !usable(hotkey) {
        return Err("nicht erlaubt".into());
    }
    let shortcuts = handle.global_shortcut();
    let _ = shortcuts.unregister_all();
    shortcuts
        .on_shortcut(hotkey, |handle, _, event| {
            let app = handle.state::<App>();
            if event.state() == ShortcutState::Pressed {
                if let Ok(at) = handle.cursor_position() {
                    *lock(&app.card_at) = at;
                }
                return;
            }
            // Erst beim Loslassen kopieren: solange die Taste unten ist, leitet X11 alle Tasten
            // hierher um, und das Spiel bekäme vom Strg+C nichts mit.
            let cancel = app.next_check();
            let _ = app.jobs.send(Job::Hotkey(cancel));
        })
        .map_err(|e| {
            tracing::warn!("Taste {hotkey}: {e}");
            e.to_string()
        })
}

fn show_main(handle: &AppHandle) {
    if let Some(w) = handle.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn tray(handle: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(handle, "open", "Lootwaage", true, None::<&str>)?;
    let quit = MenuItem::with_id(handle, "quit", "Beenden / Quit", true, None::<&str>)?;
    let mut tray = TrayIconBuilder::new()
        .tooltip("Lootwaage")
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
                .unwrap_or_else(|_| "warn,lootwaage_app=info,lootwaage_core=info".into()),
        )
        .with_writer(std::io::stderr)
        .init();

    let result = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|handle, _, _| show_main(handle)))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            overview,
            save_settings,
            import_build,
            check_text,
            show_card,
            hide_card,
            suggest_items,
            suggest_stats,
            find_offers,
            open_trade,
            start_plan,
            stop_plan
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let path = handle.path().app_config_dir()?.join("settings.json");
            let settings = Settings::load(&path);
            let build = settings.build.as_deref().and_then(|xml| build::load(xml).ok());
            let (jobs, inbox) = channel();
            let _ = jobs.send(Job::Load(build.clone()));
            app.manage(App {
                market: Mutex::new(Arc::new(Market::new(&settings.league))),
                build: Mutex::new(build),
                jobs,
                checking: Mutex::default(),
                planning: Mutex::default(),
                searching: Mutex::default(),
                catalog: Mutex::default(),
                build_error: Mutex::default(),
                card_at: Mutex::new(PhysicalPosition::new(0.0, 0.0)),
                hotkey_error: Mutex::new(register(&handle, &settings.hotkey).err()),
                settings: Mutex::new(settings),
                path,
            });
            let for_worker = handle.clone();
            std::thread::Builder::new()
                .name("pruefer".into())
                .stack_size(lootwaage_core::STACK_SIZE)
                .spawn(move || worker(&for_worker, &inbox))?;
            let for_catalog = handle.clone();
            std::thread::Builder::new()
                .name("katalog".into())
                .spawn(move || load_catalog(&for_catalog))?;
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
    fn keys_that_would_break_typing_or_copying_are_refused() {
        for ok in ["F4", "F12", "Ctrl+D", "Alt+Q", "Ctrl+Shift+C2"] {
            assert!(usable(ok), "{ok}");
        }
        for bad in ["A", "Shift+A", "Ctrl+C", "Escape", "Ctrl+Enter", ""] {
            assert!(!usable(bad), "{bad}");
        }
    }
}
