//! Other ways to say a short command. Only whole sentences are changed, so a
//! longer wish is never cut down to a small one.

/// What was said, then the words the readers know.
const SAME: &[(&[&str], &str)] = &[
    (
        &[
            "do you know what time it is",
            "do you have the time",
            "what's the time now",
            "time now",
        ],
        "what time is it",
    ),
    (
        &[
            "which day is it",
            "which day is it today",
            "what's today",
            "what is today",
            "what's the day",
            "what's the day today",
            "tell me the date",
            "today date",
        ],
        "what day is it",
    ),
    (
        &["what's todays date", "what is todays date", "todays date"],
        "what's today's date",
    ),
    (
        &[
            "how is my battery",
            "how's my battery",
            "how much charge is left",
            "how much charge do i have",
            "what's my battery",
            "what's my battery level",
            "what's the battery level",
            "what's the battery",
            "battery percentage",
            "battery status",
            "is my battery low",
            "is the battery low",
            "check the battery",
            "check my battery",
        ],
        "battery",
    ),
    (
        &[
            "turn it up a bit",
            "turn it up a little",
            "turn the volume up a bit",
            "turn up the volume a bit",
            "turn up the volume a little",
            "turn up volume",
            "increase volume",
            "raise volume",
            "a bit louder",
            "a little louder",
            "make it a bit louder",
            "increase the sound",
            "i can't hear it",
            "it is too quiet",
            "it's too quiet",
        ],
        "volume up",
    ),
    (
        &[
            "turn it down a bit",
            "turn it down a little",
            "turn the volume down a bit",
            "turn down the volume a bit",
            "turn down the volume a little",
            "turn down volume",
            "reduce volume",
            "decrease volume",
            "lower volume",
            "a bit quieter",
            "a little quieter",
            "make it a bit quieter",
            "reduce the sound",
            "it is too loud",
            "it's too loud",
            "too loud",
        ],
        "volume down",
    ),
    (
        &[
            "max volume",
            "full volume",
            "maximum volume",
            "volume max",
            "volume full",
            "turn the volume all the way up",
            "set the volume to max",
            "set volume to max",
        ],
        "volume 100",
    ),
    (
        &[
            "mute the laptop",
            "mute my laptop",
            "mute my computer",
            "mute the pc",
            "mute the mac",
        ],
        "mute",
    ),
    (
        &[
            "unmute the laptop",
            "unmute my laptop",
            "unmute my computer",
            "unmute the pc",
        ],
        "unmute",
    ),
    (
        &[
            "stop this song",
            "pause spotify",
            "stop the song now",
            "pause song",
        ],
        "pause the music",
    ),
    (
        &["play some music", "resume spotify", "resume song"],
        "play music",
    ),
    (
        &[
            "skip song",
            "skip",
            "change the song",
            "change this song",
            "skip to the next song",
            "go to the next song",
            "play next",
            "play another song",
        ],
        "next song",
    ),
    (
        &[
            "go back to the last song",
            "play the last song",
            "go to the previous song",
        ],
        "previous song",
    ),
    (
        &[
            "make a new tab",
            "give me a new tab",
            "make new tab",
            "create a new tab",
            "one more tab",
        ],
        "new tab",
    ),
    (
        &[
            "bring back the closed tab",
            "bring back the tab",
            "bring back that tab",
            "reopen the tab i closed",
            "reopen the tab i just closed",
            "open the tab i just closed",
            "undo close tab",
            "restore the closed tab",
        ],
        "reopen tab",
    ),
    (
        &[
            "switch to the next tab",
            "switch to next tab",
            "move to the next tab",
        ],
        "next tab",
    ),
    (
        &[
            "switch to the previous tab",
            "switch to previous tab",
            "last tab",
            "go back to the last tab",
        ],
        "previous tab",
    ),
    (
        &[
            "refresh the tab",
            "refresh this tab",
            "reload the tab",
            "reload this tab",
            "reload the website",
            "refresh the website",
            "refresh the site",
            "reload the site",
            "refresh it",
            "reload it",
        ],
        "refresh",
    ),
    (
        &[
            "go back a page",
            "go back one page",
            "back",
            "go one page back",
        ],
        "go back",
    ),
    (
        &["forward", "go forward a page", "go forward one page"],
        "go forward",
    ),
    (
        &[
            "page down",
            "keep scrolling",
            "go down",
            "scroll it down",
            "scroll the page down",
            "scroll this page down",
            "scroll",
            "go down a bit",
            "go down a little",
            "scroll further down",
        ],
        "scroll down",
    ),
    (
        &[
            "page up",
            "go up",
            "scroll it up",
            "scroll the page up",
            "scroll this page up",
            "go up a bit",
            "go up a little",
            "scroll back up",
        ],
        "scroll up",
    ),
    (
        &[
            "scroll to the end",
            "scroll to the end of the page",
            "scroll to the bottom of the page",
            "go to the bottom of the page",
            "go to the end of the page",
            "bottom of the page",
        ],
        "scroll to the bottom",
    ),
    (
        &[
            "scroll to the top of the page",
            "go to the top of the page",
            "back to top",
            "back to the top",
            "go back to the top",
            "top of the page",
        ],
        "scroll to the top",
    ),
    (
        &[
            "copy the selected text",
            "copy the selection",
            "copy selected text",
            "copy what i selected",
        ],
        "copy",
    ),
    (&["paste that", "paste what i copied"], "paste"),
    (
        &["cut this", "cut it", "cut that", "cut the selected text"],
        "cut",
    ),
    (
        &[
            "undo the last thing",
            "undo the last change",
            "undo last change",
            "undo the last one",
        ],
        "undo",
    ),
    (
        &[
            "select everything",
            "select all the text",
            "select all text",
            "select the whole text",
        ],
        "select all",
    ),
    (
        &[
            "save the document",
            "save this document",
            "save my work",
            "save the changes",
            "save my changes",
        ],
        "save",
    ),
    (
        &[
            "hide everything",
            "hide all windows",
            "go to the desktop",
            "go to desktop",
            "minimise everything",
            "minimise all windows",
            "take me to the desktop",
        ],
        "show desktop",
    ),
    (
        &["zoom in a bit", "make the page bigger", "zoom in please"],
        "zoom in",
    ),
    (&["zoom out a bit", "make the page smaller"], "zoom out"),
    (
        &[
            "hide this window",
            "hide the window",
            "make this window small",
        ],
        "minimize this window",
    ),
    (
        &[
            "make this window bigger",
            "make the window bigger",
            "make this window full screen",
        ],
        "maximize this window",
    ),
    (
        &[
            "which windows are open",
            "what windows are open",
            "which apps are running",
            "what apps are running",
            "list the open apps",
            "show the open windows",
        ],
        "what is open",
    ),
    (
        &["yo", "assalamu alaikum", "salam", "hello friend", "hey you"],
        "hello",
    ),
    (
        &[
            "how r u",
            "what's up",
            "how is it going",
            "how's it going",
            "are you okay",
        ],
        "how are you",
    ),
    (
        &[
            "what do you do",
            "how can you help me",
            "how can you help",
            "what are you able to do",
        ],
        "what can you do",
    ),
    (
        &["leave it", "forget about it", "it's okay", "don't worry"],
        "never mind",
    ),
];

