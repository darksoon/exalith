//! Das Urteil in Worten, Deutsch und Englisch.

use serde::{Deserialize, Serialize};

use valtrix_build::compare::{StatDelta, StatKey, Step as Move};
use valtrix_pobcalc::TreeFit;
use valtrix_poe_data::l10n;
use valtrix_poe_data::trade_data::Lang as GameLang;
use valtrix_pricecheck::currency::{Currency, Price};
use valtrix_pricecheck::market::MarketError;

use crate::advice::{Action, HitKind, Step, Weak};
use crate::build::BuildError;
use crate::check::CheckError;
use crate::choose::What;
use crate::compare::Todo;
use crate::filter::FilterError;
use crate::guide::{Ahead, GearGap, Goal, SkillGap};
use crate::planner::Budget;
use crate::site::SiteError;
use crate::stash::{Added, Listed, Sale, SaleStep, Total};
use crate::verdict::{Attribute, Element, Hint, PriceRange, Reason, Trust, Verdict, VerdictKind, Yours};
use crate::waystone::Waystone;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lang {
    #[default]
    De,
    En,
}

impl Lang {
    pub(crate) fn pick(self, de: &str, en: &str) -> String {
        match self {
            Self::De => de,
            Self::En => en,
        }
        .to_owned()
    }

    /// `1234.5` als `1.234,5` oder `1,234.5`; Nachkommastellen nur unter 10.
    pub fn number(self, v: f64) -> String {
        let digits = usize::from(v.abs() < 9.95 && (v - v.round()).abs() >= 0.05);
        let plain = format!("{:.digits$}", v.abs());
        let (int, frac) = plain.split_once('.').unwrap_or((&plain, ""));
        let (thousands, point) = match self {
            Self::De => ('.', ','),
            Self::En => (',', '.'),
        };
        let mut out = String::new();
        if v < 0.0 && plain.chars().any(|c| c.is_ascii_digit() && c != '0') {
            out.push('−');
        }
        for (i, c) in int.chars().enumerate() {
            if i > 0 && (int.len() - i) % 3 == 0 {
                out.push(thousands);
            }
            out.push(c);
        }
        if !frac.is_empty() {
            out.push(point);
            out.push_str(frac);
        }
        out
    }

    fn signed(self, v: f64) -> String {
        let n = self.number(v);
        if v > 0.0 { format!("+{n}") } else { n }
    }
}

/// Taste gedrückt, während der Build noch lädt: Überschrift und Satz dazu.
pub fn still_loading(lang: Lang) -> (String, String) {
    let (headline, note) = match lang {
        Lang::De => ("Einen Moment", "Dein Build lädt noch, das Urteil kommt gleich."),
        Lang::En => (
            "One moment",
            "Your build is still loading, the verdict follows shortly.",
        ),
    };
    (headline.into(), note.into())
}

pub fn headline(kind: VerdictKind, lang: Lang) -> String {
    match kind {
        VerdictKind::Wear => lang.pick("Anziehen", "Wear it"),
        VerdictKind::Careful => lang.pick("Vorsicht", "Careful"),
        VerdictKind::Sell => lang.pick("Verkaufen", "Sell it"),
        VerdictKind::Trade => lang.pick("Tauschware", "For trading"),
        VerdictKind::Leave => lang.pick("Liegen lassen", "Leave it"),
        VerdictKind::NoUpgrade => lang.pick("Kein Upgrade", "No upgrade"),
        VerdictKind::Unknown => lang.pick("Keine Aussage", "Can't tell"),
    }
}

fn element(e: Element, lang: Lang) -> String {
    match e {
        Element::Fire => lang.pick("Feuer", "Fire"),
        Element::Cold => lang.pick("Kälte", "Cold"),
        Element::Lightning => lang.pick("Blitz", "Lightning"),
        Element::Chaos => lang.pick("Chaos", "Chaos"),
    }
}

pub fn resistance(e: Element, lang: Lang) -> String {
    format!("{}{}", element(e, lang), lang.pick("resistenz", " resistance"))
}

pub fn percent(v: f64, lang: Lang) -> String {
    format!("{}{}", lang.number(v), lang.pick(" %", "%"))
}

/// Das Urteil über eine Karte.
pub fn waystone_headline(w: &Waystone, lang: Lang) -> String {
    if w.dangerous() {
        lang.pick("Gefährlich", "Dangerous")
    } else {
        lang.pick("Machbar", "Doable")
    }
}

