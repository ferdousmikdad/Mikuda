//! From one action to clicks and keys. Every action passes the safety checks
//! first. See `docs/describe/action-loop.md`.

use std::time::Duration;

use crate::{
    guard::{Guard, Sameness, Shot, Ticket, Trouble},
    input::{Button, Input, Key, combination},
    risk,
    said::{self, What},
    screen::{Monitor, Picture, Rect, difference, on_a_screen, same_inside, same_picture},
    sight::{self, Layer, View},
    system::{Front, Launch, WindowAction},
};

/// How fast the pointer moves.
#[derive(Clone, Copy)]
struct Pace {
    /// The pointer glides for this long.
    glide: Duration,
    /// Between the small moves of a drag.
    drag_gap: Duration,
}

const NORMAL: Pace = Pace {
    glide: Duration::from_millis(180),
    drag_gap: Duration::from_millis(16),
};
/// For a step the next one follows at once: the user asked for speed.
const BRISK: Pace = Pace {
    glide: Duration::from_millis(70),
    drag_gap: Duration::from_millis(8),
};
/// After a brisk step, so the app has taken the input before the next one.
const BRISK_PAUSE: Duration = Duration::from_millis(40);
const GLIDE_STEP: Duration = Duration::from_millis(8);
/// How far the path bends, as a part of the distance.
const BEND: f32 = 0.08;
const DRAG_STEPS: i32 = 12;
/// One whole blink of a text cursor, and a little more.
pub const BLINK: Duration = Duration::from_millis(1200);
const LETTER_GAP: Duration = Duration::from_millis(8);

/// Points are parts of the picture from 0 to 1, from its top left.
pub type Point = (f32, f32);

#[allow(dead_code)] // Some are first used by a later phase.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Take a screenshot and change nothing.
    Look,
    Move(Point),
    Click {
        at: Point,
        button: Button,
        times: u8,
        /// What is being clicked, in a few words.
        name: String,
        /// Shift or Ctrl, held down meanwhile: to choose more than one thing.
        held: Vec<Key>,
    },
    Drag {
        from: Point,
        to: Point,
        name: String,
    },
    /// Up is positive.
    Scroll {
        at: Point,
        steps: i32,
    },
    /// One combination, such as `Ctrl+L`.
    Keys(String),
    Type(String),
    /// Put text on the clipboard and paste it. For long text.
    Paste(String),
    Wait(u64),
    Open(Launch),
    Window {
        action: WindowAction,
        id: String,
    },
}

pub struct Request {
    pub action: Action,
    /// The screenshot it was decided on. Not needed to look or wait.
    pub shot: u64,
    /// Why, and what should happen.
    pub reason: String,
}

/// The new screenshot after an action.
pub struct Seen {
    pub shot: Shot,
    pub picture: Picture,
    /// What the click or the typing before it did, if there was one.
    pub effect: Option<Effect>,
}

/// What a click or typing did to the window in front, as far as the screen
/// shows. Compared here; no brain is asked and nothing is sent for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Changed,
    Nothing,
    CannotTell,
}

/// Done. `None` means done, but the result could not be seen.
pub type Done = Option<Seen>;

fn refused<T>(why: impl Into<String>) -> Result<T, Trouble> {
    Err(Trouble::Refused(why.into()))
}

fn inside(point: Point) -> bool {
    (0.0..=1.0).contains(&point.0) && (0.0..=1.0).contains(&point.1)
}

/// Check every value before doing anything.
pub fn check(action: &Action) -> Result<(), Trouble> {
    let points = match action {
        Action::Move(at) | Action::Scroll { at, .. } | Action::Click { at, .. } => vec![*at],
        Action::Drag { from, to, .. } => vec![*from, *to],
        _ => Vec::new(),
    };
    if !points.into_iter().all(inside) {
        return refused("A point must be between 0 and 1.");
    }
    match action {
        Action::Click { name, .. } | Action::Drag { name, .. } if name.trim().is_empty() => {
            refused("Say what you are clicking.")
        }
        Action::Click { times, .. } if !(1..=3).contains(times) => {
            refused("Click 1, 2 or 3 times.")
        }
        Action::Click { held, .. }
            if !held.iter().all(|key| matches!(key, Key::Shift | Key::Ctrl)) =>
        {
            refused("Only Shift and Ctrl can be held for a click.")
        }
        Action::Scroll { steps: 0, .. } => refused("Scroll at least 1 step."),
        Action::Scroll { steps, .. } if steps.unsigned_abs() > 100 => {
            refused("Scroll at most 100 steps.")
        }
        Action::Type(text) | Action::Paste(text) if text.is_empty() => {
            refused("There is no text to type.")
        }
        Action::Wait(time) if *time > 60_000 => refused("Wait at most 60 seconds."),
        Action::Keys(keys) => combination(keys).map(|_| ()).or_else(refused),
        Action::Open(launch) => launch.check().or_else(refused),
        _ => Ok(()),
    }
}

