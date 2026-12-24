//! Fun faces: headphones while a song plays, happy, dancing, sleepy and cool.
//! Only the look changes: they never act, and real work always comes first.
//! See `docs/describe/character-and-bar.md`, section 2b.
use std::time::Duration;

/// A fun face, shown only while Mikuda is idle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fun {
    /// Headphones on, happy eyes, a little dance to the beat.
    Music,
    /// Smiling eyes and pink cheeks.
    Happy,
    /// Happy eyes, swinging side to side, notes about.
    Dance,
    /// Eyes nearly shut, Z's floating up.
    Sleepy,
    /// Sunglasses.
    Cool,
}

pub const ALL: [Fun; 5] = [Fun::Music, Fun::Happy, Fun::Dance, Fun::Sleepy, Fun::Cool];

/// Sound must play this long before the headphones go on.
const MUSIC_AFTER: Duration = Duration::from_secs(4);
/// And stop this long before they come off: songs have quiet parts.
const MUSIC_GONE: Duration = Duration::from_secs(8);
/// After a minute of music Mikuda dances for a while each minute.
const DANCE_AFTER: Duration = Duration::from_secs(60);
const DANCE_EACH: Duration = Duration::from_secs(60);
const DANCE_FOR: Duration = Duration::from_secs(15);
/// Happy for a moment after work went well.
const HAPPY_AFTER_DONE: Duration = Duration::from_secs(5);
/// Nobody used Mikuda for this long: it gets sleepy.
pub const SLEEPY_AFTER: Duration = Duration::from_secs(10 * 60);

impl Fun {
    /// Its name, for the app window's pictures.
    pub fn name(self) -> &'static str {
        match self {
            Self::Music => "music",
            Self::Happy => "happy",
            Self::Dance => "dance",
            Self::Sleepy => "sleepy",
            Self::Cool => "cool",
        }
    }

    /// What the bar says when it starts by itself.
    pub fn note(self) -> &'static str {
        match self {
            Self::Music => "Vibing to your song 🎶",
            Self::Happy => "Yay! 😊",
            Self::Dance => "Let's dance! 💃",
            Self::Sleepy => "Zzz… call me when you need me",
            Self::Cool => "Feeling cool 😎",
        }
    }

    /// How long it stays when asked for.
    fn lasts(self) -> Duration {
        Duration::from_secs(match self {
            Self::Happy => 6,
            Self::Dance => 12,
            Self::Cool => 30,
            Self::Music | Self::Sleepy => 20,
        })
    }
}

/// A fun face asked for in words, and the answer. Only short, whole
/// sentences: "dance and open Chrome" is not one.
pub fn asked(request: &str) -> Option<(Fun, &'static str)> {
    let words = crate::instant::words::words(request);
    let words = words
        .trim_end_matches(" for me")
        .trim_end_matches(" mikuda");
    let fun = match words {
        "dance"
        | "dance now"
        | "do a dance"
        | "show me a dance"
        | "show me your dance"
        | "show your dance"
        | "dance mode"
        | "নাচো"
        | "নাচ"
        | "নাচ দেখাও" => Fun::Dance,
        "be cool"
        | "look cool"
        | "act cool"
        | "put on sunglasses"
        | "put on your sunglasses"
        | "wear sunglasses"
        | "wear your sunglasses"
        | "sunglasses"
        | "sunglass mode"
        | "sunglasses mode"
        | "cool mode"
        | "সানগ্লাস পরো" => Fun::Cool,
        "thank you"
        | "thanks"
        | "thank you so much"
        | "thank you very much"
        | "many thanks"
        | "dhonnobad"
        | "thanks a lot"
        | "good job"
        | "well done"
        | "great job"
        | "nice work"
        | "good boy"
        | "you are the best"
        | "you're the best"
        | "i love you"
        | "happy mode"
        | "be happy"
        | "ধন্যবাদ"
        | "থ্যাংক ইউ" => Fun::Happy,
        "go to sleep" | "sleep" | "take a nap" | "sleepy mode" | "ঘুমাও" => Fun::Sleepy,
        _ => return None,
    };
    let answer = match (fun, words) {
        (Fun::Dance, _) => "Let's dance! 💃",
        (Fun::Cool, _) => "Feeling cool 😎",
        (Fun::Sleepy, _) => "Zzz… call me when you need me.",
        (_, "happy mode" | "be happy") => "Yay! 😊",
        _ => "You're welcome! 😊",
    };
    Some((fun, answer))
}

/// What Mikuda remembers to choose a fun face.
#[derive(Clone, Copy, Debug, Default)]
pub struct Moments {
    /// Asked for in words, and when.
    pub asked: Option<(Fun, Duration)>,
    /// Since when other sound plays, and when it was last heard.
    pub sound: Option<(Duration, Duration)>,
    /// When work last went well.
    pub done: Option<Duration>,
    /// When Mikuda was last used or touched.
    pub used: Duration,
}

impl Moments {
    /// Other sound is playing now, or not.
    pub fn heard(&mut self, playing: bool, now: Duration) {
        self.sound = match (self.sound, playing) {
            (Some((since, _)), true) => Some((since, now)),
            (None, true) => Some((now, now)),
            (Some((since, last)), false) if now.saturating_sub(last) < MUSIC_GONE => {
                Some((since, last))
            }
            (_, false) => None,
        };
    }

    /// Since when music plays, if it played long enough to count.
    fn music(&self, now: Duration) -> Option<Duration> {
        let (since, _) = self.sound?;
        (now.saturating_sub(since) >= MUSIC_AFTER).then_some(since + MUSIC_AFTER)
    }

