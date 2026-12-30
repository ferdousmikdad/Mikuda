//! What a request asks of the connected apps, in English and Bangla. It only
//! says what was asked: whether an app is connected, who is meant and what
//! may be done is decided after this.

use super::list::App;
use crate::{
    instant::bangla,
    life::when::{self, Words, is},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Mail,
    WhatsApp,
    /// Not said.
    Any,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// Sort the new mail.
    Check,
    /// The last mail from somebody.
    From(String),
    /// Answer their last mail. With no words a brain writes them.
    Reply {
        who: String,
        words: Option<String>,
        draft: bool,
    },
    Send {
        who: String,
        by: By,
        /// Exactly these words.
        words: Option<String>,
        /// What it should be about, for a brain to write.
        about: Option<String>,
        file: Option<String>,
        draft: bool,
    },
    Days {
        from: i64,
        to: i64,
    },
    Event {
        what: String,
        day: Option<i64>,
        at: Option<u32>,
    },
    Find {
        what: String,
    },
    /// Read a document and answer about it.
    Read {
        what: String,
    },
    /// A new Google document.
    Write {
        about: String,
    },
    NoAnswer,
    /// Something in a work app, like Notion or Linear.
    Work {
        app: &'static str,
    },
}

/// Other ways to write to people, which are done on the screen as before.
const ELSEWHERE: [&str; 13] = [
    "messenger",
    "telegram",
    "slack",
    "discord",
    "facebook",
    "instagram",
    "sms",
    "imessage",
    "linkedin",
    "signal",
    "teams",
    "viber",
    "outlook",
];

pub fn understand(request: &str, today: i64) -> Option<Ask> {
    let mut words = Words::new(request);
    while words
        .plain
        .first()
        .is_some_and(|word| matches!(word.as_str(), "mikuda" | "please" | "hey" | "ok" | "and"))
    {
        words.said.remove(0);
        words.plain.remove(0);
    }
    if words.plain.is_empty() {
        return None;
    }
    if words
        .plain
        .iter()
        .any(|word| ELSEWHERE.contains(&word.as_str()))
    {
        return None;
    }
    if bangla::is_bangla(request) {
        return bengali(&words, today);
    }
    english(&words, today)
}

fn at(plain: &[&str], phrase: &[&str]) -> Option<usize> {
    plain.windows(phrase.len()).position(|part| part == phrase)
}

/// The words without a day and a time in them, and both. The longest that
/// can be read wins: "tomorrow at 10" and not only "tomorrow".
fn take_when(
    words: &Words,
    from: usize,
    to: usize,
    today: i64,
) -> (String, Option<i64>, Option<u32>) {
    let plain = words.as_strs();
    for long in (1..=(to - from).min(9)).rev() {
        for start in (from..=to - long).rev() {
            if let Some((day, at)) = when::day_and_time(&plain[start..start + long], today) {
                let what = [words.text(from, start), words.text(start + long, to)];
                let what = what.join(" ").trim().to_owned();
                return (what, day, at);
            }
        }
    }
    (words.text(from, to), None, None)
}

fn is_name(words: &[&str]) -> bool {
    const NOT: [&str; 26] = [
        "me",
        "it",
        "this",
        "that",
        "them",
        "him",
        "her",
        "us",
        "you",
        "myself",
        "everyone",
        "everybody",
        "all",
        "the",
        "a",
        "an",
        "my",
        "trash",
        "bin",
        "front",
        "back",
        "sleep",
        "screen",
        "clipboard",
        "desktop",
        "mikuda",
    ];
    (1..=4).contains(&words.len()) && !words.iter().any(|word| NOT.contains(word))
}

fn english(words: &Words, today: i64) -> Option<Ask> {
    let plain = words.as_strs();
    let all = plain.len();
    let bare: Vec<String> = plain
        .iter()
        .map(|word| word.replace(['\'', '’'], ""))
        .collect();
    let whole = bare.join(" ");
    let whole = whole
        .strip_prefix("can you ")
        .or_else(|| whole.strip_prefix("could you "))
        .unwrap_or(&whole)
        .to_owned();
    if matches!(
        whole.as_str(),
        "check my mail"
            | "check my mails"
            | "check my email"
            | "check my emails"
            | "check mail"
            | "check email"
            | "sort my mail"
            | "sort my mails"
            | "sort my email"
            | "sort my emails"
            | "read my mail"
            | "read my mails"
            | "read my email"
            | "read my emails"
            | "any new mail"
            | "any new mails"
            | "any new email"
            | "any new emails"
            | "do i have new mail"
            | "do i have any new mail"
            | "do i have new mails"
            | "do i have new emails"
            | "do i have any new emails"
            | "what is in my mail"
            | "whats in my mail"
            | "whats new in my mail"
            | "what is new in my mail"
            | "check my inbox"
            | "sort my inbox"
            | "which mails need an answer"
            | "which emails need an answer"
            | "check my gmail"
            | "what mails came today"
            | "what emails came today"
            | "what mail came today"
    ) {
        return Some(Ask::Check);
    }
    if matches!(
        whole.as_str(),
        "who did not answer me"
            | "who didnt answer me"
            | "who has not answered me"
            | "who hasnt answered me"
            | "who did not reply"
            | "who didnt reply"
            | "who hasnt replied"
            | "who has not replied"
            | "who did not answer"
            | "who hasnt answered"
            | "any follow ups"
            | "any follow-ups"
            | "show my follow ups"
            | "show my follow-ups"
            | "what should i follow up"
            | "what did i promise"
            | "check my follow ups"
            | "check my follow-ups"
    ) {
        return Some(Ask::NoAnswer);
    }
    // Somebody's last mail.
    let mail = |word: &str| matches!(word, "mail" | "email" | "e-mail" | "mails" | "emails");
    match plain.as_slice() {
        ["what", "did", who @ .., "write" | "mail" | "email"]
        | ["what", "did", who @ .., "write" | "mail" | "email", "me"]
            if is_name(who) =>
        {
            return Some(Ask::From(words.text(2, 2 + who.len())));
        }
        ["read", "the", "last", kind, "from", who @ ..] if mail(kind) && is_name(who) => {
            return Some(Ask::From(words.text(5, all)));
        }
        ["read", "the", kind, "from", who @ ..] if mail(kind) && is_name(who) => {
            return Some(Ask::From(words.text(4, all)));
        }
        _ => {}
    }
    if let Some(ask) = calendar(words, &plain, &bare, today) {
        return Some(ask);
    }
    if let Some(ask) = drive(words, &plain) {
        return Some(ask);
    }
    if let Some(ask) = work(&plain) {
        return Some(ask);
    }
    send(words, &plain).or_else(|| question(&plain))
}