/// `None` for looking and waiting, which do not count as going in circles.
pub fn sameness(action: &Action) -> Option<Sameness> {
    let (what, at) = match action {
        Action::Look | Action::Wait(_) => return None,
        Action::Move(at) => ("move".to_string(), Some(*at)),
        Action::Click {
            at,
            button,
            times,
            held,
            ..
        } => (format!("click {button:?} {times} {held:?}"), Some(*at)),
        Action::Drag { from, to, .. } => (format!("drag {to:?}"), Some(*from)),
        Action::Scroll { at, steps } => (format!("scroll {steps}"), Some(*at)),
        other => (format!("{other:?}"), None),
    };
    Some(Sameness { what, at })
}

/// Take a screenshot of the monitor the front window is on.
pub fn look(guard: &Guard, ticket: Ticket) -> Result<Seen, Trouble> {
    look_at(guard, ticket, None)
}

/// Take a screenshot of one monitor, counted from 1. A wrong number is an
/// error, never some other screen.
pub fn look_at(guard: &Guard, ticket: Ticket, which: Option<usize>) -> Result<Seen, Trouble> {
    take(guard, ticket, which, None)
}

/// Smaller than this says nothing about where it is.
const PART_AT_LEAST: i32 = 256;

/// Look closer at one part of a monitor, given as places on the screen. A
/// small part grows a little.
pub fn look_closer(
    guard: &Guard,
    ticket: Ticket,
    monitor: &Monitor,
    part: Rect,
) -> Result<Seen, Trouble> {
    let monitors = guard.system().monitors().or_else(refused)?;
    let Some(at) = monitors.iter().position(|now| now == monitor) else {
        return refused("The monitors changed. Look again.");
    };
    let grow = |from: i32, size: i32, start: i32, all: i32| {
        let wide = size.max(PART_AT_LEAST).min(all);
        let from = (from - (wide - size) / 2).clamp(start, start + all - wide);
        (from, wide)
    };
    let (x, width) = grow(part.x, part.width, monitor.area.x, monitor.area.width);
    let (y, height) = grow(part.y, part.height, monitor.area.y, monitor.area.height);
    let part = Rect {
        x,
        y,
        width,
        height,
    };
    take(guard, ticket, Some(at + 1), Some(part))
}

fn take(
    guard: &Guard,
    ticket: Ticket,
    which: Option<usize>,
    part: Option<Rect>,
) -> Result<Seen, Trouble> {
    guard.check(ticket)?;
    let system = guard.system();
    let monitors = system.monitors().or_else(refused)?;
    let front = system.front();
    let monitor = match which {
        Some(number) => number.checked_sub(1).and_then(|at| monitors.get(at)),
        None => front
            .as_ref()
            .and_then(|front| {
                let (x, y) = front.area.middle();
                monitors.iter().find(|m| m.area.contains(x, y))
            })
            .or_else(|| monitors.iter().find(|m| m.area.contains(0, 0)))
            .or_else(|| monitors.first()),
    }
    .ok_or_else(|| Trouble::Refused("There is no such monitor.".into()))?
    .clone();
    let View {
        picture, hidden, ..
    } = sight::see(
        system,
        &guard.eyes,
        &monitor,
        front.as_ref(),
        guard.sees_everything(),
    )
    .or_else(refused)?;
    let picture = match part {
        Some(part) => picture.part(Rect {
            x: part.x - monitor.area.x,
            y: part.y - monitor.area.y,
            ..part
        }),
        None => picture,
    };
    let shot = guard.keep_shot(
        ticket,
        Shot {
            id: 0,
            monitor,
            monitors,
            front,
            hidden,
            part,
        },
    )?;
    Ok(Seen {
        shot,
        picture,
        effect: None,
    })
}

