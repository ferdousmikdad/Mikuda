//! The apps Mikuda knows, in groups, and those the user adds by the address
//! of their server. See `safety.md` 12y.

use std::sync::{LazyLock, Mutex};

use serde_json::{Value, json};

use crate::{settings, system::System};

/// How an app is signed in to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    /// Its page in the browser, and nothing to make before.
    Browser,
    /// A key the user makes in the app and pastes once.
    Key,
    /// Google's page, with a Google project.
    Google,
    /// Added by the user: its page in the browser, or a key.
    Own,
}

impl Sign {
    pub fn word(self) -> &'static str {
        match self {
            Self::Browser => "browser",
            Self::Key => "key",
            Self::Google => "google",
            Self::Own => "own",
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct App {
    pub id: &'static str,
    pub title: &'static str,
    pub group: &'static str,
    /// Its official server, when it has one.
    pub server: &'static str,
    pub sign: Sign,
    /// Said before it is connected.
    pub reads: &'static str,
    pub changes: &'static str,
    /// Google's words for what may be read, and what more when changing is on.
    pub(super) scopes: (&'static str, &'static str),
    /// Where a key is made.
    pub help: &'static str,
    /// What the user may call it beside its title, in small letters.
    pub said: &'static [&'static str],
    /// Money: Mikuda only looks, whatever the user switches on.
    pub only_reads: bool,
}

pub const GROUPS: [&str; 10] = [
    "Productivity",
    "Documents",
    "Design",
    "Research",
    "Numbers and ads",
    "Posts and automation",
    "Meetings",
    "Customers",
    "Websites and code",
    "Money",
];

const WAITS: &str = "Prepare changes. Each waits for your yes.";
const ONLY: &str = "Mikuda only looks here. It never pays, refunds or changes anything.";

/// An app that is connected with a click: its own page opens in the browser.
const fn click(
    id: &'static str,
    title: &'static str,
    group: usize,
    server: &'static str,
    reads: &'static str,
    said: &'static [&'static str],
) -> App {
    App {
        id,
        title,
        group: GROUPS[group],
        server,
        sign: Sign::Browser,
        reads,
        changes: WAITS,
        scopes: ("", ""),
        help: "",
        said,
        only_reads: false,
    }
}

pub(super) const fn google(
    id: &'static str,
    title: &'static str,
    group: usize,
    (reads, changes): (&'static str, &'static str),
    scopes: (&'static str, &'static str),
) -> App {
    App {
        sign: Sign::Google,
        changes,
        scopes,
        ..click(id, title, group, "", reads, &[])
    }
}

const fn money(
    id: &'static str,
    title: &'static str,
    server: &'static str,
    reads: &'static str,
) -> App {
    App {
        changes: ONLY,
        only_reads: true,
        ..click(id, title, MONEY, server, reads, &[])
    }
}

const DAILY: usize = 0;
const PAPERS: usize = 1;
const DESIGN: usize = 2;
const MEETINGS: usize = 6;
const CUSTOMERS: usize = 7;
const SITES: usize = 8;
const MONEY: usize = 9;

/// Slack lets in only programs registered there, and one that is not in its
/// Marketplace only in the workspace it was registered in.
pub const SLACK: &str = "slack";

/// Every app of the list, at one place in memory for as long as Mikuda runs:
/// the first ones, then those of `more.tsv`.
pub static APPS: LazyLock<Vec<App>> = LazyLock::new(|| {
    let more = include_str!("more.tsv").lines().filter_map(one_more);
    FIRST.into_iter().chain(more).collect()
});

/// A line of `more.tsv`. The tests read every one.
fn one_more(line: &'static str) -> Option<App> {
    if line.starts_with('#') {
        return None;
    }
    let mut parts = line.split('\t');
    let mut next = || parts.next();
    let (group, title, server, reads, said) = (next()?, next()?, next()?, next()?, next()?);
    let group = GROUPS.iter().position(|one| *one == group)?;
    let id: String = title
        .to_lowercase()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    let id: &'static str = Box::leak(id.into_boxed_str());
    let names: Vec<&str> = said.split(',').filter(|name| !name.is_empty()).collect();
    let app = if group == MONEY {
        money(id, title, server, reads)
    } else {
        click(id, title, group, server, reads, &[])
    };
    Some(App {
        said: Box::leak(names.into_boxed_slice()),
        ..app
    })
}

