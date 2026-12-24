//! Small everyday things that need no brain and no look at the screen: the
//! time, the day, the battery, a sum, a greeting, the sound and the song.
use super::timers::number;
use crate::{
    life::when::{self, Moment},
    system::{Media, System, Volume},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Everyday {
    Time,
    Day,
    Battery,
    /// Only an answer, ready to say.
    Say(String),
    Sound(Volume),
    Song(Song),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Song {
    Pause,
    Play,
    Next,
    Previous,
}

const CAN: &str = "I open apps and pages, click and type for you, search, set timers and \
                   reminders, find files, write what you say, and keep your day. Say it in \
                   your own words. Say \"what can I change\" for my settings.";

/// `words` are lowercase with no polite parts.
pub fn read(words: &str) -> Option<Everyday> {
    let words = words.strip_suffix(" mikuda").unwrap_or(words);
    let say = |text: &str| Some(Everyday::Say(text.into()));
    match words {
        "what time is it"
        | "what's the time"
        | "what is the time"
        | "tell me the time"
        | "the time"
        | "time"
        | "what time is it here"
        | "current time" => Some(Everyday::Time),
        "what day is it"
        | "what day is it today"
        | "what day is today"
        | "what is the date"
        | "what's the date"
        | "what is the date today"
        | "what's the date today"
        | "what is today's date"
        | "what's today's date"
        | "what date is it"
        | "what is the day today"
        | "today's date" => Some(Everyday::Day),
        "how is the battery"
        | "how's the battery"
        | "how much battery is left"
        | "how much battery do i have"
        | "battery"
        | "battery level"
        | "what is the battery level"
        | "what is my battery"
        | "is it charging" => Some(Everyday::Battery),
        "hello" | "hi" | "hey" | "hello there" | "hi there" => say("Hello! What can I do for you?"),
        "good morning" => say("Good morning! What can I do for you?"),
        "good afternoon" => say("Good afternoon! What can I do for you?"),
        "good evening" => say("Good evening! What can I do for you?"),
        "good night" => say("Good night!"),
        "how are you" | "how are you doing" | "how are you today" => {
            say("I am fine, thank you! What can I do for you?")
        }
        "who are you" | "what are you" | "what is your name" | "what's your name" => {
            say("I am Mikuda, your helper on this computer.")
        }
        "what can you do" | "what can i say" | "what can i ask you" | "help" | "help me" => {
            say(CAN)
        }
        // While something runs or is said, these stop it before they get here.
        "never mind" | "nevermind" | "nothing" | "stop" | "be quiet" | "shut up" => say("Okay."),
        "set a timer" | "set timer" | "start a timer" | "timer" => {
            say("For how long? Say, for example, \"timer 10 minutes\".")
        }
        "stop listening" | "stop listening to me" => {
            say("Say \"turn off the wake word\", and I stop listening for my name.")
        }
        "delete my history" | "clear my history" => {
            say("To delete all I keep about our work, say \"forget everything\".")
        }
        "volume up"
        | "turn up the volume"
        | "turn the volume up"
        | "turn it up"
        | "louder"
        | "make it louder"
        | "increase the volume"
        | "raise the volume"
        | "sound up" => Some(Everyday::Sound(Volume::Up)),
        "volume down"
        | "turn down the volume"
        | "turn the volume down"
        | "turn it down"
        | "quieter"
        | "make it quieter"
        | "decrease the volume"
        | "lower the volume"
        | "reduce the volume"
        | "sound down" => Some(Everyday::Sound(Volume::Down)),
        "mute" | "mute the sound" | "mute the computer" | "mute the volume" | "sound off"
        | "turn off the sound" | "turn the sound off" => Some(Everyday::Sound(Volume::Mute)),
        "unmute"
        | "unmute the sound"
        | "unmute the computer"
        | "unmute the volume"
        | "sound on"
        | "turn on the sound"
        | "turn the sound on" => Some(Everyday::Sound(Volume::Unmute)),
        "pause the music" | "pause music" | "pause the song" | "pause this song"
        | "stop the music" | "stop music" | "stop the song" => Some(Everyday::Song(Song::Pause)),
        "play music" | "play the music" | "resume the music" | "resume music"
        | "resume the song" | "play the song" | "continue the music" => {
            Some(Everyday::Song(Song::Play))
        }
        "next song" | "play the next song" | "skip this song" | "skip the song" | "next track"
        | "play next song" => Some(Everyday::Song(Song::Next)),
        "previous song" | "play the previous song" | "last song" | "previous track" => {
            Some(Everyday::Song(Song::Previous))
        }
        _ if no_time(words) => {
            say("When? Say it again with a time, such as \"at 6 pm\" or \"in 20 minutes\".")
        }
        _ => level(words)
            .map(|level| Everyday::Sound(Volume::To(level)))
            .or_else(|| sum(words).map(Everyday::Say)),
    }
}

/// "remind me to pay the rent", with no word about when.
fn no_time(words: &str) -> bool {
    const WHEN: [&str; 21] = [
        "when", "if", "after", "before", "every", "each", "next", "on", "at", "in", "by", "until",
        "later", "tonight", "today", "tomorrow", "daily", "weekly", "soon", "once", "while",
    ];
    words.strip_prefix("remind me to ").is_some_and(|what| {
        !what
            .split(' ')
            .any(|word| WHEN.contains(&word) || word.starts_with(|c: char| c.is_ascii_digit()))
    })
}

/// "set the volume to 50", "volume 30 percent".
fn level(words: &str) -> Option<u8> {
    let rest = [
        "set the volume to ",
        "set volume to ",
        "set the volume at ",
        "turn the volume to ",
        "volume to ",
        "volume ",
    ]
    .iter()
    .find_map(|start| words.strip_prefix(start))?;
    let rest = rest.trim_end_matches(" percent").trim_end_matches('%');
    if rest == "zero" {
        return Some(0);
    }
    number(rest)
        .and_then(|level| u8::try_from(level).ok())
        .filter(|level| *level <= 100)
}

/// "what is 25 times 4": two numbers and one thing to do with them. Longer
/// ones go to the brain.
fn sum(words: &str) -> Option<String> {
    let asked = ["what is ", "what's ", "how much is ", "calculate "]
        .iter()
        .find_map(|start| words.strip_prefix(start))
        .unwrap_or(words);
    const DO: [(&str, &str); 11] = [
        (" percent of ", "% of"),
        ("% of ", "% of"),
        (" multiplied by ", "times"),
        (" times ", "times"),
        (" x ", "times"),
        (" * ", "times"),
        (" plus ", "plus"),
        (" + ", "plus"),
        (" minus ", "minus"),
        (" - ", "minus"),
        (" divided by ", "divided by"),
    ];
    // Whisper writes "times four" as "times for".
    let four = asked.strip_suffix(" for").map(|rest| format!("{rest} 4"));
    let asked = four.as_deref().unwrap_or(asked);
    let (left, right, what) = DO.iter().find_map(|(sign, what)| {
        let (left, right) = asked.split_once(sign)?;
        Some((value(left)?, value(right)?, *what))
    })?;
    let made = match what {
        "% of" => left / 100.0 * right,
        "times" => left * right,
        "plus" => left + right,
        "minus" => left - right,
        _ if right == 0.0 => return Some("Nothing can be divided by zero.".into()),
        _ => left / right,
    };
    let joint = if what == "% of" { "" } else { " " };
    Some(format!(
        "{}{joint}{what} {} is {}.",
        shown(left),
        shown(right),
        shown(made)
    ))
}

/// "2 400" is how "2,400" is left after the commas went.
fn value(said: &str) -> Option<f64> {
    let said = said.trim();
    let parts: Vec<&str> = said.split(' ').collect();
    let thousands = parts.len() > 1
        && (1..=3).contains(&parts[0].len())
        && parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit()))
        && parts[1..].iter().all(|p| p.len() == 3);
    let joined = if thousands {
        parts.concat()
    } else {
        said.to_owned()
    };
    let digits = joined.starts_with(|c: char| c.is_ascii_digit())
        && joined.len() <= 12
        && joined.chars().all(|c| c.is_ascii_digit() || c == '.');
    if digits {
        return joined.parse().ok();
    }
    // "a" is 1 for a timer, but not in a sum.
    if said == "a" || said == "an" {
        return None;
    }
    number(said).map(|n| n as f64)
}