/// Anything else that asks about the user's mail, calendar or files, in
/// their own words. What changes or sends something, and what is about the
/// page in the browser, is not for here.
fn question(plain: &[&str]) -> Option<Ask> {
    let any = |list: &[&str]| plain.iter().any(|word| list.contains(word));
    let pair = |list: &[[&str; 2]]| {
        plain
            .windows(2)
            .any(|two| list.iter().any(|one| two == one))
    };
    if any(&[
        "tab",
        "tabs",
        "browser",
        "chrome",
        "safari",
        "window",
        "screen",
        "page",
        "website",
        "remind",
        "every",
        "password",
        "address",
        "settings",
        "delete",
        "remove",
        "archive",
        "unsubscribe",
        "cancel",
        "add",
        "put",
        "connect",
        "disconnect",
    ]) {
        return None;
    }
    let mut start = plain;
    while let Some((first, rest)) = start.split_first() {
        if !matches!(
            *first,
            "can"
                | "could"
                | "would"
                | "will"
                | "you"
                | "i"
                | "want"
                | "need"
                | "to"
                | "please"
                | "now"
                | "just"
                | "so"
                | "mikuda"
        ) {
            break;
        }
        start = rest;
    }
    let does = |word: &str| {
        matches!(
            word,
            "send"
                | "write"
                | "reply"
                | "answer"
                | "draft"
                | "compose"
                | "forward"
                | "open"
                | "go"
                | "close"
                | "email"
                | "mail"
                | "switch"
                | "click"
                | "type"
                | "start"
                | "make"
                | "create"
                | "move"
                | "book"
                | "join"
                | "use"
                | "stop"
        )
    };
    let then = plain
        .windows(2)
        .any(|two| matches!(two[0], "and" | "then") && does(two[1]));
    if start.first().is_none_or(|word| does(word)) || then {
        return None;
    }
    // "How do I write an email" is about writing, not about the mails.
    if matches!(
        start,
        ["how", "to", ..] | ["how", "do" | "can" | "should", "i", ..]
    ) {
        return None;
    }
    if plain
        .windows(3)
        .any(|part| matches!(part, ["am", "i", "free" | "busy"]))
    {
        return Some(Ask::Work { app: "calendar" });
    }
    let looks = any(&[
        "look",
        "check",
        "read",
        "see",
        "show",
        "sort",
        "any",
        "new",
        "which",
        "what",
        "whats",
        "what's",
        "who",
        "did",
        "do",
        "does",
        "is",
        "are",
        "has",
        "have",
        "find",
        "search",
        "summarize",
        "summarise",
        "tell",
        "unread",
        "important",
        "skip",
        "how",
        "when",
        "get",
        "give",
        "go",
    ]);
    let mine = any(&["my", "mine", "i", "me", "our"]);
    if !looks {
        return None;
    }
    // Speech writes Gmail in many ways.
    let gmail = any(&[
        "gmail", "gmails", "gemail", "g-mail", "jmail", "gmail's", "inbox",
    ]) || pair(&[["g", "mail"], ["g", "mails"], ["gee", "mail"]]);
    let mail = any(&["mail", "mails", "email", "emails", "e-mail", "e-mails"]);
    // "Find the email about the invoice", but not "find the email of a shop".
    let the_mail = matches!(
        start.first(),
        Some(&("find" | "search" | "read" | "check" | "show"))
    ) && pair(&[
        ["the", "mail"],
        ["the", "mails"],
        ["the", "email"],
        ["the", "emails"],
    ]) && !any(&["of", "for"]);
    if gmail || mail && (mine || the_mail || any(&["new", "unread", "from"])) {
        // About one mail or person, or a time: that is looked for. Else the
        // new ones are sorted.
        let one = any(&[
            "from",
            "about",
            "find",
            "search",
            "did",
            "say",
            "says",
            "said",
            "with",
            "yesterday",
            "week",
            "month",
            "last",
            "attachment",
            "invoice",
            "how",
            "when",
            "who",
        ]);
        return Some(if one {
            Ask::Work { app: "gmail" }
        } else {
            Ask::Check
        });
    }
    if any(&["calendar"]) || mine && any(&["meeting", "meetings", "appointment", "appointments"]) {
        return Some(Ask::Work { app: "calendar" });
    }
    let disk = pair(&[
        ["hard", "drive"],
        ["usb", "drive"],
        ["pen", "drive"],
        ["c", "drive"],
    ]);
    if !disk && pair(&[["my", "drive"], ["google", "drive"]]) {
        return Some(Ask::Work { app: "drive" });
    }
    None
}

