//! Den eigenen Build laden: PoB-Code, Link (pobb.in, pastebin.com), XML oder Datei.

use valtrix_build::pob::{Input, PobError, classify, decode_code, parse_xml};

#[derive(Debug, thiserror::Error)]
pub enum BuildError {
    #[error("das ist kein Path-of-Building-Code, Link oder Build")]
    NotABuild,
    #[error("Build nicht lesbar: {0}")]
    Pob(#[from] PobError),
    #[error("Build nicht ladbar: {0}")]
    Network(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Build {
    pub xml: String,
    pub class: String,
    pub level: u32,
}

pub fn load(text: &str) -> Result<Build, BuildError> {
    // Hinter einem Link steht immer ein Code, nie noch ein Link.
    let xml = if let Some(url) = shared(text) {
        decode_code(download(&url)?.trim())?
    } else {
        match classify(text).ok_or(BuildError::NotABuild)? {
            Input::Xml(xml) => xml,
            Input::Code(code) => decode_code(&code)?,
            Input::Link(link) => decode_code(download(&link.download_url)?.trim())?,
            Input::NinjaJson(_) | Input::TreeLink(_) | Input::Planner(_) => return Err(BuildError::NotABuild),
        }
    };
    let c = parse_xml(&xml)?;
    Ok(Build {
        // Sonst rät Path of Building die Stufe aus den Punkten im Baum, und mit ihr Leben und
        // die Stufe gewährter Skills.
        xml: current_helmet(&xml, c.level).replacen(
            "characterLevelAutoMode=\"true\"",
            "characterLevelAutoMode=\"false\"",
            1,
        ),
        class: c.class,
        level: c.level,
    })
}

/// Charakterstufe, ab der „Radiance“ Stufe 1, 2, 3 … hat.
const RADIANCE: [u32; 20] = [
    0, 3, 6, 10, 14, 18, 22, 26, 31, 36, 41, 46, 52, 58, 64, 66, 72, 78, 84, 90,
];

/// „Strahlende Trauer“ gewährt seit 1.0 den Skill Radiance. Vorlagen aus älterem Path of Building
/// tragen noch den alten Text, den nichts berechnet: der Build stünde ohne seinen Schaden da.
fn current_helmet(xml: &str, level: u32) -> String {
    let mut out = String::with_capacity(xml.len() + 200);
    let mut rest = xml;
    while let Some(start) = rest.find("<Item ") {
        let end = rest[start..].find("</Item>").map_or(rest.len(), |e| start + e);
        let item = &rest[start..end];
        out.push_str(&rest[..start]);
        if item.contains("\nRadiant Grief") && !item.contains("Radiance") && item.contains(OLD_HELMET) {
            let skill = RADIANCE.iter().filter(|l| **l <= level.max(1)).count();
            let mut lines: Vec<String> = Vec::new();
            for line in item.lines() {
                if line.contains(OLD_HELMET) {
                    continue;
                }
                if line.trim() == "Implicits: 0" {
                    lines.push("Implicits: 1".to_owned());
                    lines.push(format!("Grants Skill: Level {skill} Radiance"));
                } else {
                    lines.push(line.to_owned());
                }
                if line.contains("increased Light Radius") {
                    lines.push("Increases and Reductions to Light Radius also apply to Ignite Magnitude".to_owned());
                }
            }
            out.push_str(&lines.join("\n"));
        } else {
            out.push_str(item);
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

const OLD_HELMET: &str = "Enemies in your Presence are Ignited as though dealt";

/// Ein Build von unserer Website: `exalith.sven-neurath.de/b/<Kennung>`, auch mit `/en` davor.
fn shared(text: &str) -> Option<String> {
    let rest = text.trim();
    let rest = rest.strip_prefix("https://").unwrap_or(rest);
    let path = rest.strip_prefix("exalith.sven-neurath.de/")?;
    let id = path.strip_prefix("en/").unwrap_or(path).strip_prefix("b/")?;
    let id = id.split(['/', '?', '#']).next()?;
    (id.len() == 10 && id.chars().all(|c| c.is_ascii_alphanumeric()))
        .then(|| format!("https://exalith.sven-neurath.de/b/{id}/pob"))
}

fn download(url: &str) -> Result<String, BuildError> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(20)))
        .user_agent(crate::USER_AGENT)
        .build()
        .into();
    agent
        .get(url)
        .call()
        .and_then(|mut r| r.body_mut().with_config().limit(8 << 20).read_to_string())
        .map_err(|e| BuildError::Network(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_to_our_own_builds() {
        let url = Some("https://exalith.sven-neurath.de/b/abcdefgh23/pob".to_owned());
        for link in [
            "https://exalith.sven-neurath.de/b/abcdefgh23",
            " exalith.sven-neurath.de/en/b/abcdefgh23/ ",
            "https://exalith.sven-neurath.de/b/abcdefgh23/edit#geheim",
        ] {
            assert_eq!(shared(link), url, "{link}");
        }
        for other in [
            "https://exalith.sven-neurath.de.evil.example/b/abcdefgh23",
            "https://exalith.sven-neurath.de/b/../../api",
            "https://pobb.in/abcdefgh23",
        ] {
            assert_eq!(shared(other), None, "{other}");
        }
    }
}