/// Wait for the app to finish drawing: two pictures 50 ms apart that match,
/// for at most about half a second. Gives the last picture, and whether it
/// came to rest.
fn settle(
    guard: &Guard,
    ticket: Ticket,
    monitor: &Monitor,
) -> Result<(Option<Picture>, bool), Trouble> {
    let system = guard.system();
    let until = system.now() + Duration::from_millis(500);
    let mut before = system.capture(monitor).ok();
    while system.now() < until {
        guard.wait(ticket, Duration::from_millis(50))?;
        let after = system.capture(monitor).ok();
        let same = match (&before, &after) {
            (Some(before), Some(after)) => same_picture(before, after),
            (None, None) => true,
            _ => false,
        };
        if same {
            return Ok((after, true));
        }
        before = after;
    }
    Ok((before, false))
}

/// A slow page may need this long to show that a click did something.
const SLOW: Duration = Duration::from_millis(900);

/// The window just before a click or typing.
struct Before {
    picture: Picture,
    front: Front,
    own: Vec<Layer>,
    /// Where the pointer is, for a click.
    at: Option<(i32, i32)>,
}

/// What two pictures of the window say.
enum Compared {
    Changed,
    Same,
    /// Only a text cursor came or went where the click was.
    CursorHere,
    /// Only something as small as a blinking text cursor, or a tip.
    Small,
}

impl Before {
    fn take(guard: &Guard, shot: &Shot, at: Option<(i32, i32)>) -> Option<Self> {
        let system = guard.system();
        let front = system.front()?;
        let (own, _) = sight::around(system, &front)?;
        Some(Self {
            picture: system.capture(&shot.monitor).ok()?,
            front,
            own,
            at,
        })
    }

    /// `None` when it cannot be compared.
    fn compare(&self, guard: &Guard, monitor: &Monitor, now: &Picture) -> Option<Compared> {
        let system = guard.system();
        let points = |size: i32| size * monitor.dpi as i32 / 96;
        let front = system.front();
        if front.as_ref().is_none_or(|front| {
            front.id != self.front.id
                || front.title != self.front.title
                || front.area != self.front.area
        }) {
            return Some(Compared::Changed);
        }
        let (own, mut skip) = sight::around(system, &self.front)?;
        // The name that shows when the pointer rests on a thing.
        let tip = |layer: &Layer| {
            let near = points(80);
            layer.part
                && layer.area.height <= points(48)
                && self.at.is_some_and(|(x, y)| {
                    Rect {
                        x: layer.area.x - near,
                        y: layer.area.y - near,
                        width: layer.area.width + near * 2,
                        height: layer.area.height + near * 2,
                    }
                    .contains(x, y)
                })
        };
        let new = |a: &[Layer], b: &[Layer]| -> Vec<Layer> {
            a.iter()
                .filter(|a| !b.iter().any(|b| b.id == a.id && b.area == a.area))
                .cloned()
                .collect()
        };
        let changed = [new(&own, &self.own), new(&self.own, &own)].concat();
        if changed.iter().any(|layer| !tip(layer)) {
            return Some(Compared::Changed);
        }
        skip.extend(changed.iter().map(|layer| layer.area));
        if (now.width, now.height) != (self.picture.width, self.picture.height) {
            return None;
        }
        let local = |area: Rect| Rect {
            x: area.x - monitor.area.x,
            y: area.y - monitor.area.y,
            ..area
        };
        let skip: Vec<Rect> = skip.into_iter().map(local).collect();
        Some(
            match difference(&self.picture, now, local(self.front.area), &skip) {
                None if changed.is_empty() => Compared::Same,
                None => Compared::Small,
                Some(at) if at.width <= points(3).max(2) && at.height <= points(64) => {
                    let here = self.at.is_some_and(|(_, y)| {
                        (at.y..at.y + at.height).contains(&(y - monitor.area.y))
                    });
                    if here {
                        Compared::CursorHere
                    } else {
                        Compared::Small
                    }
                }
                Some(_) => Compared::Changed,
            },
        )
    }
}

/// Things that work without the window showing it.
fn silent(action: &Action) -> bool {
    matches!(action, Action::Click { name, .. } if surface(name)
    || name.split_whitespace().next().is_some_and(|first| {
        ["copy", "save", "download"].contains(&first.to_lowercase().as_str())
    }))
}

