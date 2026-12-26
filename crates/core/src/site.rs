//! Schickt die Kiste ins eigene Konto auf der Website. Nur mit dem Schlüssel, den man dort selbst erstellt.

use std::time::Duration;

/// Beim Bauen umstellbar, um gegen einen eigenen Server zu testen.
pub const SITE: &str = match option_env!("EXALITH_SITE") {
    Some(site) => site,
    None => "https://exalith.sven-neurath.de",
};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SiteError {
    /// Der Schlüssel gilt nicht (mehr).
    #[error("Schlüssel ungültig")]
    Key,
    #[error("{0}")]
    Network(String),
}

/// Schlüssel sind 32 Zeichen lang, alles andere gehört in keinen Anfragekopf.
pub fn is_key(key: &str) -> bool {
    key.len() == 32 && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Fragt, ob der Schlüssel gilt. An der Kiste ändert das nichts.
pub fn check(site: &str, key: &str) -> Result<(), SiteError> {
    if !is_key(key) {
        return Err(SiteError::Key);
    }
    answer(
        agent()
            .get(format!("{site}/api/stash/app"))
            .header("authorization", format!("Bearer {key}"))
            .call(),
    )
}

pub fn send(site: &str, key: &str, stash: &str) -> Result<(), SiteError> {
    if !is_key(key) {
        return Err(SiteError::Key);
    }
    answer(
        agent()
            .put(format!("{site}/api/stash/app"))
            .header("authorization", format!("Bearer {key}"))
            .content_type("application/json")
            .send(stash),
    )
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(30)))
        .max_redirects(0)
        .user_agent(crate::USER_AGENT)
        .build()
        .into()
}

fn answer(result: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<(), SiteError> {
    match result {
        Ok(r) if r.status().is_success() => Ok(()),
        Ok(r) => Err(SiteError::Network(r.status().to_string())),
        Err(ureq::Error::StatusCode(401 | 403)) => Err(SiteError::Key),
        Err(e) => Err(SiteError::Network(e.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_real_keys_leave_the_computer() {
        assert!(is_key("abcdefghijklmnopqrstuvwxyz-_0123"));
        for bad in [
            "",
            "kurz",
            "abcdefghijklmnopqrstuvwxyz-_012\n",
            "Name#1234",
            "äbcdefghijklmnopqrstuvwxyz-_012",
        ] {
            assert!(!is_key(bad), "{bad}");
            assert_eq!(send("http://127.0.0.1:1", bad, "{}"), Err(SiteError::Key));
        }
    }
}