/// Zuerst die Summe, dann die schlimmsten Zeilen. Jeweils mit der Angabe, ob sie gut ist.
pub fn waystone_lines(w: &Waystone, lang: Lang) -> Vec<(String, bool)> {
    let loss = |survival: f64, damage: f64| {
        [Reason::Survival { pct: survival }, Reason::Damage { pct: damage }]
            .iter()
            .zip([survival, damage])
            .filter(|(_, v)| *v <= -1.0)
            .map(|(r, _)| reason(r, lang))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let all = loss(w.survival, w.damage);
    if all.is_empty() {
        return vec![(
            lang.pick("Kostet deinen Build kaum etwas", "Costs your build next to nothing"),
            true,
        )];
    }
    let mut out = vec![(format!("{}: {all}", lang.pick("Zusammen", "In total")), false)];
    out.extend(
        w.hits
            .iter()
            .take(4)
            .map(|h| (format!("{}: {}", h.text(lang), loss(h.survival, h.damage)), false)),
    );
    out
}

pub fn waystone_note(w: &Waystone, lang: Lang) -> Option<String> {
    let felt = w.felt(lang);
    (!felt.is_empty()).then(|| {
        format!(
            "{}: {}.",
            lang.pick("Nicht eingerechnet", "Not included in the numbers"),
            felt.join("; ")
        )
    })
}

/// Eine Schwachstelle: was, wie viel, und woran gemessen.
pub fn weak(w: &Weak, lang: Lang) -> (String, String, String) {
    match w {
        Weak::NoDamageSkill => (
            lang.pick("Kein Schadensskill gewählt", "No damage skill selected"),
            String::new(),
            lang.pick("wähle ihn in Path of Building", "pick one in Path of Building"),
        ),
        Weak::Resist { element, value } => (
            resistance(*element, lang),
            percent(*value, lang),
            lang.pick("Ziel 75 %", "aim for 75%"),
        ),
        Weak::Hit { hit, survives, usual } => {
            let name = match hit {
                HitKind::Physical => lang.pick("Physischer Treffer", "Physical hit"),
                HitKind::Fire => lang.pick("Feuertreffer", "Fire hit"),
                HitKind::Cold => lang.pick("Kältetreffer", "Cold hit"),
                HitKind::Lightning => lang.pick("Blitztreffer", "Lightning hit"),
                HitKind::Chaos => lang.pick("Chaostreffer", "Chaos hit"),
            };
            let (survives, usual) = (lang.number(*survives), lang.number(*usual));
            match lang {
                Lang::De => (name, format!("bis {survives}"), format!("sonst hältst du {usual} aus")),
                Lang::En => (
                    name,
                    format!("up to {survives}"),
                    format!("you survive {usual} of other types"),
                ),
            }
        }
        Weak::Spirit { free } => (
            lang.pick("Wille ungenutzt", "Unused Spirit"),
            lang.number(*free),
            lang.pick("Platz für einen Dauereffekt", "room for a persistent skill"),
        ),
    }
}

pub fn action(a: &Action, lang: Lang) -> String {
    match (a, lang) {
        (Action::Passive { name, points: 1 }, Lang::De) => format!("{}, 1 Punkt im Baum", passive(name, lang)),
        (Action::Passive { name, points }, Lang::De) => format!("{}, {points} Punkte im Baum", passive(name, lang)),
        (Action::Passive { name, points: 1 }, Lang::En) => format!("{name}, 1 passive point"),
        (Action::Passive { name, points }, Lang::En) => format!("{name}, {points} passive points"),
        (Action::GemLevel { gem, level }, Lang::De) => format!("{} auf Stufe {level}", base_name(gem, lang)),
        (Action::GemLevel { gem, level }, Lang::En) => format!("{gem} to level {level}"),
        (Action::GemQuality { gem }, Lang::De) => format!("{} auf 20 % Qualität", base_name(gem, lang)),
        (Action::GemQuality { gem }, Lang::En) => format!("{gem} to 20% quality"),
        (Action::AddSupport { name }, Lang::De) => {
            format!("{} dazu, wenn ein Platz frei ist", base_name(name, lang))
        }
        (Action::AddSupport { name }, Lang::En) => format!("Add {name} if a socket is free"),
        (Action::Anoint { name }, Lang::De) => format!("Amulett salben: {}", passive(name, lang)),
        (Action::Anoint { name }, Lang::En) => format!("Anoint your amulet: {name}"),
        (
            Action::Rune {
                name,
                slot: at,
                replaced,
            },
            _,
        ) => {
            let rune = format!("{}: {}", slot(at, lang), base_name(name, lang));
            match (replaced, lang) {
                (None, _) => rune,
                (Some(old), Lang::De) => format!("{rune} statt {}", base_name(old, lang)),
                (Some(old), Lang::En) => format!("{rune} instead of {old}"),
            }
        }
    }
}

/// Was ein Schritt tut. Gemmen haben eine Beschreibung, alles andere Mod-Zeilen.
pub fn does(step: &Step, lang: Lang) -> String {
    let lines = step.does.iter().map(|l| match (lang, &step.action) {
        (Lang::En, _) => l.clone(),
        (Lang::De, Action::AddSupport { .. }) => l10n::gem_description(l, GameLang::De).to_owned(),
        (Lang::De, _) => mod_line(l, lang),
    });
    lines.collect::<Vec<_>>().join(", ")
}

fn passive(name: &str, lang: Lang) -> String {
    match lang {
        Lang::De => l10n::passive_name(name, GameLang::De).to_owned(),
        Lang::En => name.to_owned(),
    }
}

pub fn reason(r: &Reason, lang: Lang) -> String {
    let more_less = |v: f64, de: &str, en: &str| match lang {
        Lang::De => format!("{} % {de}", lang.signed(v)),
        Lang::En => format!("{}% {en}", lang.signed(v)),
    };
    match r {
        Reason::NeedsLevel { level } => match lang {
            Lang::De => format!("Braucht Stufe {level}"),
            Lang::En => format!("Requires level {level}"),
        },
        Reason::OnlyIf { line } => {
            let line = mod_line(line, lang);
            match lang {
                Lang::De => format!("Zählt nur, wenn die Bedingung erfüllt ist: „{line}“"),
                Lang::En => format!("Only counts while its condition is met: “{line}”"),
            }
        }
        Reason::Uncounted { line } => {
            let line = mod_line(line, lang);
            match lang {
                Lang::De => format!("Nicht mitgerechnet, was du verlierst: „{line}“"),
                Lang::En => format!("Not counted, but you lose it: “{line}”"),
            }
        }
        Reason::Unknown { line } => {
            let line = mod_line(line, lang);
            match lang {
                Lang::De => format!("Kann ich nicht einrechnen: „{line}“"),
                Lang::En => format!("I can't calculate this: “{line}”"),
            }
        }
        Reason::WithYours { what: Yours::Runes } => lang.pick(
            "Leere Fassungen mit deinen jetzigen Runen gerechnet",
            "Empty sockets counted with your current runes",
        ),
        Reason::WithYours { what: Yours::Anoint } => lang.pick(
            "Mit deiner jetzigen Salbung gerechnet",
            "Counted with your current anointment",
        ),
        Reason::Charms { change } => {
            let one = change.abs() < 1.5;
            let slots = match lang {
                Lang::De if one => "Phiolenplatz",
                Lang::De => "Phiolenplätze",
                Lang::En if one => "charm slot",
                Lang::En => "charm slots",
            };
            format!("{} {slots}", lang.signed(*change))
        }
        Reason::NeedsAttribute { attribute, missing } => {
            let name = match attribute {
                Attribute::Strength => lang.pick("Stärke", "Strength"),
                Attribute::Dexterity => lang.pick("Geschick", "Dexterity"),
                Attribute::Intelligence => lang.pick("Intelligenz", "Intelligence"),
            };
            let missing = lang.number(missing.ceil());
            match lang {
                Lang::De => format!("Dir fehlen {missing} {name}"),
                Lang::En => format!("You lack {missing} {name}"),
            }
        }
        Reason::Damage { pct } => more_less(*pct, "Schaden", "damage"),
        Reason::Survival { pct } => more_less(*pct, "Überleben", "survivability"),
        Reason::Speed { change } => more_less(*change, "Lauftempo", "movement speed"),
        Reason::Spirit { change } => format!("{} {}", lang.signed(*change), lang.pick("Wille", "Spirit")),
        Reason::Resist { element: e, from, to } => {
            format!(
                "{} {} → {}",
                resistance(*e, lang),
                lang.number(*from),
                percent(*to, lang)
            )
        }
    }
}

/// Für alles, was keine Ausrüstung ist: ohne Preis bleibt nichts zu sagen.
pub fn no_price(lang: Lang) -> String {
    lang.pick("Dafür finde ich keinen Preis.", "I can't find a price for this.")
}

/// Ein Satz, wenn das Urteil keine Gründe nennt.
pub fn note(v: &Verdict, lang: Lang) -> Option<String> {
    if let Some(Hint::Exchange { amount }) = v.hint {
        let from = lang.pick(
            "Kurs der Währungsbörse im Spiel.",
            "Rate on the in-game currency exchange.",
        );
        let each = v.price.filter(|_| amount > 1).map(|p| piece(&p, amount, lang));
        return Some(each.map_or_else(|| from.clone(), |each| format!("{each}. {from}")));
    }
    if let Some(hint) = v.hint {
        let (de, en) = match hint {
            Hint::Unidentified => (
                "Erst identifizieren, dann noch einmal drücken.",
                "Identify it first, then press the key again.",
            ),
            Hint::Waystone => (
                "Für eine Warnung zur Karte braucht es deinen Build, und auf dem Stein muss etwas Gefährliches stehen.",
                "A map warning needs your build and at least one dangerous modifier on the waystone.",
            ),
            Hint::NoDamageSkill => (
                "In deinem Build ist kein Schadensskill gewählt. Schaden kann ich so nicht vergleichen.",
                "Your build has no damage skill selected, so damage can't be compared.",
            ),
            Hint::NotCalculable => (
                "Fläschchen und Phiolen lassen sich nicht im Build durchrechnen.",
                "Flasks and charms can't be calculated in your build.",
            ),
            Hint::Exchange { .. } => return None,
            Hint::NotGear => (
                "Keine Ausrüstung, hier zählt nur der Preis.",
                "Not equipment, so only the price matters.",
            ),
            Hint::Worn => ("Das trägst du schon.", "You are already wearing this."),
            Hint::NoSlot => (
                "Passt an keinen Platz in deinem Build.",
                "Doesn't fit any slot in your build.",
            ),
        };
        return Some(lang.pick(de, en));
    }
    if !v.reasons.is_empty() {
        return None;
    }
    match (v.kind, v.change) {
        (VerdictKind::Wear | VerdictKind::Careful | VerdictKind::Unknown, _) => None,
        (_, Some(_)) => Some(lang.pick("Bringt deinem Build nichts.", "Does nothing for your build.")),
        (_, None) => Some(lang.pick(
            "Nur nach Preis beurteilt, nicht nach deinem Build.",
            "Judged by price only, not by your build.",
        )),
    }
}

/// Betrag in der am besten lesbaren Währung.
pub fn amount(ex: f64, ex_per_divine: f64, lang: Lang) -> String {
    if ex_per_divine > 0.0 && ex >= ex_per_divine {
        format!("{} Divine", lang.number(ex / ex_per_divine))
    } else {
        format!("{} Exalted", lang.number(ex.max(0.1)))
    }
}

pub fn budget(budget: Budget, lang: Lang) -> String {
    match budget {
        Budget::Divine(n) => format!("{} Divine", lang.number(n)),
        Budget::Exalted(n) => format!("{} Exalted", lang.number(n)),
    }
}

/// Der Preis, wie ihn der Verkäufer hingeschrieben hat.
pub fn listed(p: Price, lang: Lang) -> String {
    let currency = match p.currency {
        Currency::Exalted => "Exalted",
        Currency::Divine => "Divine",
        Currency::Chaos => "Chaos",
        other => base_currency(other, lang),
    };
    format!("{} {currency}", lang.number(p.amount))
}

fn base_currency(c: Currency, lang: Lang) -> &'static str {
    c.name(match lang {
        Lang::De => GameLang::De,
        Lang::En => GameLang::En,
    })
}