/// Each address is the app maker's own, from their public papers.
const FIRST: [App; 45] = [
    google(
        "gmail",
        "Gmail",
        DAILY,
        (
            "Read your mail and say what matters.",
            "Write drafts, and send what you say yes to.",
        ),
        (
            "https://www.googleapis.com/auth/gmail.readonly",
            "https://www.googleapis.com/auth/gmail.compose",
        ),
    ),
    google(
        "calendar",
        "Google Calendar",
        DAILY,
        (
            "See what is on your days.",
            "Add entries for you, with a reminder. No guests.",
        ),
        (
            "https://www.googleapis.com/auth/calendar.events.readonly",
            "https://www.googleapis.com/auth/calendar.events",
        ),
    ),
    // WhatsApp needs no sign-in here: it is only told of in the list.
    App {
        changes: "Prepare messages. Each waits for your yes.",
        scopes: (
            "search:read.public search:read.private search:read.mpim search:read.im \
             search:read.files search:read.users channels:history groups:history mpim:history \
             im:history channels:read groups:read mpim:read im:read users:read files:read \
             canvases:read",
            "chat:write",
        ),
        ..click(
            SLACK,
            "Slack",
            DAILY,
            "https://mcp.slack.com/mcp",
            "Find and read messages, in the workspace Mikuda is registered in.",
            &[],
        )
    },
    App {
        changes: "You press Send there yourself.",
        ..click(
            "whatsapp",
            "WhatsApp",
            DAILY,
            "",
            "Open the chat with your words in it. Nothing to connect.",
            &[],
        )
    },
    google(
        "drive",
        "Google Drive",
        PAPERS,
        (
            "Find and read your files.",
            "Write new documents. It never changes or deletes yours.",
        ),
        (
            "https://www.googleapis.com/auth/drive.readonly",
            "https://www.googleapis.com/auth/drive.file",
        ),
    ),
    // Files are found by their names through Drive, so Drive comes with these.
    App {
        said: &[
            "google doc",
            "google document",
            "google documents",
            "গুগল ডক",
        ],
        ..google(
            "docs",
            "Google Docs",
            PAPERS,
            (
                "Read your documents.",
                "Add and change text. Each change waits for your yes.",
            ),
            (
                "https://www.googleapis.com/auth/documents.readonly",
                "https://www.googleapis.com/auth/documents",
            ),
        )
    },
    App {
        said: &["google sheet", "google spreadsheet", "গুগল শিট"],
        ..google(
            "sheets",
            "Google Sheets",
            PAPERS,
            (
                "Read your spreadsheets.",
                "Add rows and change cells. Each change waits for your yes.",
            ),
            (
                "https://www.googleapis.com/auth/spreadsheets.readonly",
                "https://www.googleapis.com/auth/spreadsheets",
            ),
        )
    },
    App {
        said: &["google slide", "google presentation", "গুগল স্লাইড"],
        ..google(
            "slides",
            "Google Slides",
            PAPERS,
            (
                "Read your presentations.",
                "Add slides and change text. Each change waits for your yes.",
            ),
            (
                "https://www.googleapis.com/auth/presentations.readonly",
                "https://www.googleapis.com/auth/presentations",
            ),
        )
    },
    App {
        changes: "Add pages and change them. Comments wait for your yes.",
        ..click(
            "notion",
            "Notion",
            PAPERS,
            "https://mcp.notion.com/mcp",
            "Find and read your pages.",
            &[],
        )
    },
    click(
        "airtable",
        "Airtable",
        PAPERS,
        "https://mcp.airtable.com/mcp",
        "Find and read your tables.",
        &["air table"],
    ),
    click(
        "coda",
        "Coda",
        PAPERS,
        "https://coda.io/apis/mcp",
        "Find and read your documents.",
        &[],
    ),
    click(
        "craft",
        "Craft",
        PAPERS,
        "https://mcp.craft.do/my/mcp",
        "Find and read your documents.",
        &[],
    ),
    click(
        "dropbox",
        "Dropbox",
        PAPERS,
        "https://mcp.dropbox.com/mcp",
        "Find and read your files.",
        &["drop box"],
    ),
    click(
        "gitbook",
        "GitBook",
        PAPERS,
        "https://mcp.gitbook.com/mcp",
        "Find and read your documents.",
        &["git book"],
    ),
    App {
        changes: "Prepare issues and comments. Each waits for your yes.",
        ..click(
            "linear",
            "Linear",
            DAILY,
            "https://mcp.linear.app/mcp",
            "Find and read issues and projects.",
            &[],
        )
    },
    click(
        "atlassian",
        "Jira and Confluence",
        DAILY,
        "https://mcp.atlassian.com/v1/mcp",
        "Find and read issues and pages.",
        &["jira", "confluence", "atlassian"],
    ),
    click(
        "clickup",
        "ClickUp",
        DAILY,
        "https://mcp.clickup.com/mcp",
        "Find and read your tasks.",
        &["click up"],
    ),
    click(
        "monday",
        "monday.com",
        DAILY,
        "https://mcp.monday.com/mcp",
        "Find and read your boards.",
        &["monday com", "monday app"],
    ),
    click(
        "ticktick",
        "TickTick",
        DAILY,
        "https://mcp.ticktick.com",
        "Find and read your tasks.",
        &["tick tick"],
    ),
    click(
        "todoist",
        "Todoist",
        DAILY,
        "https://ai.todoist.net/mcp",
        "Find and read your tasks.",
        &["to doist"],
    ),
    click(
        "canva",
        "Canva",
        DESIGN,
        "https://mcp.canva.com/mcp",
        "Find and look at your designs.",
        &["canvas app"],
    ),
    click(
        "figma",
        "Figma",
        DESIGN,
        "https://mcp.figma.com/mcp",
        "Read the designs you name.",
        &[],
    ),
    click(
        "gamma",
        "Gamma",
        DESIGN,
        "https://mcp.gamma.app/mcp",
        "Find your slides and pages.",
        &[],
    ),
    click(
        "higgsfield",
        "Higgsfield",
        DESIGN,
        "https://mcp.higgsfield.ai/mcp",
        "Look at your pictures and videos.",
        &["higgs field"],
    ),
    click(
        "miro",
        "Miro",
        DESIGN,
        "https://mcp.miro.com",
        "Find and read your boards.",
        &[],
    ),
    click(
        "mobbin",
        "Mobbin",
        DESIGN,
        "https://api.mobbin.com/mcp",
        "Find screens of real apps for ideas.",
        &[],
    ),
    click(
        "cloudinary",
        "Cloudinary",
        DESIGN,
        "https://asset-management.mcp.cloudinary.com/mcp",
        "Find your pictures and videos.",
        &[],
    ),
    click(
        "calendly",
        "Calendly",
        MEETINGS,
        "https://mcp.calendly.com",
        "See who booked a time with you.",
        &[],
    ),
    click(
        "fireflies",
        "Fireflies",
        MEETINGS,
        "https://api.fireflies.ai/mcp",
        "Find and read notes of your meetings.",
        &["fire flies"],
    ),
    click(
        "granola",
        "Granola",
        MEETINGS,
        "https://mcp.granola.ai/mcp",
        "Find and read notes of your meetings.",
        &[],
    ),
    click(
        "attio",
        "Attio",
        CUSTOMERS,
        "https://mcp.attio.com/mcp",
        "Find people, companies and deals.",
        &[],
    ),
    click(
        "close",
        "Close",
        CUSTOMERS,
        "https://mcp.close.com/mcp",
        "Find people, companies and deals.",
        &["close crm"],
    ),
    click(
        "intercom",
        "Intercom",
        CUSTOMERS,
        "https://mcp.intercom.com/mcp",
        "Read what customers ask you.",
        &["inter com"],
    ),
    click(
        "klaviyo",
        "Klaviyo",
        CUSTOMERS,
        "https://mcp.klaviyo.com/mcp",
        "See how your campaigns do.",
        &[],
    ),
    click(
        "framer",
        "Framer",
        SITES,
        "https://mcp.framer.com/mcp",
        "Read your websites.",
        &[],
    ),
    App {
        sign: Sign::Key,
        changes: "Prepare issues and comments. Each waits for your yes.",
        help: "https://github.com/settings/personal-access-tokens/new",
        ..click(
            "github",
            "GitHub",
            SITES,
            "https://api.githubcopilot.com/mcp/",
            "Find and read issues, pull requests and code.",
            &["git hub"],
        )
    },
    click(
        "sentry",
        "Sentry",
        SITES,
        "https://mcp.sentry.dev/mcp",
        "Find and read errors of your programs.",
        &[],
    ),
    click(
        "supabase",
        "Supabase",
        SITES,
        "https://mcp.supabase.com/mcp",
        "Look at your projects and tables.",
        &["supa base"],
    ),
    click(
        "vercel",
        "Vercel",
        SITES,
        "https://mcp.vercel.com",
        "Look at your projects and what is online.",
        &[],
    ),
    click(
        "webflow",
        "Webflow",
        SITES,
        "https://mcp.webflow.com/mcp",
        "Read your websites.",
        &["web flow"],
    ),
    click(
        "wix",
        "Wix",
        SITES,
        "https://mcp.wix.com/mcp",
        "Read your websites.",
        &[],
    ),
    click(
        "wordpress",
        "WordPress.com",
        SITES,
        "https://public-api.wordpress.com/wpcom/v2/mcp/v1",
        "Read your websites.",
        &["wordpress", "word press"],
    ),
    money(
        "paypal",
        "PayPal",
        "https://mcp.paypal.com/mcp",
        "See invoices and what came in.",
    ),
    money(
        "stripe",
        "Stripe",
        "https://mcp.stripe.com",
        "See customers, invoices and what came in.",
    ),
    // For apps with no door of their own. The user picks each action there.
    App {
        sign: Sign::Key,
        changes: "Prepare what you ask in those apps. Each waits for your yes.",
        help: "https://mcp.zapier.com",
        ..click(
            "zapier",
            "Zapier, for other apps",
            DAILY,
            "https://mcp.zapier.com/api/v1/connect",
            "Look things up in the apps you picked at Zapier. What is asked and found goes \
             through Zapier.",
            &["zapier"],
        )
    },
];