/// The request without "um", "okay", "could you" and a last "please", as it
/// was written. For the readers here only: the brain gets every word.
pub fn bare(request: &str) -> &str {
    const BEFORE: [&str; 21] = [
        "hey mikuda",
        "mikuda",
        "um",
        "umm",
        "uh",
        "er",
        "hmm",
        "hey",
        "ok",
        "okay",
        "please",
        "can you",
        "could you",
        "would you",
        "will you",
        "i want you to",
        "i need you to",
        "i'd like you to",
        "i would like you to",
        "go ahead and",
        "just",
    ];
    let gap = |c: char| matches!(c, ' ' | ',' | '.' | '!' | ':');
    let end = |c: char| matches!(c, ' ' | ',' | '.' | '!' | '?');
    let mut said = request.trim();
    let mut asked = false;
    'more: loop {
        for start in BEFORE {
            if let Some(first) = said.get(..start.len())
                && first.eq_ignore_ascii_case(start)
                && said[start.len()..].starts_with(gap)
            {
                let rest = said[start.len()..].trim_start_matches(gap);
                if rest.is_empty() {
                    return said;
                }
                asked |= start.ends_with(" you");
                said = rest;
                continue 'more;
            }
        }
        break;
    }
    let without = |said: &str, last: &str| {
        let open = said.trim_end_matches(end);
        let cut = open.len().checked_sub(last.len())?;
        let ends = open
            .get(cut..)
            .is_some_and(|tail| tail.eq_ignore_ascii_case(last));
        (ends && cut > 0).then_some(cut)
    };
    if let Some(cut) = without(said, " please") {
        said = said[..cut].trim_end_matches(end);
    }
    // "Could you dim it for me?" is a wish, no question.
    if asked {
        said = said.trim_end_matches('?');
        if let Some(cut) = without(said, " for me") {
            said = said[..cut].trim_end_matches(end);
        }
    }
    said
}