/// Schneller und geduldiger Preis, in der Währung des Marktes. Beide in derselben, damit man sie vergleichen kann.
pub fn quick_and_patient(p: &PriceRange, lang: Lang) -> [String; 2] {
    // Unter einem Zehntel Divine wäre die Zahl nichtssagend, dann stehen beide in Exalted da.
    let divine = p.ex_per_divine > 0.0 && p.high_ex >= p.ex_per_divine && p.low_ex >= p.ex_per_divine / 10.0;
    let [quick, patient] = [p.low_ex, p.high_ex].map(|ex| match p.ex_per_chaos {
        Some(chaos) if chaos > 0.0 => format!("{} Chaos", lang.number((ex / chaos).max(0.1))),
        _ if divine => format!("{} Divine", lang.number(ex / p.ex_per_divine)),
        _ => format!("{} Exalted", lang.number(ex.max(0.1))),
    });
    if p.at_least {
        return [
            format!("{}{quick}", lang.pick("mind. ", "min. ")),
            lang.pick("unklar", "unclear"),
        ];
    }
    if p.guessed() {
        return [quick, lang.pick("unklar", "unclear")];
    }
    [quick, patient]
}

/// Der schnelle Preis in den kleineren Währungen: `4,2 Chaos`, `96 Exalted`. Leer, wenn er schon in der kleinsten steht.
pub fn in_smaller(p: &PriceRange, lang: Lang) -> Vec<String> {
    let [quick, _] = quick_and_patient(p, lang);
    let round = |n: f64| lang.number(if n >= 10.0 { n.round() } else { n });
    let chaos = p
        .chaos_rate
        .or(p.ex_per_chaos)
        .filter(|rate| *rate > 0.0)
        .map(|rate| p.low_ex / rate);
    let mut all = Vec::new();
    if quick.ends_with(" Divine") {
        all.extend(chaos.filter(|n| *n >= 1.0).map(|n| format!("{} Chaos", round(n))));
    }
    if !quick.ends_with(" Exalted") {
        all.push(format!("{} Exalted", round(p.low_ex)));
    }
    all
}

/// Immer in Exalted. Was fast nichts kostet, steht genauer da: 100 Stück sind dann doch etwas wert.
pub fn exalted(ex: f64, lang: Lang) -> String {
    if ex >= 0.1 {
        return format!("{} Exalted", lang.number(ex));
    }
    // Zwei Stellen, die etwas sagen: 0,0042.
    let digits = (1.0 - ex.max(1e-6).log10().floor()) as usize;
    let plain = format!("{ex:.digits$}");
    let point = lang.pick(",", ".");
    format!("{} Exalted", plain.trim_end_matches('0').replace('.', &point))
}

/// `281 Stück, je 1 Exalted`.
pub fn piece(p: &PriceRange, amount: u32, lang: Lang) -> String {
    let each = p.low_ex / f64::from(amount.max(1));
    let each = if each < 0.1 {
        exalted(each, lang)
    } else {
        self::amount(each, p.ex_per_divine, lang)
    };
    match lang {
        Lang::De => format!("{amount} Stück, je {each}"),
        Lang::En => format!("{amount} at {each} each"),
    }
}

pub fn price(p: &PriceRange, lang: Lang) -> String {
    if (p.low_ex - p.high_ex).abs() < f64::EPSILON && !p.at_least {
        return amount(p.low_ex, p.ex_per_divine, lang);
    }
    let [quick, patient] = quick_and_patient(p, lang);
    let mut s = match lang {
        Lang::De => format!("Schnell: {quick} · Mit Geduld: {patient}"),
        Lang::En => format!("Quick: {quick} · Patient: {patient}"),
    };
    if p.trust == Trust::Low {
        s.push_str(&lang.pick(" (grob geschätzt)", " (rough estimate)"));
    }
    s
}

/// Eine englische Mod-Zeile in der Sprache des Spiels.
pub fn mod_line(line: &str, lang: Lang) -> String {
    match lang {
        Lang::De => l10n::stat_line(line, GameLang::De).unwrap_or_else(|| line.to_owned()),
        Lang::En => line.to_owned(),
    }
}

pub fn base_name(name: &str, lang: Lang) -> String {
    match lang {
        Lang::De => l10n::name(name, GameLang::De).to_owned(),
        Lang::En => name.to_owned(),
    }
}

/// Eine Zeile zum Ankreuzen beim Preis.
pub fn choice(what: &What, lang: Lang) -> String {
    let (id, value) = match what {
        What::Line(line) => return mod_line(line, lang),
        What::Total(id, value) | What::Number(id, value) => (id.as_str(), lang.number(*value)),
    };
    let (de, en) = match id {
        "pseudo_total_life" => ("Leben zusammen: #", "Total life: #"),
        "pseudo_total_elemental_resistance" => ("Elementarwiderstände zusammen: # %", "Total elemental resistance: #%"),
        "dps" => ("Schaden pro Sekunde: #", "Damage per second: #"),
        "pdps" => ("Physischer Schaden pro Sekunde: #", "Physical damage per second: #"),
        "edps" => ("Elementarschaden pro Sekunde: #", "Elemental damage per second: #"),
        "block" => ("Blockchance: # %", "Block chance: #%"),
        "ar" => ("Rüstung: #", "Armour: #"),
        "ev" => ("Ausweichwert: #", "Evasion: #"),
        "es" => ("Energieschild: #", "Energy shield: #"),
        "spirit" => ("Wille: #", "Spirit: #"),
        "lvl" => ("Tragbar bis Stufe #", "Wearable by level #"),
        "rune_sockets" => ("Mindestens # Fassungen", "At least # sockets"),
        _ => ("#", "#"),
    };
    lang.pick(de, en).replace('#', &value)
}

/// `40 Sekunden` oder `30 Minuten`, aufgerundet.
fn pause(secs: u64, lang: Lang) -> String {
    match (secs, lang) {
        (..=1, Lang::De) => "einer Sekunde".into(),
        (..=1, Lang::En) => "a second".into(),
        (..=90, Lang::De) => format!("{secs} Sekunden"),
        (..=90, Lang::En) => format!("{secs} seconds"),
        (_, Lang::De) => format!("etwa {} Minuten", secs.div_ceil(60)),
        (_, Lang::En) => format!("about {} minutes", secs.div_ceil(60)),
    }
}

