//! Which windows are private: password managers, banks, private browsing, and
//! the names the user adds. One list for the pictures (`sight`), the actions
//! (`act`) and the diary (`trail`). See `docs/describe/safety.md` 12k.

use crate::{settings, system::System};

/// The user's own names, with commas between them.
pub const SETTING: &str = "private_names";

const PASSWORD_APPS: &[&str] = &[
    "1password",
    "keepass",
    "keepassxc",
    "bitwarden",
    "lastpass",
    "dashlane",
    "nordpass",
    "keeper",
    "enpass",
    "roboform",
    "proton pass",
    "keychain access",
];

pub const BROWSERS: &[&str] = &[
    "chrome",
    "google chrome",
    "msedge",
    "microsoft edge",
    "firefox",
    "brave",
    "brave browser",
    "opera",
    "vivaldi",
    "arc",
    "zen",
    "librewolf",
    "waterfox",
    "safari",
];

/// Marks of a private browser window in its title.
const PRIVATE_BROWSING: &[&str] = &["inprivate", "incognito", "private browsing"];

/// Sites for money and passwords. A site with "bank" in its name counts too.
const SITES: &[&str] = &[
    "paypal.com",
    "payoneer.com",
    "wise.com",
    "revolut.com",
    "skrill.com",
    "stripe.com",
    "pay.google.com",
    "wallet.google.com",
    "bkash.com",
    "nagad.com.bd",
    "chase.com",
    "wellsfargo.com",
    "hsbc.com",
    "citi.com",
    "barclays.co.uk",
    "passwords.google.com",
    "1password.com",
    "bitwarden.com",
    "lastpass.com",
    "dashlane.com",
];

/// The same by title, for when a page gives no address.
const MONEY_WORDS: &[&str] = &["paypal", "payoneer", "bkash", "nagad", "wallet", "checkout"];

/// Whether this is a password manager.
pub fn keeps_passwords(app: &str) -> bool {
    let app = app.to_lowercase();
    // Apple's own is just called "Passwords".
    app == "passwords" || PASSWORD_APPS.iter().any(|name| app.contains(name))
}

pub fn is_browser(app: &str) -> bool {
    BROWSERS.contains(&app.to_lowercase().as_str())
}

pub fn private_browsing(title: &str) -> bool {
    let title = title.to_lowercase();
    PRIVATE_BROWSING.iter().any(|word| title.contains(word))
}

/// "bank", "banking", "citybank" and "banks", but not "embankment".
fn bank_word(word: &str) -> bool {
    ["bank", "banks", "banking"]
        .iter()
        .any(|end| word.ends_with(end))
        || word.starts_with("bankof")
}

/// The name of the site in an address, with or without "https://".
fn host(address: &str) -> Option<String> {
    let rest = address
        .split_once("://")
        .map_or(address, |(_, rest)| rest)
        .trim();
    let host = rest.split(['/', '?', '#']).next()?;
    let host = host.rsplit('@').next()?.split(':').next()?.to_lowercase();
    (host.contains('.') && !host.contains(char::is_whitespace)).then_some(host)
}

fn money_site(host: &str) -> bool {
    SITES
        .iter()
        .any(|site| host == *site || host.ends_with(&format!(".{site}")))
        || host.split('.').any(|part| part.contains("bank"))
}

/// The names the user added.
pub fn names(system: &dyn System) -> Vec<String> {
    split(&settings::get(system, SETTING).unwrap_or_default())
}

pub fn split(names: &str) -> Vec<String> {
    names
        .split([',', '\n'])
        .map(|name| name.trim().to_lowercase())
        // One letter would hide everything.
        .filter(|name| name.chars().count() > 1)
        .collect()
}

/// Why nothing of this window may be shown or touched, in a few words, or
/// `None` if it is not private. `address` is the page of a browser, if known.
pub fn why(
    app: &str,
    title: &str,
    address: Option<&str>,
    added: &[String],
) -> Option<&'static str> {
    if keeps_passwords(app) {
        return Some("a password manager");
    }
    let named = |text: &str| {
        let text = text.to_lowercase();
        added.iter().any(|name| text.contains(name.as_str()))
    };
    if named(app) || named(title) || address.is_some_and(named) {
        return Some("on your private list");
    }
    if !is_browser(app) {
        let money_app = app
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| bank_word(word) || ["paypal", "bkash", "nagad"].contains(&word));
        return money_app.then_some("a bank or payment app");
    }
    if private_browsing(title) {
        return Some("a private browser window");
    }
    // The address says it best: a page about banks is not a bank.
    let money = match address.and_then(host) {
        Some(host) => money_site(&host),
        None => title
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| bank_word(word) || MONEY_WORDS.contains(&word)),
    };
    money.then_some("a bank or payment page")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(app: &str, title: &str, address: Option<&str>) -> bool {
        why(app, title, address, &[]).is_some()
    }

    #[test]
    fn password_managers_and_banks_are_private() {
        assert!(plain("1Password 8", "All Items", None));
        assert!(plain("Passwords", "", None));
        assert!(plain("KeePassXC", "x", None));
        assert!(plain("BRAC Bank", "Accounts", None));
        assert!(plain(
            "chrome",
            "Welcome",
            Some("https://www.citybank.com.bd/login")
        ));
        assert!(plain("chrome", "Welcome", Some("ibank.example.com")));
        assert!(plain(
            "Safari",
            "Send money",
            Some("https://www.paypal.com/x")
        ));
        assert!(plain(
            "msedge",
            "Vault",
            Some("https://vault.bitwarden.com/#/")
        ));
        assert!(plain("chrome", "Internet Banking - Google Chrome", None));
    }

    #[test]
    fn private_browsing_is_private_only_in_a_browser() {
        assert!(plain("msedge", "Cats - [InPrivate] - Microsoft Edge", None));
        assert!(plain(
            "Google Chrome",
            "Cats - Google Chrome (Incognito)",
            Some("https://cats.example")
        ));
        assert!(!plain("Notes", "How incognito works", None));
    }

    #[test]
    fn usual_windows_are_not_private() {
        assert!(!plain("notepad", "bank.txt - Notepad", None));
        assert!(!plain("chrome", "Embankment - Google Chrome", None));
        assert!(!plain("Code", "wallet.rs", None));
        // A page about banks, on a site that is none.
        assert!(!plain(
            "chrome",
            "World Bank - Wikipedia",
            Some("https://en.wikipedia.org/wiki/World_Bank")
        ));
        // A site cannot be hidden by words after its name.
        assert!(!plain(
            "chrome",
            "x",
            Some("https://example.com/paypal.com")
        ));
        assert!(plain("chrome", "x", Some("https://a@paypal.com/b")));
    }

    #[test]
    fn the_users_own_names_count_everywhere() {
        let added = split("My Diary, , x\nacme.example");
        assert_eq!(added, ["my diary", "acme.example"]);
        assert!(why("Notes", "My diary 2026", None, &added).is_some());
        assert!(why("chrome", "Home", Some("https://acme.example/a"), &added).is_some());
        assert!(why("Notes", "Shopping", None, &added).is_none());
    }
}