fn shown(value: f64) -> String {
    let text = format!("{value:.4}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// What only needs the clock or the battery. `None`: this system cannot say.
pub fn told(asked: &Everyday, system: &dyn System) -> Option<String> {
    match asked {
        Everyday::Time => {
            let now = Moment::now(system)?;
            Some(format!("It is {}.", when::say_time(now.minute())))
        }
        Everyday::Day => Some(format!(
            "Today is {}.",
            when::say_date(Moment::now(system)?.day)
        )),
        Everyday::Battery => {
            let (level, charging) = system.battery()?;
            Some(format!(
                "The battery is at {level} percent{}.",
                if charging { " and charging" } else { "" }
            ))
        }
        Everyday::Say(text) => Some(text.clone()),
        Everyday::Sound(_) | Everyday::Song(_) => None,
    }
}

/// Which button of the player does this now, or why none does. `None`: no
/// song is known here, so the brain may look.
pub fn button(song: Song, system: &dyn System) -> Option<Result<Media, String>> {
    let playing = system.now_playing(false).filter(|song| !song.only_name)?;
    Some(match song {
        // The button turns it over, so pause must never start a song.
        Song::Pause if playing.paused => Err("The song is paused already.".into()),
        Song::Play if !playing.paused => Err("The song plays already.".into()),
        Song::Pause | Song::Play => Ok(Media::PlayPause),
        Song::Next => Ok(Media::Next),
        Song::Previous => Ok(Media::Previous),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(words: &str) -> String {
        match read(words) {
            Some(Everyday::Say(text)) => text,
            other => format!("{other:?}"),
        }
    }

    #[test]
    fn sums_are_done_here() {
        for (asked, answer) in [
            ("what is 25 times 4", "25 times 4 is 100."),
            ("what is 15 percent of 2400", "15% of 2400 is 360."),
            ("what is 15 percent of 2 400", "15% of 2400 is 360."),
            ("what's 12 + 30", "12 plus 30 is 42."),
            ("calculate 10 divided by 4", "10 divided by 4 is 2.5."),
            ("twenty five minus five", "25 minus 5 is 20."),
            ("what is 0.1 plus 0.2", "0.1 plus 0.2 is 0.3."),
            ("what is 25 times for", "25 times 4 is 100."),
            ("5 divided by 0", "Nothing can be divided by zero."),
        ] {
            assert_eq!(said(asked), answer, "{asked}");
        }
        for no in [
            "what is 2 plus 2 times 3",
            "what is love",
            "10 minus the tax",
            "what is a times b",
            "play the video 3 times 2024 remix",
        ] {
            assert_eq!(read(no), None, "{no}");
        }
    }

    #[test]
    fn the_sound_is_set_only_to_a_clear_level() {
        assert_eq!(
            read("set volume to 50"),
            Some(Everyday::Sound(Volume::To(50)))
        );
        assert_eq!(
            read("volume thirty percent"),
            Some(Everyday::Sound(Volume::To(30)))
        );
        assert_eq!(read("set the volume to 500"), None);
        assert_eq!(read("volume of the box"), None);
    }

    #[test]
    fn longer_requests_are_not_everyday_ones() {
        for no in [
            "what time is it in london",
            "what time is my meeting",
            "help me write a mail",
            "hello world in rust",
            "play music by queen",
            "mute my microphone",
            "remind me to call mom when I get home",
            "remind me to call mom next week",
            "yes",
            "no",
        ] {
            assert_eq!(read(no), None, "{no}");
        }
    }
}
