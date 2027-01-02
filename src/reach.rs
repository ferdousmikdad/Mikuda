//! What a helper may touch: the sites and folders on its list, and nothing
//! else. See `safety.md` 12p.

use std::path::{Path, PathBuf};

/// The sites and folders of a helper. One in a branch must also stay inside
/// the branch's own list, so there can be two, and all of them must agree.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reach {
    pub who: String,
    pub lists: Vec<Keys>,
}

/// One list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Keys {
    pub sites: Vec<String>,
    pub folders: Vec<PathBuf>,
}

/// The host of a web address, only when it is written plainly. Whatever a
/// browser could read in another way is no host.
pub fn host(url: &str) -> Option<String> {
    let url = url.trim();
    let rest = ["https://", "http://"].iter().find_map(|start| {
        url.get(..start.len())
            .filter(|head| head.eq_ignore_ascii_case(start))
            .map(|_| &url[start.len()..])
    })?;
    let host = rest.split(['/', '?', '#']).next()?;
    let (host, port) = host.split_once(':').unwrap_or((host, "0"));
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-');
    (!host.is_empty() && host.chars().all(plain) && port.chars().all(|c| c.is_ascii_digit()))
        .then(|| host.to_ascii_lowercase().trim_end_matches('.').to_owned())
}

/// Endings under which everybody can have a site.
const SHARED: [&str; 14] = [
    "co.uk",
    "org.uk",
    "ac.uk",
    "com.bd",
    "net.bd",
    "org.bd",
    "edu.bd",
    "gov.bd",
    "com.au",
    "co.in",
    "co.jp",
    "com.br",
    "github.io",
    "web.app",
];

/// A site as it is kept, such as "shop.example.com", from what a person
/// writes. A whole ending such as "com" is no site.
pub fn site(text: &str) -> Option<String> {
    let text = text.trim().trim_end_matches(['.', ',', ';', '!', '?', ')']);
    let lower = text.to_lowercase();
    let full = if lower.starts_with("http://") || lower.starts_with("https://") {
        lower
    } else {
        format!("https://{lower}")
    };
    let host = host(&full)?;
    let host = host.strip_prefix("www.").unwrap_or(&host).to_owned();
    let parts: Vec<&str> = host.split('.').collect();
    let ending = parts.last()?;
    (parts.len() >= 2
        && parts.iter().all(|part| !part.is_empty())
        && ending.len() >= 2
        && ending.chars().all(|c| c.is_ascii_alphabetic())
        && !SHARED.contains(&host.as_str()))
    .then_some(host)
}

/// The sites named in a text, each once.
pub fn sites_in(text: &str) -> Vec<String> {
    let mut all = Vec::new();
    for word in text.split(|c: char| c.is_whitespace() || matches!(c, ',' | '(' | '"')) {
        // "invoice.pdf" is a file.
        const FILES: [&str; 12] = [
            "pdf", "png", "jpg", "txt", "doc", "docx", "xlsx", "csv", "mp4", "zip", "psd", "md",
        ];
        let Some(site) = site(word) else { continue };
        if !word.contains('/') && FILES.iter().any(|end| site.ends_with(&format!(".{end}"))) {
            continue;
        }
        if !all.contains(&site) {
            all.push(site);
        }
    }
    all
}

impl Keys {
    fn site_ok(&self, host: &str) -> bool {
        self.sites
            .iter()
            .any(|site| host == site || host.ends_with(&format!(".{site}")))
    }

    fn folder_ok(&self, folder: &Path) -> bool {
        self.folders.iter().any(|one| folder.starts_with(one))
    }

    /// The list in words, for a question or a brain.
    pub fn said(&self) -> String {
        let folders = self.folders.iter().map(|one| one.display().to_string());
        let all: Vec<String> = self.sites.iter().cloned().chain(folders).collect();
        if all.is_empty() {
            "nothing, it only answers in words".into()
        } else {
            all.join(", ")
        }
    }
}

impl Reach {
    /// Whether any site can be used at all.
    pub fn web(&self) -> bool {
        !self.lists.is_empty() && self.lists.iter().all(|list| !list.sites.is_empty())
    }