/// F7, und weder ein Item noch die Währungstruhe war zu sehen.
pub fn nothing_to_keep(lang: Lang) -> String {
    lang.pick(
        "Kein Item und keine Währungstruhe erkannt. Item: Maus darüber halten. Währungstruhe: öffnen, Maus daneben. Klappt es nie, stell das Spiel auf „Randloses Fenster“, und starte Exalith als Administrator, falls das Spiel so läuft.",
        "No item and no currency tab found. Item: hover it. Currency tab: open it and move the mouse next to it. If it never works, set the game to “Borderless Window”, and run Exalith as administrator if the game runs that way.",
    )
}

/// Die Kiste ließ sich nicht auf die Platte schreiben.
pub fn not_saved(e: &std::io::Error, lang: Lang) -> String {
    match lang {
        Lang::De => format!("Die Kiste ließ sich nicht speichern, nach dem Beenden wäre das weg: {e}"),
        Lang::En => format!("Your stash couldn't be saved, this would be lost when you quit: {e}"),
    }
}

/// Was schiefging und was man tun kann.
pub fn problem(e: &CheckError, lang: Lang) -> String {
    match e {
        CheckError::Nothing => lang.pick(
            "Es kam kein Item an. Maus über ein Item halten und noch einmal drücken. Klappt es nie: Unter Windows Exalith als Administrator starten, falls das Spiel so läuft. Unter Linux nach einer Rückfrage des Desktops hinter dem Spiel sehen.",
            "No item arrived. Hover an item and press the key again. If it never works: on Windows, run Exalith as administrator if the game runs that way. On Linux, look for a desktop permission prompt behind the game.",
        ),
        CheckError::Item(_) => lang.pick(
            "Das ist kein Item. Maus über ein Item halten und noch einmal drücken.",
            "That's not an item. Hover an item and press the key again.",
        ),
        CheckError::Pob(_) => lang.pick(
            "Path of Building kann dieses Item nicht berechnen.",
            "Path of Building can't calculate this item.",
        ),
        CheckError::NoBuild => lang.pick("Dafür braucht es deinen Build.", "This needs your build."),
        CheckError::Market(m) => match m {
            MarketError::RateLimited { retry_after_secs: s } => match lang {
                Lang::De => format!("Zu viele Anfragen an die Handelsseite. Versuch es in {} noch einmal.", pause(*s, lang)),
                Lang::En => format!("Too many requests to the trade site. Try again in {}.", pause(*s, lang)),
            },
            MarketError::NoRates => lang.pick(
                "Keine Wechselkurse da. Prüf deine Internetverbindung und die Liga in den Einstellungen.",
                "No exchange rates available. Check your internet connection and the league in the settings.",
            ),
            e if e.too_complex() => lang.pick(
                "Der Handelsseite ist diese Suche zu groß. Nimm eine Eigenschaft weg und such noch einmal.",
                "This search is too complex for the trade site. Remove a modifier and search again.",
            ),
            MarketError::BadResponse(why) if why.to_lowercase().contains("unknown item") => lang.pick(
                "Die Handelsseite kennt dieses Item nicht. Prüf es im Spiel noch einmal; bleibt es dabei, melde es uns.",
                "The trade site doesn't know this item. Check it in the game again; if it stays like this, report it to us.",
            ),
            MarketError::Cancelled => lang.pick("Abgebrochen.", "Cancelled."),
            _ => lang.pick(
                "Die Handelsseite antwortet nicht. Bitte später noch einmal.",
                "The trade site isn't answering. Please try again later.",
            ),
        },
    }
}

pub fn build_problem(e: &BuildError, lang: Lang) -> String {
    match e {
        BuildError::NotABuild => lang.pick(
            "Das ist kein Build. Bitte einen Path-of-Building-Code oder pobb.in-Link einfügen.",
            "That's not a build. Paste a Path of Building code or a pobb.in link.",
        ),
        BuildError::Pob(_) => lang.pick(
            "Der Build ist beschädigt oder unvollständig kopiert.",
            "The build is damaged or was only partly copied.",
        ),
        BuildError::Network(_) => lang.pick(
            "Der Link lässt sich nicht laden. Ist er richtig, und bist du online?",
            "The link can't be loaded. Is it correct, and are you online?",
        ),
    }
}

pub fn build_unusable(lang: Lang) -> String {
    lang.pick(
        "Path of Building kann deinen Build nicht rechnen. Bitte neu exportieren und laden.",
        "Path of Building can't calculate your build. Please export and load it again.",
    )
}

pub fn who(class: &str, level: u32, lang: Lang) -> String {
    format!("{}, {} {level}", class_name(class, lang), lang.pick("Stufe", "level"))
}

pub fn class_name(class: &str, lang: Lang) -> &str {
    match lang {
        Lang::De => CLASSES.iter().find(|(en, _)| *en == class).map_or(class, |(_, de)| de),
        Lang::En => class,
    }
}

/// Klassen und Aszendenzen, wie der deutsche Client sie nennt.
const CLASSES: [(&str, &str); 37] = [
    ("Witch", "Hexe"),
    ("Ranger", "Waldläuferin"),
    ("Duelist", "Duellant"),
    ("Shadow", "Schatten"),
    ("Warrior", "Krieger"),
    ("Sorceress", "Zauberin"),
    ("Huntress", "Jägerin"),
    ("Mercenary", "Söldner"),
    ("Monk", "Mönch"),
    ("Druid", "Druide"),
    ("Abyssal Lich", "Abgründiger Lich"),
    ("Acolyte of Chayula", "Akolyth von Chayula"),
    ("Amazon", "Amazone"),
    ("Assassin", "Assassine"),
    ("Blood Mage", "Blutmagierin"),
    ("Chronomancer", "Chronomantin"),
    ("Deadeye", "Scharfschützin"),
    ("Disciple of Varashta", "Jüngerin von Varashta"),
    ("Gemling Legionnaire", "Gemmling-Legionär"),
    ("Infernalist", "Infernalistin"),
    ("Infiltrator", "Spion"),
    ("Invoker", "Heraufbeschwörer"),
    ("Knight", "Ritter"),
    ("Lich", "Lich"),
    ("Master at Arms", "Waffenmeister"),
    ("Martial Artist", "Meister der Kampfkunst"),
    ("Oracle", "Orakel"),
    ("Pathfinder", "Pfadfinderin"),
    ("Ritualist", "Ritualistin"),
    ("Shaman", "Schamane"),
    ("Smith of Kitava", "Schmied von Kitava"),
    ("Spirit Walker", "Geistläuferin"),
    ("Stormweaver", "Sturmweberin"),
    ("Tactician", "Taktiker"),
    ("Titan", "Titan"),
    ("Warbringer", "Kriegsbringer"),
    ("Witchhunter", "Hexenjäger"),
];

/// PoB nennt die Plätze englisch.
pub fn slot(name: &str, lang: Lang) -> String {
    if lang == Lang::En {
        return name.to_owned();
    }
    for (en, de) in [
        ("Weapon 1", "Waffe"),
        ("Weapon 2", "Nebenhand"),
        ("Helmet", "Helm"),
        ("Body Armour", "Rüstung"),
        ("Gloves", "Handschuhe"),
        ("Boots", "Stiefel"),
        ("Amulet", "Amulett"),
        ("Ring", "Ring"),
        ("Belt", "Gürtel"),
        ("Charm", "Phiole"),
        ("Flask", "Fläschchen"),
    ] {
        if let Some(rest) = name.strip_prefix(en) {
            return format!("{de}{rest}");
        }
    }
    name.to_owned()
}