/// Whether the window shows that a click or typing did something. When it does
/// not, a slow page gets a little longer.
fn effect(
    guard: &Guard,
    ticket: Ticket,
    monitor: &Monitor,
    action: &Action,
    before: &Before,
    (mut now, mut calm): (Option<Picture>, bool),
) -> Result<Effect, Trouble> {
    let system = guard.system();
    let until = system.now() + SLOW;
    let mut small = false;
    loop {
        let compared = now
            .as_ref()
            .and_then(|now| before.compare(guard, monitor, now));
        match compared {
            // A window that keeps moving, such as a video, says nothing.
            Some(Compared::Changed) if calm => return Ok(Effect::Changed),
            Some(Compared::Changed) | Some(Compared::CursorHere) | None => {
                return Ok(Effect::CannotTell);
            }
            Some(Compared::Small) => small = true,
            Some(Compared::Same) => {}
        }
        if silent(action) {
            return Ok(Effect::CannotTell);
        }
        if system.now() >= until {
            return Ok(if small {
                Effect::CannotTell
            } else {
                Effect::Nothing
            });
        }
        guard.wait(ticket, Duration::from_millis(100))?;
        now = system.capture(monitor).ok();
        // Let the page finish what it began.
        let begun = now.as_ref().is_some_and(|now| {
            matches!(before.compare(guard, monitor, now), Some(Compared::Changed))
        });
        if begun {
            (now, calm) = settle(guard, ticket, monitor)?;
        }
    }
}

/// Do one action, with every check, and look again.
pub fn run(guard: &Guard, ticket: Ticket, request: &Request) -> Result<Done, Trouble> {
    let mut before = None;
    let monitor = match &request.action {
        Action::Look => {
            run_unseen(guard, ticket, request)?;
            return look(guard, ticket).map(Some);
        }
        Action::Wait(_) => {
            run_unseen(guard, ticket, request)?;
            return Ok(look(guard, ticket).ok());
        }
        _ => {
            let monitor = guard.shot(ticket, request.shot)?.monitor.clone();
            run_paced(guard, ticket, request, NORMAL, Some(&mut before))?;
            monitor
        }
    };
    // Only these are for the window in front to answer.
    let answers = matches!(
        request.action,
        Action::Click { .. } | Action::Drag { .. } | Action::Type(_) | Action::Paste(_)
    );
    // The action is done. A failed picture must never make it happen again.
    let seen = settle(guard, ticket, &monitor).and_then(|rest| {
        let did = match &before {
            _ if !answers => None,
            Some(before) => Some(effect(
                guard,
                ticket,
                &monitor,
                &request.action,
                before,
                rest,
            )?),
            None => Some(Effect::CannotTell),
        };
        Ok(Seen {
            effect: did,
            ..look(guard, ticket)?
        })
    });
    match seen {
        Ok(seen) => Ok(Some(seen)),
        Err(Trouble::Refused(_)) => Ok(None),
        Err(ended) => Err(ended),
    }
}

/// Do one action, with every check, quickly and with no picture after it:
/// the next step follows at once.
pub fn run_brisk(guard: &Guard, ticket: Ticket, request: &Request) -> Result<(), Trouble> {
    run_paced(guard, ticket, request, BRISK, None)?;
    guard.wait(ticket, BRISK_PAUSE)
}

/// Do one action, with every check, for when nobody needs the picture after it.
pub fn run_unseen(guard: &Guard, ticket: Ticket, request: &Request) -> Result<(), Trouble> {
    run_paced(guard, ticket, request, NORMAL, None)
}

/// `before` gets the window as it was just before a click or typing, when
/// somebody wants to know what that did.
fn run_paced(
    guard: &Guard,
    ticket: Ticket,
    request: &Request,
    pace: Pace,
    before: Option<&mut Option<Before>>,
) -> Result<(), Trouble> {
    guard.check(ticket)?;
    let action = &request.action;
    check(action)?;
    if let Some(same) = sameness(action) {
        guard.count_same(ticket, same)?;
    }
    match action {
        Action::Look => return Ok(()),
        Action::Wait(time) => return guard.wait(ticket, Duration::from_millis(*time)),
        _ => {}
    }
    let shot = guard.shot(ticket, request.shot)?;
    still_there(guard, &shot, action)?;
    let targets = targets(&shot, action)?;
    guard.aim(ticket, &targets)?;
    let mut ordered = None;
    let question = needs_confirm(guard, &shot, request, &targets, &mut ordered)?;
    // What the user's own words ordered is not asked again (safety.md 7b).
    if let Some((question, tab)) = question
        && !guard.was_said(ticket, ordered)
    {
        // Strict around the target and the front window, not a clock in the
        // corner.
        let window = shot.front.as_ref().map_or(shot.monitor.area, |f| f.area);
        let areas: Vec<Rect> = targets
            .iter()
            .map(|(x, y)| Rect {
                x: x - 40,
                y: y - 40,
                width: 80,
                height: 80,
            })
            .chain([window])
            .collect();
        let here = (!targets.is_empty()).then_some(tab);
        ask_and_compare(guard, ticket, &shot, &question, here, &areas)?;
        guard.aim(ticket, &targets)?;
    }
    perform(guard, ticket, &shot, action, &targets, pace, before)
}

