//! Neue Versionen von GitHub. Geladen und installiert wird nur auf Knopfdruck, und nur, was mit
//! unserem Schlüssel signiert ist.

use std::sync::Mutex;

use serde::Serialize;
use tauri::utils::config::BundleType;
use tauri::utils::platform::bundle_type;
use tauri::{AppHandle, Emitter as _, Manager as _};
use tauri_plugin_opener::OpenerExt as _;
use tauri_plugin_updater::{Update, UpdaterExt as _};

use crate::lock;

const RELEASES: &str = "https://github.com/darksoon/exalith/releases/latest";

/// Die zuletzt gefundene neue Version.
#[derive(Default)]
pub struct Newer(Mutex<Option<Update>>);

#[derive(Serialize)]
pub struct UpdateView {
    version: String,
    /// Ein .deb gehört der Paketverwaltung und braucht das Administratorpasswort. Danach fragt
    /// Exalith nicht, sondern zeigt die Seite zum Herunterladen.
    by_hand: bool,
}

fn report(e: &tauri_plugin_updater::Error) -> String {
    tracing::warn!("Update: {e}");
    e.to_string()
}

#[tauri::command]
pub async fn find_update(handle: AppHandle) -> Result<Option<UpdateView>, String> {
    let updater = handle.updater().map_err(|e| report(&e))?;
    let found = updater.check().await.map_err(|e| report(&e))?;
    let view = found.as_ref().map(|u| UpdateView {
        version: u.version.clone(),
        by_hand: bundle_type() == Some(BundleType::Deb),
    });
    *lock(&handle.state::<Newer>().0) = found;
    Ok(view)
}

/// Meldet den Fortschritt in Prozent als „update" und startet danach neu.
#[tauri::command]
pub async fn install_update(handle: AppHandle) -> Result<(), String> {
    // Herausnehmen: ein zweiter Klick lädt nicht noch einmal.
    let Some(update) = lock(&handle.state::<Newer>().0).take() else {
        return Ok(());
    };
    let (mut done, mut shown) = (0, 0);
    let progress = |chunk: usize, total: Option<u64>| {
        done += chunk as u64;
        let percent = total.filter(|t| *t > 0).map_or(0, |t| (done * 100 / t).min(100));
        if percent > shown {
            shown = percent;
            let _ = handle.emit("update", percent);
        }
    };
    if let Err(e) = update.download_and_install(progress, || {}).await {
        *lock(&handle.state::<Newer>().0) = Some(update);
        return Err(report(&e));
    }
    // Unter Windows beendet der Installer die App und startet sie selbst wieder.
    handle.restart()
}

#[tauri::command]
pub fn open_releases(handle: AppHandle) -> Result<(), String> {
    handle
        .opener()
        .open_url(RELEASES, None::<&str>)
        .map_err(|e| e.to_string())
}