fn calendar(words: &Words, plain: &[&str], bare: &[String], today: i64) -> Option<Ask> {
    let place = plain.iter().position(|word| *word == "calendar")?;
    let all = plain.len();
    let looks = matches!(
        bare.iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .as_slice(),
        [
            "whats" | "what" | "show" | "check" | "read" | "tell" | "anything" | "is",
            ..
        ]
    );
    if looks {
        let rest = &plain[place + 1..];
        let rest = rest.strip_prefix(&["for"]).unwrap_or(rest);
        return match rest {
            [] => Some(Ask::Days {
                from: today,
                to: today,
            }),
            ["this", "week"] | ["the", "week"] => Some(Ask::Days {
                from: today,
                to: today + 6,
            }),
            day => when::day(day, today).map(|day| Ask::Days { from: day, to: day }),
        };
    }
    if !matches!(
        plain[0],
        "add" | "put" | "write" | "set" | "make" | "create" | "save"
    ) {
        return None;
    }
    // "Add to my calendar: lunch tomorrow at 1", "put lunch in my calendar".
    let mut from = place;
    while from > 1
        && matches!(
            plain[from - 1],
            "my" | "the" | "to" | "on" | "in" | "into" | "google"
        )
    {
        from -= 1;
    }
    let mut left = Words {
        said: Vec::new(),
        plain: Vec::new(),
    };
    for at in (1..from).chain(place + 1..all) {
        left.said.push(words.said[at].clone());
        left.plain.push(words.plain[at].clone());
    }
    let count = left.plain.len();
    let (what, day, at) = take_when(&left, 0, count, today);
    let what = what
        .trim_start_matches("a ")
        .trim_start_matches("an ")
        .to_owned();
    (!what.is_empty()).then_some(Ask::Event { what, day, at })
}

fn drive(words: &Words, plain: &[&str]) -> Option<Ask> {
    let all = plain.len();
    let place = plain.iter().position(|word| *word == "drive");
    if let Some(place) = place {
        let mut from = place;
        while from > 1
            && matches!(
                plain[from - 1],
                "my" | "the" | "in" | "on" | "from" | "google"
            )
        {
            from -= 1;
        }
        let first = plain[0];
        let skip = |start: usize| {
            let mut start = start;
            while start < from && matches!(plain[start], "me" | "my" | "the" | "a" | "for" | "file")
            {
                start += 1;
            }
            start
        };
        if first == "search" && plain.get(place + 1) == Some(&"for") && place + 2 < all {
            return Some(Ask::Find {
                what: words.text(place + 2, all),
            });
        }
        let start = skip(1);
        if place + 1 == all && start < from {
            return match first {
                "find" | "search" | "look" | "show" | "get" => Some(Ask::Find {
                    what: words.text(start, from),
                }),
                "read" | "summarize" | "summarise" => Some(Ask::Read {
                    what: words.text(start, from),
                }),
                _ => None,
            };
        }
        return None;
    }
    let start = [
        &["write", "a", "google", "doc", "about"][..],
        &["make", "a", "google", "doc", "about"],
        &["create", "a", "google", "doc", "about"],
        &["write", "a", "google", "document", "about"],
        &["make", "a", "google", "document", "about"],
    ]
    .iter()
    .find(|start| plain.starts_with(start))?
    .len();
    (start < all).then(|| Ask::Write {
        about: words.text(start, all),
    })
}

fn work(plain: &[&str]) -> Option<Ask> {
    // Opening the app or the page stays what it was.
    let asks = [
        "find",
        "search",
        "what",
        "whats",
        "what's",
        "which",
        "add",
        "create",
        "make",
        "write",
        "list",
        "read",
        "summarize",
        "summarise",
        "get",
        "look",
        "put",
        "save",
        "comment",
        "update",
        "any",
        "how",
        "check",
        "who",
        "when",
        "show",
        "is",
        "are",
        "tell",
    ];
    if !asks.contains(&plain[0]) {
        return None;
    }
    let app = |word: &str| match word {
        "notion" => Some("notion"),
        "linear" => Some("linear"),
        "github" => Some("github"),
        "zapier" => Some("zapier"),
        _ => None,
    };
    plain
        .iter()
        .enumerate()
        .find_map(|(at, word)| {
            // "Linear" is also a usual word: only "in Linear" and the like.
            let before = at.checked_sub(1).map(|at| plain[at]);
            let named = *word != "linear" || before.is_some_and(|word| BEFORE.contains(&word));
            app(word).filter(|_| named)
        })
        .map(|app| Ask::Work { app })
}

/// Words before the name of an app: "in Canva", "my Todoist".
const BEFORE: [&str; 9] = [
    "in", "on", "to", "from", "my", "into", "with", "inside", "at",
];

/// Names of apps that are usual words too. "To make", "my kit" and "on
/// instantly" are not the app: only "in Make", "from Square".
const USUAL: [&str; 25] = [
    "close",
    "make",
    "buffer",
    "extend",
    "square",
    "mercury",
    "ramp",
    "era",
    "massive",
    "guru",
    "mem",
    "kit",
    "bird",
    "folk",
    "fellow",
    "instantly",
    "resend",
    "hex",
    "neon",
    "railway",
    "opus",
    "roam",
    "clarify",
    "mural",
    "runway",
];

