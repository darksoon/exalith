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
    let xml = match classify(text).ok_or(BuildError::NotABuild)? {
        Input::Xml(xml) => xml,
        Input::Code(code) => decode_code(&code)?,
        Input::Link(link) => decode_code(download(&link.download_url)?.trim())?,
        Input::NinjaJson(_) | Input::TreeLink(_) | Input::Planner(_) => return Err(BuildError::NotABuild),
    };
    let c = parse_xml(&xml)?;
    Ok(Build {
        xml,
        class: c.class,
        level: c.level,
    })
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