/// The usual words for a sentence that is only said in another way.
pub fn usual(words: &str) -> Option<String> {
    let known = |words: &str| {
        SAME.iter()
            .find(|(said, _)| said.contains(&words))
            .map(|(_, usual)| (*usual).to_owned())
    };
    let whole = match words.strip_prefix("whats ") {
        Some(rest) => format!("what's {rest}"),
        None => words.to_owned(),
    };
    if let Some(usual) = known(&whole) {
        return Some(usual);
    }
    let changed = whole != words;
    timer(&whole)
        .or_else(|| level(&whole))
        .or_else(|| turned(&whole))
        .or_else(|| place(&whole))
        .or_else(|| changed.then_some(whole))
}

/// "give me a 5 minute timer", "count down 5 minutes".
fn timer(words: &str) -> Option<String> {
    for start in [
        "give me ", "put ", "i need ", "make ", "create ", "put on ", "start ", "set ",
    ] {
        if let Some(rest) = words.strip_prefix(start) {
            let rest = rest
                .strip_prefix("a ")
                .or_else(|| rest.strip_prefix("an "))
                .unwrap_or(rest);
            if rest.starts_with("timer for ") || rest.starts_with("timer of ") {
                return Some(format!("set a {}", rest.replacen(" of ", " for ", 1)));
            }
            if rest.ends_with(" timer") {
                return Some(format!("set a {rest}"));
            }
        }
    }
    ["count down from ", "count down ", "countdown "]
        .iter()
        .find_map(|start| words.strip_prefix(start))
        .map(|length| format!("set a timer for {length}"))
}

/// "change the volume to 30", "put the sound at 30".
fn level(words: &str) -> Option<String> {
    let rest = ["change ", "put ", "make ", "set ", "turn "]
        .iter()
        .find_map(|start| words.strip_prefix(start))?;
    let rest = rest.strip_prefix("the ").unwrap_or(rest);
    let rest = rest
        .strip_prefix("volume ")
        .or_else(|| rest.strip_prefix("sound "))?;
    let to = ["to ", "at ", "down to ", "up to "]
        .iter()
        .find_map(|joint| rest.strip_prefix(joint))
        .unwrap_or(rest);
    to.starts_with(|c: char| c.is_ascii_digit())
        .then(|| format!("volume {to}"))
}

