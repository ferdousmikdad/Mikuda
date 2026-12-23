//! Show only and Guide: Mikuda points at what it would do and never does it.
//! Show only points at each step for a moment. In Guide the user does each
//! step with their own hands, and Mikuda waits until they have. Nothing is
//! ever sent: the guard refuses all input while work only points. See
//! `docs/describe/plans/features.md`, section 5.

use std::time::Duration;

use super::{Answer, Hands, Step, Todo, find};
use crate::{
    act::{self, Action, Seen},
    guard::{Hand, Shot, Ticket, Trouble},
    input::{Button, combination},
    live, risk,
    screen::{Rect, on_a_screen},
    system::Launch,
};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pointing {
    /// Point at each step for a moment, and change nothing.
    Show,
    /// Point at each step, and wait until the user has done it.
    Guide,
}

/// How long Show only points at one step.
const SHOWN_FOR: Duration = Duration::from_millis(1500);
/// A sentence of a lesson stays this long, and for each letter a little more.
const READ: Duration = Duration::from_millis(1200);
const LETTER: Duration = Duration::from_millis(55);
/// And never longer, also when speaking takes very long.
const SAID_AT_MOST: Duration = Duration::from_secs(25);
/// How long Guide waits for the user to do one step.
pub const GUIDE_WAIT: Duration = Duration::from_secs(120);
/// Keys, scrolling or other work count as done once the hands rest this long.
const RESTED: Duration = Duration::from_millis(1200);
/// After the user's step, so the screen settles before Mikuda looks.
const SETTLE: Duration = Duration::from_millis(400);
/// A click this many points outside the outline still counts.
const NEAR: i32 = 8;
/// The outline of a place where Windows names no thing, in points.
const BOX: (i32, i32) = (80, 40);
/// A thing bigger than this says nothing about what is meant, in points.
const BIGGEST: (i32, i32) = (600, 200);
const EVERY: Duration = Duration::from_millis(40);

/// Told to the brain after Show only pointed at an action.
const SHOWN: &str = "Shown to the person, not done. The screen did not change. Go on with \
                     the next step as if this one was done; what is not on this screen yet can \
                     only be named.";
pub const GAVE_UP: &str = "Nothing happened for 2 minutes, so I stopped guiding.";
pub const ELSEWHERE: &str = "You clicked somewhere else, so I paused. Ask again to go on.";

/// What the user's hands must do for a step in Guide.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Wanted {
    /// A click inside this area.
    Click(Rect),
    /// Typing or keys, then a rest.
    Keys,
    /// Scrolling, then a rest.
    Scroll,
    /// Another window in front, or any key or click and then a rest.
    Anything,
    /// Nothing: it is only shown for a moment.
    Nothing,
}

/// One step, made ready to point at.
struct Pointed {
    /// What the user should do, such as "Click \"Send\"".
    told: String,
    area: Option<Rect>,
    risky: bool,
    wanted: Wanted,
    /// What the system calls it.
    real: Option<String>,
}

/// The same with its first letter small: "click \"Send\"".
fn small(told: &str) -> String {
    let mut letters = told.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(letters).collect()
    })
}

/// An action that was shown, as a step that can be done later. `None` when
/// only its place says what it is.
fn as_step(action: &Action, real: Option<&str>) -> Option<Value> {
    Some(match action {
        Action::Click {
            name,
            button,
            times,
            held,
            ..
        } if held.is_empty() => json!({
            "action": "click",
            "name": real.unwrap_or(name),
            "button": match button {
                Button::Left => "left",
                Button::Right => "right",
                Button::Middle => "middle",
            },
            "times": times,
        }),
        Action::Keys(keys) => json!({"action": "keys", "keys": keys}),
        Action::Type(text) => json!({"action": "type", "text": text}),
        Action::Paste(text) => json!({"action": "paste", "text": text}),
        Action::Open(Launch::Website(address)) => json!({"action": "website", "target": address}),
        Action::Open(Launch::App(name)) => json!({"action": "app", "target": name}),
        Action::Wait(ms) => json!({"action": "wait", "ms": ms}),
        _ => return None,
    })
}

impl Hands {
    /// Keep a step that was only shown.
    fn keep_shown(&self, step: Option<Value>, reason: &str) {
        let mut shown = self.shown.lock().unwrap_or_else(|e| e.into_inner());
        match step {
            Some(mut step) => {
                if !reason.is_empty() {
                    step["reason"] = json!(reason);
                }
                shown.0.push(step);
            }
            None => shown.1 = false,
        }
    }

