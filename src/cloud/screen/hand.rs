//! The user's phone as their mouse and keyboard (`safety.md` 12zh). Every
//! press goes through the guard, which takes it all away the moment a real
//! hand touches this computer.

use std::time::Duration;

use serde_json::Value;

use super::frames::{CHANGED, Frame, Frames};
use crate::{
    guard::{Grip, Guard},
    input::{Button, Input, Key, combination},
    screen::{Monitor, Rect},
    sight::{self, Eyes},
    system::{Front, System, WindowAction},
};

/// Longer texts come in pieces.
const LETTERS: usize = 400;
const KEYS: usize = 4;
const STEPS: i32 = 20;
const LETTER_GAP: Duration = Duration::from_millis(6);
/// A second tap at the same place within so long is a double click.
const DOUBLE: Duration = Duration::from_millis(700);
/// While it drags, the phone says so all the time. Silent for so long, and
/// the button is let go.
const HOLD: Duration = Duration::from_secs(2);

const PRIVATE: &str = "That window is private. Use it at the computer.";
const OURS: &str = "Mikuda's own window can only be used at the computer.";
const SECRET: &str = "A password is asked there. Type it at the computer.";
const NOTHING: &str = "No window is in front there.";
const ADMIN: &str = "That window runs as administrator, so it cannot be used from here.";
const LOCKS: &str = "That would lock you out. Do it at the computer.";
const BROKEN: &str = "That came broken from the phone.";
const NOT_YOURS: &str = "Your phone does not control this computer.";

pub struct Hand<'a> {
    system: &'a dyn System,
    guard: &'a Guard,
    eyes: &'a Eyes,
    grip: Option<Grip>,
    /// The left button is down, and when the phone last said so.
    holds: Option<Duration>,
    tapped: Option<(Duration, (i32, i32), Option<String>)>,
    /// When the phone last did something.
    pub touched: Option<Duration>,
}

impl Drop for Hand<'_> {
    fn drop(&mut self) {
        self.give_back();
    }
}

fn point(word: &Value) -> Option<(f32, f32)> {
    let part = |at: usize| word[at].as_f64().filter(|part| (0.0..=1.0).contains(part));
    Some((part(0)? as f32, part(1)? as f32))
}

impl<'a> Hand<'a> {
    pub fn new(system: &'a dyn System, guard: &'a Guard, eyes: &'a Eyes) -> Self {
        Self {
            system,
            guard,
            eyes,
            grip: None,
            holds: None,
            tapped: None,
            touched: None,
        }
    }

    pub fn has(&self) -> bool {
        self.grip.is_some()
    }

    pub fn take(&mut self) -> Result<(), String> {
        if self.grip.is_none() {
            self.grip = Some(self.guard.phone_takes()?);
            self.touched = Some(self.system.now());
        }
        Ok(())
    }

    pub fn give_back(&mut self) {
        (self.holds, self.tapped) = (None, None);
        if let Some(grip) = self.grip.take() {
            self.guard.phone_lets_go(grip);
        }
    }