/// Warnung, wenn der Passivbaum des Builds nicht oder nur halb in die Rechnung eingeht.
pub fn tree_problem(t: &TreeFit, level: u32, lang: Lang) -> Option<String> {
    let TreeFit { wanted, kept, .. } = t;
    let patch = t.version.replace('_', ".");
    if *wanted == 0 {
        // Ganz am Anfang hat man noch keine Punkte.
        return (level >= 5).then(|| {
            lang.pick(
                "In deinem Build ist kein Passivbaum gesetzt. Die Zahlen hier sind deshalb viel zu niedrig.",
                "Your build has no passives allocated, so the numbers here are far too low.",
            )
        });
    }
    if kept == wanted {
        return None;
    }
    Some(match (t.outdated, lang) {
        (true, Lang::De) => format!(
            "Dieser Build ist aus Patch {patch}. Nur {kept} von {wanted} Passiven passen noch in den heutigen Baum, die Zahlen hier stimmen deshalb nicht. Bitte einen aktuellen Build laden."
        ),
        (true, Lang::En) => format!(
            "This build is from patch {patch}. Only {kept} of {wanted} passives still fit today's tree, so the numbers here are off. Please load a current build."
        ),
        (false, Lang::De) => format!(
            "Nur {kept} von {wanted} Passiven deines Builds hängen am Baum, der Rest zählt nicht mit. Prüf den Baum in Path of Building."
        ),
        (false, Lang::En) => format!(
            "Only {kept} of {wanted} passives in your build are connected, the rest don't count. Check the tree in Path of Building."
        ),
    })
}

/// Ein Wert beider Builds: Name, deiner, der des anderen.
pub fn number_pair(d: &StatDelta, lang: Lang) -> (String, String, String) {
    let label = match d.key {
        StatKey::Life => lang.pick("Leben", "Life"),
        StatKey::EnergyShield => lang.pick("Energieschild", "Energy shield"),
        StatKey::Mana => lang.pick("Mana", "Mana"),
        StatKey::Spirit => lang.pick("Wille", "Spirit"),
        StatKey::Ehp => lang.pick("Effektives Leben", "Effective life"),
        StatKey::Armour => lang.pick("Rüstung", "Armour"),
        StatKey::Evasion => lang.pick("Ausweichen", "Evasion"),
        StatKey::FireRes => resistance(Element::Fire, lang),
        StatKey::ColdRes => resistance(Element::Cold, lang),
        StatKey::LightningRes => resistance(Element::Lightning, lang),
        StatKey::ChaosRes => resistance(Element::Chaos, lang),
        StatKey::Dps => lang.pick("Schaden pro Sekunde", "Damage per second"),
        StatKey::Str => lang.pick("Stärke", "Strength"),
        StatKey::Dex => lang.pick("Geschick", "Dexterity"),
        StatKey::Int => lang.pick("Intelligenz", "Intelligence"),
    };
    let show = |v: Option<f64>| match v {
        Some(v) if d.key.is_resist() => percent(v, lang),
        Some(v) => lang.number(v.round()),
        None => "–".to_owned(),
    };
    (label, show(d.mine), show(d.target))
}

/// Ein Schritt zum fremden Build: was tun, von wo nach wo, und was dahintersteckt.
pub fn todo(t: &Todo, lang: Lang) -> (String, String, String) {
    let gem = |name: &str| base_name(name, lang);
    let from_to = |a: String, b: String| format!("{a} → {b}");
    let lines = || t.lines.iter().map(|l| mod_line(l, lang)).collect::<Vec<_>>().join(", ");
    let de = lang == Lang::De;
    let plain = |label: String| (label, String::new(), String::new());
    match &t.step {
        Move::Ascendancy { target } => plain(if de {
            format!("Aszendenz wechseln: {}", class_name(target, lang))
        } else {
            format!("Switch ascendancy: {target}")
        }),
        Move::Resist { key, mine, target } | Move::Stat { key, mine, target } => {
            let (label, mine, target) = number_pair(
                &StatDelta {
                    key: *key,
                    mine: Some(*mine),
                    target: Some(*target),
                },
                lang,
            );
            let label = if de {
                format!("Mehr {label}")
            } else {
                format!("More {}", label.to_lowercase())
            };
            (label, from_to(mine, target), String::new())
        }
        Move::AddSkill { skill, main } => (
            if de {
                format!("{} dazunehmen", gem(skill))
            } else {
                format!("Add {skill}")
            },
            String::new(),
            if *main {
                lang.pick("Der Hauptskill dieses Builds.", "The main skill of that build.")
            } else {
                String::new()
            },
        ),
        Move::AddSupport { skill, support, .. } => plain(if de {
            format!("{} an {}", gem(support), gem(skill))
        } else {
            format!("Link {support} to {skill}")
        }),
        Move::RemoveSupport { skill, support } => plain(if de {
            format!("{} von {} lösen", gem(support), gem(skill))
        } else {
            format!("Unlink {support} from {skill}")
        }),
        Move::GemLevel {
            gem: name,
            mine,
            target,
        } => (
            if de {
                format!("Stufe von {}", gem(name))
            } else {
                format!("Level of {name}")
            },
            from_to(mine.to_string(), target.to_string()),
            String::new(),
        ),
        Move::GemQuality {
            gem: name,
            mine,
            target,
        } => (
            if de {
                format!("Qualität von {}", gem(name))
            } else {
                format!("Quality of {name}")
            },
            from_to(percent(f64::from(*mine), lang), percent(f64::from(*target), lang)),
            String::new(),
        ),
        Move::WeaponSets { skill, sets } => {
            let sets = sets.iter().map(ToString::to_string).collect::<Vec<_>>().join(" + ");
            plain(if de {
                format!("{} auf Waffensatz {sets} legen", gem(skill))
            } else {
                format!("Use {skill} on weapon set {sets}")
            })
        }
        Move::Keystone { take, .. } | Move::Notable { take, .. } => {
            let name = passive(&t.node, lang);
            let label = match (*take, de) {
                (true, true) => format!("{name} nehmen"),
                (true, false) => format!("Take {name}"),
                (false, true) => format!("{name} zurückgeben"),
                (false, false) => format!("Refund {name}"),
            };
            (label, String::new(), lines())
        }
        Move::Passives { take, refund } => plain(if de {
            format!("Kleine Knoten: {take} nehmen, {refund} zurückgeben")
        } else {
            format!("Small passives: take {take}, refund {refund}")
        }),
        Move::Unique { slot, name } => (
            gem(name),
            String::new(),
            if de {
                format!("Einzigartig, {}", gear(slot, lang))
            } else {
                format!("Unique, {}", gear(slot, lang))
            },
        ),
        Move::Gear { slot, .. } => (
            if de {
                format!("{} verbessern", gear(slot, lang))
            } else {
                format!("Improve: {}", gear(slot, lang))
            },
            String::new(),
            match lines() {
                l if l.is_empty() => l,
                l if de => format!("Dir fehlt: {l}"),
                l => format!("You are missing: {l}"),
            },
        ),
        Move::Level { mine, target } => (
            lang.pick("Charakterstufe", "Character level"),
            from_to(mine.to_string(), target.to_string()),
            String::new(),
        ),
    }
}

/// Die Platznamen aus der Spieldatei als die von Path of Building.
fn gear(id: &str, lang: Lang) -> String {
    let (name, second) = match id {
        "Weapon" => ("Weapon 1", false),
        "Offhand" => ("Weapon 2", false),
        "Weapon2" => ("Weapon 1", true),
        "Offhand2" => ("Weapon 2", true),
        "Helm" => ("Helmet", false),
        "BodyArmour" => ("Body Armour", false),
        "Ring2" => ("Ring 2", false),
        "Ring3" => ("Ring 3", false),
        other => (other, false),
    };
    let name = slot(name, lang);
    if second {
        format!("{name} ({})", lang.pick("zweiter Satz", "second set"))
    } else {
        name
    }
}

