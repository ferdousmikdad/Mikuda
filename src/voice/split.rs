//! When someone starts and stops talking, judged by loudness alone.

use std::collections::VecDeque;

/// Everything is counted in pieces of 20 ms.
const START: usize = 2;
/// Kept from before the start, or a soft "h" is lost.
const BEFORE: usize = 10;
/// After this much quiet the sentence may be over.
const PAUSE: usize = 10;
/// After this much it is. People breathe for half a second.
const END: usize = 40;
/// Less real sound than this is a knock.
const KNOCK: usize = 8;
const LONGEST: usize = 750;
/// The same two in milliseconds, for `mikuda try speed`.
pub const PAUSE_MS: f32 = PAUSE as f32 * 20.0;
pub const END_MS: f32 = END as f32 * 20.0;
/// How much of the past says how loud the room is.
const ROOM: usize = 250;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Began,
    /// Maybe over: worth turning into text already.
    Pause,
    /// It was only a pause.
    GoesOn,
    /// Over. [`Splitter::sound`] has it until the next one begins.
    End,
    /// It was only a knock.
    Nothing,
}

/// How loud a piece is, from 0 to 1.
pub fn loudness(piece: &[f32]) -> f32 {
    let sum: f32 = piece.iter().map(|s| s * s).sum();
    (sum / piece.len().max(1) as f32).sqrt()
}

/// The quiet part of some loudness values: speech has gaps, a fan has none.
fn quiet_part(levels: impl Iterator<Item = f32>) -> f32 {
    let mut levels: Vec<f32> = levels.collect();
    if levels.is_empty() {
        return 0.0;
    }
    let at = levels.len() / 7;
    *levels.select_nth_unstable_by(at, f32::total_cmp).1
}

#[derive(Default)]
pub struct Splitter {
    levels: VecDeque<f32>,
    before: VecDeque<Vec<f32>>,
    sound: Vec<f32>,
    talking: bool,
    /// Loud pieces in a row, before the start.
    rising: usize,
    /// Pieces so far, the loud ones, and the quiet ones at the end.
    count: usize,
    loud: usize,
    quiet: usize,
}

impl Splitter {
    pub fn talking(&self) -> bool {
        self.talking
    }

    /// What was said, so far or last.
    pub fn sound(&self) -> &[f32] {
        &self.sound
    }

    /// Keep only the last `count` samples of what is being said.
    pub fn keep_last(&mut self, count: usize) {
        let extra = self.sound.len().saturating_sub(count);
        self.sound.drain(..extra);
    }

    /// Forget what is being said, but not the room.
    pub fn forget(&mut self) {
        self.talking = false;
        self.rising = 0;
        self.before.clear();
        self.sound.clear();
    }

    pub fn push(&mut self, piece: &[f32]) -> Option<Step> {
        let level = loudness(piece);
        self.levels.push_back(level);
        if self.levels.len() > ROOM {
            self.levels.pop_front();
        }
        let room = quiet_part(self.levels.iter().copied());
        if !self.talking {
            self.before.push_back(piece.to_vec());
            if self.before.len() > BEFORE + START {
                self.before.pop_front();
            }
            let clear = level > (room * 3.0).max(room + 0.004);
            self.rising = if clear { self.rising + 1 } else { 0 };
            if self.rising < START {
                return None;
            }
            self.talking = true;
            self.sound = self.before.drain(..).flatten().collect();
            (self.count, self.loud, self.quiet) = (START, START, 0);
            self.rising = 0;
            return Some(Step::Began);
        }
        self.sound.extend_from_slice(piece);
        self.count += 1;
        // Once started, softer sound counts too: the soft ends of words.
        let heard = level > (room * 1.8).max(room + 0.002);
        let paused = self.quiet >= PAUSE;
        if heard {
            self.loud += 1;
            self.quiet = 0;
        } else {
            self.quiet += 1;
        }
        if self.count >= LONGEST || self.quiet >= END {
            self.talking = false;
            return Some(if self.loud < KNOCK {
                Step::Nothing
            } else {
                Step::End
            });
        }
        if self.loud < KNOCK {
            return None;
        }
        if heard && paused {
            Some(Step::GoesOn)
        } else if self.quiet == PAUSE {
            Some(Step::Pause)
        } else {
            None
        }
    }
}

