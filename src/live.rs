//! Live steps: short words for the bar and the app window about what Mikuda
//! is doing now. Made from the actions themselves, so they cost no model
//! trip. Text from the screen or the brain is quoted and cut short.

use crate::{
    act::Action,
    system::{Launch, WindowAction},
};

/// Most characters of a name or text inside a step.
const QUOTE_AT_MOST: usize = 40;
/// Most characters of a reason a step failed.
const WHY_AT_MOST: usize = 90;

/// Shortened, on one line, in quotes.
pub fn quote(text: &str) -> String {
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut short: String = one_line.chars().take(QUOTE_AT_MOST).collect();
    if one_line.chars().count() > QUOTE_AT_MOST {
        short.push('…');
    }
    format!("\"{short}\"")
}

/// Most words and letters of a title.
const TITLE_WORDS: usize = 6;
const TITLE_AT_MOST: usize = 38;

/// What starts a request, and how a title says it.
const DOING: &[(&str, &str)] = &[
    ("add", "Adding"),
    ("answer", "Answering"),
    ("arrange", "Arranging"),
    ("book", "Booking"),
    ("build", "Building"),
    ("change", "Changing"),
    ("check", "Checking"),
    ("clean", "Cleaning"),
    ("close", "Closing"),
    ("compare", "Comparing"),
    ("convert", "Converting"),
    ("copy", "Copying"),
    ("create", "Creating"),
    ("crop", "Cropping"),
    ("delete", "Deleting"),
    ("design", "Designing"),
    ("download", "Downloading"),
    ("draft", "Drafting"),
    ("draw", "Drawing"),
    ("edit", "Editing"),
    ("export", "Exporting"),
    ("fill", "Filling"),
    ("find", "Finding"),
    ("fix", "Fixing"),
    ("go", "Going"),
    ("install", "Installing"),
    ("look", "Looking"),
    ("make", "Making"),
    ("move", "Moving"),
    ("open", "Opening"),
    ("organize", "Organizing"),
    ("paint", "Painting"),
    ("plan", "Planning"),
    ("play", "Playing"),
    ("post", "Posting"),
    ("prepare", "Preparing"),
    ("read", "Reading"),
    ("remove", "Removing"),
    ("rename", "Renaming"),
    ("reply", "Replying"),
    ("resize", "Resizing"),
    ("save", "Saving"),
    ("schedule", "Scheduling"),
    ("search", "Searching"),
    ("send", "Sending"),
    ("show", "Showing"),
    ("sketch", "Sketching"),
    ("sort", "Sorting"),
    ("start", "Starting"),
    ("summarize", "Summarizing"),
    ("translate", "Translating"),
    ("turn", "Turning"),
    ("type", "Typing"),
    ("update", "Updating"),
    ("write", "Writing"),
];

/// Whether a word says what to do, such as "export".
pub fn is_doing(word: &str) -> bool {
    DOING.iter().any(|(does, _)| *does == word)
}

/// What people say before what they want.
const BEFORE: &[&str] = &[
    "a", "ahead", "alright", "and", "can", "could", "go", "hello", "help", "hey", "hi", "i",
    "just", "kindly", "let's", "lets", "like", "me", "mikuda", "need", "next", "no", "now", "ok",
    "okay", "please", "so", "then", "to", "want", "will", "would", "yes", "you",
];