/// Old information is never used.
fn still_there(guard: &Guard, shot: &Shot, action: &Action) -> Result<(), Trouble> {
    let system = guard.system();
    if system.monitors().or_else(refused)? != shot.monitors {
        return refused("The monitors changed. Look again.");
    }
    // Switching and opening do not send anything to the front window.
    if matches!(action, Action::Window { .. } | Action::Open(_)) {
        return Ok(());
    }
    let front = system.front();
    if front.as_ref().map(|f| &f.id) != shot.front.as_ref().map(|f| &f.id) {
        return refused("The screen changed. Look again.");
    }
    if front.as_ref().is_some_and(|front| front.elevated) {
        return refused("That window runs as administrator, so I cannot use it.");
    }
    // Going to the screen beside this one does nothing in the window.
    let leaves = matches!(action, Action::Keys(keys)
        if [true, false].iter().any(|next| system.screen_keys(*next) == Some(keys.as_str())));
    if !leaves
        && let Some(front) = &front
        && let Some(why) = guard.eyes.private(system, front)
    {
        return refused(sight::private_in_front(why));
    }
    Ok(())
}

/// The places on the screen an action touches.
fn targets(shot: &Shot, action: &Action) -> Result<Vec<(i32, i32)>, Trouble> {
    let points = match action {
        Action::Move(at) | Action::Scroll { at, .. } | Action::Click { at, .. } => vec![*at],
        Action::Drag { from, to, .. } => vec![*from, *to],
        _ => Vec::new(),
    };
    points
        .into_iter()
        .map(|at| {
            let place = shot.place(at);
            if on_a_screen(&shot.monitors, place.0, place.1) {
                Ok(place)
            } else {
                refused("There is no screen at that point.")
            }
        })
        .collect()
}

/// An empty place on a drawing surface, such as Figma's canvas. What
/// Windows names there is a layer or the page under it, so another name is no
/// sign of a wrong place. A risky name there still asks for Confirm.
fn surface(name: &str) -> bool {
    const SURFACES: [&str; 5] = [
        "canvas",
        "artboard",
        "drawing area",
        "frame area",
        "empty area",
    ];
    SURFACES.contains(&name.trim().to_lowercase().as_str())
}

/// Whether two names for one thing have no word in common.
pub fn disagree(model: &str, windows: &str) -> bool {
    let words = |name: &str| -> Vec<String> {
        name.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            // "X field" and "X-position" are one: these name a size or place.
            .filter(|word| word.chars().count() > 1 || ["x", "y", "w", "h"].contains(word))
            .map(String::from)
            .collect()
    };
    let (a, b) = (words(model), words(windows));
    !a.is_empty()
        && !b.is_empty()
        && !a.iter().any(|x| {
            b.iter().any(|y| {
                // One letter must be the whole word, or it is in most words.
                x == y
                    || (x.len() > 1
                        && y.len() > 1
                        && (x.contains(y.as_str()) || y.contains(x.as_str())))
            })
        })
}

