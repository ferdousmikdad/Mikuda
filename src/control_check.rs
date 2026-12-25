//! The check before Mikuda may act on a Mac: it moves only the pointer, and the
//! user moves the mouse to stop it. Passed only when the pointer went where it
//! should and the user's real hand paused it. It goes through the guard like
//! any other work. See `docs/describe/mac.md`, section 4.

use std::time::Duration;

use crate::{
    act::{Action, Request, look, run_brisk},
    guard::{Display, Guard, Source, State, Ticket, Trouble},
    settings,
};

/// How long the user has to take over.
const PATIENCE: Duration = Duration::from_secs(20);
/// In pixels. A place in points may be one Retina pixel off.
const CLOSE: i32 = 4;
const PLACES: [(f32, f32); 2] = [(0.35, 0.45), (0.65, 0.55)];
/// How long the pointer stays at each place the first time, so that the user
/// can follow it.
const STAY: Duration = Duration::from_millis(900);

/// How far the check is, for who shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum At {
    /// The pointer arrived at this place, counted from 0.
    Place(usize),
    /// Now the user's hand must stop it.
    YourTurn,
}

pub const PASSED: &str =
    "The control test passed: your hand stops me. I can use this computer now.";

fn go(guard: &Guard, ticket: Ticket, place: (f32, f32)) -> Result<(), Trouble> {
    let shot = look(guard, ticket)?.shot;
    let request = Request {
        action: Action::Move(place),
        shot: shot.id,
        reason: String::new(),
    };
    run_brisk(guard, ticket, &request)?;
    guard.wait(ticket, Duration::from_millis(150))?;
    let (x, y) = guard.system().pointer();
    let (to_x, to_y) = shot.monitor.place(place.0, place.1);
    if (x - to_x).abs() > CLOSE || (y - to_y).abs() > CLOSE {
        return Err(Trouble::Refused(
            "The pointer did not go where I sent it. Allow Mikuda in Accessibility, then \
             start Mikuda again."
                .into(),
        ));
    }
    Ok(())
}

fn steps(
    guard: &Guard,
    display: &dyn Display,
    ticket: Ticket,
    places: &[(f32, f32)],
    stay: Duration,
    tell: &dyn Fn(At),
) -> Result<(), (bool, Trouble)> {
    let first = || -> Result<(), Trouble> {
        display.step("Take your hands off");
        guard.wait_for_hands_off(ticket)?;
        places.iter().enumerate().try_for_each(|(number, place)| {
            go(guard, ticket, *place)?;
            tell(At::Place(number));
            guard.wait(ticket, stay)
        })
    };
    first().map_err(|why| (false, why))?;
    display.step("Now move the mouse to stop me");
    tell(At::YourTurn);
    let until = guard.system().now() + PATIENCE;
    for place in places.iter().cycle() {
        if guard.system().now() >= until {
            break;
        }
        go(guard, ticket, *place).map_err(|why| (true, why))?;
    }
    Ok(())
}

/// What to tell the user. Saved only when it passed.
pub fn run(guard: &Guard, display: &dyn Display) -> Result<&'static str, String> {
    run_at(guard, display, &PLACES, Duration::ZERO, true, &|_| {})
}

/// The same over places the user looks at, such as the practice list in the
/// first setup. With `keep` off nothing is saved: that is only a try.
pub fn practice(
    guard: &Guard,
    display: &dyn Display,
    places: &[(f32, f32)],
    keep: bool,
    tell: &dyn Fn(At),
) -> Result<&'static str, String> {
    let on_it = |(x, y): &(f32, f32)| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y);
    if !(2..=6).contains(&places.len()) || !places.iter().all(on_it) {
        return Err("I cannot see the list. Move my window to the middle, and try again.".into());
    }
    run_at(guard, display, places, STAY, keep, tell)
}