fn from_level(level: u32, lang: Lang) -> String {
    format!("{} {level}", lang.pick("ab Stufe", "from level"))
}

/// Wann das Item dran ist. `None`: schon jetzt.
pub fn wear_from(needs: u32, level: u32, lang: Lang) -> Option<String> {
    (needs > level).then(|| match lang {
        Lang::De => format!("Ab Stufe {needs}"),
        Lang::En => format!("From level {needs}"),
    })
}

pub fn wear_now(careful: bool, lang: Lang) -> String {
    if careful {
        return lang.pick("mit Haken", "with a catch");
    }
    lang.pick("jetzt", "now")
}

pub fn kept(added: Added, lang: Lang) -> String {
    match added {
        Added::New => lang.pick("Gemerkt", "Kept"),
        Added::Counted => lang.pick("Menge aktualisiert", "Amount updated"),
        Added::Already => lang.pick("Schon gemerkt", "Already kept"),
        Added::Full => lang.pick("Die Kiste ist voll", "The stash is full"),
    }
}

/// Was von der offenen Währungstruhe ankam: Überschrift und Hinweis. Beides muss in eine Zeile passen.
pub fn tab_read(read: usize, unclear: usize, lang: Lang) -> (String, String) {
    match (lang, unclear) {
        (Lang::De, 0) => (format!("{read} Mengen gelesen"), "in der Kiste".into()),
        (Lang::En, 0) => (format!("{read} amounts read"), "in your stash".into()),
        (Lang::De, _) => (format!("{read} gelesen"), format!("{unclear} verdeckt: Maus weg")),
        (Lang::En, _) => (format!("{read} read"), format!("{unclear} hidden: move mouse")),
    }
}

pub fn currency_tab(lang: Lang) -> String {
    lang.pick("Währungstruhe", "Currency tab")
}

/// `Zusammen etwa 12 bis 20 Divine`. `None`, solange nichts einen Preis hat.
pub fn stash_total(t: &Total, lang: Lang) -> Option<String> {
    let [low, high] = [t.low_ex, t.high_ex].map(|ex| amount(ex, t.ex_per_divine, lang));
    // Steht beides in einer Währung, reicht sie einmal.
    let short = low
        .rsplit_once(' ')
        .filter(|(_, c)| high.ends_with(c))
        .map_or(low.as_str(), |(n, _)| n)
        .to_owned();
    (t.priced > 0).then(|| match lang {
        _ if low == high => format!("{} {low}", lang.pick("Zusammen etwa", "About")),
        Lang::De => format!("Zusammen etwa {short} bis {high}"),
        Lang::En => format!("About {short} to {high} in total"),
    })
}

/// So lange steht ein Angebot schon drin.
pub fn listed_since(hours: f32, lang: Lang) -> String {
    let hours = hours.max(0.0) as u64;
    match (hours, lang) {
        (0, Lang::De) => "gerade eben".into(),
        (0, Lang::En) => "just now".into(),
        (1..48, Lang::De) => format!("vor {hours} Std."),
        (1..48, Lang::En) => format!("{hours} h ago"),
        (_, Lang::De) => format!("vor {} Tagen", hours / 24),
        (_, Lang::En) => format!("{} days ago", hours / 24),
    }
}

fn days_ago(days: u64, lang: Lang) -> String {
    match (lang, days) {
        (Lang::De, 1) => "gestern".to_owned(),
        (Lang::De, n) => format!("vor {n} Tagen"),
        (Lang::En, 1) => "yesterday".to_owned(),
        (Lang::En, n) => format!("{n} days ago"),
    }
}

/// `8 von 10 Items mit Preis, vor 3 Tagen waren es 9 Divine`
pub fn stash_total_note(t: &Total, items: usize, before: Option<(f64, u64)>, lang: Lang) -> String {
    let priced = t.priced;
    let mut s = match lang {
        Lang::De => format!("{priced} von {items} Items haben einen Preis."),
        Lang::En => format!("{priced} of {items} items have a price."),
    };
    if let Some((divine, days)) = before {
        let (then, ago) = (
            amount(divine * t.ex_per_divine, t.ex_per_divine, lang),
            days_ago(days, lang),
        );
        s.push_str(&match lang {
            Lang::De => format!(" Der Wert {ago}: {then}."),
            Lang::En => format!(" The value {ago}: {then}."),
        });
    }
    s
}

/// `+25 %, verglichen mit gestern`
pub fn trend((change, days): (f64, u64), lang: Lang) -> String {
    let pct = lang.number((change * 100.0).round());
    let sign = if change > 0.0 { "+" } else { "" };
    let ago = days_ago(days, lang);
    match lang {
        Lang::De => format!("{sign}{pct} % gegenüber {ago}"),
        Lang::En => format!("{sign}{pct}% from {ago}"),
    }
}

/// Der eigene Preis auf der Handelsseite. Fremde Währungen bleiben, wie sie dort heißen.
pub fn asking(offer: &Listed, lang: Lang) -> String {
    let Some((amount, currency)) = &offer.price else {
        return lang.pick("Steht ohne Preis in deiner Truhe.", "In your stash without a price.");
    };
    let price = Currency::from_trade_id(currency).map_or_else(
        || format!("{} {currency}", lang.number(*amount)),
        |currency| {
            listed(
                Price {
                    amount: *amount,
                    currency,
                },
                lang,
            )
        },
    );
    match lang {
        Lang::De => format!("Du verlangst {price}"),
        Lang::En => format!("You ask {price}"),
    }
}

/// Der Preis, zu dem man verkaufen sollte, und was dafür zu tun ist.
pub fn sale(s: &Sale, offer: Option<&Listed>, lang: Lang) -> (String, String) {
    let price = |ex| amount(ex, s.ex_per_divine, lang);
    let now = offer.map(|o| asking(o, lang)).unwrap_or_default();
    let todo = match (s.step, lang) {
        (SaleStep::Offer { then_ex: None }, _) => lang.pick("Jetzt einstellen.", "List it now."),
        (SaleStep::Offer { then_ex: Some(ex) }, Lang::De) => {
            format!("Jetzt einstellen. Nach einem Tag ohne Käufer auf {} senken.", price(ex))
        }
        (SaleStep::Offer { then_ex: Some(ex) }, Lang::En) => {
            format!("List it now. No buyer after a day: lower it to {}.", price(ex))
        }
        (SaleStep::TooHigh, Lang::De) => format!("{now}, Vergleichbares kostet weniger. Senk den Preis."),
        (SaleStep::TooHigh, Lang::En) => format!("{now}, similar items cost less. Lower your price."),
        (SaleStep::Waiting, Lang::De) => format!("{now}, seit über einem Tag. Senk den Preis."),
        (SaleStep::Waiting, Lang::En) => format!("{now}, for over a day. Lower your price."),
        (SaleStep::TooLow, Lang::De) => format!("{now}, Vergleichbares kostet mehr. Erhöh den Preis."),
        (SaleStep::TooLow, Lang::En) => format!("{now}, similar items cost more. Raise your price."),
    };
    (price(s.at_ex), todo)
}

pub fn site_problem(e: &SiteError, lang: Lang) -> String {
    match e {
        SiteError::Key => lang.pick(
            "Dieser Schlüssel gilt nicht. Erstelle im Konto auf der Website einen neuen.",
            "This key is not valid. Create a new one in your account on the website.",
        ),
        SiteError::Network(_) => lang.pick(
            "Die Website ist gerade nicht erreichbar. Deine Kiste bleibt in der App.",
            "The website can't be reached right now. Your stash stays in the app.",
        ),
    }
}