/// What to show on Confirm, if this needs it, and whether a real press of Tab
/// will do for it. `ordered` is what it would do, when that is clear.
fn needs_confirm(
    guard: &Guard,
    shot: &Shot,
    request: &Request,
    targets: &[(i32, i32)],
    ordered: &mut Option<What>,
) -> Result<Option<(String, bool)>, Trouble> {
    let mut tab = false;
    let in_chat = shot
        .front
        .as_ref()
        .is_some_and(|front| risk::chat_or_mail(&front.app, &front.title));
    // In a design or video app, removing a shape, layer or clip is undone
    // with Ctrl+Z, so it asks nothing. Anything else risky still asks.
    let design = shot
        .front
        .as_ref()
        .is_some_and(|front| risk::design_app(&front.app, &front.title));
    let reason = if design {
        risk::risky_in_design(&request.reason)
    } else {
        risk::risky_name(&request.reason)
    };
    let question = match &request.action {
        Action::Click { name, .. } | Action::Drag { name, .. } => {
            // Ask Windows what is really there. Never trust only the model.
            let real: Vec<String> = targets
                .iter()
                .filter_map(|(x, y)| guard.system().name_at(*x, *y))
                .filter(|name| !name.trim().is_empty())
                .collect();
            // In a design app removing an element is undone with Ctrl+Z, so
            // a Delete button there asks nothing (safety.md section 7).
            let risky_here = |name: &str| {
                if design {
                    risk::risky_in_design(name)
                } else {
                    risk::risky_name(name)
                }
            };
            let risky = real.iter().find(|name| risky_here(name));
            if let Some(real) = risky {
                // Only a plain click on one thing, by the name Windows gives,
                // and the model's name and reason for it. The window's title
                // is not about the button: Gmail keeps the open mail's
                // subject there while a new mail is written.
                let plain = matches!(
                    request.action,
                    Action::Click {
                        button: Button::Left,
                        times: 1,
                        ..
                    }
                ) && shot.front.is_some();
                let about = [name.as_str(), &request.reason];
                tab = plain && risk::only_seen(real, &about);
                *ordered = plain.then(|| said::click(real, &about)).flatten();
                Some(format!("Click \"{}\"", short(real)))
            } else if reason || risky_here(name) {
                Some(format!("Click \"{}\"", short(name)))
            } else if matches!(request.action, Action::Click { .. })
                && !surface(name)
                && real.first().is_some_and(|real| disagree(name, real))
            {
                return refused(format!(
                    "Windows calls that \"{}\", not \"{}\". Look again.",
                    short(&real[0]),
                    short(name)
                ));
            } else {
                None
            }
        }
        Action::Keys(keys) => {
            let pressed = combination(keys).or_else(refused)?;
            if design && !reason && risk::only_removes(&pressed) {
                return Ok(None);
            }
            *ordered = said::keys(&pressed, in_chat, &request.reason);
            (reason || risk::risky_keys(&pressed, in_chat, reason)).then(|| format!("Press {keys}"))
        }
        Action::Type(text) | Action::Paste(text) => {
            // A new line is sent as Enter, which sends the message in chat.
            (reason || risk::risky_text(text) || (in_chat && text.contains('\n')))
                .then(|| format!("Type \"{}\"", short(text)))
        }
        Action::Open(launch) => (reason || risk::risky_name(launch.target()))
            .then(|| format!("Open {}", launch.target())),
        Action::Window { .. } => reason.then(|| short(&request.reason)),
        _ => reason.then(|| short(&request.reason)),
    };
    Ok(question.map(|question| (question, tab)))
}

pub fn short(text: &str) -> String {
    const LONG: usize = 80;
    match text.char_indices().nth(LONG) {
        Some((end, _)) => format!("{}...", &text[..end]),
        None => text.to_string(),
    }
}

/// Ask, and only go on if a real hand said yes and the screen is the same.
/// `here` is for a question about the place just aimed at, and says whether
/// Tab will do.
fn ask_and_compare(
    guard: &Guard,
    ticket: Ticket,
    shot: &Shot,
    question: &str,
    here: Option<bool>,
    areas: &[Rect],
) -> Result<(), Trouble> {
    let system = guard.system();
    let before = system.capture(&shot.monitor).or_else(refused)?;
    match here {
        Some(tab) => guard.ask_here(ticket, question, tab)?,
        None => guard.ask(ticket, question)?,
    }
    let changed = || refused("The screen changed, so I did not do it.");
    let local = |area: Rect| Rect {
        x: area.x - shot.monitor.area.x,
        y: area.y - shot.monitor.area.y,
        ..area
    };
    // A blinking text cursor comes and goes, so wait a little for the screen
    // to look as it did. It must still match just as closely.
    let until = system.now() + BLINK;
    loop {
        let after = system.capture(&shot.monitor).or_else(refused)?;
        if system.monitors().or_else(refused)? != shot.monitors {
            return changed();
        }
        let front = system.front();
        if front.as_ref().map(|f| &f.id) != shot.front.as_ref().map(|f| &f.id) {
            return changed();
        }
        if areas
            .iter()
            .all(|area| same_inside(&before, &after, local(*area)))
        {
            return guard.check(ticket);
        }
        if system.now() >= until {
            return changed();
        }
        guard.wait(ticket, Duration::from_millis(80))?;
    }
}