    /// Say a sentence of a lesson, and wait until it was heard or read.
    fn say_it(&self, ticket: Ticket, words: &str) -> Result<(), Trouble> {
        self.display.teach(words);
        let system = self.guard.system();
        let start = system.now();
        let read = READ + LETTER * words.chars().count().min(300) as u32;
        loop {
            self.guard.wait(ticket, EVERY)?;
            let took = system.now().saturating_sub(start);
            if took >= SAID_AT_MOST || (took >= read && !self.display.speaking()) {
                return Ok(());
            }
        }
    }

    fn mode(&self) -> Pointing {
        self.pointing.unwrap_or(Pointing::Show)
    }

    /// Check an action and find what it points at.
    fn prepare(&self, action: &Action, shot: &Shot, reason: &str) -> Result<Pointed, Trouble> {
        act::check(action)?;
        let system = self.guard.system();
        let place = match action {
            Action::Click { at, .. }
            | Action::Drag { from: at, .. }
            | Action::Scroll { at, .. }
            | Action::Move(at) => Some(shot.place(*at)),
            _ => None,
        };
        if let Some((x, y)) = place
            && !on_a_screen(&shot.monitors, x, y)
        {
            return Err(Trouble::Refused("There is no screen at that point.".into()));
        }
        let points = |size: i32| size * shot.monitor.dpi as i32 / 96;
        let area = place.map(|(x, y)| {
            system
                .area_at(x, y)
                .filter(|a| a.contains(x, y))
                .filter(|a| a.width <= points(BIGGEST.0) && a.height <= points(BIGGEST.1))
                .unwrap_or(Rect {
                    x: x - points(BOX.0) / 2,
                    y: y - points(BOX.1) / 2,
                    width: points(BOX.0),
                    height: points(BOX.1),
                })
        });
        // Windows' own name is the truth; the model's is only its guess.
        let real = place
            .and_then(|(x, y)| system.name_at(x, y))
            .map(|name| name.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|name| !name.is_empty());
        let in_chat = shot
            .front
            .as_ref()
            .is_some_and(|front| risk::chat_or_mail(&front.app, &front.title));
        let for_reason = risk::risky_name(reason);
        let risky = match action {
            Action::Click { name, .. } | Action::Drag { name, .. } => {
                for_reason
                    || risk::risky_name(name)
                    || real.as_deref().is_some_and(risk::risky_name)
            }
            Action::Keys(keys) => {
                combination(keys).map_or(true, |keys| risk::risky_keys(&keys, in_chat, for_reason))
            }
            Action::Type(text) | Action::Paste(text) => {
                for_reason || risk::risky_text(text) || (text.contains('\n') && in_chat)
            }
            _ => for_reason,
        };
        let told = match (action, &real) {
            (
                Action::Click {
                    at,
                    button,
                    times,
                    held,
                    ..
                },
                Some(real),
            ) => live::told(
                &Action::Click {
                    at: *at,
                    button: *button,
                    times: *times,
                    name: real.clone(),
                    held: held.clone(),
                },
                None,
            ),
            (Action::Window { id, .. }, _) => {
                let title = system
                    .windows()
                    .into_iter()
                    .find(|window| window.id == *id)
                    .map(|window| window.title);
                live::told(action, title.as_deref())
            }
            _ => live::told(action, None),
        };
        let wanted = match (action, area) {
            (Action::Click { .. }, Some(area)) => Wanted::Click(area),
            (Action::Keys(_) | Action::Type(_) | Action::Paste(_), _) => Wanted::Keys,
            (Action::Scroll { .. }, _) => Wanted::Scroll,
            (Action::Drag { .. } | Action::Open(_) | Action::Window { .. }, _) => Wanted::Anything,
            _ => Wanted::Nothing,
        };
        Ok(Pointed {
            told,
            area,
            risky,
            wanted,
            real,
        })
    }

