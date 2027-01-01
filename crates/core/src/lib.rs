//! Exalith: ein Tastendruck, eine Antwort.
//!
//! * [`verdict`]: anziehen, verkaufen, liegen lassen oder Vorsicht (reine Logik)
//! * [`text`]: das Urteil als Satz, Deutsch und Englisch
//! * [`rates`]: Wechselkurse aus GGGs öffentlicher Währungsbörse
//! * [`listing`]: Angebote der Handelsseite als Item-Text für Path of Building
//! * [`planner`]: Upgrades je Ausrüstungsplatz, sortiert nach Gewinn pro Divine
//! * [`advice`]: Schwachstellen und der beste nächste Schritt
//! * [`profile`]: Charakterwerte, Waffenskalierung und Schadensverlauf
//! * [`build`]: den eigenen Build laden
//! * [`catalog`]: Itemnamen, Eigenschaften und Ligen zum Suchen
//! * [`search`]: freie Handelssuche
//! * [`cache`]: kurzlebiger Zwischenspeicher
//! * [`waystone`]: was eine Karte mit dem Build macht
//! * [`compare`]: der eigene Build neben einem fremden
//! * [`guide`]: was ein Guide als Nächstes vorsieht
//! * [`filter`]: ein Lootfilter nach Börsenkursen und Build
//! * [`stash`]: gemerkte Items und wann sie etwas bringen
//! * [`tab`]: die Währungstruhe vom Bildschirm ablesen
//! * [`site`]: die Kiste im eigenen Konto auf der Website
//! * [`files`]: Ordner von Path of Building und Steam
//! * [`check`]: verbindet Item, Build und Markt

pub mod advice;
pub mod build;
pub mod cache;
pub mod catalog;
pub mod check;
pub mod choose;
pub mod compare;
pub mod files;
pub mod filter;
pub mod guide;
pub mod helpers;
pub mod listing;
pub mod log;
pub mod pictures;
pub mod planner;
pub mod profile;
pub mod rates;
pub mod search;
pub mod site;
pub mod stash;
pub mod tab;
pub mod text;
pub mod verdict;
pub mod waystone;
mod zip;

pub use valtrix_pobcalc::STACK_SIZE;
pub use verdict::{Goal, Phase, Verdict, VerdictKind};

/// Kennung gegenüber den Webseiten, ohne persönliche Angaben.
pub const USER_AGENT: &str = concat!(
    "exalith/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/darksoon/exalith)"
);