fn run_at(
    guard: &Guard,
    display: &dyn Display,
    places: &[(f32, f32)],
    stay: Duration,
    keep: bool,
    tell: &dyn Fn(At),
) -> Result<&'static str, String> {
    let system = guard.system();
    system.checking_control(true);
    let done = guard.begin(Source::User).map(|ticket| {
        display.title("Control test");
        let done = steps(guard, display, ticket, places, stay, tell);
        // Read before finishing changes it.
        let state = guard.state();
        guard.finish(ticket);
        (done, state)
    });
    system.checking_control(false);
    match done? {
        (Err((true, Trouble::Ended)), State::Paused) => {
            if keep {
                settings::set(system, &[("control_checked", Some("true".into()))])?;
            }
            // What is allowed is asked again.
            system.checking_control(false);
            Ok(PASSED)
        }
        (Err((_, Trouble::Refused(why))), _) => Err(why),
        (Err((false, Trouble::Ended)), State::Paused) => {
            Err("You moved too early. Start the test again, and wait until I ask.".into())
        }
        (Err(_), _) => Err("The control test was stopped. Control stays off.".into()),
        (Ok(()), _) => {
            Err("I did not notice your hand, so control stays off. Start the test again.".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        guard::Hand,
        pretend::{Pretend, change, ms, rig, user},
    };

    fn saved(desk: &Pretend) -> Option<String> {
        settings::get(desk, "control_checked")
    }

    fn folder(desk: &Pretend) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        desk.world().folder = Some(dir.path().to_owned());
        dir
    }

    #[test]
    fn passes_only_when_the_hand_stopped_it_after_it_was_asked_to() {
        let (desk, screen, guard) = rig();
        let _dir = folder(&desk);
        desk.later(ms(12_000), user(Hand::Move { dx: 60, dy: 0 }));
        assert_eq!(run(&guard, &*screen), Ok(PASSED));
        assert_eq!(saved(&desk).as_deref(), Some("true"));
        assert_eq!(guard.state(), State::Paused);
    }

    #[test]
    fn the_practice_list_is_the_same_check_over_its_own_places() {
        let (desk, screen, guard) = rig();
        let _dir = folder(&desk);
        let rows = [(0.4, 0.4), (0.4, 0.5), (0.4, 0.6)];
        let seen = std::cell::RefCell::new(Vec::new());
        let tell = |at| seen.borrow_mut().push(at);
        desk.later(ms(16_000), user(Hand::Move { dx: 60, dy: 0 }));
        assert_eq!(practice(&guard, &*screen, &rows, false, &tell), Ok(PASSED));
        assert_eq!(saved(&desk), None, "a try saves nothing");
        assert_eq!(
            *seen.borrow(),
            [At::Place(0), At::Place(1), At::Place(2), At::YourTurn]
        );
        for wrong in [&rows[..1], &[(0.4, 0.4), (1.4, 0.5)]] {
            assert!(practice(&guard, &*screen, wrong, true, &tell).is_err());
        }
        assert_eq!(saved(&desk), None);
    }

    #[test]
    fn nobody_moving_leaves_control_off() {
        let (desk, screen, guard) = rig();
        let _dir = folder(&desk);
        assert!(run(&guard, &*screen).is_err());
        assert_eq!(saved(&desk), None);
        assert!(!desk.world().checking);
    }

    #[test]
    fn a_programs_hand_does_not_pass_it() {
        let (desk, screen, guard) = rig();
        let _dir = folder(&desk);
        desk.later(
            ms(12_000),
            crate::pretend::Happens::Hand(
                crate::guard::Whose::Program,
                Hand::Move { dx: 60, dy: 0 },
            ),
        );
        assert!(run(&guard, &*screen).is_err());
        assert_eq!(saved(&desk), None);
    }

    #[test]
    fn a_pointer_that_does_not_arrive_fails() {
        let (desk, screen, guard) = rig();
        let _dir = folder(&desk);
        desk.world().send_fails = Some(Box::new(|_| true));
        assert!(run(&guard, &*screen).is_err());
        assert_eq!(saved(&desk), None);
    }

    #[test]
    fn stopping_it_is_not_passing_it() {
        let (desk, screen, guard) = rig();
        let _dir = folder(&desk);
        desk.later(ms(12_000), change(|world| world.watching = false));
        assert!(run(&guard, &*screen).is_err());
        assert_eq!(saved(&desk), None);
    }
}
