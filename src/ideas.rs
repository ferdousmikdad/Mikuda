//! Looking for ideas (`safety.md` 12j): with no reference picture, the
//! designer may look at design pages on a fixed list of sites. A hidden
//! browser with a new, empty profile only opens the page and takes its
//! picture: no clicks, no typing, no sign-in, nothing saved. Only pages the
//! site's robots.txt allows, for every program and for AI programs.

use std::{
    fs,
    io::Read,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use jpeg_encoder::{ColorType, Encoder};

use crate::{
    guard::{Guard, Ticket, Trouble},
    system::System,
};

/// A design site Mikuda may look at, and how its search page is made.
pub struct Site {
    pub name: &'static str,
    pub host: &'static str,
    /// The path of its search page for these words.
    path: fn(&str) -> String,
}

/// The fixed list. Sites whose robots.txt keeps out programs or AI programs,
/// or that show a check for robots, are not here: Pinterest, Behance, Canva.
pub const SITES: [Site; 1] = [Site {
    name: "Dribbble",
    host: "dribbble.com",
    path: |words| format!("/search/{}", words.replace(' ', "-")),
}];

/// The robots.txt groups that count: every program, and AI programs.
const AGENTS: [&str; 5] = [
    "*",
    "claudebot",
    "claude-user",
    "claude-web",
    "anthropic-ai",
];
/// The page's size in the hidden browser. Its picture goes as two halves.
const WIDE: u32 = 1280;
const TALL: u32 = 1800;
/// Most time for one page, and in all.
const PAGE_LIMIT: Duration = Duration::from_secs(40);
pub const ALL_LIMIT: Duration = Duration::from_secs(60);
pub const PAGES_AT_MOST: usize = 3;

/// The words to search for: only letters, digits and spaces from the
/// request, small, at most 6 words. `None` if nothing is left.
pub fn words_of(asked: &str) -> Option<String> {
    let clean: String = asked
        .chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c.to_lowercase().next().unwrap_or(c)
            } else {
                ' '
            }
        })
        .collect();
    let words: Vec<&str> = clean.split_whitespace().take(6).collect();
    let words = words.join(" ");
    (!words.is_empty() && words.chars().count() <= 60).then_some(words)
}

/// The search page's address on a site, and its path, for these words.
pub fn page(site: &Site, words: &str) -> (String, String) {
    let path = (site.path)(words);
    let path: String = path
        .bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' => {
                char::from(b).to_string()
            }
            other => format!("%{other:02X}"),
        })
        .collect();
    (format!("https://{}{path}", site.host), path)
}

/// One robots.txt group: the agents named together, and their rules, each
/// with whether it allows.
type Group = (Vec<String>, Vec<(bool, String)>);

/// Whether robots.txt lets every program and AI programs see this path. The
/// longest rule that fits wins; Allow wins a tie.
pub fn allowed(robots: &str, path: &str) -> bool {
    // Groups: the agents named together, then their rules.
    let mut groups: Vec<Group> = Vec::new();
    let mut naming = false;
    for line in robots.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let (key, value) = (key.trim().to_lowercase(), value.trim().to_string());
        match key.as_str() {
            "user-agent" => {
                if !naming {
                    groups.push((Vec::new(), Vec::new()));
                }
                naming = true;
                if let Some(group) = groups.last_mut() {
                    group.0.push(value.to_lowercase());
                }
            }
            "allow" | "disallow" => {
                naming = false;
                if let Some(group) = groups.last_mut()
                    && !value.is_empty()
                {
                    group.1.push((key == "allow", value));
                }
            }
            _ => naming = false,
        }
    }
    AGENTS.iter().all(|agent| {
        let mine: Vec<&(bool, String)> = groups
            .iter()
            .filter(|(names, _)| names.iter().any(|name| name == agent))
            .flat_map(|(_, rules)| rules)
            .collect();
        let best = mine
            .iter()
            .filter(|(_, rule)| fits(rule, path))
            .max_by_key(|(allow, rule)| (rule.len(), *allow));
        best.is_none_or(|(allow, _)| *allow)
    })
}