/// Move like a person: a slightly bent path that slows down on arrival.
fn glide(
    guard: &Guard,
    ticket: Ticket,
    monitors: &[Monitor],
    to: (i32, i32),
    pace: Pace,
) -> Result<(), Trouble> {
    let system = guard.system();
    let from = system.pointer();
    let (dx, dy) = ((to.0 - from.0) as f32, (to.1 - from.1) as f32);
    // The middle of a curve reaches half way to its control point.
    let control = (
        from.0 as f32 + dx / 2.0 - dy * BEND * 2.0,
        from.1 as f32 + dy / 2.0 + dx * BEND * 2.0,
    );
    let start = system.now();
    loop {
        // From the clock, so a busy computer does not slow the glide.
        let t = (system.now() - start).as_secs_f32() / pace.glide.as_secs_f32();
        if t >= 1.0 {
            break;
        }
        let t = 1.0 - (1.0 - t).powi(3);
        let u = 1.0 - t;
        let along = |a: i32, c: f32, b: i32| {
            (u * u * a as f32 + 2.0 * u * t * c + t * t * b as f32).round() as i32
        };
        let (x, y) = (
            along(from.0, control.0, to.0),
            along(from.1, control.1, to.1),
        );
        if on_a_screen(monitors, x, y) {
            guard.send(ticket, Input::MoveTo(x, y))?;
        }
        guard.wait(ticket, GLIDE_STEP)?;
    }
    guard.send(ticket, Input::MoveTo(to.0, to.1))
}

/// Press in the order given and let go backwards.
fn press(guard: &Guard, ticket: Ticket, keys: &[Key]) -> Result<(), Trouble> {
    for key in keys {
        guard.send(ticket, Input::KeyDown(*key))?;
    }
    guard.wait(ticket, LETTER_GAP)?;
    for key in keys.iter().rev() {
        guard.send(ticket, Input::KeyUp(*key))?;
    }
    Ok(())
}

/// The key for copy, paste and the like: Ctrl, or Command on a Mac.
fn main_key(guard: &Guard) -> Key {
    Key::named(guard.system().main_key()).unwrap_or(Key::Ctrl)
}

fn perform(
    guard: &Guard,
    ticket: Ticket,
    shot: &Shot,
    action: &Action,
    targets: &[(i32, i32)],
    pace: Pace,
    before: Option<&mut Option<Before>>,
) -> Result<(), Trouble> {
    let monitors = &shot.monitors;
    // After the pointer came to rest, so what lights up under it is no sign
    // that a click worked.
    let note = |at: Option<(i32, i32)>| {
        if let Some(before) = before {
            *before = Before::take(guard, shot, at);
        }
    };
    // Stop typing if another window jumps in front.
    let same_front = || {
        let front = guard.system().front();
        if front.as_ref().map(|f| &f.id) != shot.front.as_ref().map(|f| &f.id) {
            return refused("Another window came to the front, so I stopped there.");
        }
        // The same browser window can go to a private page meanwhile.
        match front.and_then(|front| guard.eyes.private_by_title(guard.system(), &front)) {
            Some(why) => refused(sight::private_in_front(why)),
            None => Ok(()),
        }
    };
    match action {
        Action::Look | Action::Wait(_) => Ok(()),
        Action::Move(_) => glide(guard, ticket, monitors, targets[0], pace),
        Action::Click {
            button,
            times,
            held,
            ..
        } => {
            glide(guard, ticket, monitors, targets[0], pace)?;
            note(Some(targets[0]));
            same_front()?;
            // Choosing more than one thing needs Command on a Mac; Control
            // would make it a right click.
            let held: Vec<Key> = held
                .iter()
                .map(|key| match key {
                    Key::Ctrl => main_key(guard),
                    other => *other,
                })
                .collect();
            for key in &held {
                guard.send(ticket, Input::KeyDown(*key))?;
            }
            for _ in 0..*times {
                guard.send(ticket, Input::ButtonDown(*button))?;
                guard.wait(ticket, Duration::from_millis(20))?;
                guard.send(ticket, Input::ButtonUp(*button))?;
                guard.wait(ticket, Duration::from_millis(60))?;
            }
            for key in held.iter().rev() {
                guard.send(ticket, Input::KeyUp(*key))?;
            }
            Ok(())
        }
        Action::Drag { .. } => {
            let (from, to) = (targets[0], targets[1]);
            glide(guard, ticket, monitors, from, pace)?;
            note(None);
            same_front()?;
            guard.send(ticket, Input::ButtonDown(Button::Left))?;
            // Some apps ignore a drag that jumps.
            for step in 1..=DRAG_STEPS {
                guard.wait(ticket, pace.drag_gap)?;
                let x = from.0 + (to.0 - from.0) * step / DRAG_STEPS;
                let y = from.1 + (to.1 - from.1) * step / DRAG_STEPS;
                if on_a_screen(monitors, x, y) {
                    guard.send(ticket, Input::MoveTo(x, y))?;
                }
            }
            guard.wait(ticket, pace.drag_gap)?;
            guard.send(ticket, Input::ButtonUp(Button::Left))
        }
        Action::Scroll { steps, .. } => {
            glide(guard, ticket, monitors, targets[0], pace)?;
            for _ in 0..steps.unsigned_abs() {
                guard.send(ticket, Input::Scroll(steps.signum()))?;
                guard.wait(ticket, Duration::from_millis(16))?;
            }
            Ok(())
        }
        Action::Keys(keys) => press(guard, ticket, &combination(keys).or_else(refused)?),
        Action::Type(text) => {
            note(None);
            // One character at a time, so it can be stopped inside a word.
            for letter in text.chars().filter(|c| *c != '\r') {
                same_front()?;
                match letter {
                    '\n' => press(guard, ticket, &[Key::Enter])?,
                    '\t' => press(guard, ticket, &[Key::Tab])?,
                    letter => guard.send(ticket, Input::Text(letter))?,
                }
                guard.wait(ticket, LETTER_GAP)?;
            }
            Ok(())
        }
        Action::Paste(text) => {
            note(None);
            same_front()?;
            guard.check(ticket)?;
            guard.system().copy(text).or_else(refused)?;
            same_front()?;
            press(guard, ticket, &[main_key(guard), Key::Char('v')])
        }
        Action::Open(launch) => {
            guard.check(ticket)?;
            guard.system().open(launch).or_else(refused)
        }
        Action::Window { action, id } => {
            guard.check(ticket)?;
            if guard.system().window(*action, id) {
                Ok(())
            } else {
                refused("The system did not let me do that to the window.")
            }
        }
    }
}