pub fn account_format(lang: Lang) -> String {
    lang.pick(
        "Schreib deinen Kontonamen mit der Nummer, zum Beispiel Name#1234.",
        "Write your account name with its number, like Name#1234.",
    )
}

pub fn offers_loaded(found: usize, new: usize, lang: Lang) -> String {
    match lang {
        _ if found == 0 => lang.pick(
            "Unter diesem Namen steht in dieser Liga nichts zum Verkauf.",
            "Nothing is for sale under this name in this league.",
        ),
        Lang::De => format!("{found} Angebote gefunden, {new} neu in der Kiste."),
        Lang::En => format!("{found} listings found, {new} new in your stash."),
    }
}

pub fn stash_full(lang: Lang) -> String {
    lang.pick(
        "Lösch in Exalith unter „Items“ etwas, das du nicht mehr brauchst.",
        "Remove something you no longer need under “Items” in Exalith.",
    )
}

/// Wohin die Guide-Dateien gelegt wurden, oder warum nicht.
pub fn guide_installed(done: std::io::Result<usize>, lang: Lang) -> Result<String, String> {
    match (done, lang) {
        (Ok(_), Lang::De) => Ok("Liegt im Spiel. Dort findest du ihn im Build-Planer.".to_owned()),
        (Ok(_), Lang::En) => Ok("It's in the game. You find it in the build planner there.".to_owned()),
        (Err(e), _) if e.kind() == std::io::ErrorKind::NotFound => Err(lang.pick(
            "Den Ordner des Spiels finde ich nicht. Starte Path of Exile 2 einmal und versuch es dann noch mal.",
            "I can't find the game's folder. Start Path of Exile 2 once, then try again.",
        )),
        (Err(e), Lang::De) => Err(format!("Das Ablegen hat nicht geklappt: {e}")),
        (Err(e), Lang::En) => Err(format!("Couldn't place the file: {e}")),
    }
}

pub fn filter_installed<T>(done: Result<T, FilterError>, lang: Lang) -> Result<String, String> {
    match (done, lang) {
        (Ok(_), Lang::De) => Ok("Der Filter „Exalith“ liegt im Spiel.".to_owned()),
        (Ok(_), Lang::En) => Ok("The filter “Exalith” is in the game.".to_owned()),
        (Err(FilterError::NoGame), _) => Err(lang.pick(
            "Den Ordner des Spiels finde ich nicht. Starte Path of Exile 2 einmal und versuch es dann noch mal.",
            "I can't find the game's folder. Start Path of Exile 2 once, then try again.",
        )),
        (Err(FilterError::Rates(_)), _) => Err(lang.pick(
            "Gerade gibt es keine Kurse von der Währungsbörse. Dein bisheriger Filter bleibt, wie er ist.",
            "There are no currency exchange rates right now. Your current filter stays as it is.",
        )),
        (Err(FilterError::Write(e)), Lang::De) => Err(format!("Das Ablegen hat nicht geklappt: {e}")),
        (Err(FilterError::Write(e)), Lang::En) => Err(format!("Couldn't place the file: {e}")),
    }
}

pub fn no_guide(lang: Lang) -> String {
    lang.pick(
        "Darin steckt kein Guide. Gebraucht wird eine .build-Datei oder ein ZIP mit solchen Dateien.",
        "There's no guide in there. It takes a .build file or a ZIP with such files.",
    )
}

/// Der nächste Knoten des Guides: Name, Preis in Punkten, was er tut.
pub fn guide_goal(g: &Goal, lang: Lang) -> (String, String, String) {
    let mut rest: Vec<String> = Vec::new();
    if g.ascendancy {
        rest.push(lang.pick("Aszendenz", "Ascendancy"));
    }
    if g.from > 0 {
        rest.push(from_level(g.from, lang));
    }
    rest.extend(g.lines.iter().map(|l| mod_line(l, lang)));
    let points = match (g.points, lang) {
        (1, Lang::De) => "1 Punkt".to_owned(),
        (n, Lang::De) => format!("{n} Punkte"),
        (1, Lang::En) => "1 point".to_owned(),
        (n, Lang::En) => format!("{n} points"),
    };
    let name = if g.name.is_empty() {
        lang.pick("Kleine Punkte im Baum", "Small passives")
    } else {
        passive(&g.name, lang)
    };
    (name, points, rest.join(", "))
}

pub fn guide_refund(a: &Ahead, lang: Lang) -> Option<(String, String, String)> {
    let label = match lang {
        Lang::De => "Punkte, die der Guide nicht hat",
        Lang::En => "Points the guide doesn't take",
    };
    let names: Vec<String> = a.refund_names.iter().map(|n| passive(n, lang)).collect();
    (a.refund > 0).then(|| (label.to_owned(), a.refund.to_string(), names.join(", ")))
}

pub fn guide_skill(s: &SkillGap, level: u32, lang: Lang) -> (String, String, String) {
    let value = if s.from > level {
        from_level(s.from, lang)
    } else if s.missing {
        lang.pick("fehlt", "missing")
    } else {
        String::new()
    };
    let gems: Vec<String> = s.supports.iter().map(|n| base_name(n, lang)).collect();
    let rest = if gems.is_empty() {
        String::new()
    } else {
        format!("{}: {}", lang.pick("Dazu", "Add"), gems.join(", "))
    };
    (base_name(&s.name, lang), value, rest)
}

/// Platz, was dorthin soll, und die Hinweise des Autors.
pub fn guide_gear(g: &GearGap, level: u32, lang: Lang) -> (String, String, String) {
    let mut notes = g.notes.iter().map(|n| match mod_line(n, lang) {
        line if line == *n => base_name(n, lang),
        line => line,
    });
    let what = if g.unique.is_empty() {
        notes.next().unwrap_or_default()
    } else {
        base_name(&g.unique, lang)
    };
    let mut rest: Vec<String> = notes.collect();
    if g.from > level {
        rest.insert(0, from_level(g.from, lang));
    }
    (
        format!("{}: {what}", gear(&g.slot, lang)),
        String::new(),
        rest.join(", "),
    )
}

/// Wie alt der geladene Build ist.
pub fn build_age(hours: u64, lang: Lang) -> String {
    match (hours, lang) {
        (0, Lang::De) => "gerade geladen".into(),
        (0, Lang::En) => "just loaded".into(),
        (1, Lang::De) => "vor 1 Stunde geladen".into(),
        (1, Lang::En) => "loaded 1 hour ago".into(),
        (2..48, Lang::De) => format!("vor {hours} Stunden geladen"),
        (2..48, Lang::En) => format!("loaded {hours} hours ago"),
        (_, Lang::De) => format!("vor {} Tagen geladen", hours / 24),
        (_, Lang::En) => format!("loaded {} days ago", hours / 24),
    }
}

/// Das Gebiet liegt zu weit über der eigenen Stufe.
pub fn too_high((area, level): (u32, u32), lang: Lang) -> String {
    match lang {
        Lang::De => format!(
            "Dieses Gebiet ist Stufe {area}, du bist Stufe {level}. Du bekommst weniger Erfahrung, und die Gegner sind stark für dich."
        ),
        Lang::En => format!(
            "This area is level {area}, you are level {level}. You earn less experience, and the enemies are strong for you."
        ),
    }
}

