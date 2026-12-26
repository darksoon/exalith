//! Ein Angebot der Handelsseite (JSON) als englischer Item-Text, den Path of Building liest.

use serde_json::Value;
use valtrix_build::game_text::item_class;
use valtrix_build::{Item, Rarity};
use valtrix_poe_data::item::Requirements;
use valtrix_pricecheck::currency::{Currency, Price};
use valtrix_pricecheck::trade::strip_markup;

const SEPARATOR: &str = "--------";

#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub id: String,
    pub seller: String,
    pub name: String,
    pub base: String,
    pub price: Price,
    pub text: String,
    /// Mod-Zeilen (Englisch), für die Anzeige.
    pub lines: Vec<String>,
    pub needs: Requirements,
}

/// Der verlangte Preis. `None` ohne Preis oder in unbekannter Währung.
pub fn asked(v: &Value) -> Option<Price> {
    let price = &v["listing"]["price"];
    Some(Price {
        amount: price["amount"].as_f64().filter(|a| *a > 0.0)?,
        currency: Currency::from_trade_id(price["currency"].as_str()?)?,
    })
}

/// `None` ohne lesbaren Preis in bekannter Währung oder bei unidentifizierten Items.
pub fn offer(v: &Value) -> Option<Offer> {
    let price = asked(v)?;
    let Copied {
        name,
        base,
        text,
        lines,
    } = copied(v)?;
    Some(Offer {
        id: v["id"].as_str().unwrap_or_default().to_owned(),
        seller: v["listing"]["account"]["name"].as_str().unwrap_or_default().to_owned(),
        name,
        base,
        price,
        text,
        lines,
        needs: requirements(&v["item"]),
    })
}

/// Das Item eines Angebots, als hätte man es im Spiel kopiert.
pub struct Copied {
    pub name: String,
    pub base: String,
    pub text: String,
    pub lines: Vec<String>,
}

/// Der Text so, wie das Spiel ihn kopiert: mit Klasse und Grundwerten, die der Preischeck braucht.
/// Path of Building verlangt dagegen die knappe Fassung aus [`copied`].
pub fn as_in_game(v: &Value) -> Option<String> {
    let text = copied(v)?.text;
    let (_, rest) = text.split_once('\n')?;
    let item = &v["item"];
    let named = |key: &str| item[key].as_str().unwrap_or_default().to_owned();
    let class = item_class(&Item {
        slot: String::new(),
        name: named("name"),
        type_line: named("typeLine"),
        base_type: named("baseType"),
        rarity: Rarity::Rare,
        icon: None,
        item_level: None,
        level_req: None,
        corrupted: false,
        mods: Vec::new(),
        properties: Vec::new(),
        socketed: Vec::new(),
    });
    let mut out: Vec<String> = class.map(|c| format!("Item Class: {c}")).into_iter().collect();
    out.push(format!("Rarity: {}", item["rarity"].as_str().unwrap_or("Rare")));
    let (head, rest) = rest.split_once(SEPARATOR)?;
    out.push(head.trim_end().to_owned());
    out.push(SEPARATOR.into());
    let values: Vec<String> = item["properties"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let value = p["values"][0][0].as_str()?;
            Some(format!("{}: {value}", strip_markup(p["name"].as_str()?)))
        })
        .collect();
    if !values.is_empty() {
        out.extend(values);
        out.push(SEPARATOR.into());
    }
    // Die Qualität steht jetzt schon bei den Grundwerten.
    let rest = rest.trim_start();
    let rest = match rest.split_once(SEPARATOR) {
        Some((first, after)) if first.starts_with("Quality: ") => after.trim_start(),
        _ => rest,
    };
    out.push(rest.to_owned());
    Some(out.join("\n"))
}

pub fn copied(v: &Value) -> Option<Copied> {
    let item = &v["item"];
    if item["identified"] == Value::Bool(false) {
        return None;
    }
    let base = item["baseType"].as_str().or(item["typeLine"].as_str())?.to_owned();
    let name = item["name"].as_str().unwrap_or_default().to_owned();
    let rarity = item["rarity"].as_str().unwrap_or("Rare");

    let mut out = vec![format!("Rarity: {}", rarity.to_uppercase())];
    if name.is_empty() {
        // Magische Items tragen ihre Affixe im Namen, daraus liest PoB die Basis.
        out.push(item["typeLine"].as_str().unwrap_or(&base).to_owned());
    } else {
        out.push(name.clone());
        out.push(base.clone());
    }
    out.push(SEPARATOR.into());
    if let Some(q) = quality(item) {
        out.push(format!("Quality: +{q}%"));
        out.push(SEPARATOR.into());
    }
    if let Some(n) = item["sockets"].as_array().map(Vec::len).filter(|n| *n > 0) {
        out.push(format!("Sockets: {}", vec!["S"; n].join(" ")));
        out.push(SEPARATOR.into());
    }
    let needs = requirements(item);
    let attributes = [(needs.str, "Str"), (needs.dex, "Dex"), (needs.int, "Int")];
    let needs: Vec<String> = needs
        .level
        .map(|n| format!("Level {n}"))
        .into_iter()
        .chain(
            attributes
                .iter()
                .filter_map(|(n, name)| Some(format!("{} {name}", (*n)?))),
        )
        .collect();
    if !needs.is_empty() {
        out.push(format!("Requires: {}", needs.join(", ")));
        out.push(SEPARATOR.into());
    }
    if let Some(level) = item["ilvl"].as_u64() {
        out.push(format!("Item Level: {level}"));
        out.push(SEPARATOR.into());
    }

    let mut lines = Vec::new();
    let mut grants = false;
    for g in item["grantedSkills"].as_array().into_iter().flatten() {
        if let Some(skill) = g["values"][0][0].as_str() {
            let line = format!("Grants Skill: {}", strip_markup(skill));
            out.push(line.clone());
            lines.push(line);
            grants = true;
        }
    }
    if grants {
        out.push(SEPARATOR.into());
    }
    for (key, suffix) in [
        ("enchantMods", " (enchant)"),
        ("runeMods", " (rune)"),
        ("implicitMods", " (implicit)"),
        ("fracturedMods", " (fractured)"),
        ("explicitMods", ""),
        ("desecratedMods", " (desecrated)"),
        ("craftedMods", " (crafted)"),
    ] {
        let mut any = false;
        for m in item[key].as_array().into_iter().flatten() {
            let Some(text) = m["description"].as_str().or(m.as_str()) else {
                continue;
            };
            for line in strip_markup(text).lines().filter(|l| !l.trim().is_empty()) {
                out.push(format!("{line}{suffix}"));
                lines.push(line.to_owned());
                any = true;
            }
        }
        // Explizite Mods bilden einen gemeinsamen Block.
        if any && matches!(key, "enchantMods" | "runeMods" | "implicitMods") {
            out.push(SEPARATOR.into());
        }
    }
    if item["corrupted"] == Value::Bool(true) {
        out.push(SEPARATOR.into());
        out.push("Corrupted".into());
    }
    if item["mirrored"] == Value::Bool(true) || item["duplicated"] == Value::Bool(true) {
        out.push(SEPARATOR.into());
        out.push("Mirrored".into());
    }
    Some(Copied {
        name,
        base,
        text: out.join("\n"),
        lines,
    })
}