/// The connected app a request names: "find the spring plan in ClickUp". Only
/// those that are connected: else these are usual words.
pub fn in_an_app(request: &str, connected: &[&'static App]) -> Option<Ask> {
    let words = Words::new(request);
    let plain = words.as_strs();
    // To open it, or a site of that name, stays what it was.
    let opens = |word: &&str| matches!(*word, "open" | "close" | "start" | "go" | "quit");
    let first = plain.iter().find(|word| {
        !matches!(
            **word,
            "mikuda" | "please" | "hey" | "can" | "could" | "you"
        )
    });
    if plain.len() < 3 || first.is_none_or(opens) {
        return None;
    }
    let bengali = bangla::is_bangla(request);
    let named = |app: &App| {
        let title = app.title.to_lowercase();
        let mut names: Vec<Vec<&str>> = vec![title.split(' ').collect()];
        names.extend(app.said.iter().map(|name| name.split(' ').collect()));
        names.iter().any(|name| {
            (0..plain.len()).any(|at| {
                let last = name.len() - 1;
                let here = plain.get(at..=at + last).is_some_and(|part| {
                    // "Linear-এ" is one word there.
                    let end = if bengali {
                        part[last].starts_with(name[last])
                    } else {
                        part[last] == name[last]
                    };
                    end && part[..last] == name[..last]
                });
                let before = at.checked_sub(1).map(|at| plain[at]);
                // In Bangla the small word comes after: "ক্যানভাতে".
                let usual = name.len() == 1 && USUAL.contains(&name[0]);
                let fits = |word: &str| {
                    if usual {
                        matches!(word, "in" | "from" | "inside")
                    } else {
                        BEFORE.contains(&word)
                    }
                };
                here && (bengali || before.is_some_and(fits))
            })
        })
    };
    let app = connected.iter().find(|app| named(app)).map(|app| app.id);
    let app = app.or_else(|| {
        let app = a_named_file(&plain)?;
        connected.iter().any(|one| one.id == app).then_some(app)
    })?;
    Some(Ask::Work { app })
}

/// "Add milk, 60 to my shopping sheet": which of Google's three it is for.
/// Only a file with a name, not "this sheet" or "a new deck": those are on
/// the screen.
fn a_named_file(plain: &[&str]) -> Option<&'static str> {
    const VERBS: [&str; 18] = [
        "add",
        "put",
        "read",
        "what",
        "whats",
        "what's",
        "which",
        "how",
        "find",
        "check",
        "show",
        "summarize",
        "summarise",
        "change",
        "update",
        "set",
        "tell",
        "replace",
    ];
    // Of another program, or a job for later.
    const NOT: [&str; 14] = [
        "excel",
        "numbers",
        "word",
        "powerpoint",
        "keynote",
        "pdf",
        "drive",
        "folder",
        "screen",
        "every",
        "remind",
        "calendar",
        "front",
        "open",
    ];
    if !VERBS.contains(plain.first()?) || plain.iter().any(|word| NOT.contains(word)) {
        return None;
    }
    plain.iter().enumerate().skip(2).find_map(|(at, word)| {
        let app = match *word {
            "doc" | "docs" => "docs",
            "sheet" | "spreadsheet" => "sheets",
            "slides" | "presentation" | "deck" => "slides",
            _ => return None,
        };
        const SMALL: [&str; 14] = [
            "this", "that", "these", "those", "a", "an", "new", "the", "my", "our", "same",
            "current", "to", "in",
        ];
        let named = !SMALL.contains(&plain[at - 1]);
        let whose = plain[at.saturating_sub(6)..at - 1]
            .iter()
            .any(|word| matches!(*word, "my" | "the" | "our"));
        (named && whose).then_some(app)
    })
}

/// Which way was said, and where the words for it are.
fn channel(plain: &[&str]) -> Option<(By, usize, usize)> {
    const WAYS: [(&[&str], By); 14] = [
        (&["by", "mail"], By::Mail),
        (&["by", "email"], By::Mail),
        (&["by", "gmail"], By::Mail),
        (&["via", "email"], By::Mail),
        (&["via", "mail"], By::Mail),
        (&["in", "an", "email"], By::Mail),
        (&["in", "a", "mail"], By::Mail),
        (&["with", "gmail"], By::Mail),
        (&["on", "whatsapp"], By::WhatsApp),
        (&["by", "whatsapp"], By::WhatsApp),
        (&["via", "whatsapp"], By::WhatsApp),
        (&["in", "whatsapp"], By::WhatsApp),
        (&["through", "whatsapp"], By::WhatsApp),
        (&["with", "whatsapp"], By::WhatsApp),
    ];
    WAYS.iter()
        .filter_map(|(way, by)| Some((*by, at(plain, way)?, way.len())))
        .min_by_key(|(_, at, _)| *at)
}