    /// Point at one action. In Guide, `Some` is the screen after the user
    /// did it; Show only changes nothing and gives `None`.
    fn point_one(
        &self,
        ticket: Ticket,
        action: &Action,
        picture: Option<u64>,
        reason: &str,
        of: Option<(usize, usize)>,
    ) -> Result<Option<Seen>, Trouble> {
        let mode = self.mode();
        match action {
            Action::Look => {
                let seen = act::look(&self.guard, ticket)?;
                return Ok((mode == Pointing::Guide).then_some(seen));
            }
            // Only Guide waits: in Show only nothing would come.
            Action::Wait(ms) if mode == Pointing::Guide => {
                act::check(action)?;
                self.guard.wait(ticket, Duration::from_millis(*ms))?;
                return act::look(&self.guard, ticket).map(Some);
            }
            Action::Wait(_) => {
                self.keep_shown(as_step(action, None), "");
                return Ok(None);
            }
            _ => {}
        }
        let shot = match picture {
            Some(number) => self.guard.shot(ticket, number)?,
            None => act::look(&self.guard, ticket)?.shot,
        };
        let pointed = self.prepare(action, &shot, reason)?;
        let count = live::count(of);
        let bar = match (mode, pointed.risky) {
            (Pointing::Show, false) => format!("{count}I would {}", small(&pointed.told)),
            (Pointing::Show, true) => {
                format!("{count}I would {}, after you confirm", small(&pointed.told))
            }
            (Pointing::Guide, false) => format!("{count}Your turn: {}", pointed.told),
            (Pointing::Guide, true) => {
                format!("{count}Your turn, check first: {}", pointed.told)
            }
        };
        self.display
            .point(pointed.area.map(|area| (area, pointed.risky)));
        self.display.step(&bar);
        let lesson = self.teaches && !reason.trim().is_empty();
        let (did, seen) = match mode {
            Pointing::Show => {
                self.keep_shown(as_step(action, pointed.real.as_deref()), reason);
                let waited = if lesson {
                    self.say_it(ticket, reason)
                } else {
                    self.guard.wait(ticket, SHOWN_FOR)
                };
                self.display.point(None);
                waited?;
                (format!("Shown: {}", pointed.told), None)
            }
            Pointing::Guide => {
                if lesson {
                    self.display.teach(reason);
                }
                let waited = self.wait_for_user(ticket, &shot, pointed.wanted, of);
                self.display.point(None);
                waited?;
                self.guard.wait(ticket, SETTLE)?;
                let seen = act::look(&self.guard, ticket)?;
                (format!("You did: {}", small(&pointed.told)), Some(seen))
            }
        };
        self.display.step(&live::done(of, &did));
        let mut done = self.done.lock().unwrap_or_else(|e| e.into_inner());
        if done.len() < super::DONE_AT_MOST {
            done.push(match mode {
                Pointing::Show => format!("Showed (not done): {}", pointed.told),
                Pointing::Guide => format!("The user did: {}", pointed.told),
            });
        }
        Ok(seen)
    }

    /// Wait until the user's own hands have done the step. A click somewhere
    /// else pauses: the user went another way.
    fn wait_for_user(
        &self,
        ticket: Ticket,
        shot: &Shot,
        wanted: Wanted,
        of: Option<(usize, usize)>,
    ) -> Result<(), Trouble> {
        let system = self.guard.system();
        let start = system.now();
        let near = NEAR * shot.monitor.dpi as i32 / 96;
        let front = |id: Option<&str>| shot.front.as_ref().map(|f| f.id.as_str()) != id;
        loop {
            self.guard.wait(ticket, EVERY)?;
            let now = system.now();
            let hands = self.guard.hands_since(ticket, start)?;
            let rested = |kind: fn(&Hand) -> bool| {
                hands
                    .iter()
                    .rev()
                    .find(|(_, hand)| kind(hand))
                    .is_some_and(|(at, _)| now.saturating_sub(*at) >= RESTED)
                    // Something still down is not a rest.
                    && !system.hands_down()
            };
            let done = match wanted {
                Wanted::Click(area) => {
                    let grown = Rect {
                        x: area.x - near,
                        y: area.y - near,
                        width: area.width + 2 * near,
                        height: area.height + 2 * near,
                    };
                    let press = hands.iter().find_map(|(_, hand)| match hand {
                        Hand::Press {
                            on_mikuda: false,
                            at,
                        } => Some(*at),
                        _ => None,
                    });
                    match press {
                        Some((x, y)) if grown.contains(x, y) => true,
                        Some(_) => {
                            self.display.step(&live::failed(of, ELSEWHERE));
                            self.guard.pause(ticket);
                            return Err(Trouble::Ended);
                        }
                        None => false,
                    }
                }
                Wanted::Keys => rested(|hand| matches!(hand, Hand::Key)),
                Wanted::Scroll => rested(|hand| matches!(hand, Hand::Scroll)),
                Wanted::Anything => {
                    let now_front = system.front().map(|f| f.id);
                    front(now_front.as_deref())
                        || rested(|hand| {
                            matches!(
                                hand,
                                Hand::Key
                                    | Hand::Scroll
                                    | Hand::Press {
                                        on_mikuda: false,
                                        ..
                                    }
                            )
                        })
                }
                Wanted::Nothing => now.saturating_sub(start) >= SHOWN_FOR,
            };
            if done {
                return Ok(());
            }
            if now.saturating_sub(start) >= GUIDE_WAIT {
                self.guard.give_up(ticket, GAVE_UP);
                return Err(Trouble::Ended);
            }
        }
    }