    /// Once, when somebody at the computer or the guard took it away.
    pub fn lost(&mut self) -> Option<&'static str> {
        let why = self.guard.phone_has(self.grip?).err()?;
        self.give_back();
        Some(why)
    }

    /// The line broke, or the phone is silent in the middle of a drag.
    pub fn let_go(&mut self) {
        self.holds = None;
        if let Some(grip) = self.grip {
            self.guard.phone_drops(grip);
        }
    }

    pub fn check_hold(&mut self) {
        let silent = |at: Duration| self.system.now().saturating_sub(at) >= HOLD;
        if self.holds.is_some_and(silent) {
            self.let_go();
        }
    }

    fn send(&self, input: Input) -> Result<(), String> {
        let grip = self.grip.ok_or(NOT_YOURS)?;
        self.guard.phone_sends(grip, input).map_err(Into::into)
    }

    /// One thing the user's finger did. `None` when the word was about
    /// something else; an error says why it was not done.
    pub fn does(
        &mut self,
        word: &Value,
        frames: &Frames,
        monitor: Option<&Monitor>,
    ) -> Option<Result<(), String>> {
        let known = [
            "tap", "down", "move", "up", "scroll", "text", "press", "away",
        ];
        let what = known.into_iter().find(|name| !word[*name].is_null())?;
        if self.grip.is_none() {
            // It may have been on its way when the phone lost it.
            return Some(Ok(()));
        }
        let done = self.act(what, word, frames, monitor);
        if done.is_ok() {
            self.touched = Some(self.system.now());
        }
        Some(done)
    }

    fn act(
        &mut self,
        what: &str,
        word: &Value,
        frames: &Frames,
        monitor: Option<&Monitor>,
    ) -> Result<(), String> {
        let its = &word[what];
        let seen = || frames.on(word["on"].as_u64().unwrap_or(0));
        match what {
            "tap" => self.tap(point(its).ok_or(BROKEN)?, seen()?, frames, word),
            "down" => {
                let place = seen()?;
                let at = point(its).ok_or(BROKEN)?;
                let at = place.monitor.place(at.0, at.1);
                self.sure(place, frames, at)?;
                self.go(at)?;
                self.send(Input::ButtonDown(Button::Left))?;
                self.holds = Some(self.system.now());
                Ok(())
            }
            "move" | "up" => {
                let at = point(its).ok_or(BROKEN)?;
                let at = monitor.ok_or(CHANGED)?.place(at.0, at.1);
                let held = self.holds.is_some();
                if held {
                    self.holds = Some(self.system.now());
                }
                // Over a private window the pointer just stays where it is.
                if self.window_at(at).is_ok() && self.system.pointer() != at {
                    self.send(Input::MoveTo(at.0, at.1))?;
                }
                if what == "up" && held {
                    self.holds = None;
                    self.system.sleep(Duration::from_millis(30));
                    self.send(Input::ButtonUp(Button::Left))?;
                }
                Ok(())
            }
            "scroll" => {
                let at = point(&word["at"]).ok_or(BROKEN)?;
                let at = monitor.ok_or(CHANGED)?.place(at.0, at.1);
                self.window_at(at)?;
                if self.system.pointer() != at {
                    self.go(at)?;
                }
                let steps = its.as_i64().ok_or(BROKEN)? as i32;
                let steps = steps.clamp(-STEPS, STEPS);
                for _ in 0..steps.unsigned_abs() {
                    self.send(Input::Scroll(steps.signum()))?;
                }
                Ok(())
            }
            "text" => {
                let text = its.as_str().filter(|text| text.chars().count() <= LETTERS);
                let text = text.ok_or(BROKEN)?;
                let front = seen()?.front.clone();
                self.may_type(front.as_deref(), true)?;
                for letter in text.chars().filter(|one| *one != '\r') {
                    // Not one letter into a window that jumped in front.
                    self.may_type(front.as_deref(), false)?;
                    match letter {
                        '\n' => self.keys(&[Key::Enter])?,
                        '\t' => self.keys(&[Key::Tab])?,
                        letter if letter.is_control() => {}
                        letter => self.send(Input::Text(letter))?,
                    }
                    self.system.sleep(LETTER_GAP);
                }
                Ok(())
            }
            "press" => {
                let keys = combination(its.as_str().ok_or(BROKEN)?)?;
                let has = |key: Key| keys.contains(&key);
                if keys.len() > KEYS {
                    return Err(BROKEN.into());
                }
                if has(Key::Win) && has(Key::Char('q')) && (has(Key::Ctrl) || has(Key::Shift)) {
                    return Err(LOCKS.into());
                }
                // These lead out of a box for a password.
                let out = keys == [Key::Esc] || keys == [Key::Tab];
                self.may_type(seen()?.front.clone().as_deref(), !out)?;
                self.keys(&keys)
            }
            // With a private window in front nothing is shown and nothing can
            // be tapped. Putting it away is the way back.
            _ => {
                let front = self.system.front().ok_or(NOTHING)?;
                if self.eyes.private(self.system, &front).is_none() {
                    return Ok(());
                }
                let grip = self.grip.ok_or(NOT_YOURS)?;
                self.guard.phone_has(grip)?;
                let done = self.system.window(WindowAction::Minimize, &front.id);
                done.then_some(()).ok_or_else(|| "It did not work.".into())
            }
        }
    }

    fn tap(
        &mut self,
        at: (f32, f32),
        frame: &Frame,
        frames: &Frames,
        word: &Value,
    ) -> Result<(), String> {
        let at = frame.monitor.place(at.0, at.1);
        let now = self.system.now();
        let right = word["button"] == "right";
        let window = self.window_at(at)?;
        // The second tap of a double click: the first one may have changed
        // how it looks there.
        let again = !right
            && self.tapped.as_ref().is_some_and(|(when, place, was)| {
                *place == at && *was == window && now.saturating_sub(*when) <= DOUBLE
            });
        if !again {
            self.sure(frame, frames, at)?;
            self.go(at)?;
        }
        let button = if right { Button::Right } else { Button::Left };
        self.send(Input::ButtonDown(button))?;
        self.system.sleep(Duration::from_millis(20));
        self.send(Input::ButtonUp(button))?;
        self.tapped = (!right && !again).then_some((now, at, window));
        Ok(())
    }

    fn go(&self, at: (i32, i32)) -> Result<(), String> {
        self.guard.phone_aims(at);
        self.send(Input::MoveTo(at.0, at.1))?;
        self.system.sleep(Duration::from_millis(15));
        Ok(())
    }

    fn keys(&self, keys: &[Key]) -> Result<(), String> {
        for key in keys {
            self.send(Input::KeyDown(*key))?;
        }
        self.system.sleep(LETTER_GAP);
        for key in keys.iter().rev() {
            self.send(Input::KeyUp(*key))?;
        }
        Ok(())
    }

    /// The window at a place, when the phone may touch it.
    fn window_at(&self, at: (i32, i32)) -> Result<Option<String>, String> {
        let front = self.system.front();
        let plan = sight::windows_now(self.system, self.eyes, front.as_ref());
        let plan = plan.map_err(|why| {
            if why == sight::UNSURE {
                CHANGED
            } else {
                PRIVATE
            }
        })?;
        self.not_ours(plan.at(at)?)
    }

    fn not_ours(&self, window: Option<(&str, Rect)>) -> Result<Option<String>, String> {
        let Some((id, area)) = window else {
            return Ok(None);
        };
        let window = Front {
            id: id.into(),
            app: String::new(),
            title: String::new(),
            area,
            elevated: false,
        };
        if self.system.is_ours(&window) {
            return Err(OURS.into());
        }
        Ok(Some(window.id))
    }

    /// Whether at this place there still is what the user saw.
    fn sure(&self, frame: &Frame, frames: &Frames, at: (i32, i32)) -> Result<(), String> {
        let system = self.system;
        if !system.monitors()?.contains(&frame.monitor) {
            return Err(CHANGED.into());
        }
        let front = system.front();
        let now = frame.look_again(system, self.eyes, front.as_ref())?;
        match now.hidden.as_deref() {
            None => {}
            Some(sight::UNSURE) => return Err(CHANGED.into()),
            Some(_) => return Err(PRIVATE.into()),
        }
        self.not_ours(now.plan.at(at)?)?;
        frames.same_at(frame, &now, at, system.now())
    }

    /// Whether letters may go to the window in front, which must be the one
    /// the user saw. `all` also looks at the box they go to.
    fn may_type(&self, saw: Option<&str>, all: bool) -> Result<(), String> {
        let system = self.system;
        let front = system.front().ok_or(NOTHING)?;
        if saw != Some(front.id.as_str()) {
            return Err(CHANGED.into());
        }
        if system.is_ours(&front) {
            return Err(OURS.into());
        }
        if front.elevated {
            return Err(ADMIN.into());
        }
        let private = if all {
            self.eyes.private(system, &front)
        } else {
            self.eyes.private_by_title(system, &front)
        };
        if private.is_some() {
            return Err(PRIVATE.into());
        }
        // While a password is typed, macOS hides the real keyboard from
        // Mikuda, so a real hand on it would not be noticed.
        if all && system.text_box(&front).is_some_and(|text| text.secret) {
            return Err(SECRET.into());
        }
        Ok(())
    }
}