pub fn is_google(id: &str) -> bool {
    APPS.iter()
        .any(|app| app.id == id && app.sign == Sign::Google)
}

/// Those that need nothing: shown, and never connected.
pub fn needs_nothing(app: &App) -> bool {
    app.server.is_empty() && app.sign != Sign::Google
}

/// Apps the user added, as text in the settings.
const OWN: &str = "apps_own";
const MOST: usize = 12;

/// The same words again and again are kept once for as long as Mikuda runs,
/// so an app can be handed round like those of the list.
static KEPT: Mutex<Vec<&'static App>> = Mutex::new(Vec::new());

fn kept(id: &str, title: &str, server: &str) -> &'static App {
    let mut all = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let same = |one: &&&App| one.id == id && one.title == title && one.server == server;
    if let Some(one) = all.iter().find(same) {
        return one;
    }
    let long = |text: &str| -> &'static str { Box::leak(text.to_owned().into_boxed_str()) };
    let one: &'static App = Box::leak(Box::new(App {
        sign: Sign::Own,
        group: "",
        ..click(
            long(id),
            long(title),
            DAILY,
            long(server),
            "Look things up there when you ask.",
            &[],
        )
    }));
    all.push(one);
    one
}

pub fn own(system: &dyn System) -> Vec<&'static App> {
    let all = settings::get(system, OWN)
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .unwrap_or_default();
    all.as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| {
            let (id, title) = (one["id"].as_str()?, one["title"].as_str()?);
            let server = address(one["server"].as_str()?).ok()?;
            id.starts_with("own-").then(|| kept(id, title, &server))
        })
        .take(MOST)
        .collect()
}

