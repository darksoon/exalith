//! Ordner auf dem Rechner des Spielers: Dokumente, Steam und die gespeicherten Builds von Path of Building.

use std::path::{Path, PathBuf};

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

/// Liest JSON. Eine kaputte Datei wird beiseitegelegt statt überschrieben.
pub fn load_json<T: DeserializeOwned + Default>(path: &Path) -> T {
    let Ok(text) = std::fs::read_to_string(path) else {
        return T::default();
    };
    serde_json::from_str(&text).unwrap_or_else(|e| {
        tracing::warn!("{} nicht lesbar, fange neu an: {e}", path.display());
        let _ = std::fs::rename(path, path.with_extension("json.defekt"));
        T::default()
    })
}

pub fn save_json(path: &Path, value: &impl Serialize) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Erst daneben schreiben: ein Absturz mittendrin kostet dann nicht die alte Datei.
    let tmp = path.with_extension("json.neu");
    std::fs::write(&tmp, serde_json::to_vec_pretty(value)?)?;
    std::fs::rename(tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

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