    /// One action from the brain, pointed at instead of done.
    pub(super) fn point_act(
        &self,
        ticket: Ticket,
        action: &Action,
        picture: Option<u64>,
        reason: &str,
    ) -> Result<Answer, Trouble> {
        match self.point_one(ticket, action, picture, reason, None)? {
            Some(seen) => self.show(
                "The person did it with their own hands. This is the screen now. ",
                &[seen],
            ),
            None => Ok(Answer::said(SHOWN)),
        }
    }

    /// Several actions, pointed at one after the other.
    pub(super) fn point_steps(
        &self,
        ticket: Ticket,
        steps: Vec<Step>,
        picture: Option<u64>,
    ) -> Result<Answer, Trouble> {
        let mode = self.mode();
        let total = steps.len();
        let mut picture = picture;
        let mut last = None;
        let mut named = 0;
        for (i, step) in steps.into_iter().enumerate() {
            let number = i + 1;
            let of = Some((number, total));
            let Step { todo, reason, .. } = step;
            let action = match todo {
                Todo::Do(action) => action,
                Todo::Find {
                    name,
                    button,
                    times,
                } => {
                    let seen = act::look(&self.guard, ticket)?;
                    let listed = self.list(&seen.shot);
                    match find(&name, &listed.found) {
                        Ok(at) => {
                            let thing = &listed.found[at];
                            let (x, y) = thing.area.middle();
                            picture = Some(seen.shot.id);
                            Action::Click {
                                at: seen.shot.point((x, y)),
                                button,
                                times,
                                name: thing.name.split_whitespace().collect::<Vec<_>>().join(" "),
                                held: Vec::new(),
                            }
                        }
                        // Show only: what is not on the screen yet is named.
                        Err(_) if mode == Pointing::Show => {
                            let told = format!("Click {}", live::quote(&name));
                            self.display.step(&format!(
                                "{}Then I would {}",
                                live::count(of),
                                small(&told)
                            ));
                            self.keep_shown(
                                Some(json!({
                                    "action": "click",
                                    "name": name,
                                    "button": match button {
                                        Button::Left => "left",
                                        Button::Right => "right",
                                        Button::Middle => "middle",
                                    },
                                    "times": times,
                                })),
                                &reason,
                            );
                            if self.teaches && !reason.trim().is_empty() {
                                self.say_it(ticket, &reason)?;
                            } else {
                                self.guard.wait(ticket, SHOWN_FOR)?;
                            }
                            self.display
                                .step(&live::done(of, &format!("Shown: {told}")));
                            named += 1;
                            continue;
                        }
                        Err(why) => {
                            self.display.step(&live::failed(of, &why));
                            let mut answer = self.send(
                                &format!(
                                    "{}Step {number} not shown: {why} The steps after it were \
                                     not shown. ",
                                    guided_before(number)
                                ),
                                &seen,
                                listed,
                                true,
                            );
                            answer.failed = true;
                            return Ok(answer);
                        }
                    }
                }
            };
            match self.point_one(ticket, &action, picture, &reason, of) {
                Ok(seen) => {
                    if mode == Pointing::Guide {
                        // The screen has changed: later steps look again.
                        picture = None;
                        last = seen;
                    }
                }
                Err(Trouble::Refused(why)) => {
                    self.display.step(&live::failed(of, &why));
                    return Ok(Answer::failed(format!(
                        "{}Step {number} not shown: {why} The steps after it were not shown.",
                        match mode {
                            Pointing::Show if number > 1 => "The steps before it were shown. ",
                            Pointing::Show => "",
                            Pointing::Guide => guided_before(number),
                        }
                    )));
                }
                Err(ended) => return Err(ended),
            }
        }
        let all = if total == 1 {
            "the step".to_string()
        } else {
            format!("all {total} steps")
        };
        match (mode, last) {
            (Pointing::Guide, Some(seen)) => self.show(
                &format!("The person did {all} with their own hands. This is the screen now. "),
                &[seen],
            ),
            (Pointing::Guide, None) => Ok(Answer::said("There were no steps.")),
            (Pointing::Show, _) => {
                let mut text =
                    format!("Shown to the person: {all}, none done. The screen did not change.");
                if named > 0 {
                    text += &format!(
                        " {named} of them were not on this screen, so they were only named."
                    );
                }
                Ok(Answer::said(text))
            }
        }
    }
}

#[cfg(test)]
mod tests;

/// What the user did before a step that could not be shown.
fn guided_before(number: usize) -> &'static str {
    match number {
        1 => "",
        2 => "The person did step 1. ",
        _ => "The person did the steps before it. ",
    }
}