/// A title for the bar, from the request itself, so that it costs no model
/// trip: "Playing 2048" from "can you play 2048 for me?". `None` when the
/// request does not say what to do.
pub fn title(request: &str) -> Option<String> {
    let bare = |word: &str| {
        word.trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase()
    };
    let doing = |word: &str| {
        let word = bare(word);
        DOING.iter().find(|(does, _)| *does == word).map(|d| d.1)
    };
    let words: Vec<&str> = request.split_whitespace().collect();
    let mut first = None;
    for (at, word) in words.iter().enumerate() {
        if let Some(says) = doing(word)
            // "Go ahead and play" is about playing.
            && !(says == "Going" && words.get(at + 1).is_some_and(|w| bare(w) != "to"))
        {
            first = Some((at, says));
            break;
        }
        if !BEFORE.contains(&bare(word).as_str()) {
            return None;
        }
    }
    let mut start = first?;
    // "Open Excalidraw and draw a plan" is about drawing.
    if matches!(start.1, "Opening" | "Going" | "Starting") {
        let next = words
            .iter()
            .enumerate()
            .skip(start.0 + 2)
            .find_map(|(at, w)| {
                let joined = matches!(bare(words[at - 1]).as_str(), "and" | "then")
                    || words[at - 1].ends_with([',', '.', ';']);
                doing(w).filter(|_| joined).map(|says| (at, says))
            });
        start = next.unwrap_or(start);
    }
    let mut title: Vec<&str> = vec![start.1];
    for word in &words[start.0 + 1..] {
        let plain = bare(word);
        if matches!(
            plain.as_str(),
            "and" | "then" | "because" | "so" | "but" | "which" | "that" | "please"
        ) || title.len() >= TITLE_WORDS
        {
            break;
        }
        if title.len() == 1 && plain == "me" {
            continue;
        }
        let ends = word.ends_with([',', '.', ';', ':', '!', '?']);
        let word = word.trim_end_matches([',', '.', ';', ':', '!', '?']);
        let long = title.iter().map(|w| w.chars().count() + 1).sum::<usize>();
        if long + word.chars().count() > TITLE_AT_MOST {
            break;
        }
        title.push(word);
        if ends {
            break;
        }
    }
    // Never end in the middle of a thought.
    while title.len() > 1
        && title.last().is_some_and(|word| {
            matches!(
                bare(word).as_str(),
                "a" | "an"
                    | "the"
                    | "to"
                    | "in"
                    | "on"
                    | "of"
                    | "for"
                    | "my"
                    | "with"
                    | "me"
                    | "your"
                    | "from"
                    | "at"
                    | "by"
                    | "is"
                    | ""
            )
        })
    {
        title.pop();
    }
    Some(title.join(" "))
}

/// "youtube.com" from "https://www.youtube.com/results?q=cats".
pub fn site(address: &str) -> String {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let host = host.strip_prefix("www.").unwrap_or(host);
    if host.is_empty() {
        quote(address)
    } else {
        quote(host)
    }
}

/// Whether a text is a drawing written as SVG code.
pub fn is_svg(text: &str) -> bool {
    text.trim_start().starts_with("<svg")
}

/// The newest named part of a design in SVG code, such as "Sidebar" from
/// `<g id="Sidebar">`. The code may be cut off, and may still be inside JSON,
/// where a quote has a backslash before it.
pub fn last_part(code: &str) -> Option<String> {
    const LONGEST: usize = 28;
    code.rmatch_indices("<g id=").find_map(|(at, found)| {
        let rest = code[at + found.len()..].trim_start_matches('\\');
        let name = rest.strip_prefix('"')?;
        // Not whole yet: the part before it is still the newest.
        let name = &name[..name.find(['"', '\\'])?];
        let plain: String = name
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { ' ' })
            .take(LONGEST)
            .collect();
        let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
        (!plain.is_empty()).then_some(plain)
    })
}

/// What is being done now, and what was done, in a few words.
pub fn words(action: &Action) -> (String, String) {
    let pair = |now: String, done: String| (now, done);
    match action {
        Action::Look => pair("Looking at the screen".into(), "Looked".into()),
        Action::Move(_) => pair("Moving the pointer".into(), "Moved the pointer".into()),
        Action::Click { name, times, .. } => {
            let name = quote(name);
            if *times > 1 {
                pair(
                    format!("Double-clicking {name}"),
                    format!("Double-clicked {name}"),
                )
            } else {
                pair(format!("Clicking {name}"), format!("Clicked {name}"))
            }
        }
        Action::Drag { name, .. } => {
            let name = quote(name);
            pair(format!("Dragging {name}"), format!("Dragged {name}"))
        }
        Action::Scroll { steps, .. } => {
            let way = if *steps > 0 { "up" } else { "down" };
            pair(format!("Scrolling {way}"), format!("Scrolled {way}"))
        }
        Action::Keys(keys) => {
            let keys: String = keys.chars().take(QUOTE_AT_MOST).collect();
            pair(format!("Pressing {keys}"), format!("Pressed {keys}"))
        }
        Action::Type(text) => {
            let text = quote(text);
            pair(format!("Typing {text}"), format!("Typed {text}"))
        }
        Action::Paste(text) if is_svg(text) => {
            let part = last_part(text).unwrap_or_else(|| "a part of the design".into());
            pair(format!("Adding {part}"), format!("Added {part}"))
        }
        Action::Paste(text) => {
            let lines = text.lines().count().max(1);
            let what = if lines == 1 {
                quote(text)
            } else {
                format!("{lines} lines")
            };
            pair(format!("Pasting {what}"), format!("Pasted {what}"))
        }
        Action::Wait(ms) => {
            let seconds = (*ms as f32 / 1000.0).max(0.1);
            pair(
                format!("Waiting {seconds:.1} s"),
                format!("Waited {seconds:.1} s"),
            )
        }
        Action::Open(Launch::Website(address)) => {
            let site = site(address);
            pair(format!("Opening {site}"), format!("Opened {site}"))
        }
        Action::Open(Launch::App(name)) => {
            let name = quote(name);
            pair(format!("Opening {name}"), format!("Opened {name}"))
        }
        // A Start menu id says nothing to the user.
        Action::Open(Launch::Entry(_)) => pair("Opening an app".into(), "Opened an app".into()),
        Action::Window { action, .. } => match action {
            WindowAction::Show => pair("Switching windows".into(), "Switched windows".into()),
            WindowAction::Minimize => {
                pair("Minimizing a window".into(), "Minimized a window".into())
            }
            WindowAction::Maximize => {
                pair("Maximizing a window".into(), "Maximized a window".into())
            }
            WindowAction::Close => pair("Closing a window".into(), "Closed a window".into()),
        },
    }
}