fn keep_own(system: &dyn System, all: &[&App]) -> Result<(), String> {
    let list: Vec<Value> = all
        .iter()
        .map(|one| json!({"id": one.id, "title": one.title, "server": one.server}))
        .collect();
    let text = (!list.is_empty()).then(|| Value::from(list).to_string());
    settings::set(system, &[(OWN, text)])
}

/// The address of a server on the internet, whole and safe.
fn address(text: &str) -> Result<String, String> {
    let text = text.trim();
    let Some(rest) = text.strip_prefix("https://") else {
        return Err("The address must begin with https://".into());
    };
    if rest.contains(['?', '#', '@']) {
        return Err(
            "Leave out what comes after ? in the address. A key goes into its own box.".into(),
        );
    }
    let name = rest.split('/').next().unwrap_or_default();
    let host = name.split(':').next().unwrap_or_default().to_lowercase();
    let end = host.rsplit('.').next().unwrap_or_default();
    let fine = text.len() < 300
        && text.chars().all(|c| c.is_ascii_graphic())
        && host.contains('.')
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
        // A number is no name: 192.168.0.1 is a machine in this house.
        && end.len() > 1
        && end.starts_with(|c: char| c.is_ascii_alphabetic())
        && !matches!(end, "local" | "localhost" | "internal" | "lan" | "home");
    if fine {
        Ok(text.to_owned())
    } else {
        Err("That is not the address of a server on the internet.".into())
    }
}