fn send(words: &Words, plain: &[&str]) -> Option<Ask> {
    // The exact words come after the first of these.
    let mut cut = None;
    for (at, word) in plain.iter().enumerate().skip(1) {
        let two = plain.get(at + 1).copied().unwrap_or_default();
        let long = match (*word, two) {
            ("saying" | "that", "that") | ("that", "says") | ("and", "say") => 2,
            ("saying", _) | ("that", _) => 1,
            _ if words.said[at].ends_with(':') => 1,
            _ => continue,
        };
        // With a colon the word itself still belongs to the first part.
        let end = if words.said[at].ends_with(':') {
            at + 1
        } else {
            at
        };
        cut = Some((end, at + long));
        break;
    }
    let (end, begin) = cut.unwrap_or((plain.len(), plain.len()));
    let text = (begin < plain.len()).then(|| words.text(begin, plain.len()));
    if cut.is_some() && text.is_none() {
        return None;
    }
    // Take the way out of the first part.
    let mut head = Words {
        said: words.said[..end].to_vec(),
        plain: words.plain[..end].to_vec(),
    };
    let mut by = By::Any;
    if let Some((way, from, long)) = channel(&head.as_strs()) {
        by = way;
        head.said.drain(from..from + long);
        head.plain.drain(from..from + long);
    }
    let mut about = None;
    if let Some(place) = head.plain.iter().position(|word| word == "about") {
        if place + 1 < head.plain.len() {
            about = Some(head.text(place + 1, head.plain.len()));
        }
        head.said.truncate(place);
        head.plain.truncate(place);
    }
    let first = head.as_strs();
    let done = |who: String, by, file, draft| {
        Some(Ask::Send {
            who,
            by,
            words: text.clone(),
            about: about.clone(),
            file,
            draft,
        })
    };
    let kind = |word: &str| match word {
        "mail" | "email" | "e-mail" => Some(By::Mail),
        "message" | "note" => Some(By::Any),
        "whatsapp" => Some(By::WhatsApp),
        _ => None,
    };
    let both = |one: By| if one == By::Any { by } else { one };
    match first.as_slice() {
        // An answer to their last mail.
        [verb @ ("reply" | "answer" | "draft"), rest @ ..] => {
            let draft = *verb == "draft";
            let rest = match rest {
                ["a" | "an", "reply" | "answer", "to" | "for", rest @ ..] => rest,
                ["a", "mail" | "email", "to" | "for", who @ ..]
                | ["an", "email", "to" | "for", who @ ..]
                    if draft && is_name(who) =>
                {
                    let from = first.len() - who.len();
                    return done(head.text(from, first.len()), By::Mail, None, true);
                }
                ["to", rest @ ..] if *verb == "reply" => rest,
                rest if *verb == "answer" => rest,
                _ => return None,
            };
            let rest = match rest {
                [rest @ .., "mail" | "email"] => rest,
                rest => rest,
            };
            let from = first.len()
                - rest.len()
                - usize::from(matches!(first.last(), Some(&("mail" | "email"))));
            let who = head.text(from, from + rest.len());
            let owned = who.strip_suffix("'s").or_else(|| who.strip_suffix("’s"));
            // "Answer the phone" is about something else.
            if *verb == "answer" && owned.is_none() {
                return None;
            }
            let who = owned.unwrap_or(&who).to_owned();
            is_name(rest).then_some(Ask::Reply {
                who,
                words: text,
                draft,
            })
        }
        [
            "send" | "write",
            "a" | "an" | "the",
            "whatsapp",
            "message",
            "to",
            who @ ..,
        ] if is_name(who) => done(head.text(5, first.len()), By::WhatsApp, None, false),
        ["send" | "write", "a" | "an", one, "to", who @ ..]
            if kind(one).is_some() && is_name(who) =>
        {
            done(head.text(4, first.len()), both(kind(one)?), None, false)
        }
        ["send" | "write", who @ .., "a" | "an", one] if kind(one).is_some() && is_name(who) => {
            done(head.text(1, 1 + who.len()), both(kind(one)?), None, false)
        }
        ["send" | "write", who @ .., "a", "whatsapp", "message"] if is_name(who) => {
            done(head.text(1, 1 + who.len()), By::WhatsApp, None, false)
        }
        [verb @ ("email" | "mail" | "whatsapp"), who @ ..]
            if is_name(who) && (text.is_some() || about.is_some()) =>
        {
            done(head.text(1, first.len()), kind(verb)?, None, false)
        }
        ["message" | "tell" | "text", who @ ..]
            if is_name(who) && text.is_some() && by != By::Any =>
        {
            done(head.text(1, first.len()), by, None, false)
        }
        // A file: "send the price list to Rafi", "send Rafi the price list".
        ["send" | "forward", rest @ ..] => {
            let to = rest.iter().rposition(|word| *word == "to");
            let clean = |from: usize, to: usize| {
                let mut from = from;
                while from < to
                    && matches!(
                        first[from],
                        "the" | "my" | "our" | "a" | "an" | "usual" | "file" | "document"
                    )
                {
                    from += 1;
                }
                let one = first.get(from).copied().unwrap_or_default();
                (from < to && !matches!(one, "it" | "this" | "that" | "these" | "them" | "me"))
                    .then(|| head.text(from, to))
            };
            if let Some(to) = to {
                let who = &rest[to + 1..];
                let file = clean(1, 1 + to)?;
                return if is_name(who) {
                    done(head.text(to + 2, first.len()), by, Some(file), false)
                } else {
                    None
                };
            }
            let split = rest
                .iter()
                .position(|word| matches!(*word, "the" | "my" | "our" | "usual"))?;
            let file = clean(1 + split, first.len())?;
            is_name(&rest[..split])
                .then(|| done(head.text(1, 1 + split), by, Some(file), false))
                .flatten()
        }
        _ => None,
    }
}