fn requirements(item: &Value) -> Requirements {
    let mut out = Requirements::default();
    for r in item["requirements"].as_array().into_iter().flatten() {
        let value = r["values"][0][0].as_str().and_then(|v| v.parse().ok());
        match strip_markup(r["name"].as_str().unwrap_or_default()).as_str() {
            "Level" => out.level = value,
            "Str" | "Strength" => out.str = value,
            "Dex" | "Dexterity" => out.dex = value,
            "Int" | "Intelligence" => out.int = value,
            _ => {}
        }
    }
    out
}

fn quality(item: &Value) -> Option<u32> {
    item["properties"].as_array()?.iter().find_map(|p| {
        let name = strip_markup(p["name"].as_str()?);
        (name == "Quality").then(|| {
            let v = p["values"][0][0].as_str()?;
            v.trim_matches(|c: char| !c.is_ascii_digit()).parse().ok()
        })?
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ring() -> Value {
        json!({"id": "a", "listing": {"price": {"amount": 3, "currency": "divine"}},
            "item": {"name": "Hate Grip", "typeLine": "Ruby Ring", "baseType": "Ruby Ring", "rarity": "Rare",
                "ilvl": 41, "identified": true, "corrupted": true,
                "requirements": [{"name": "Level", "values": [["36", 0]]},
                    {"name": "[Intelligence|Int]", "values": [["64", 0]]}],
                "properties": [{"name": "[Quality]", "values": [["+12%", 1]]}],
                "implicitMods": [{"description": "+20% to [Resistances|Fire Resistance]"}],
                "explicitMods": [{"description": "+98 to maximum Life"}]}})
    }

    #[test]
    fn a_granted_skill_and_a_mirrored_copy_are_kept() {
        let mut v = ring();
        v["item"]["grantedSkills"] = json!([{"name": "Grants Skill", "values": [["Level 16 Fulmination", 25]]}]);
        v["item"]["duplicated"] = json!(true);
        let item = valtrix_poe_data::parse_item(&as_in_game(&v).unwrap()).unwrap().item;
        assert_eq!(item.granted_skills, ["Level 16 Fulmination"]);
        assert!(item.flags.mirrored && item.flags.corrupted);
        assert!(
            offer(&v)
                .unwrap()
                .text
                .contains("\nGrants Skill: Level 16 Fulmination\n")
        );
    }

    #[test]
    fn listing_becomes_item_text() {
        let o = offer(&ring()).unwrap();
        assert_eq!(o.price.currency, Currency::Divine);
        assert!(o.text.starts_with("Rarity: RARE\nHate Grip\nRuby Ring\n"), "{}", o.text);
        assert!(o.text.contains("Quality: +12%"));
        assert!(o.text.contains("+20% to Fire Resistance (implicit)"));
        assert!(o.text.ends_with("Corrupted"));
        assert_eq!((o.needs.level, o.needs.int, o.needs.str), (Some(36), Some(64), None));
        assert_eq!(o.lines, ["+20% to Fire Resistance", "+98 to maximum Life"]);
    }

    #[test]
    fn the_price_check_reads_every_line_of_a_listing() {
        let text = as_in_game(&ring()).unwrap();
        let item = valtrix_poe_data::parse_item(&text).unwrap().item;
        assert_eq!(item.item_class.as_deref(), Some("Rings"), "{text}");
        assert_eq!(item.rarity, Some(valtrix_poe_data::Rarity::Rare));
        assert_eq!((item.quality, item.item_level), (Some(12), Some(41)));
        assert_eq!((item.mods.len(), item.requirements.level), (2, Some(36)));
        assert!(item.flags.corrupted);
        assert_eq!(text.matches("Quality").count(), 1);
    }

    #[test]
    fn unpriced_or_unidentified_items_are_skipped() {
        let mut v = ring();
        v["listing"]["price"] = Value::Null;
        assert!(offer(&v).is_none());
        let mut v = ring();
        v["item"]["identified"] = json!(false);
        assert!(offer(&v).is_none());
    }
}