    /// Whether the headphones are on.
    pub fn headphones(&self, now: Duration) -> bool {
        self.music(now).is_some()
    }

    /// Mikuda is busy: it does not get sleepy.
    pub fn busy(&mut self, now: Duration) {
        self.used = now;
    }

    /// The user turned to Mikuda: it wakes up, even if it was sent to sleep.
    pub fn woke(&mut self, now: Duration) {
        self.used = now;
        if self.asked.is_some_and(|(fun, _)| fun == Fun::Sleepy) {
            self.asked = None;
        }
    }

    /// The fun face to show now, while idle.
    pub fn pick(&self, now: Duration) -> Option<Fun> {
        if let Some((fun, at)) = self.asked
            && now.saturating_sub(at) < fun.lasts()
        {
            return Some(fun);
        }
        if self
            .done
            .is_some_and(|at| now.saturating_sub(at) < HAPPY_AFTER_DONE)
        {
            return Some(Fun::Happy);
        }
        if let Some(since) = self.music(now) {
            let heard = now.saturating_sub(since);
            let dancing = heard >= DANCE_AFTER
                && (heard - DANCE_AFTER).as_secs() % DANCE_EACH.as_secs() < DANCE_FOR.as_secs();
            return Some(if dancing { Fun::Dance } else { Fun::Music });
        }
        (now.saturating_sub(self.used) >= SLEEPY_AFTER).then_some(Fun::Sleepy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn only_whole_short_sentences_ask_for_a_face() {
        assert_eq!(asked("Mikuda, dance!").map(|a| a.0), Some(Fun::Dance));
        assert_eq!(asked("let's dance").map(|a| a.0), Some(Fun::Dance));
        assert_eq!(asked("Be cool.").map(|a| a.0), Some(Fun::Cool));
        assert_eq!(
            asked("put on your sunglasses").map(|a| a.0),
            Some(Fun::Cool)
        );
        assert_eq!(asked("Thank you!").map(|a| a.0), Some(Fun::Happy));
        assert_eq!(asked("ধন্যবাদ").map(|a| a.0), Some(Fun::Happy));
        assert_eq!(asked("নাচো").map(|a| a.0), Some(Fun::Dance));
        assert_eq!(asked("go to sleep").map(|a| a.0), Some(Fun::Sleepy));
        assert_eq!(asked("thank you").map(|a| a.1), Some("You're welcome! 😊"));
        for not in [
            "dance and open chrome",
            "find a dance video",
            "thanks, now open youtube",
            "buy sunglasses",
            "put my pc to sleep",
            "sleep the computer",
        ] {
            assert_eq!(asked(not), None, "{not}");
        }
    }

    #[test]
    fn an_asked_face_stays_a_while() {
        let moments = Moments {
            asked: Some((Fun::Dance, secs(100))),
            used: secs(100),
            ..Moments::default()
        };
        assert_eq!(moments.pick(secs(105)), Some(Fun::Dance));
        assert_eq!(moments.pick(secs(113)), None);
    }

    #[test]
    fn headphones_go_on_after_some_seconds_of_sound_and_stay_through_quiet_parts() {
        let mut moments = Moments {
            used: secs(0),
            ..Moments::default()
        };
        moments.heard(true, secs(10));
        assert_eq!(moments.pick(secs(12)), None);
        moments.heard(true, secs(15));
        assert_eq!(moments.pick(secs(15)), Some(Fun::Music));
        // A quiet part of the song.
        moments.heard(false, secs(18));
        assert_eq!(moments.pick(secs(18)), Some(Fun::Music));
        moments.heard(false, secs(24));
        assert_eq!(moments.pick(secs(24)), None);
    }

    #[test]
    fn after_a_minute_of_music_it_dances_now_and_then() {
        let mut moments = Moments::default();
        moments.heard(true, secs(0));
        moments.heard(true, secs(30));
        assert_eq!(moments.pick(secs(30)), Some(Fun::Music));
        moments.heard(true, secs(70));
        assert_eq!(moments.pick(secs(70)), Some(Fun::Dance));
        moments.heard(true, secs(90));
        assert_eq!(moments.pick(secs(90)), Some(Fun::Music));
        moments.heard(true, secs(126));
        assert_eq!(moments.pick(secs(126)), Some(Fun::Dance));
    }

    #[test]
    fn happy_after_work_then_sleepy_when_unused_until_used_again() {
        let mut moments = Moments {
            done: Some(secs(100)),
            used: secs(100),
            ..Moments::default()
        };
        assert_eq!(moments.pick(secs(102)), Some(Fun::Happy));
        assert_eq!(moments.pick(secs(110)), None);
        let late = secs(100) + SLEEPY_AFTER;
        assert_eq!(moments.pick(late), Some(Fun::Sleepy));
        moments.woke(late);
        assert_eq!(moments.pick(late), None);
        // Music wakes it up too.
        let later = late + SLEEPY_AFTER;
        assert_eq!(moments.pick(later), Some(Fun::Sleepy));
        moments.heard(true, later);
        moments.heard(true, later + secs(5));
        assert_eq!(moments.pick(later + secs(5)), Some(Fun::Music));
    }

    #[test]
    fn being_used_ends_an_asked_sleep() {
        let mut moments = Moments {
            asked: Some((Fun::Sleepy, secs(5))),
            ..Moments::default()
        };
        assert_eq!(moments.pick(secs(6)), Some(Fun::Sleepy));
        moments.woke(secs(7));
        assert_eq!(moments.pick(secs(8)), None);
    }
}
