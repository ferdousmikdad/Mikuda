//! Every word on the bar, in one place, so it can be translated.

use crate::risk;

pub const LISTENING: &str = "Listening";
pub const THINKING: &str = "Thinking";
pub const WORKING: &str = "Working";
pub const CHANGING: &str = "Changing course after this step…";
pub const DONE: &str = "Done";
/// In Background, before a site is open.
pub const BEHIND: &str = "My Chrome window";
pub const JOB: &str = "1 job running";
/// "Watch me" runs.
pub const WATCHING: &str = "Watching you. Say \"done\" at the end";
/// The live screen is on (`safety.md` 12zg).
pub const PHONE_SEES: &str = "Your phone sees this screen";
/// The same while the phone is the user's mouse and keyboard.
pub const PHONE_CONTROLS: &str = "Your phone controls this computer";
/// The same two for another computer of the user's. Its name comes after.
pub const COMPUTER_SEES: &str = "Your other computer sees this screen";
pub const COMPUTER_CONTROLS: &str = "Your other computer controls this computer";
/// Another device of the user's looks at files here (12zj).
pub const FILES_SEEN: &str = "Your other device reads files here";
pub const FILES: &str = "📁 ";
/// Before other words while it is on.
pub const PHONE: &str = "📱 ";
pub const COMPUTER: &str = "🖥 ";
pub const PAUSED: &str = "Over to you";
pub const STOPPED: &str = "Stopped";
pub const ASKING: &str = "Shall I do this?";
pub const CONFIRM: &str = "Confirm";
pub const CANCEL: &str = "Cancel";
pub const RESUME: &str = "Resume";
pub const DO_IT: &str = "Now do it";
pub const EMPTY_BOX: &str = "What can I do for you?";
pub const ONLY_A_TEST: &str = "This is only a test. Use \"start\" to get an answer.";
pub const NO_KEYBOARD: &str = "I could not take the keyboard.";
/// On the bar, while the box beside our cursor says the rest.
pub const YOUR_TURN: &str = "Your turn";
pub const PROBLEM: &str = "I need your help";
pub const STUCK_WINDOW: &str = "My window stopped answering, so I stopped.";

/// The name of a button without its keys, such as "(Ctrl-Enter)", and without
/// letters that hide or turn others. It comes from a page or a program.
fn tidy(name: &str) -> String {
    let name = match name.split_once('(') {
        Some((name, keys)) if keys.contains("Ctrl") => name,
        _ => name,
    };
    name.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .filter(|c| {
            !matches!(c, '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}')
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn small_start(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(letters).collect()
    })
}

/// What will happen, as the box beside the target says it: "Tab to send",
/// "Click here to delete". `what` is the question, such as `Click "Send"`.
pub fn question(what: &str, tab: bool) -> String {
    let name = what
        .strip_prefix("Click \"")
        .and_then(|rest| rest.strip_suffix('"'))
        .map(tidy);
    let does = match name {
        Some(name) if risk::says_what_it_does(&name) => small_start(&name),
        Some(name) => format!("press \"{name}\""),
        None => small_start(&tidy(what)),
    };
    format!("{} to {does}", if tab { "Tab" } else { "Click here" })
}

pub const HEARD_NOTHING: &str = "I did not hear any words.";
/// Said once when words came while another app played sound.
pub const SAY_NAME: &str = "Sound is playing, so say \"Mikuda\" first.";
pub const NO_MICROPHONE: &str =
    "I cannot hear your microphone. Is it plugged in, and am I allowed to use it?";
pub const WRITING_OVER: &str = "I stopped writing.";
pub const WRITING_IDLE: &str = "I heard nothing for two minutes, so I stopped writing.";
pub const NO_EARS: &str = "My ears stopped working. Try again.";
pub const NO_VOICE: &str = "I lost my voice, so I only write.";
/// Voice ID.
pub const ONLY_MINE: &str = "I only answer to my user's voice.";
pub const NOT_SURE: &str = "I'm not sure that was you. Say it again, or tap the talk key.";
pub const CANNOT_CHECK: &str = "I cannot check whose voice that is. Tap the talk key, or type.";
pub const NO_KEY: &str = "Another program is using the talk key.";

#[cfg(test)]
mod tests {
    use super::question;

    #[test]
    fn a_question_says_what_to_press_and_what_happens() {
        for (what, tab, says) in [
            ("Click \"Send\"", true, "Tab to send"),
            ("Click \"Send (Ctrl-Enter)\"", true, "Tab to send"),
            ("Click \"Reply all\"", true, "Tab to reply all"),
            ("Click \"Delete\"", false, "Click here to delete"),
            ("Click \"Next\"", false, "Click here to press \"Next\""),
            // What a name really says is never left out.
            (
                "Click \"Send (to everyone)\"",
                true,
                "Tab to send (to everyone)",
            ),
            ("Click \"Se\u{202e}nd\nnow\"", true, "Tab to send now"),
            ("Move the file", false, "Click here to move the file"),
        ] {
            assert_eq!(question(what, tab), says);
        }
    }
}
