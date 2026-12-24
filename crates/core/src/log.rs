//! Das Log des Spiels (`Client.txt`), nur wenn der Spieler es einschaltet.
//!
//! Ausgewertet werden genau zwei Zeilen: das betretene Gebiet und Stufenaufstiege. Alles andere,
//! auch der Chat, wird sofort verworfen. Nichts davon wird gespeichert oder verschickt.

use std::collections::VecDeque;
use std::fs::File;
use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};

use crate::verdict::Phase;

/// So viel vom Ende der Datei reicht, um beim Start Gebiet und Stufe zu kennen.
const LOOK_BACK: u64 = 4 << 20;
/// Aus so vielen letzten Aufstiegen wird die eigene Figur bestimmt.
const RISES: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Event {
    Area { level: u32, code: String },
    Level { name: String, level: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Area {
    level: u32,
    code: String,
}

/// Wo der Spieler gerade ist und welche Stufe er hat, soweit das Log es verrät.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Place {
    area: Option<Area>,
    rises: VecDeque<(String, u32)>,
}

impl Place {
    /// Stufe der eigenen Figur. Aufstiege von Mitspielern stehen auch im Log, die eigene Figur steigt aber am häufigsten auf.
    pub fn level(&self) -> Option<u32> {
        let count = |name: &str| self.rises.iter().filter(|(n, _)| n == name).count();
        self.rises
            .iter()
            .enumerate()
            .max_by_key(|(at, (name, _))| (count(name), *at))
            .map(|(_, (_, level))| *level)
    }

    pub fn phase(&self) -> Option<Phase> {
        let area = self.area.as_ref().filter(|a| !a.is_safe())?;
        if area.code.starts_with("Map") {
            Some(Phase::Maps)
        } else {
            (area.level < 65).then_some(Phase::Campaign)
        }
    }

    /// (Stufe des Gebiets, eigene Stufe), wenn das Gebiet so weit darüber liegt, dass es Erfahrung kostet.
    pub fn too_high(&self) -> Option<(u32, u32)> {
        let area = self.area.as_ref().filter(|a| !a.is_safe())?;
        let level = self.level()?;
        (area.level > level + 3 + level / 16).then_some((area.level, level))
    }

    fn apply(&mut self, event: Event) {
        match event {
            Event::Area { level, code } => self.area = Some(Area { level, code }),
            Event::Level { name, level } => {
                if self.rises.len() == RISES {
                    self.rises.pop_front();
                }
                self.rises.push_back((name, level));
            }
        }
    }
}

impl Area {
    /// Städte und Verstecke.
    fn is_safe(&self) -> bool {
        let code = self.code.to_ascii_lowercase();
        code.contains("town") || code.contains("hideout")
    }
}

fn parse(line: &str) -> Option<Event> {
    // `2026/12/24 20:15:01 1234 abc [DEBUG Client 4321] Generating level 12 area "G1_4" with seed 99`
    let (head, text) = line.split_once("] ")?;
    if !head.contains(" Client ") {
        return None;
    }
    if let Some(rest) = text.strip_prefix("Generating level ") {
        let (level, rest) = rest.split_once(" area \"")?;
        let (code, _) = rest.split_once('"')?;
        return Some(Event::Area {
            level: level.parse().ok().filter(|l| *l <= 200)?,
            code: code.to_owned(),
        });
    }
    // Meldungen des Spiels beginnen mit ": ", Chat mit einem Namen oder Zeichen davor.
    let text = text.trim_end().strip_prefix(": ")?;
    let (who, level) = [") is now level ", ") ist jetzt Stufe "]
        .iter()
        .find_map(|words| text.split_once(words))?;
    Some(Event::Level {
        name: who.split_once(" (")?.0.to_owned(),
        level: level
            .trim_end_matches('.')
            .parse()
            .ok()
            .filter(|l| (1..=100).contains(l))?,
    })
}

/// Liest, was seit dem letzten Mal dazugekommen ist.
#[derive(Debug)]
pub struct Log {
    path: PathBuf,
    at: u64,
    rest: Vec<u8>,
    place: Place,
}

impl Log {
    pub fn open(path: &Path) -> std::io::Result<Self> {
        let size = std::fs::metadata(path)?.len();
        let mut log = Self {
            path: path.to_owned(),
            at: size.saturating_sub(LOOK_BACK),
            rest: Vec::new(),
            place: Place::default(),
        };
        log.read()?;
        Ok(log)
    }

    pub fn place(&self) -> &Place {
        &self.place
    }

    /// `true`, wenn sich Gebiet oder Stufe geändert haben.
    pub fn read(&mut self) -> std::io::Result<bool> {
        let mut file = File::open(&self.path)?;
        let size = file.metadata()?.len();
        if size < self.at {
            // Das Spiel hat neu angefangen.
            self.at = 0;
            self.rest.clear();
        }
        if size == self.at {
            return Ok(false);
        }
        file.seek(SeekFrom::Start(self.at))?;
        self.at += file.take(LOOK_BACK).read_to_end(&mut self.rest)? as u64;
        let Some(end) = self.rest.iter().rposition(|b| *b == b'\n') else {
            // Eine so lange Zeile ist keine, die uns angeht.
            if self.rest.len() as u64 > LOOK_BACK {
                self.rest.clear();
            }
            return Ok(false);
        };
        let before = self.place.clone();
        for line in String::from_utf8_lossy(&self.rest[..end]).lines() {
            if let Some(event) = parse(line) {
                self.place.apply(event);
            }
        }
        self.rest.drain(..=end);
        Ok(self.place != before)
    }
}

const GAME: &str = "Path of Exile 2/logs/Client.txt";

/// Sucht das Log an den üblichen Orten: eigener Client, Steam und alle Steam-Bibliotheken.
pub fn find() -> Option<PathBuf> {
    let home = std::env::home_dir().unwrap_or_default();
    let mut steam = Vec::new();
    let mut places = Vec::new();
    if cfg!(windows) {
        for var in ["ProgramFiles(x86)", "ProgramFiles"] {
            if let Some(dir) = std::env::var_os(var).map(PathBuf::from) {
                places.push(dir.join("Grinding Gear Games").join(GAME));
                steam.push(dir.join("Steam"));
            }
        }
    } else {
        steam.extend(
            [
                ".steam/steam",
                ".local/share/Steam",
                ".var/app/com.valvesoftware.Steam/.local/share/Steam",
                "snap/steam/common/.local/share/Steam",
            ]
            .map(|dir| home.join(dir)),
        );
    }
    for dir in steam {
        let list = std::fs::read_to_string(dir.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
        places.extend(
            std::iter::once(dir)
                .chain(libraries(&list))
                .map(|library| library.join("steamapps/common").join(GAME)),
        );
    }
    // Wer mehrere hat, spielt mit dem zuletzt geschriebenen.
    places
        .into_iter()
        .filter_map(|p| Some((std::fs::metadata(&p).ok()?.modified().ok()?, p)))
        .max()
        .map(|(_, p)| p)
}

fn libraries(vdf: &str) -> impl Iterator<Item = PathBuf> {
    vdf.lines().filter_map(|line| {
        let path = line.trim().strip_prefix("\"path\"")?.trim().trim_matches('"');
        Some(PathBuf::from(path.replace("\\\\", "\\")))
    })
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use super::*;

    fn line(text: &str) -> String {
        format!("2026/12/24 20:15:01 123456 2caa1679 [INFO Client 4321] {text}\n")
    }
    fn area(level: u32, code: &str) -> String {
        line(&format!("Generating level {level} area \"{code}\" with seed 99"))
    }
    fn place(lines: &[String]) -> Place {
        let mut p = Place::default();
        lines.iter().filter_map(|l| parse(l)).for_each(|e| p.apply(e));
        p
    }

    #[test]
    fn chat_can_not_pretend_to_be_the_game() {
        for text in [
            "#Jemand: Generating level 80 area \"MapX\" with seed 1",
            "Jemand: : Held (Hexe) ist jetzt Stufe 99",
            "@From Held: Held (Witch) is now level 99",
            ": Held (Witch) is now level 9999",
            ": Held has joined the area.",
        ] {
            assert_eq!(parse(&line(text)), None, "{text}");
        }
    }

    #[test]
    fn own_level_in_german_and_english_even_with_friends_around() {
        let p = place(&[
            line(": Held (Hexe) ist jetzt Stufe 40"),
            line(": Freund (Krieger) ist jetzt Stufe 55"),
            line(": Held (Hexe) ist jetzt Stufe 41"),
            line(": Freund (Krieger) ist jetzt Stufe 56"),
            line(": Held (Hexe) ist jetzt Stufe 42"),
        ]);
        assert_eq!(p.level(), Some(42));
        assert_eq!(place(&[line(": Hero (Infernalist) is now level 7")]).level(), Some(7));
    }

    #[test]
    fn warns_only_when_the_area_is_far_above_and_never_in_town() {
        let level = line(": Held (Hexe) ist jetzt Stufe 32");
        // 3 + 32 / 16 = 5 Stufen sind frei.
        assert_eq!(place(&[level.clone(), area(37, "G3_1")]).too_high(), None);
        assert_eq!(place(&[level.clone(), area(38, "G3_1")]).too_high(), Some((38, 32)));
        assert_eq!(place(&[level, area(60, "G3_town")]).too_high(), None);
        assert_eq!(
            place(&[area(60, "G3_1")]).too_high(),
            None,
            "ohne eigene Stufe keine Warnung"
        );
    }

    #[test]
    fn knows_campaign_from_maps() {
        assert_eq!(place(&[area(12, "G1_4")]).phase(), Some(Phase::Campaign));
        assert_eq!(place(&[area(65, "MapSteppe")]).phase(), Some(Phase::Maps));
        assert_eq!(place(&[area(65, "MapHideoutFelled")]).phase(), None);
        assert_eq!(place(&[area(15, "G1_town")]).phase(), None);
    }

    #[test]
    fn follows_the_file_through_half_lines_and_restarts() {
        let dir = std::env::temp_dir().join(format!("exalith-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Client.txt");
        std::fs::write(&path, area(12, "G1_4")).unwrap();
        let mut log = Log::open(&path).unwrap();
        assert_eq!(log.place().phase(), Some(Phase::Campaign));
        assert!(!log.read().unwrap());

        let next = area(70, "MapSteppe");
        let (a, b) = next.split_at(70);
        let mut file = File::options().append(true).open(&path).unwrap();
        file.write_all(a.as_bytes()).unwrap();
        assert!(!log.read().unwrap(), "halbe Zeile");
        file.write_all(b.as_bytes()).unwrap();
        assert!(log.read().unwrap());
        assert_eq!(log.place().phase(), Some(Phase::Maps));

        std::fs::write(&path, area(3, "G1_2")).unwrap();
        assert!(log.read().unwrap(), "neu angefangen");
        assert_eq!(log.place().phase(), Some(Phase::Campaign));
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