/// A robots.txt rule: `*` is any letters, `$` the end.
fn fits(rule: &str, path: &str) -> bool {
    let (rule, end) = match rule.strip_suffix('$') {
        Some(rule) => (rule, true),
        None => (rule, false),
    };
    let parts: Vec<&str> = rule.split('*').collect();
    let Some(first) = parts.first() else {
        return true;
    };
    let Some(mut rest) = path.strip_prefix(first) else {
        return false;
    };
    for (at, part) in parts.iter().enumerate().skip(1) {
        let last = at == parts.len() - 1;
        if last && end {
            return rest.ends_with(part);
        }
        match rest.find(part) {
            Some(found) => rest = &rest[found + part.len()..],
            None => return false,
        }
    }
    !end || rest.is_empty()
}

/// The site's robots.txt, read now. Not there means all is allowed; any
/// other trouble means the site is left.
fn robots(host: &str) -> Result<String, String> {
    let agent = ureq::Agent::config_builder()
        .tls_config(crate::brain::messages::tls())
        .timeout_global(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .build()
        .new_agent();
    let answer = agent
        .get(format!("https://{host}/robots.txt"))
        .call()
        .map_err(|_| format!("I could not reach {host}."))?;
    match answer.status().as_u16() {
        200 => {
            let mut text = String::new();
            answer
                .into_body()
                .into_reader()
                .take(512 * 1024)
                .read_to_string(&mut text)
                .map_err(|_| format!("{host} sent rules I cannot read."))?;
            Ok(text)
        }
        404 | 410 => Ok(String::new()),
        _ => Err(format!("{host} did not give its rules, so I left it.")),
    }
}

/// Whether this site lets programs and AI programs see that path, read now.
pub fn may_look(site: &Site, path: &str) -> Result<bool, String> {
    Ok(allowed(&robots(site.host)?, path))
}

/// The same for any page Mikuda reads for research. Tests ask no network.
pub fn may_read(host: &str, path: &str) -> Result<bool, String> {
    if cfg!(test) {
        return Ok(!host.starts_with("closed."));
    }
    Ok(allowed(&robots(host)?, path))
}

/// The page's picture, taken by a hidden browser with a new, empty profile
/// in `folder`, which is deleted after. Two JPEG halves, top first. Ends at
/// once when the work ends.
pub fn picture(
    system: &dyn System,
    guard: &Guard,
    ticket: Ticket,
    url: &str,
    folder: &Path,
) -> Result<Vec<Vec<u8>>, Trouble> {
    let refused = |why: &str| Trouble::Refused(why.into());
    let browser = system
        .hidden_browser()
        .ok_or_else(|| refused("There is no Chrome or Edge here to look with."))?;
    let _ = fs::remove_dir_all(folder);
    fs::create_dir_all(folder).map_err(|_| refused("I cannot write my folder."))?;
    let shot = folder.join("page.png");
    let result = (|| {
        let mut child = Command::new(browser)
            .args(hidden_args(folder, &shot))
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| refused("The hidden browser did not start."))?;
        let start = Instant::now();
        loop {
            if let Err(ended) = guard.check(ticket) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(ended);
            }
            if child.try_wait().ok().flatten().is_some() {
                break;
            }
            if start.elapsed() > PAGE_LIMIT {
                let _ = child.kill();
                let _ = child.wait();
                return Err(refused("The page took too long."));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let png = fs::read(&shot).map_err(|_| refused("The page gave no picture."))?;
        halves(&png).ok_or_else(|| refused("The page's picture could not be read."))
    })();
    let _ = fs::remove_dir_all(folder);
    result
}

/// Only to look: no first-run pages, add-ons, sync, keychain or sound.
fn hidden_args(folder: &Path, shot: &Path) -> Vec<String> {
    vec![
        "--headless=new".into(),
        format!("--user-data-dir={}", folder.join("profile").display()),
        "--no-first-run".into(),
        "--no-default-browser-check".into(),
        "--disable-extensions".into(),
        "--disable-sync".into(),
        "--disable-background-networking".into(),
        "--use-mock-keychain".into(),
        "--password-store=basic".into(),
        "--mute-audio".into(),
        "--hide-scrollbars".into(),
        format!("--window-size={WIDE},{TALL}"),
        "--virtual-time-budget=8000".into(),
        format!("--screenshot={}", shot.display()),
    ]
}

/// The page's PNG as two JPEG halves, so small pictures stay clear.
fn halves(png: &[u8]) -> Option<Vec<Vec<u8>>> {
    let page = image::load_from_memory(png).ok()?.to_rgb8();
    let (width, height) = page.dimensions();
    let half = height / 2;
    (0..2)
        .map(|at| {
            let part = image::imageops::crop_imm(&page, 0, at * half, width, half).to_image();
            let mut out = Vec::new();
            Encoder::new(&mut out, 82)
                .encode(
                    part.as_raw(),
                    u16::try_from(width).ok()?,
                    u16::try_from(half).ok()?,
                    ColorType::Rgb,
                )
                .ok()?;
            Some(out)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_words_from_the_request_are_searched() {
        assert_eq!(words_of("Hiring banner!").as_deref(), Some("hiring banner"));
        assert_eq!(
            words_of("a b c d e f g h").as_deref(),
            Some("a b c d e f"),
            "at most 6 words"
        );
        assert_eq!(words_of("../?&="), None);
        let (url, path) = page(&SITES[0], "hiring banner");
        assert_eq!(url, "https://dribbble.com/search/hiring-banner");
        assert_eq!(path, "/search/hiring-banner");
        let (url, _) = page(&SITES[0], "café");
        assert!(url.ends_with("/search/caf%C3%A9"), "{url}");
    }

    #[test]
    fn robots_rules_for_programs_and_ai_programs_both_count() {
        let open = "User-agent: *\nDisallow: /account$\nDisallow: /*/tags/*\n\nUser-agent: PetalBot\nDisallow: /search/*\n";
        assert!(allowed(open, "/search/hiring-banner"));
        assert!(!allowed(open, "/me/tags/x"));
        assert!(allowed(open, "/account/more"), "$ is the end");
        assert!(!allowed("User-agent: *\nDisallow: /\n", "/search/x"));
        // A site that keeps out AI programs is left, even when others may come.
        let no_ai =
            "User-agent: ClaudeBot\nUser-agent: GPTBot\nDisallow: /\n\nUser-agent: *\nAllow: /\n";
        assert!(!allowed(no_ai, "/search/x"));
        // The longest rule wins, and Allow wins a tie.
        let both = "User-agent: *\nDisallow: /search\nAllow: /search/ideas\n";
        assert!(allowed(both, "/search/ideas/1"));
        assert!(!allowed(both, "/search/other"));
        assert!(allowed("", "/anything"), "no rules: all allowed");
    }

    #[test]
    fn the_hidden_browser_is_empty_and_only_looks() {
        let folder = Path::new("/tmp/x");
        let args = hidden_args(folder, &folder.join("page.png"));
        for needed in [
            "--headless=new",
            "--disable-extensions",
            "--use-mock-keychain",
            "--no-first-run",
        ] {
            assert!(args.iter().any(|arg| arg == needed), "{needed}");
        }
        // Joined as the system does: Windows puts another slash.
        let profile = format!("--user-data-dir={}", folder.join("profile").display());
        assert!(args.contains(&profile));
        assert!(!args.iter().any(|arg| arg.contains("remote-debugging")));
    }

    /// `cargo test real_dribbble -- --ignored --nocapture`, by hand: the real
    /// robots.txt, and the real hidden Chrome. Writes `ideas-try/` in the temp
    /// folder, and deletes its profile.
    #[test]
    #[ignore = "asks Dribbble, and starts a hidden browser"]
    fn real_dribbble_page_is_allowed_and_seen() {
        let site = &SITES[0];
        let (url, path) = page(site, "hiring banner");
        assert!(may_look(site, &path).unwrap(), "robots.txt allows it");
        let browser = crate::system::current()
            .hidden_browser()
            .expect("a browser");
        let folder = std::env::temp_dir().join("ideas-try");
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let shot = folder.join("page.png");
        let start = Instant::now();
        let done = Command::new(browser)
            .args(hidden_args(&folder, &shot))
            .arg(&url)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap();
        println!("{done} in {:?}", start.elapsed());
        let parts = halves(&fs::read(&shot).unwrap()).unwrap();
        for (at, part) in parts.iter().enumerate() {
            fs::write(folder.join(format!("half-{at}.jpg")), part).unwrap();
        }
        let _ = fs::remove_dir_all(folder.join("profile"));
        println!("{}", folder.display());
    }

    #[test]
    fn a_page_comes_back_as_two_halves() {
        let page = image::RgbImage::from_pixel(40, 60, image::Rgb([10, 20, 30]));
        let mut png = Vec::new();
        image::DynamicImage::ImageRgb8(page)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let parts = halves(&png).unwrap();
        assert_eq!(parts.len(), 2);
        assert!(parts.iter().all(|part| part.starts_with(&[0xFF, 0xD8])));
    }
}
