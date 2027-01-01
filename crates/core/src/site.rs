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

/// So weit zeigt die Karte zurück.
const HISTORY_HOURS: u64 = 7 * 24;

/// Was eine Ware der Währungsbörse zuletzt gekostet hat: Stunde und Erhabene je Stück, das Älteste zuerst.
pub fn history(site: &str, good: &str, hardcore: bool) -> Result<Vec<(u64, f64)>, SiteError> {
    let league = if hardcore { "hc" } else { "sc" };
    let failed = |e: ureq::Error| SiteError::Network(e.to_string());
    let text = agent()
        .get(format!("{site}/api/prices/{}?league={league}", percent(good)))
        .call()
        .and_then(|mut r| r.body_mut().with_config().limit(1 << 20).read_to_string())
        .map_err(failed)?;
    Ok(recent(&text))
}

/// Kennungen haben auch Umlaute: `RuneOlrothsLegacyMjölner`.
fn percent(good: &str) -> String {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
    good.bytes()
        .map(|b| {
            if plain(b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// `Stunde,Preis,Umsatz;` je Messung.
fn recent(text: &str) -> Vec<(u64, f64)> {
    let mut all: Vec<(u64, f64)> = text
        .split(';')
        .filter_map(|point| {
            let mut parts = point.split(',');
            let (hour, price) = (parts.next()?.trim().parse().ok()?, parts.next()?.parse::<f64>().ok()?);
            (price.is_finite() && price > 0.0).then_some((hour, price))
        })
        .collect();
    all.sort_by_key(|(hour, _)| *hour);
    let from = all.last().map_or(0, |(hour, _)| hour.saturating_sub(HISTORY_HOURS));
    all.retain(|(hour, _)| *hour >= from);
    all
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
    fn a_history_keeps_the_last_week_and_skips_rubbish() {
        let text = "100,5,1;299,2.5,9;quatsch;300,0,1;301,3,7;300,2,1;";
        assert_eq!(recent(text), [(299, 2.5), (300, 2.0), (301, 3.0)]);
        assert!(recent("").is_empty());
        assert_eq!(percent("RuneMjölner-1"), "RuneMj%C3%B6lner-1");
    }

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
