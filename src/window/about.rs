//! Who made Mikuda, for the About page, and how many stars it has on GitHub.
//! GitHub is asked at most once an hour, only while About is open.

use std::{
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

const WEBSITE: &str = "https://ferdousmikdad.com";
const GITHUB: &str = "https://github.com/ferdousmikdad/Mikuda";
const STARS: &str = "https://api.github.com/repos/ferdousmikdad/Mikuda";
const AGAIN: Duration = Duration::from_secs(60 * 60);
/// After GitHub did not answer.
const RETRY: Duration = Duration::from_secs(5 * 60);

/// When GitHub was last asked, and what it said.
static KNOWN: Mutex<(Option<Instant>, Option<u64>)> = Mutex::new((None, None));

/// Only these two addresses can be opened from About.
pub fn site(which: &str) -> Option<&'static str> {
    match which {
        "website" => Some(WEBSITE),
        "github" => Some(GITHUB),
        _ => None,
    }
}

/// The stars as last known. Asks GitHub beside, if it is time.
pub fn stars() -> Option<u64> {
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let wait = if known.1.is_some() { AGAIN } else { RETRY };
    if known.0.is_none_or(|at| at.elapsed() >= wait) {
        known.0 = Some(Instant::now());
        thread::spawn(|| {
            if let Some(stars) = ask() {
                KNOWN.lock().unwrap_or_else(|e| e.into_inner()).1 = Some(stars);
            }
        });
    }
    known.1
}

fn ask() -> Option<u64> {
    let agent = ureq::Agent::config_builder()
        .tls_config(crate::brain::messages::tls())
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .new_agent();
    let text = agent
        .get(STARS)
        .header("User-Agent", "Mikuda")
        .header("Accept", "application/vnd.github+json")
        .call()
        .ok()?
        .into_body()
        .with_config()
        .limit(256 * 1024)
        .read_to_string()
        .ok()?;
    let answer: serde_json::Value = serde_json::from_str(&text).ok()?;
    answer["stargazers_count"].as_u64()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_two_known_sites_open() {
        assert_eq!(site("website"), Some("https://ferdousmikdad.com"));
        assert!(site("github").is_some_and(|site| site.starts_with("https://github.com/")));
        assert_eq!(site("https://example.com"), None);
    }
}
