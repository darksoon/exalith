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
        xml,
        class: c.class,
        level: c.level,
    })
}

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