fn bengali(words: &Words, today: i64) -> Option<Ask> {
    let plain = words.as_strs();
    let all = plain.len();
    let one_of = |any: &[&str]| plain.iter().any(|word| is(word, any));
    let place = |any: &[&str]| plain.iter().position(|word| is(word, any));
    let mail: &[&str] = &[
        "মেইল",
        "ইমেইল",
        "মেইলে",
        "ইমেইলে",
        "মেইলগুলো",
        "জিমেইল",
        "জিমেইলে",
        "জিমেইলের",
        "মেইলের",
        "ইনবক্স",
        "ইনবক্সে",
    ];
    let look: &[&str] = &["দেখো", "দেখ", "দেখাও", "চেক", "পড়ো", "পড়", "সাজাও", "এসেছে"];
    if one_of(&["দেয়নি", "দেয়নি", "দিল"]) && one_of(&["কে", "কারা"]) && one_of(&["উত্তর", "জবাব"])
    {
        return Some(Ask::NoAnswer);
    }
    if let Some(place) = place(&["ক্যালেন্ডারে", "ক্যালেন্ডার", "ক্যালেন্ডারের"])
    {
        let day = plain.iter().find_map(|word| when::day(&[*word], today));
        if one_of(&["কী", "কি", "দেখাও", "দেখো", "আছে"]) {
            let day = day.unwrap_or(today);
            return Some(Ask::Days { from: day, to: day });
        }
        let ends: &[&str] = &["রাখো", "রাখ", "যোগ", "করো", "কর", "লেখো", "লিখে", "দাও", "আমার"];
        if !one_of(&["রাখো", "রাখ", "যোগ", "লেখো", "লিখে"]) {
            return None;
        }
        let mut left = Words {
            said: Vec::new(),
            plain: Vec::new(),
        };
        for at in (0..all).filter(|at| *at != place && !is(plain[*at], ends)) {
            left.said.push(words.said[at].clone());
            left.plain.push(words.plain[at].clone());
        }
        let count = left.plain.len();
        if count == 0 {
            return None;
        }
        let (what, day, at) = take_when(&left, 0, count, today);
        return (!what.is_empty()).then_some(Ask::Event { what, day, at });
    }
    if let Some(place) = place(&["ড্রাইভে", "ড্রাইভ", "ড্রাইভের"])
    {
        let ends: &[&str] = &[
            "খুঁজো",
            "খোঁজো",
            "খুঁজে",
            "দাও",
            "বের",
            "করো",
            "কর",
            "থেকে",
            "আমার",
            "গুগল",
            "দেখাও",
        ];
        if !one_of(&["খুঁজো", "খোঁজো", "খুঁজে", "বের"]) {
            return None;
        }
        let left: Vec<&str> = (0..all)
            .filter(|at| *at != place && !is(plain[*at], ends))
            .map(|at| words.said[at].as_str())
            .collect();
        let what = left.join(" ").trim_matches(['।', '.', ' ']).to_owned();
        return (!what.is_empty()).then_some(Ask::Find { what });
    }
    // "রাফিকে মেইল করো যে …", "রাফিকে দামের তালিকা পাঠাও".
    let to = (0..all.min(3)).find(|at| {
        let word = plain[*at];
        word.len() > "কে".len() * 2
            && word.ends_with("কে")
            && !is(word, &["আমাকে", "তাকে", "ওকে", "সবাইকে", "আজকে", "কালকে"])
    });
    if let Some(to) = to {
        let who = words.text(0, to + 1);
        let who = who.strip_suffix("কে")?.trim().to_owned();
        let that = plain.iter().position(|word| *word == "যে");
        let head = &plain[to + 1..that.unwrap_or(all)];
        let by = if head.iter().any(|word| is(word, mail)) {
            By::Mail
        } else if head
            .iter()
            .any(|word| is(word, &["হোয়াটসঅ্যাপে", "হোয়াটসঅ্যাপ", "হোয়াটসঅ্যাপে"]))
        {
            By::WhatsApp
        } else {
            By::Any
        };
        if let Some(that) = that {
            let text = words.text(that + 1, all);
            return (by != By::Any && !text.is_empty()).then_some(Ask::Send {
                who,
                by,
                words: Some(text),
                about: None,
                file: None,
                draft: false,
            });
        }
        let sends: &[&str] = &[
            "পাঠাও",
            "পাঠাও।",
            "পাঠান",
            "পাঠিয়ে",
            "দাও",
            "মেইল",
            "ইমেইল",
            "মেইলে",
            "ইমেইলে",
            "হোয়াটসঅ্যাপে",
            "আমার",
            "ফাইলটা",
            "ফাইল",
        ];
        if !one_of(&["পাঠাও", "পাঠান", "পাঠিয়ে"]) {
            return None;
        }
        let left: Vec<&str> = (to + 1..all)
            .filter(|at| !is(plain[*at], sends))
            .map(|at| words.said[at].as_str())
            .collect();
        let file = left.join(" ").trim_matches(['।', '.', ' ']).to_owned();
        return (!file.is_empty() && !is(&file, &["এটা", "ওটা", "সেটা"])).then_some(Ask::Send {
            who,
            by,
            words: None,
            about: None,
            file: Some(file),
            draft: false,
        });
    }
    if one_of(mail) && !one_of(&["পাঠাও", "পাঠান", "লেখো", "লিখে", "মুছে", "মোছো", "খোলো", "ঠিকানা"])
    {
        let asks: &[&str] = &[
            "কোন",
            "কোনটা",
            "কোনগুলো",
            "কী",
            "কি",
            "নতুন",
            "জরুরি",
            "দরকারি",
            "বলো",
        ];
        if one_of(&["খুঁজো", "খোঁজো", "খুঁজে", "থেকে", "নিয়ে", "কে", "কবে"])
        {
            return Some(Ask::Work { app: "gmail" });
        }
        return (one_of(look) || one_of(asks)).then_some(Ask::Check);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Day 0 was a Thursday.
    fn ask(said: &str) -> Option<Ask> {
        understand(said, 0)
    }

    fn sent(who: &str, by: By, words: Option<&str>, file: Option<&str>) -> Option<Ask> {
        Some(Ask::Send {
            who: who.into(),
            by,
            words: words.map(Into::into),
            about: None,
            file: file.map(Into::into),
            draft: false,
        })
    }

    #[test]
    fn who_what_and_which_way() {
        let all = [
            (
                "Send a mail to Rafi saying I will come at 10.",
                sent("Rafi", By::Mail, Some("I will come at 10"), None),
            ),
            (
                "email Rafi Khan that the logo is ready",
                sent("Rafi Khan", By::Mail, Some("the logo is ready"), None),
            ),
            (
                "tell Mina on WhatsApp that I am late",
                sent("Mina", By::WhatsApp, Some("I am late"), None),
            ),
            (
                "send a WhatsApp message to Mina: On my way",
                sent("Mina", By::WhatsApp, Some("On my way"), None),
            ),
            (
                "send Rafi an email saying hello",
                sent("Rafi", By::Mail, Some("hello"), None),
            ),
            (
                "Send Rafi the usual price list",
                sent("Rafi", By::Any, None, Some("price list")),
            ),
            (
                "send the price list to Rafi by mail",
                sent("Rafi", By::Mail, None, Some("price list")),
            ),
            (
                "রাফিকে মেইল করো যে আমি কাল আসব",
                sent("রাফি", By::Mail, Some("আমি কাল আসব"), None),
            ),
            (
                "রাফিকে দামের তালিকা পাঠাও",
                sent("রাফি", By::Any, None, Some("দামের তালিকা")),
            ),
        ];
        for (said, wanted) in all {
            assert_eq!(ask(said), wanted, "{said}");
        }
        assert!(matches!(
            ask("send a mail to Rafi about the new banner"),
            Some(Ask::Send { about: Some(about), words: None, .. }) if about == "the new banner"
        ));
        assert_eq!(
            ask("reply to Rafi's mail saying yes"),
            Some(Ask::Reply {
                who: "Rafi".into(),
                words: Some("yes".into()),
                draft: false
            })
        );
        assert_eq!(
            ask("draft a reply to Mina"),
            Some(Ask::Reply {
                who: "Mina".into(),
                words: None,
                draft: true
            })
        );
    }

    #[test]
    fn what_is_done_on_the_screen_stays_so() {
        for other in [
            "send it",
            "send this to Rafi",
            "send the window to the back",
            "answer the phone",
            "send a message to Rafi on Messenger",
            "open notion",
            "open my mail",
            "open google drive",
            "tell me a joke",
            "write a letter",
            "send",
            "mail",
            "what is a linear function",
            "message",
            "write hello",
            "open my calendar",
            "draft",
            "reply",
        ] {
            assert_eq!(ask(other), None, "{other}");
        }
    }

    #[test]
    fn days_and_times_in_both_languages() {
        let event = |what: &str, day, at| {
            Some(Ask::Event {
                what: what.into(),
                day,
                at,
            })
        };
        assert_eq!(
            ask("Add call with Rafi tomorrow at 10 to my calendar"),
            event("call with Rafi", Some(1), Some(600))
        );
        assert_eq!(
            ask("put lunch on my calendar on Friday at 1 pm"),
            event("lunch", Some(1), Some(780))
        );
        assert_eq!(
            ask("add to my calendar: dentist, 5 January at 3 pm"),
            event("dentist", Some(4), Some(900))
        );
        assert_eq!(
            ask("add a meeting to my calendar"),
            event("meeting", None, None)
        );
        assert_eq!(
            ask("ক্যালেন্ডারে কাল সকাল ১০টায় মিটিং রাখো"),
            event("মিটিং", Some(1), Some(600))
        );
        assert_eq!(
            ask("পরশু বিকাল ৪টায় রাফির সাথে দেখা ক্যালেন্ডারে যোগ করো"),
            event("রাফির সাথে দেখা", Some(2), Some(960))
        );
        assert_eq!(
            ask("what's on my calendar tomorrow?"),
            Some(Ask::Days { from: 1, to: 1 })
        );
        assert_eq!(
            ask("show my calendar for this week"),
            Some(Ask::Days { from: 0, to: 6 })
        );
        assert_eq!(
            ask("কাল ক্যালেন্ডারে কী আছে"),
            Some(Ask::Days { from: 1, to: 1 })
        );
    }

    #[test]
    fn mail_files_and_work_apps() {
        for said in [
            "Check my mail",
            "any new emails?",
            "What's in my mail?",
            "আমার মেইল দেখো",
            "নতুন মেইল এসেছে?",
        ] {
            assert_eq!(ask(said), Some(Ask::Check), "{said}");
        }
        assert_eq!(ask("what did Rafi write?"), Some(Ask::From("Rafi".into())));
        assert_eq!(ask("Who didn't answer me?"), Some(Ask::NoAnswer));
        assert_eq!(ask("কে উত্তর দেয়নি?"), Some(Ask::NoAnswer));
        assert_eq!(
            ask("find my shop logo in Google Drive"),
            Some(Ask::Find {
                what: "shop logo".into()
            })
        );
        assert_eq!(
            ask("search my drive for the May report"),
            Some(Ask::Find {
                what: "the May report".into()
            })
        );
        assert_eq!(
            ask("ড্রাইভে লোগো খুঁজে দাও"),
            Some(Ask::Find {
                what: "লোগো".into()
            })
        );
        assert_eq!(
            ask("summarize the May report in my drive"),
            Some(Ask::Read {
                what: "May report".into()
            })
        );
        assert_eq!(
            ask("write a google doc about goat food"),
            Some(Ask::Write {
                about: "goat food".into()
            })
        );
        assert_eq!(
            ask("which issues are open in Linear?"),
            Some(Ask::Work { app: "linear" })
        );
        assert_eq!(
            ask("add milk to my list in notion"),
            Some(Ask::Work { app: "notion" })
        );
        assert_eq!(
            ask("add a row with 20 eggs to my sheet with zapier"),
            Some(Ask::Work { app: "zapier" })
        );
    }

    #[test]
    fn of_all_the_apps_the_right_one_is_found_and_no_usual_word_is_one() {
        let all: Vec<&'static App> = super::super::APPS.iter().collect();
        for (said, app) in [
            ("find the plan of monday's call in Otter", "otterai"),
            ("which campaigns run in customer.io", "customerio"),
            ("find my note about goats in Evernote", "evernote"),
            ("what came in this week from Square", "square"),
            ("which scenarios failed in Make", "make"),
        ] {
            assert_eq!(in_an_app(said, &all), Some(Ask::Work { app }), "{said}");
        }
        for said in [
            "change this text to make it shorter",
            "help me to extend the fence",
            "write to my guru about the visit",
            "put the hammer into my kit",
            "tell me about my fellow farmers",
        ] {
            assert_eq!(in_an_app(said, &all), None, "{said}");
        }
    }

    #[test]
    fn a_connected_app_is_found_by_its_name_and_a_usual_word_is_not() {
        let apps: Vec<&'static App> = ["todoist", "monday", "close", "atlassian", "canva"]
            .iter()
            .map(|id| super::super::APPS.iter().find(|app| app.id == *id).unwrap())
            .collect();
        for (said, app) in [
            ("add milk to my list in Todoist", "todoist"),
            ("what is new in Jira?", "atlassian"),
            ("find the spring board in monday.com", "monday"),
            ("which deals are open in Close", "close"),
            ("find my logo in canva", "canva"),
            ("আমার Todoist-এ নতুন কী আছে", "todoist"),
        ] {
            assert_eq!(in_an_app(said, &apps), Some(Ask::Work { app }), "{said}");
        }
        for said in [
            "remind me on monday to call Rafi",
            "add a meeting on Monday at 10",
            "stay close to the plan",
            "open canva",
            "close my canva tab in chrome",
            "what is canva",
            "find it in notion",
        ] {
            assert_eq!(in_an_app(said, &apps), None, "{said}");
        }
    }

    #[test]
    fn a_file_of_google_is_named_and_the_one_on_the_screen_is_not() {
        let on: Vec<&App> = crate::apps::APPS
            .iter()
            .filter(|app| crate::apps::office::is(app.id) || app.id == "notion")
            .collect();
        let of = |request: &str| match in_an_app(request, &on) {
            Some(Ask::Work { app }) => app,
            _ => "",
        };
        for (request, app) in [
            ("add milk, 60 to my shopping sheet", "sheets"),
            ("what does the price list doc say", "docs"),
            ("summarize my pitch deck", "slides"),
            ("what does my plan doc say", "docs"),
            ("add a line to Plan in Google Docs", "docs"),
            ("গুগল শিটে আমার বাজেট কত", "sheets"),
            ("add milk to my shopping list in notion", "notion"),
            ("add a row to this sheet", ""),
            ("add a total to the sheet", ""),
            ("make a new sheet for my budget", ""),
            ("add a row to my budget sheet in Excel", ""),
            ("check my sales sheet every morning", ""),
            ("open my budget sheet", ""),
            ("find the budget sheet in my drive", ""),
            ("write a google doc about goats", ""),
        ] {
            assert_eq!(of(request), app, "{request}");
        }
        assert_eq!(in_an_app("summarize my pitch deck", &[]), None);
    }

    #[test]
    fn a_free_question_goes_to_the_app_and_not_to_the_browser() {
        let of = |request: &str| match ask(request) {
            Some(Ask::Check) => "sort",
            Some(Ask::Work { app }) => app,
            None => "",
            Some(_) => "other",
        };
        for (request, app) in [
            // The user's own words on 2026-12-30.
            (
                "Mikuda can you look at my gemail. which One should I read or which one can I skip",
                "sort",
            ),
            ("look at my gmail", "sort"),
            ("can you check my g mail please", "sort"),
            ("is there anything important in my inbox", "sort"),
            ("what should I read in my email today", "sort"),
            ("which emails do I need to reply to", "sort"),
            ("do I have a mail from the bank", "gmail"),
            ("find the email about the invoice", "gmail"),
            ("what did Rafi say in his last email to me", "gmail"),
            ("how many mails did I get yesterday", "gmail"),
            ("am I free on Friday", "calendar"),
            ("when is my next meeting", "calendar"),
            ("what files are in my google drive", "drive"),
            ("আমার জিমেইলে কোনটা পড়ব আর কোনটা বাদ দেব", "sort"),
            ("ব্যাংক থেকে কোনো মেইল এসেছে", "gmail"),
            ("open my gmail", ""),
            ("go to gmail", ""),
            ("open gmail and check my mail", ""),
            ("switch to the gmail tab", ""),
            ("delete the last mail in my inbox", ""),
            ("how do I write an email", ""),
            ("what is an email server", ""),
            ("find the email of the Adobe support", ""),
            ("write an email and send it to me", ""),
            ("remind me to check my mail", ""),
            ("how much space is on my hard drive", ""),
            ("what is my email address", ""),
            ("what time is it", ""),
        ] {
            assert_eq!(of(request), app, "{request}");
        }
    }

    #[test]
    fn slack_is_named_in_a_question_and_in_a_message() {
        let slack = crate::apps::APPS
            .iter()
            .find(|app| app.id == "slack")
            .unwrap();
        for request in [
            "what is new in Slack",
            "check my Slack messages",
            "send hello team to general in Slack",
        ] {
            let asked = in_an_app(request, &[slack]);
            assert!(
                matches!(asked, Some(Ask::Work { app: "slack" })),
                "{request}"
            );
        }
        assert!(in_an_app("open my Slack", &[slack]).is_none());
    }
}