/// Whether somebody spoke in this recording. Silence must not go to Whisper,
/// which makes up words for it.
pub fn has_speech(sound: &[f32]) -> bool {
    let levels: Vec<f32> = sound.chunks(crate::system::PIECE).map(loudness).collect();
    let room = quiet_part(levels.iter().copied());
    let needed = (room * 2.0).max(0.004);
    levels.iter().filter(|level| **level > needed).count() >= KNOCK
}

/// The part where somebody speaks, without the quiet before and after it.
pub fn spoken(sound: &[f32]) -> &[f32] {
    use crate::system::PIECE;
    let levels: Vec<f32> = sound.chunks(PIECE).map(loudness).collect();
    let needed = (quiet_part(levels.iter().copied()) * 1.8).max(0.003);
    let loud = |level: &f32| *level > needed;
    let ends = levels
        .iter()
        .position(loud)
        .zip(levels.iter().rposition(loud));
    match ends {
        Some((first, last)) => &sound[first * PIECE..((last + 1) * PIECE).min(sound.len())],
        None => sound,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::hum;
    use crate::system::PIECE;

    /// Push this many pieces, and give every step with its place.
    fn feed(ears: &mut Splitter, level: f32, count: usize) -> Vec<(usize, Step)> {
        (0..count)
            .filter_map(|n| Some((n, ears.push(&hum(level))?)))
            .collect()
    }

    #[test]
    fn a_sentence_begins_pauses_and_ends() {
        let mut ears = Splitter::default();
        assert!(feed(&mut ears, 0.001, 100).is_empty());
        assert_eq!(feed(&mut ears, 0.05, 30), [(1, Step::Began)]);
        assert_eq!(feed(&mut ears, 0.001, 20), [(9, Step::Pause)]);
        assert_eq!(feed(&mut ears, 0.05, 10), [(0, Step::GoesOn)]);
        assert_eq!(
            feed(&mut ears, 0.001, 40),
            [(9, Step::Pause), (39, Step::End)]
        );
        // 200 ms from before are kept.
        assert_eq!(ears.sound().len(), (10 + 30 + 20 + 10 + 40) * PIECE);
    }

    #[test]
    fn a_knock_and_a_fan_are_not_speech() {
        let mut ears = Splitter::default();
        feed(&mut ears, 0.001, 100);
        feed(&mut ears, 0.3, 4);
        assert_eq!(feed(&mut ears, 0.001, 60), [(39, Step::Nothing)]);
        // A fan starts. It may be heard once, and then belongs to the room.
        feed(&mut ears, 0.02, 400);
        assert!(!ears.talking());
        assert!(feed(&mut ears, 0.02, 400).is_empty());
        assert_eq!(feed(&mut ears, 0.1, 5), [(1, Step::Began)]);
    }

    #[test]
    fn soft_ends_of_words_stay() {
        let mut ears = Splitter::default();
        feed(&mut ears, 0.001, 100);
        feed(&mut ears, 0.05, 20);
        assert!(feed(&mut ears, 0.0035, 30).is_empty());
        assert!(ears.talking());
    }

    #[test]
    fn nobody_talks_forever() {
        let mut ears = Splitter::default();
        feed(&mut ears, 0.001, 200);
        let mut ended = false;
        for _ in 0..200 {
            ended |= feed(&mut ears, 0.05, 4).iter().any(|s| s.1 == Step::End);
            ended |= feed(&mut ears, 0.001, 2).iter().any(|s| s.1 == Step::End);
        }
        assert!(ended);
    }

    #[test]
    fn a_recording_of_silence_is_known() {
        let long = |level: f32, count| hum(level).repeat(count);
        assert!(!has_speech(&long(0.001, 50)));
        assert!(!has_speech(&long(0.02, 50)), "a fan");
        let mut spoken = long(0.001, 20);
        spoken.extend(long(0.05, 30));
        assert!(has_speech(&spoken));
        assert!(!has_speech(&[]));
        // Only the spoken part is compared with the user's voice.
        spoken.extend(long(0.001, 40));
        assert_eq!(super::spoken(&spoken).len(), 30 * PIECE);
        assert!(super::spoken(&[]).is_empty());
    }
}