/// Press the same keys again and again, for what Mikuda typed itself. Never
/// for what a brain asked: this asks nothing. It ends when another window
/// comes to the front.
pub fn press_own(guard: &Guard, ticket: Ticket, keys: &[Key], times: usize) -> Result<(), Trouble> {
    let system = guard.system();
    let front = system.front();
    for _ in 0..times {
        let now = system.front();
        if now.as_ref().map(|f| &f.id) != front.as_ref().map(|f| &f.id) {
            return refused("Another window came to the front, so I stopped there.");
        }
        press(guard, ticket, keys)?;
        guard.wait(ticket, LETTER_GAP)?;
    }
    Ok(())
}

/// Mikuda's own app window is in front: go back to the window before it,
/// or keys would land in the chat box.
pub fn leave_own(guard: &Guard, ticket: Ticket) -> Result<(), Trouble> {
    let system = guard.system();
    if !system.front().is_some_and(|front| system.is_ours(&front)) {
        return Ok(());
    }
    let back = system
        .windows()
        .into_iter()
        .find(|window| window.front)
        .ok_or_else(|| {
            Trouble::Refused("Click the window you mean first, then ask again.".into())
        })?;
    guard.check(ticket)?;
    if !system.window(WindowAction::Show, &back.id) {
        return refused("I could not go back to your window.");
    }
    guard.wait(ticket, Duration::from_millis(200))
}

/// For work that sends nothing to the window in front: looking, opening, and
/// going to another window. With no window of the user's to go back to, as on
/// the Desktop, it goes on from here. Keys and clicks need [`leave_own`].
pub fn leave_own_if_any(guard: &Guard, ticket: Ticket) -> Result<(), Trouble> {
    if guard.system().windows().iter().any(|window| window.front) {
        leave_own(guard, ticket)
    } else {
        guard.check(ticket)
    }
}

/// Ask about something that is not done on the screen, such as a file
/// action, and only go on if a real hand said yes and the screen is the same.
/// The only part that may change is the row the pointer rested on when the
/// question came: it was lit up only because the pointer was there.
pub fn confirm(guard: &Guard, ticket: Ticket, question: &str) -> Result<(), Trouble> {
    let system = guard.system();
    let shot = look(guard, ticket)?.shot;
    let (x, y) = system.pointer();
    let window = match &shot.front {
        Some(front) if !system.is_ours(front) => front.area,
        // The taskbar's clock is left out.
        _ => system.free_area(&shot.monitor),
    };
    let band = (160 * shot.monitor.dpi / 96) as i32;
    let areas = if window.contains(x, y) {
        let (top, bottom) = (y - band, y + band);
        vec![
            Rect {
                height: (top - window.y).max(0),
                ..window
            },
            Rect {
                y: bottom,
                height: (window.y + window.height - bottom).max(0),
                ..window
            },
        ]
    } else {
        vec![window]
    };
    ask_and_compare(guard, ticket, &shot, question, None, &areas)
}