/// The time said first: "at 6 pm remind me to call Mom". And "wake me at 7
/// in the morning", "set alarm at 7".
fn turned(words: &str) -> Option<String> {
    if let Some((when, what)) = words.split_once(" remind me ")
        && ["to ", "that ", "about "]
            .iter()
            .any(|joint| what.starts_with(joint))
        && ["in ", "at ", "tomorrow at ", "tonight at ", "today at "]
            .iter()
            .any(|start| when.starts_with(start))
        && when.split(' ').count() <= 5
    {
        return Some(format!("remind me {when} {what}"));
    }
    // A reminder is for the next such time, so "today" says nothing more.
    if words.starts_with("remind me to ")
        && let Some(rest) = words.strip_suffix(" today")
        && rest.contains(" at ")
    {
        return Some(rest.to_owned());
    }
    let alarm = [
        "set alarm at ",
        "set the alarm at ",
        "put an alarm for ",
        "put an alarm at ",
    ]
    .iter()
    .find_map(|start| words.strip_prefix(start))
    .map(|time| format!("set an alarm for {time}"));
    let words = alarm.as_deref().unwrap_or(words);
    if words.starts_with("wake me ") || words.starts_with("set an alarm ") {
        if let Some(rest) = words.strip_suffix(" in the morning") {
            return Some(format!("{rest} am"));
        }
        if let Some(rest) = words.strip_suffix(" in the evening") {
            return Some(format!("{rest} pm"));
        }
    }
    alarm
}

/// "ctrl z", "exit Chrome", "take me to YouTube", "get Figma open".
fn place(words: &str) -> Option<String> {
    if let Some(name) = words.strip_prefix("exit ") {
        return Some(format!("quit {name}"));
    }
    if ["ctrl ", "control ", "command ", "cmd "]
        .iter()
        .find_map(|key| words.strip_prefix(key))
        .is_some_and(|key| key.len() == 1)
    {
        return Some(format!("press {words}"));
    }
    if let Some(what) = words.strip_prefix("reopened ") {
        let what = format!("reopen {what}");
        return Some(usual(&what).unwrap_or(what));
    }
    if words == "open whats app" {
        return Some("open whatsapp".into());
    }
    let name = words.strip_prefix("take me to ").or_else(|| {
        words
            .strip_prefix("get ")
            .and_then(|rest| rest.strip_suffix(" open"))
    })?;
    Some(format!("open {name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_whole_sentence_is_changed() {
        for (said, short) in [
            ("skip song", "next song"),
            ("whats the time", "what's the time"),
            ("give me a 5 minute timer", "set a 5 minute timer"),
            ("put a timer for 5 minutes", "set a timer for 5 minutes"),
            ("count down 5 minutes", "set a timer for 5 minutes"),
            ("change the volume to 30", "volume 30"),
            (
                "at 6 pm remind me to call mom",
                "remind me at 6 pm to call mom",
            ),
            (
                "remind me to call mom at 6 pm today",
                "remind me to call mom at 6 pm",
            ),
            ("wake me at 7 in the morning", "wake me at 7 am"),
            ("take me to youtube", "open youtube"),
            ("reopened the tab i closed", "reopen tab"),
        ] {
            assert_eq!(usual(said).as_deref(), Some(short), "{said}");
        }
        for no in [
            "skip song three and delete it",
            "back up my files",
            "cut the last paragraph",
            "make the volume chart bigger",
            "go down the list and tick each one",
            "remind me to call mom",
            "get the invoice from my mail",
        ] {
            assert_eq!(usual(no), None, "{no}");
        }
    }

    #[test]
    fn polite_words_go_and_the_rest_stays_as_written() {
        for (said, left) in [
            ("Um, dark mode", "dark mode"),
            ("Okay, add a task Call Rafi", "add a task Call Rafi"),
            (
                "Could you add buy milk to my list for me?",
                "add buy milk to my list",
            ),
            ("Hey Mikuda, please open it, please.", "open it"),
            ("I want you to show my tasks", "show my tasks"),
            ("okay", "okay"),
            ("Okay.", "Okay."),
            ("Umbrella prices", "Umbrella prices"),
            ("Is this for me?", "Is this for me?"),
            ("well done", "well done"),
            ("ওকে, টাস্ক দেখাও", "ওকে, টাস্ক দেখাও"),
        ] {
            assert_eq!(bare(said), left, "{said}");
        }
    }

    #[test]
    fn no_way_to_say_it_is_there_twice() {
        let mut all: Vec<&str> = SAME.iter().flat_map(|(said, _)| *said).copied().collect();
        let count = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), count);
    }
}
