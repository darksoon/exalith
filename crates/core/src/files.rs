//! Ordner auf dem Rechner des Spielers: Dokumente, Steam und die gespeicherten Builds von Path of Building.

use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use serde::de::DeserializeOwned;
pub use valtrix_build::local::LocalBuild;
use valtrix_build::local::{POB_USER_FOLDER, default_builds_dir, scan};

/// Größer ist kein Build.
const MOST_BYTES: u64 = 8 << 20;

pub(crate) fn documents() -> Option<PathBuf> {
    // `…/Dokumente/Path of Building (PoE2)/Builds`, auch wenn OneDrive den Ordner verschoben hat.
    directories::UserDirs::new()?.document_dir().map(Path::to_owned)
}

/// Alle Steam-Bibliotheken, die es geben könnte.
pub(crate) fn steam_libraries() -> Vec<PathBuf> {
    let home = std::env::home_dir().unwrap_or_default();
    let steam: Vec<PathBuf> = if cfg!(windows) {
        ["ProgramFiles(x86)", "ProgramFiles"]
            .iter()
            .filter_map(std::env::var_os)
            .map(|dir| PathBuf::from(dir).join("Steam"))
            .collect()
    } else {
        [
            ".steam/steam",
            ".local/share/Steam",
            ".var/app/com.valvesoftware.Steam/.local/share/Steam",
            "snap/steam/common/.local/share/Steam",
        ]
        .map(|dir| home.join(dir))
        .into()
    };
    let more: Vec<PathBuf> = steam
        .iter()
        .flat_map(|dir| {
            let list = std::fs::read_to_string(dir.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
            libraries(&list).collect::<Vec<_>>()
        })
        .collect();
    steam.into_iter().chain(more).collect()
}

fn libraries(vdf: &str) -> impl Iterator<Item = PathBuf> {
    vdf.lines().filter_map(|line| {
        let path = line.trim().strip_prefix("\"path\"")?.trim().trim_matches('"');
        Some(PathBuf::from(path.replace("\\\\", "\\")))
    })
}

/// Der Ordner, in dem das Spiel Einstellungen, Guides und Lootfilter sucht. Nur, wenn es ihn schon gibt.
pub fn game_dir() -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        found.extend(documents());
    } else {
        // Unter Proton hat jedes Spiel seinen eigenen Windows-Ordner, und Spiele außerhalb von
        // Steam bekommen dort eine zufällige Nummer.
        for library in steam_libraries() {
            let prefixes = std::fs::read_dir(library.join("steamapps/compatdata"));
            found.extend(
                prefixes
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|p| p.path().join("pfx/drive_c/users/steamuser/Documents")),
            );
        }
    }
    found
        .into_iter()
        .map(|d| d.join("My Games/Path of Exile 2"))
        .find(|p| p.is_dir())
}

/// Wo Path of Building seine Builds ablegt.
fn builds_dir() -> Option<PathBuf> {
    default_builds_dir().or_else(|| {
        let home = std::env::home_dir()?;
        Some(home.join("Documents").join(POB_USER_FOLDER).join("Builds"))
    })
}

/// Die gespeicherten Builds, der neueste zuerst.
pub fn pob_builds() -> Vec<LocalBuild> {
    let found = builds_dir().and_then(|dir| scan(&dir).ok()).unwrap_or_default();
    // Dateien ohne Klasse sind keine Builds für PoE 2.
    found.into_iter().filter(|b| !b.class.is_empty()).collect()
}

pub fn read_build(path: &Path) -> std::io::Result<String> {
    if std::fs::metadata(path)?.len() > MOST_BYTES {
        return Err(std::io::ErrorKind::FileTooLarge.into());
    }
    std::fs::read_to_string(path)
}

/// Dateien, die sich weder lesen noch beiseitelegen ließen. Bis zum nächsten Start fasst sie niemand an.
static UNTOUCHABLE: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Liest JSON. Was sich nicht lesen lässt, wird beiseitegelegt statt überschrieben.
pub fn load_json<T: DeserializeOwned + Default>(path: &Path) -> T {
    let read = match std::fs::read(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return T::default(),
        read => read.and_then(|bytes| Ok(serde_json::from_slice(&bytes)?)),
    };
    read.unwrap_or_else(|e| {
        tracing::warn!("{} nicht lesbar, fange neu an: {e}", path.display());
        if let Err(e) = std::fs::rename(path, aside(path)) {
            tracing::error!("{} bleibt unangetastet: {e}", path.display());
            UNTOUCHABLE
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(path.to_owned());
        }
        T::default()
    })
}

/// Ein freier Name daneben, damit keine frühere Rettung verloren geht.
fn aside(path: &Path) -> PathBuf {
    let first = path.with_extension("json.defekt");
    if first.exists() {
        return path.with_extension(format!("json.defekt-{}", crate::stash::now()));
    }
    first
}

pub fn save_json(path: &Path, value: &impl Serialize) -> std::io::Result<()> {
    // Bis zum Ende gehalten: Zwei Threads, die zugleich speichern, schrieben sonst in dieselbe Datei daneben.
    let blocked = UNTOUCHABLE.lock().unwrap_or_else(PoisonError::into_inner);
    if blocked.iter().any(|p| p == path) {
        return Err(ErrorKind::PermissionDenied.into());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Erst daneben schreiben: ein Absturz mittendrin kostet dann nicht die alte Datei.
    let tmp = path.with_extension("json.neu");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    // Andere Nutzer des Rechners geht der Inhalt nichts an.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let text = serde_json::to_vec_pretty(value)?;
    let mut file = options.open(&tmp)?;
    file.write_all(&text)?;
    // Ohne das kann nach einem Stromausfall der neue Name auf eine leere Datei zeigen.
    file.sync_all()?;
    drop(file);
    std::fs::rename(tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_from_many_threads_leaves_a_whole_file() {
        let dir = std::env::temp_dir().join(format!("exalith-zugleich-{}", std::process::id()));
        let path = dir.join("website.json");
        std::thread::scope(|s| {
            for n in 1..=8_usize {
                let path = &path;
                s.spawn(move || {
                    for _ in 0..5 {
                        save_json(path, &vec![n; n * 400]).unwrap();
                    }
                });
            }
        });
        let read: Vec<usize> = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(read.len(), read[0] * 400);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn nothing_unreadable_is_ever_overwritten() {
        let dir = std::env::temp_dir().join(format!("exalith-dateien-{}", std::process::id()));
        let path = dir.join("kiste.json");
        save_json(&path, &[1, 2]).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        }
        for broken in [&b"[1, \xff]"[..], b"[1,"] {
            std::fs::write(&path, broken).unwrap();
            assert!(load_json::<Vec<u32>>(&path).is_empty() && !path.exists());
        }
        // Beide kaputten Fassungen sind noch da.
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn steam_libraries_on_windows_and_linux() {
        let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\Spiele\\\\Steam\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"/mnt/spiele\"\n";
        let found: Vec<_> = libraries(vdf).collect();
        assert_eq!(
            found,
            [PathBuf::from("D:\\Spiele\\Steam"), PathBuf::from("/mnt/spiele")]
        );
    }
}