/// What the user should do, for Show only and Guide: "Click \"Send\"".
/// `window` is the title of the window a switch goes to, if known.
pub fn told(action: &Action, window: Option<&str>) -> String {
    match action {
        Action::Look => "Look at the screen".into(),
        Action::Move(_) => "Move the pointer here".into(),
        Action::Click {
            name,
            button,
            times,
            held,
            ..
        } => {
            let keys: String = held.iter().map(|key| format!("{key:?}+")).collect();
            let how = match (button, times) {
                (crate::input::Button::Right, _) => "Right-click",
                (crate::input::Button::Middle, _) => "Middle-click",
                (_, 2) => "Double-click",
                (_, 3) => "Triple-click",
                _ => "Click",
            };
            format!("{keys}{how} {}", quote(name))
        }
        Action::Drag { name, .. } => format!("Drag {}", quote(name)),
        Action::Scroll { steps, .. } => {
            if *steps > 0 {
                "Scroll up here".into()
            } else {
                "Scroll down here".into()
            }
        }
        Action::Keys(keys) => {
            let keys: String = keys.chars().take(QUOTE_AT_MOST).collect();
            format!("Press {keys}")
        }
        Action::Type(text) => format!("Type {}", quote(text)),
        Action::Paste(text) => {
            let lines = text.lines().count().max(1);
            if lines == 1 {
                format!("Type {}", quote(text))
            } else {
                format!("Type these {lines} lines, starting {}", quote(text))
            }
        }
        Action::Wait(_) => "Wait a moment".into(),
        Action::Open(Launch::Website(address)) => format!("Open {}", site(address)),
        Action::Open(Launch::App(name)) => format!("Open {}", quote(name)),
        Action::Open(Launch::Entry(_)) => "Open the app from the Start menu".into(),
        Action::Window { action, .. } => {
            let window = window.map_or_else(|| "the window".to_string(), quote);
            match action {
                WindowAction::Show => format!("Switch to {window}"),
                WindowAction::Minimize => format!("Minimize {window}"),
                WindowAction::Maximize => format!("Maximize {window}"),
                WindowAction::Close => format!("Close {window}"),
            }
        }
    }
}

/// "Step 2 of 5: " in a list of steps, nothing for one action.
pub fn count(of: Option<(usize, usize)>) -> String {
    match of {
        Some((number, total)) if total > 1 => format!("{number}/{total} "),
        _ => String::new(),
    }
}

/// Being done now.
pub fn now(of: Option<(usize, usize)>, what: &str) -> String {
    format!("{}{what}…", count(of))
}

/// Done.
pub fn done(of: Option<(usize, usize)>, what: &str) -> String {
    format!("✓ {}{what}", count(of))
}

/// Done, but the window shows nothing of it.
pub fn nothing(of: Option<(usize, usize)>, what: &str) -> String {
    format!("✗ {}{what}, but nothing changed", count(of))
}

/// Not done, in plain words.
pub fn failed(of: Option<(usize, usize)>, why: &str) -> String {
    let why = why.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut short: String = why.chars().take(WHY_AT_MOST).collect();
    if why.chars().count() > WHY_AT_MOST {
        short.push('…');
    }
    format!("✗ {}{short}", count(of))
}