/// Add an app by its address. Nothing is asked there yet.
pub fn add_own(system: &dyn System, title: &str, server: &str) -> Result<&'static App, String> {
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let good = |c: char| c.is_alphanumeric() || matches!(c, ' ' | '-' | '.') || !c.is_ascii();
    if !(2..=30).contains(&title.chars().count()) || !title.chars().all(good) {
        return Err("Give it a short name, with letters and numbers only.".into());
    }
    let server = address(server)?;
    let mut all = own(system);
    let small = title.to_lowercase();
    let taken = |app: &App| app.title.to_lowercase() == small || app.id == small;
    if APPS.iter().any(taken) || all.iter().any(|app| taken(app)) {
        return Err("There is an app of that name already.".into());
    }
    if all.len() >= MOST {
        return Err("That is the most apps of your own. Remove one first.".into());
    }
    let number = (1..)
        .find(|number| !all.iter().any(|app| app.id == format!("own-{number}")))
        .unwrap_or(1);
    let app = kept(&format!("own-{number}"), &title, &server);
    all.push(app);
    keep_own(system, &all)?;
    Ok(app)
}

pub fn drop_own(system: &dyn System, id: &str) -> Result<(), String> {
    let mut all = own(system);
    all.retain(|app| app.id != id);
    keep_own(system, &all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;

    #[test]
    fn every_line_of_more_apps_is_read() {
        let lines = include_str!("more.tsv").lines();
        let lines = lines.filter(|line| !line.starts_with('#')).count();
        assert!(lines > 100);
        assert_eq!(APPS.len(), FIRST.len() + lines);
        for app in APPS.iter() {
            let small = app.title.to_lowercase();
            let same = |one: &&App| one.title.to_lowercase() == small;
            assert_eq!(APPS.iter().filter(same).count(), 1, "{small}");
            let server = |one: &&App| !app.server.is_empty() && one.server == app.server;
            assert!(APPS.iter().filter(server).count() < 2, "{small}");
        }
    }

    #[test]
    fn each_app_is_there_once_in_a_known_group_and_over_https() {
        for (at, app) in APPS.iter().enumerate() {
            assert!(APPS[..at].iter().all(|other| other.id != app.id));
            assert!(GROUPS.contains(&app.group), "{}", app.id);
            assert!(!app.id.starts_with("own-"));
            if !app.server.is_empty() {
                assert_eq!(address(app.server).unwrap(), app.server);
            }
            let google = app.scopes.0.ends_with("readonly");
            assert_eq!(app.sign == Sign::Google, google);
            assert_eq!(app.only_reads, app.group == "Money", "{}", app.id);
            // Every word of it is there in Bangla too.
            for words in [app.reads, app.changes, app.group] {
                assert!(crate::tongue::bangla(words).is_some(), "{words}");
            }
        }
    }

    #[test]
    fn an_own_app_needs_a_real_address_and_a_name_of_its_own() {
        let dir = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(dir.path().to_owned());
        for bad in [
            "http://shop.example/mcp",
            "https://192.168.0.4/mcp",
            "https://localhost/mcp",
            "https://printer.local/mcp",
            "https://me@shop.example/mcp",
            "https://shop.example/mcp?key=1234",
            "https://shop example/mcp",
            "file:///etc/passwd",
        ] {
            assert!(add_own(&desk, "Shop", bad).is_err(), "{bad}");
        }
        let good = "https://mcp.shop.example/mcp";
        for bad in ["", "x", "Notion", "gmail", "<b>shop</b>", "a\"b"] {
            assert!(add_own(&desk, bad, good).is_err(), "{bad}");
        }
        let app = add_own(&desk, " My  shop ", good).unwrap();
        assert_eq!((app.id, app.title, app.server), ("own-1", "My shop", good));
        assert!(add_own(&desk, "my shop", good).is_err());
        assert_eq!(add_own(&desk, "Farm", good).unwrap().id, "own-2");
        drop_own(&desk, "own-1").unwrap();
        assert_eq!(
            own(&desk).iter().map(|a| a.id).collect::<Vec<_>>(),
            ["own-2"]
        );
        assert_eq!(add_own(&desk, "My shop", good).unwrap().id, "own-1");
    }
}