    /// Why this address may not be opened, read or used.
    pub fn why_not(&self, url: &str) -> Option<String> {
        let host = host(url);
        let fine = host.as_ref().is_some_and(|host| {
            !self.lists.is_empty() && self.lists.iter().all(|list| list.site_ok(host))
        });
        (!fine).then(|| {
            format!(
                "{} is not on the list of {}, so nothing of it was read and nothing is done \
                 there. The person can add it in the chat of this helper, under List and notes.",
                host.as_deref().unwrap_or("That address"),
                self.who
            )
        })
    }

    /// Whether files in this folder may be worked on. It must be the real,
    /// full path.
    pub fn folder_ok(&self, folder: &Path) -> bool {
        !self.lists.is_empty() && self.lists.iter().all(|list| list.folder_ok(folder))
    }

    /// The folders all lists agree on.
    pub fn folders(&self) -> Vec<PathBuf> {
        let mut all: Vec<PathBuf> = self
            .lists
            .iter()
            .flat_map(|list| list.folders.iter().cloned())
            .filter(|folder| self.folder_ok(folder))
            .collect();
        all.sort();
        all.dedup();
        all
    }

    /// The sites all lists agree on.
    pub fn sites(&self) -> Vec<String> {
        let mut all: Vec<String> = self
            .lists
            .iter()
            .flat_map(|list| list.sites.iter().cloned())
            .filter(|site| self.lists.iter().all(|list| list.site_ok(site)))
            .collect();
        all.sort();
        all.dedup();
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(sites: &[&str], folders: &[&str]) -> Keys {
        Keys {
            sites: sites.iter().map(|one| (*one).to_owned()).collect(),
            folders: folders.iter().map(PathBuf::from).collect(),
        }
    }

    #[test]
    fn only_a_site_on_the_list_is_open_however_the_address_is_written() {
        let reach = Reach {
            who: "Nova".into(),
            lists: vec![keys(&["shop.example"], &[])],
        };
        for fine in [
            "https://shop.example",
            "http://shop.example/orders?x=1",
            "https://ADMIN.shop.example:443/a",
        ] {
            assert_eq!(reach.why_not(fine), None, "{fine}");
        }
        for bad in [
            "https://evil.example",
            "https://notshop.example",
            "https://shop.example.evil.com",
            "https://evil.com/shop.example",
            "https://evil.com?.shop.example",
            "https://evil.com#.shop.example",
            r"https://evil.com\.shop.example",
            "https://shop.example@evil.com",
            "https://evil.com%2F.shop.example",
            "https://evil.com\t.shop.example",
            "file:///etc/passwd",
            "chrome://settings",
            "shop.example",
            "",
        ] {
            assert!(reach.why_not(bad).is_some(), "{bad}");
        }
        assert!(
            Reach::default().why_not("https://a.example").is_some(),
            "no list is no right"
        );
    }

    #[test]
    fn a_branch_only_makes_the_list_smaller() {
        let reach = Reach {
            who: "Nova".into(),
            lists: vec![
                keys(&["shop.example", "mail.example"], &["/a/bills", "/b"]),
                keys(&["admin.shop.example"], &["/a"]),
            ],
        };
        assert_eq!(reach.why_not("https://admin.shop.example/x"), None);
        assert!(reach.why_not("https://shop.example").is_some());
        assert!(reach.why_not("https://mail.example").is_some());
        assert_eq!(reach.sites(), ["admin.shop.example"]);
        assert_eq!(reach.folders(), [PathBuf::from("/a/bills")]);
        assert!(reach.folder_ok(Path::new("/a/bills/2026")));
        assert!(!reach.folder_ok(Path::new("/a")));
        assert!(!reach.folder_ok(Path::new("/a/bills2")));
    }

    #[test]
    fn sites_are_read_from_what_a_person_says() {
        assert_eq!(
            sites_in("my shop at www.Shop.example, and https://mail.example/inbox."),
            ["shop.example", "mail.example"]
        );
        for none in ["com", "co.uk", "invoice.pdf", "e.g.", "3.5", "localhost"] {
            assert!(sites_in(none).is_empty(), "{none}");
        }
    }
}