/// Waiting for what a step expects.
pub fn waiting(of: Option<(usize, usize)>, words: &str) -> String {
    format!("{}Waiting for {}…", count(of), quote(words))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Button;

    #[test]
    fn the_part_of_a_design_is_named_while_it_is_written() {
        let whole = "<svg width=\"9\"><g id=\"Top-bar\"><rect/></g><g id=\"Side";
        assert_eq!(last_part(whole).as_deref(), Some("Top bar"));
        let in_json = r#"{"text":"<svg><g id=\"Sales chart\"><path"#;
        assert_eq!(last_part(in_json).as_deref(), Some("Sales chart"));
        assert_eq!(last_part("<svg><linearGradient id=\"g1\""), None);
        let paste = Action::Paste("<svg><g id=\"Sidebar\"></g></svg>".into());
        assert_eq!(words(&paste).0, "Adding Sidebar");
        assert_eq!(
            title("Design Sidebar").as_deref(),
            Some("Designing Sidebar")
        );
    }

    #[test]
    fn steps_are_short_and_plain() {
        let open = Action::Open(Launch::Website(
            "https://www.youtube.com/results?search_query=cats".into(),
        ));
        assert_eq!(
            words(&open),
            (
                "Opening \"youtube.com\"".into(),
                "Opened \"youtube.com\"".into()
            )
        );
        let click = Action::Click {
            at: (0.5, 0.5),
            button: Button::Left,
            times: 1,
            name: "Funny   Cats\nCompilation".into(),
            held: Vec::new(),
        };
        assert_eq!(words(&click).0, "Clicking \"Funny Cats Compilation\"");
        let long = Action::Type("x".repeat(100));
        assert!(words(&long).0.ends_with("…\""), "{}", words(&long).0);
        assert!(words(&long).0.chars().count() < 60);
        let paste = Action::Paste("a\nb\nc".into());
        assert_eq!(words(&paste).1, "Pasted 3 lines");
        assert_eq!(words(&Action::Keys("Ctrl+L".into())).0, "Pressing Ctrl+L");
        assert_eq!(words(&Action::Wait(1500)).0, "Waiting 1.5 s");
    }

    #[test]
    fn counted_in_a_list_and_failures_cut_short() {
        assert_eq!(
            now(Some((2, 5)), "Clicking \"Export\""),
            "2/5 Clicking \"Export\"…"
        );
        assert_eq!(now(Some((1, 1)), "Pressing Ctrl+L"), "Pressing Ctrl+L…");
        assert_eq!(done(None, "Pressed Ctrl+L"), "✓ Pressed Ctrl+L");
        let why = failed(Some((3, 4)), &"too long ".repeat(30));
        assert!(why.starts_with("✗ 3/4 too long"), "{why}");
        assert!(why.chars().count() < 110, "{why}");
        assert_eq!(waiting(None, "cats"), "Waiting for \"cats\"…");
    }

    #[test]
    fn what_to_do_is_said_as_an_order_to_the_user() {
        let click = Action::Click {
            at: (0.5, 0.5),
            button: Button::Left,
            times: 2,
            name: "Report.docx".into(),
            held: Vec::new(),
        };
        assert_eq!(told(&click, None), "Double-click \"Report.docx\"");
        assert_eq!(told(&Action::Keys("Ctrl+T".into()), None), "Press Ctrl+T");
        let open = Action::Open(Launch::Website("https://sheets.new".into()));
        assert_eq!(told(&open, None), "Open \"sheets.new\"");
        let switch = Action::Window {
            action: WindowAction::Show,
            id: "7".into(),
        };
        assert_eq!(
            told(&switch, Some("Inbox - Mail")),
            "Switch to \"Inbox - Mail\""
        );
        assert_eq!(told(&switch, None), "Switch to the window");
        let paste = Action::Paste("one\ntwo".into());
        assert_eq!(
            told(&paste, None),
            "Type these 2 lines, starting \"one two\""
        );
    }
}

#[cfg(test)]
mod titles {
    use super::title;

    #[test]
    fn a_title_is_made_from_the_request() {
        for (request, says) in [
            ("play 2048", Some("Playing 2048")),
            ("Can you please play 2048 for me?", Some("Playing 2048")),
            (
                "open excalidraw and draft a sketch of the login page",
                Some("Drafting a sketch of the login"),
            ),
            ("open Calculator", Some("Opening Calculator")),
            ("go ahead and send it", Some("Sending it")),
            ("what can you see?", None),
            ("the weather in Dhaka", None),
        ] {
            assert_eq!(title(request).as_deref(), says, "{request}");
        }
    }
}