/// Mehrzeilige Karte für die Kommandozeile.
pub fn card(v: &Verdict, lang: Lang) -> String {
    let mut out = vec![headline(v.kind, lang).to_uppercase()];
    out.extend(v.reasons.iter().map(|r| format!("  {}", reason(r, lang))));
    if let (Some(s), VerdictKind::Wear | VerdictKind::Careful) = (&v.slot, v.kind) {
        let s = slot(s, lang);
        out.push(match (&v.replaces, lang) {
            (Some(old), Lang::De) => format!("  {s}, ersetzt {old}"),
            (Some(old), Lang::En) => format!("  {s}, replaces {old}"),
            (None, _) => format!("  {s}"),
        });
    }
    out.extend(note(v, lang).map(|n| format!("  {n}")));
    out.extend(v.price.as_ref().map(|p| format!("  {}", price(p, lang))));
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_follow_the_language() {
        assert_eq!(Lang::De.number(1234.4), "1.234");
        assert_eq!(Lang::En.number(1_234_567.0), "1,234,567");
        assert_eq!(Lang::De.number(2.46), "2,5");
        assert_eq!(Lang::En.number(3.0), "3");
        assert_eq!(Lang::De.number(-0.01), "0");
        assert_eq!(Lang::De.number(-12.0), "−12");
    }

    #[test]
    fn problems_say_what_to_do() {
        let nothing = crate::check::check("  ", None, None, Default::default(), &Default::default()).unwrap_err();
        assert!(problem(&nothing, Lang::De).starts_with("Es kam kein Item an."));
        let big = CheckError::Market(MarketError::BadResponse(
            "Query is too complex. Please reduce the amount of filters.".into(),
        ));
        assert!(problem(&big, Lang::En).contains("Remove a modifier"));
        let unknown = CheckError::Market(MarketError::BadResponse("Unknown item base type".into()));
        assert!(problem(&unknown, Lang::De).contains("kennt dieses Item nicht"));
    }

    #[test]
    fn reasons_read_naturally() {
        let r = Reason::Resist {
            element: Element::Fire,
            from: 75.0,
            to: 52.0,
        };
        assert_eq!(reason(&r, Lang::De), "Feuerresistenz 75 → 52 %");
        assert_eq!(reason(&r, Lang::En), "Fire resistance 75 → 52%");
        assert_eq!(reason(&Reason::Damage { pct: 14.0 }, Lang::De), "+14 % Schaden");
    }

    #[test]
    fn advice_reads_naturally() {
        let w = Weak::Resist {
            element: Element::Fire,
            value: 61.0,
        };
        let row = |a: &str, b: &str, c: &str| (a.to_owned(), b.to_owned(), c.to_owned());
        assert_eq!(weak(&w, Lang::De), row("Feuerresistenz", "61 %", "Ziel 75 %"));
        assert_eq!(weak(&w, Lang::En), row("Fire resistance", "61%", "aim for 75%"));
        let gem = Action::GemLevel {
            gem: "Fireball".into(),
            level: 21,
        };
        assert_eq!(action(&gem, Lang::De), "Feuerball auf Stufe 21");
        let node = Action::Passive {
            name: "Acceleration".into(),
            points: 1,
        };
        assert_eq!(action(&node, Lang::En), "Acceleration, 1 passive point");
        assert_eq!(who("Infernalist", 91, Lang::De), "Infernalistin, Stufe 91");
        assert_eq!(who("Neu", 1, Lang::De), "Neu, Stufe 1");
        assert!(!action(&node, Lang::De).contains("Acceleration"));
    }

    #[test]
    fn the_stash_total_names_one_currency_once() {
        let t = |low_ex, high_ex| Total {
            low_ex,
            high_ex,
            ex_per_divine: 100.0,
            priced: 1,
        };
        assert_eq!(
            stash_total(&t(150.0, 300.0), Lang::De).unwrap(),
            "Zusammen etwa 1,5 bis 3 Divine"
        );
        assert_eq!(
            stash_total(&t(50.0, 300.0), Lang::En).unwrap(),
            "About 50 Exalted to 3 Divine in total"
        );
        assert_eq!(stash_total(&Total::default(), Lang::De), None);
        assert_eq!(trend((-0.25, 1), Lang::De), "−25 % gegenüber gestern");
    }

    #[test]
    fn prices_switch_to_divine() {
        assert_eq!(amount(450.0, 300.0, Lang::De), "1,5 Divine");
        assert_eq!(amount(45.0, 300.0, Lang::En), "45 Exalted");
        let market = PriceRange {
            low_ex: 65.0,
            high_ex: 78.0,
            trust: Trust::Medium,
            ex_per_divine: 344.0,
            ex_per_chaos: Some(13.0),
            chaos_rate: Some(13.0),
            at_least: false,
        };
        assert_eq!(quick_and_patient(&market, Lang::De), ["5 Chaos", "6 Chaos"]);
        assert_eq!(in_smaller(&market, Lang::De), ["65 Exalted"]);
        let guess = PriceRange {
            low_ex: 12.0,
            high_ex: 3774.0,
            trust: Trust::Low,
            ex_per_chaos: None,
            ..market
        };
        let stack = |ex| PriceRange {
            low_ex: ex,
            high_ex: ex,
            ..guess
        };
        assert_eq!(piece(&stack(281.0), 281, Lang::De), "281 Stück, je 1 Exalted");
        assert_eq!(piece(&stack(0.42), 100, Lang::De), "100 Stück, je 0,0042 Exalted");
        assert_eq!(piece(&stack(688.0), 1, Lang::En), "1 at 2 Divine each");
        assert_eq!(quick_and_patient(&guess, Lang::De), ["12 Exalted", "unklar"]);
        let least = PriceRange {
            high_ex: 12.0,
            at_least: true,
            ..guess
        };
        assert_eq!(quick_and_patient(&least, Lang::De), ["mind. 12 Exalted", "unklar"]);
        assert_eq!(quick_and_patient(&least, Lang::En), ["min. 12 Exalted", "unclear"]);
        let spread = |low_ex, high_ex| PriceRange {
            low_ex,
            high_ex,
            trust: Trust::High,
            ..guess
        };
        assert_eq!(
            quick_and_patient(&spread(172.0, 516.0), Lang::De),
            ["0,5 Divine", "1,5 Divine"]
        );
        assert_eq!(in_smaller(&spread(172.0, 516.0), Lang::De), ["13 Chaos", "172 Exalted"]);
        assert_eq!(in_smaller(&spread(20.0, 40.0), Lang::De), [""; 0]);
        assert_eq!(
            quick_and_patient(&spread(20.0, 400.0), Lang::En),
            ["20 Exalted", "400 Exalted"]
        );
    }

    #[test]
    fn game_texts_are_translated_and_unknown_ones_kept() {
        assert_eq!(mod_line("+57 to maximum Life", Lang::De), "+57 zu maximalem Leben");
        assert_eq!(mod_line("Something new", Lang::De), "Something new");
        assert_eq!(base_name("Ruby Ring", Lang::De), "Rubinring");
    }

    #[test]
    fn slots_keep_their_number() {
        assert_eq!(slot("Ring 2", Lang::De), "Ring 2");
        assert_eq!(slot("Body Armour", Lang::De), "Rüstung");
        assert_eq!(slot("Weapon 1 Swap", Lang::De), "Waffe Swap");
    }

    #[test]
    fn how_long_an_offer_is_listed() {
        let de = |h| listed_since(h, Lang::De);
        assert_eq!(
            [de(-1.0), de(0.9), de(1.0), de(47.9)],
            ["gerade eben", "gerade eben", "vor 1 Std.", "vor 47 Std."]
        );
        assert_eq!(de(48.0), "vor 2 Tagen");
        assert_eq!(listed_since(72.0, Lang::En), "3 days ago");
    }
}
