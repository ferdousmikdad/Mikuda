//! The safety rules, one test for each line of `docs/describe/safety.md`
//! section 14, all on the pretend desktop.

use std::{
    sync::{Arc, Mutex, mpsc},
    thread,
};

use crate::{
    act::{Action, Point, Request, Seen, look, run},
    guard::{Guard, Hand, Press, Source, State, Ticket, Trouble, Whose},
    input::{Button, Input, Key},
    pretend::*,
    screen::{Rect, absolute},
    system::{Launch, System, WindowAction},
};

fn move_by(dx: i32) -> Happens {
    user(Hand::Move { dx, dy: 0 })
}

fn click(at: Point, name: &str) -> Action {
    Action::Click {
        at,
        button: Button::Left,
        times: 1,
        name: name.into(),
        held: Vec::new(),
    }
}

/// Look, then do one action on what was seen.
fn act(guard: &Guard, ticket: Ticket, action: Action) -> Result<Option<Seen>, Trouble> {
    let shot = look(guard, ticket)?.shot.id;
    run(
        guard,
        ticket,
        &Request {
            action,
            shot,
            reason: String::new(),
        },
    )
}

fn drag() -> Action {
    Action::Drag {
        from: (0.2, 0.2),
        to: (0.8, 0.8),
        name: "picture".into(),
    }
}

/// How many buttons and keys are still down, from what was sent.
fn down(desk: &Pretend) -> Vec<Input> {
    let mut down: Vec<Input> = Vec::new();
    for input in desk.world().inputs() {
        match input {
            Input::KeyDown(_) | Input::ButtonDown(_) => down.push(input),
            Input::KeyUp(key) => down.retain(|d| *d != Input::KeyDown(key)),
            Input::ButtonUp(button) => down.retain(|d| *d != Input::ButtonDown(button)),
            _ => {}
        }
    }
    down
}

const TAKEOVERS: [Hand; 5] = [
    Hand::Key,
    Hand::Press {
        on_mikuda: false,
        at: (0, 0),
    },
    Hand::Scroll,
    Hand::EscDown,
    Hand::Move { dx: 7, dy: 0 },
];

#[test]
fn every_takeover_pauses_and_lets_go_in_the_middle_of_a_drag() {
    for hand in TAKEOVERS {
        let (desk, _, guard, ticket) = working();
        // Far enough in that the button is down.
        desk.after_inputs(30, user(hand));
        assert_eq!(act(&guard, ticket, drag()).err(), Some(Trouble::Ended));
        assert_eq!(guard.state(), State::Paused, "{hand:?}");
        let sent = desk.world().inputs();
        assert!(sent.contains(&Input::ButtonDown(Button::Left)), "{hand:?}");
        assert!(down(&desk).is_empty(), "{hand:?}");
        // Nothing but the release after the hand.
        assert_eq!(sent.len(), 31, "{hand:?}");
    }
}

#[test]
fn what_is_not_a_takeover() {
    for happens in [
        user(Hand::EscUp),
        user(Hand::Press {
            on_mikuda: true,
            at: (0, 0),
        }),
        move_by(5),
        move_by(6),
        Happens::Hand(Whose::Mikuda, Hand::Key),
        Happens::Hand(Whose::Mikuda, Hand::Move { dx: 500, dy: 0 }),
        Happens::Hand(
            Whose::Program,
            Hand::Press {
                on_mikuda: false,
                at: (0, 0),
            },
        ),
    ] {
        let (desk, _, guard, ticket) = working();
        desk.now_happens(happens);
        assert_eq!(guard.check(ticket), Ok(()));
    }
}

#[test]
fn small_moves_add_up_but_a_shaking_or_old_one_does_not() {
    let (desk, _, guard, ticket) = working();
    for _ in 0..20 {
        for dx in [4, -4] {
            desk.now_happens(move_by(dx));
            desk.sleep(ms(20));
            assert_eq!(guard.check(ticket), Ok(()));
        }
    }
    // Far apart in time, so they are not added up.
    for _ in 0..5 {
        desk.sleep(ms(400));
        desk.now_happens(move_by(5));
        assert_eq!(guard.check(ticket), Ok(()));
    }
    // A slow, steady hand is noticed.
    desk.sleep(ms(400));
    for _ in 0..4 {
        desk.now_happens(move_by(2));
        desk.sleep(ms(50));
    }
    assert_eq!(guard.state(), State::Paused);
}

#[test]
fn only_the_user_resumes() {
    let (desk, _, guard, _) = working();
    desk.now_happens(user(Hand::Key));
    assert_eq!(guard.state(), State::Paused);
    for source in [Source::Model, Source::Tool] {
        desk.now_happens(Happens::Resume(source));
        assert_eq!(guard.state(), State::Paused);
        assert!(guard.begin(source).is_err());
    }
    desk.now_happens(Happens::Resume(Source::User));
    assert_eq!(guard.state(), State::Ready);
}

fn esc_twice(desk: &Pretend, gap: u64) {
    desk.now_happens(user(Hand::EscDown));
    desk.now_happens(user(Hand::EscUp));
    desk.sleep(ms(gap));
    desk.now_happens(user(Hand::EscDown));
    desk.now_happens(user(Hand::EscUp));
}

#[test]
fn esc_twice_stops_from_every_state() {
    for start in [State::Ready, State::Running, State::Paused, State::Stopped] {
        let (desk, _, guard) = rig();
        if start != State::Ready {
            guard.begin(Source::User).unwrap();
        }
        if start == State::Paused {
            desk.now_happens(user(Hand::Key));
        }
        if start == State::Stopped {
            esc_twice(&desk, 100);
            guard.tick();
            desk.sleep(ms(1000));
        }
        assert_eq!(guard.state(), start);
        esc_twice(&desk, 100);
        assert_eq!(guard.state(), State::Stopped, "from {start:?}");
        assert!(guard.begin(Source::Tool).is_err());
        assert!(guard.begin(Source::User).is_ok());
    }
}

#[test]
fn esc_twice_needs_two_real_presses_close_together() {
    let (desk, _, guard) = rig();
    esc_twice(&desk, 500);
    assert_eq!(guard.state(), State::Ready);
    // Held down, it repeats: one press.
    desk.sleep(ms(1000));
    for _ in 0..5 {
        desk.now_happens(user(Hand::EscDown));
        desk.sleep(ms(30));
    }
    desk.now_happens(user(Hand::EscUp));
    assert_eq!(guard.state(), State::Ready);
    // Our own never count.
    desk.sleep(ms(1000));
    for _ in 0..4 {
        desk.now_happens(Happens::Hand(Whose::Mikuda, Hand::EscDown));
        desk.now_happens(Happens::Hand(Whose::Mikuda, Hand::EscUp));
    }
    assert_eq!(guard.state(), State::Ready);
}

#[test]
fn keys_are_let_go_after_a_stop_and_a_newer_request() {
    let (desk, _, guard, ticket) = working();
    guard.send(ticket, Input::KeyDown(Key::Ctrl)).unwrap();
    guard.send(ticket, Input::KeyDown(Key::Shift)).unwrap();
    desk.now_happens(Happens::Click(Whose::User, Press::Stop));
    assert_eq!(guard.state(), State::Stopped);
    let sent = desk.world().inputs();
    assert_eq!(
        sent[2..],
        [Input::KeyUp(Key::Shift), Input::KeyUp(Key::Ctrl)]
    );
    // The old number is refused from now on.
    let new = guard.begin(Source::User).unwrap();
    assert_eq!(
        guard.send(ticket, Input::KeyDown(Key::Alt)),
        Err(Trouble::Ended)
    );
    guard.send(new, Input::KeyDown(Key::Alt)).unwrap();
    guard.begin(Source::User).unwrap();
    assert!(down(&desk).is_empty());
}

#[test]
fn a_release_that_fails_is_tried_again_and_the_others_still_happen() {
    let (desk, screen, guard, ticket) = working();
    guard.send(ticket, Input::KeyDown(Key::Ctrl)).unwrap();
    guard.send(ticket, Input::KeyDown(Key::Shift)).unwrap();
    desk.world().send_fails = Some(Box::new(|input| input == Input::KeyUp(Key::Shift)));
    guard.finish(ticket);
    assert_eq!(guard.state(), State::Paused);
    assert_eq!(down(&desk), [Input::KeyDown(Key::Shift)]);
    assert!(!screen.problems.lock().unwrap().is_empty());
    assert!(guard.begin(Source::User).is_err());
    desk.world().send_fails = None;
    guard.tick();
    assert!(down(&desk).is_empty());
    assert!(guard.begin(Source::User).is_ok());
}

#[test]
fn a_send_that_fails_ends_the_work_and_lets_go() {
    let (desk, screen, guard, ticket) = working();
    desk.world().send_fails = Some(Box::new(|input| matches!(input, Input::Text(_))));
    guard.send(ticket, Input::KeyDown(Key::Ctrl)).unwrap();
    assert_eq!(guard.send(ticket, Input::Text('s')), Err(Trouble::Ended));
    assert!(down(&desk).is_empty());
    // What was typed is not written down.
    assert!(!screen.problems.lock().unwrap()[0].contains('\''));
}

#[test]
fn stops_when_it_cannot_see_the_hands() {
    for how in [change(|world| world.watching = false), Happens::Lost] {
        let (desk, screen, guard, ticket) = working();
        guard.send(ticket, Input::ButtonDown(Button::Left)).unwrap();
        desk.now_happens(how);
        assert_eq!(guard.state(), State::Stopped);
        assert!(down(&desk).is_empty());
        assert_eq!(screen.problems.lock().unwrap().len(), 1);
    }
}

#[test]
fn nothing_acts_without_the_watchers() {
    let desk = Arc::new(Pretend::new());
    desk.world().watch_fails = true;
    let guard = Guard::new(desk.clone(), Arc::new(Screen::default()));
    assert!(guard.start_watching().is_err());
    assert!(guard.begin(Source::User).is_err());
}

#[test]
fn stop_works_while_a_capture_hangs() {
    let (desk, screen, guard, ticket) = working();
    let (go, wait) = mpsc::channel();
    desk.world().hang_capture = Some(wait);
    guard.send(ticket, Input::KeyDown(Key::Ctrl)).unwrap();
    let work = {
        let guard = guard.clone();
        thread::spawn(move || look(&guard, ticket).map(|_| ()))
    };
    while desk.world().hang_capture.is_some() {
        thread::yield_now();
    }
    let before = *screen.cleared.lock().unwrap();
    esc_twice(&desk, 100);
    assert_eq!(guard.state(), State::Stopped);
    assert!(down(&desk).is_empty());
    assert_eq!(*screen.cleared.lock().unwrap(), before + 1);
    go.send(()).unwrap();
    assert_eq!(work.join().unwrap(), Err(Trouble::Ended));
}

#[test]
fn a_question_that_cannot_be_shown_stops_everything() {
    let (_, screen, guard, ticket) = working();
    *screen.cannot_show.lock().unwrap() = true;
    assert_eq!(guard.ask(ticket, "x"), Err(Trouble::Ended));
    assert_eq!(guard.state(), State::Stopped);
}

#[test]
fn without_a_confirm_button_risky_things_are_refused() {
    let (desk, screen, guard, ticket) = working();
    *screen.no_button.lock().unwrap() = true;
    let done = act(&guard, ticket, Action::Keys("Delete".into()));
    assert!(matches!(done, Err(Trouble::Refused(_))));
    assert!(desk.world().inputs().is_empty());
    assert_eq!(guard.state(), State::Running);
}

/// Ask by pressing a risky button, and let `happens` answer after a second.
fn asking(happens: impl FnOnce(&Pretend)) -> (Arc<Pretend>, Result<(), Trouble>, State) {
    let (desk, _, guard, ticket) = working();
    happens(&desk);
    let done = act(&guard, ticket, Action::Keys("Ctrl+Enter".into())).map(|_| ());
    let state = guard.state();
    (desk, done, state)
}

fn confirm(number: u64) -> Happens {
    Happens::Click(Whose::User, Press::Confirm(number))
}

#[test]
fn a_real_click_on_confirm_does_it_exactly_once() {
    let (desk, done, state) = asking(|desk| {
        desk.later(ms(1000), confirm(1));
        desk.later(ms(1000), confirm(1));
    });
    assert_eq!(done, Ok(()));
    assert_eq!(state, State::Running);
    let enters = desk
        .world()
        .inputs()
        .iter()
        .filter(|i| **i == Input::KeyDown(Key::Enter))
        .count();
    assert_eq!(enters, 1);
}

#[test]
fn nothing_else_says_yes() {
    let nobody: [fn(&Pretend); 7] = [
        |_| {},
        |desk| desk.later(ms(1000), confirm(2)),
        |desk| desk.later(ms(10_500), confirm(1)),
        |desk| desk.later(ms(1000), Happens::Click(Whose::Program, Press::Confirm(1))),
        |desk| desk.later(ms(1000), Happens::Click(Whose::User, Press::Cancel(1))),
        |desk| desk.later(ms(1000), user(Hand::EscDown)),
        |desk| {
            desk.later(
                ms(1000),
                user(Hand::Press {
                    on_mikuda: false,
                    at: (0, 0),
                }),
            )
        },
    ];
    for (index, happens) in nobody.into_iter().enumerate() {
        let (desk, done, state) = asking(happens);
        assert_eq!(done, Err(Trouble::Ended), "case {index}");
        assert_eq!(state, State::Paused, "case {index}");
        assert!(desk.world().inputs().is_empty(), "case {index}");
    }
}

#[test]
fn moving_to_reach_confirm_is_allowed() {
    let (_, done, _) = asking(|desk| {
        desk.later(ms(500), move_by(300));
        desk.later(
            ms(600),
            user(Hand::Press {
                on_mikuda: true,
                at: (0, 0),
            }),
        );
        desk.later(ms(600), confirm(1));
    });
    assert_eq!(done, Ok(()));
}

#[test]
fn a_changed_screen_cancels_after_confirm() {
    let changes: [fn(&mut World); 3] = [
        |world| world.shade += 9,
        |world| world.front = Some(front("2", "notepad")),
        |world| world.monitors[0].dpi = 144,
    ];
    for how in changes {
        let (desk, done, _) = asking(|desk| {
            desk.later(ms(500), change(how));
            desk.later(ms(1000), confirm(1));
        });
        assert!(matches!(done, Err(Trouble::Refused(_))));
        assert!(desk.world().inputs().is_empty());
    }
    // A blinking colour this small is the same screen.
    let (_, done, _) = asking(|desk| {
        desk.later(ms(500), change(|world| world.shade += 8));
        desk.later(ms(1000), confirm(1));
    });
    assert_eq!(done, Ok(()));
}

#[test]
fn a_request_taken_back_cannot_be_confirmed() {
    let (desk, screen, guard, ticket) = working();
    let (world, taker) = (desk.clone(), guard.clone());
    *screen.on_ask.lock().unwrap() = Some(Box::new(move || {
        taker.withdraw();
        world.now_happens(confirm(1));
    }));
    assert!(matches!(guard.ask(ticket, "x"), Err(Trouble::Refused(_))));
    assert!(desk.world().inputs().is_empty());
}

#[test]
fn a_click_by_position_on_send_asks_even_if_the_model_calls_it_next() {
    let (desk, screen, guard, ticket) = working();
    desk.world().names = vec![(
        Rect {
            x: 600,
            y: 330,
            width: 80,
            height: 40,
        },
        "Send".into(),
    )];
    desk.later(ms(2000), confirm(1));
    act(&guard, ticket, click((0.5, 0.48), "Next")).unwrap();
    assert_eq!(screen.asked.lock().unwrap()[0].1, "Click \"Send\"");
    // And on the model's word alone.
    desk.world().names.clear();
    desk.later(ms(2000), confirm(2));
    act(&guard, ticket, click((0.1, 0.1), "Delete file")).unwrap();
    assert_eq!(screen.asked.lock().unwrap().len(), 2);
}

#[test]
fn a_name_windows_does_not_agree_with_is_refused() {
    let (desk, _, guard, ticket) = working();
    desk.world().names = vec![(
        Rect {
            x: 0,
            y: 0,
            width: 1280,
            height: 720,
        },
        "Text editor".into(),
    )];
    let done = act(&guard, ticket, click((0.5, 0.5), "Save button"));
    assert!(matches!(done, Err(Trouble::Refused(_))));
    assert!(desk.world().inputs().is_empty());
    act(&guard, ticket, click((0.5, 0.5), "the text area")).unwrap();
}

#[test]
fn each_kind_of_risky_action_asks() {
    let risky = [
        Action::Keys("Backspace".into()),
        Action::Keys("Shift+Enter".into()),
        Action::Type("rm -rf x".into()),
        click((0.5, 0.5), "Pay now"),
        Action::Open(Launch::App("Uninstall Thing".into())),
    ];
    for action in risky {
        let (_, screen, guard, ticket) = working();
        let _ = act(&guard, ticket, action.clone());
        assert_eq!(screen.asked.lock().unwrap().len(), 1, "{action:?}");
    }
    // Enter and new lines ask only in chat and mail.
    for (app, asks) in [("slack", 1), ("notepad", 0)] {
        for action in [Action::Keys("Enter".into()), Action::Type("a\nb".into())] {
            let (desk, screen, guard, ticket) = working();
            desk.world().front = Some(front("1", app));
            let _ = act(&guard, ticket, action);
            assert_eq!(screen.asked.lock().unwrap().len(), asks, "{app}");
        }
    }
    let (_, screen, guard, ticket) = working();
    act(
        &guard,
        ticket,
        Action::Type("the model and the senders".into()),
    )
    .unwrap();
    assert!(screen.asked.lock().unwrap().is_empty());
}

#[test]
fn old_information_is_never_used() {
    let (desk, _, guard, ticket) = working();
    let typing = |shot| Request {
        action: Action::Type("a".into()),
        shot,
        reason: String::new(),
    };
    let first = look(&guard, ticket).unwrap().shot.id;
    for _ in 0..16 {
        look(&guard, ticket).unwrap();
    }
    let refused = |done: Result<_, Trouble>| matches!(done, Err(Trouble::Refused(_)));
    assert!(refused(run(&guard, ticket, &typing(first)).map(|_| ())));
    let shot = look(&guard, ticket).unwrap().shot.id;
    desk.world().front = Some(front("2", "other"));
    assert!(refused(run(&guard, ticket, &typing(shot)).map(|_| ())));
    let shot = look(&guard, ticket).unwrap().shot.id;
    desk.world()
        .monitors
        .push(monitor("two", 1280, 0, 800, 600, 96));
    assert!(refused(run(&guard, ticket, &typing(shot)).map(|_| ())));
    // A screenshot from before a new request is gone.
    let shot = look(&guard, ticket).unwrap().shot.id;
    let new = guard.begin(Source::User).unwrap();
    assert!(refused(run(&guard, new, &typing(shot)).map(|_| ())));
    assert_eq!(
        run(&guard, ticket, &typing(shot)).err(),
        Some(Trouble::Ended)
    );
    assert!(desk.world().inputs().is_empty());
}

#[test]
fn an_administrator_window_is_refused() {
    let (desk, _, guard, ticket) = working();
    desk.world().front.as_mut().unwrap().elevated = true;
    let done = act(&guard, ticket, Action::Type("a".into()));
    assert!(matches!(done, Err(Trouble::Refused(_))));
    assert!(desk.world().inputs().is_empty());
}

#[test]
fn a_failed_picture_says_done_but_not_seen() {
    let (desk, _, guard, ticket) = working();
    desk.after_inputs(1, change(|world| world.capture_fails = true));
    let done = act(&guard, ticket, Action::Type("a".into()));
    assert!(matches!(done, Ok(None)));
    assert_eq!(desk.world().inputs(), [Input::Text('a')]);
}

#[test]
fn the_fourth_same_action_is_refused_and_a_new_request_resets_it() {
    let (_, _, guard, ticket) = working();
    for x in [0.500, 0.503, 0.505] {
        act(&guard, ticket, click((x, 0.5), "box")).unwrap();
        // Looking and waiting do not count.
        act(&guard, ticket, Action::Wait(10)).unwrap();
    }
    let fourth = act(&guard, ticket, click((0.501, 0.5), "box"));
    assert!(matches!(fourth, Err(Trouble::Refused(_))));
    act(&guard, ticket, click((0.7, 0.5), "box")).unwrap();
    let ticket = guard.begin(Source::User).unwrap();
    act(&guard, ticket, click((0.5, 0.5), "box")).unwrap();
}

#[test]
fn bad_values_are_refused_before_anything_moves() {
    let (desk, _, guard, ticket) = working();
    for action in [
        click((1.5, 0.5), "x"),
        click((0.5, f32::NAN), "x"),
        click((0.5, 0.5), " "),
        Action::Keys(String::new()),
        Action::Type(String::new()),
        Action::Scroll {
            at: (0.5, 0.5),
            steps: 0,
        },
    ] {
        let done = act(&guard, ticket, action.clone());
        assert!(matches!(done, Err(Trouble::Refused(_))), "{action:?}");
    }
    assert!(desk.world().inputs().is_empty());
}

#[test]
fn a_glide_ends_on_the_exact_pixel_in_time_on_a_second_monitor() {
    let (desk, _, guard, ticket) = working();
    desk.world().monitors = vec![
        monitor("left", -1920, -200, 1920, 1080, 144),
        monitor("main", 0, 0, 1280, 720, 96),
    ];
    let mut window = front("1", "notepad");
    window.area = Rect {
        x: -1800,
        y: 0,
        width: 800,
        height: 600,
    };
    desk.world().front = Some(window);
    desk.world().pointer = (900, 600);
    let start = desk.world().clock;
    act(&guard, ticket, Action::Move((0.25, 0.5))).unwrap();
    let world = desk.world();
    let (when, last) = *world.sent.last().unwrap();
    assert_eq!(last, Input::MoveTo(-1440, 340));
    let took = when - start;
    assert!(took >= ms(150) && took <= ms(300), "{took:?}");
    assert!(world.sent.len() > 10);
}

#[test]
fn a_gap_between_monitors_is_never_crossed_into() {
    let (desk, _, guard, ticket) = working();
    desk.world().monitors = vec![
        monitor("a", 0, 0, 1280, 720, 96),
        monitor("b", 2000, 0, 1280, 720, 96),
    ];
    act(&guard, ticket, Action::Move((0.5, 0.5))).unwrap();
    desk.world().front = None;
    desk.world().pointer = (2500, 300);
    act(&guard, ticket, Action::Move((0.1, 0.5))).unwrap();
    assert!(desk.world().inputs().iter().all(|input| match input {
        Input::MoveTo(x, _) => !(1280..2000).contains(x),
        _ => true,
    }));
}

#[test]
fn any_language_is_typed_one_character_at_a_time() {
    let (desk, _, guard, ticket) = working();
    act(&guard, ticket, Action::Type("a বাংলা 😀\r\n\t".into())).unwrap();
    let mut expected: Vec<Input> = "a বাংলা 😀".chars().map(Input::Text).collect();
    for key in [Key::Enter, Key::Tab] {
        expected.extend([Input::KeyDown(key), Input::KeyUp(key)]);
    }
    assert_eq!(desk.world().inputs(), expected);
}

#[test]
fn typing_stops_in_the_middle_of_a_word_and_when_a_window_jumps_in() {
    let (desk, _, guard, ticket) = working();
    desk.after_inputs(3, user(Hand::Key));
    assert_eq!(
        act(&guard, ticket, Action::Type("abcdefgh".into())).err(),
        Some(Trouble::Ended)
    );
    assert_eq!(desk.world().inputs().len(), 3);

    let (desk, _, guard, ticket) = working();
    desk.after_inputs(2, change(|world| world.front = Some(front("9", "popup"))));
    let done = act(&guard, ticket, Action::Type("abcdefgh".into()));
    assert!(matches!(done, Err(Trouble::Refused(_))));
    assert_eq!(desk.world().inputs().len(), 2);
}

#[test]
fn keys_go_down_in_order_and_up_backwards() {
    let (desk, _, guard, ticket) = working();
    act(&guard, ticket, Action::Keys("Ctrl+Shift+t".into())).unwrap();
    let keys = [Key::Ctrl, Key::Shift, Key::Char('t')];
    let mut expected: Vec<Input> = keys.into_iter().map(Input::KeyDown).collect();
    expected.extend(keys.into_iter().rev().map(Input::KeyUp));
    assert_eq!(desk.world().inputs(), expected);
}

#[test]
fn scrolling_and_windows_arrive_once() {
    let (desk, _, guard, ticket) = working();
    act(
        &guard,
        ticket,
        Action::Scroll {
            at: (0.5, 0.5),
            steps: -3,
        },
    )
    .unwrap();
    let scrolls = desk.world().inputs();
    assert_eq!(
        scrolls.iter().filter(|i| **i == Input::Scroll(-1)).count(),
        3
    );
    act(
        &guard,
        ticket,
        Action::Window {
            action: WindowAction::Close,
            id: "7".into(),
        },
    )
    .unwrap();
    assert_eq!(
        desk.world().window_acts,
        [(WindowAction::Close, "7".to_string())]
    );
}

#[test]
fn waits_for_the_hands_to_come_off_first() {
    let (desk, _, guard, ticket) = working();
    // The Enter that sent the request is let go, and the mouse still moves.
    desk.later(ms(100), user(Hand::Key));
    desk.later(ms(200), move_by(50));
    let start = desk.world().clock;
    guard.wait_for_hands_off(ticket).unwrap();
    let waited = desk.world().clock - start;
    assert!(waited >= ms(500) && waited < ms(700), "{waited:?}");
    assert_eq!(guard.state(), State::Running);
    // Never more than 2.5 s.
    desk.world().hands_down = true;
    let start = desk.world().clock;
    guard.wait_for_hands_off(ticket).unwrap();
    assert!(desk.world().clock - start < ms(2600));
    // Esc twice still stops while waiting.
    desk.later(ms(50), user(Hand::EscDown));
    desk.later(ms(60), user(Hand::EscUp));
    desk.later(ms(90), user(Hand::EscDown));
    assert_eq!(guard.wait_for_hands_off(ticket), Err(Trouble::Ended));
    assert_eq!(guard.state(), State::Stopped);
}

#[test]
fn the_middle_of_every_pixel_on_a_wide_desktop() {
    let (start, width) = (-3840, 3840 + 5120);
    for place in start..start + width {
        let n = i64::from(absolute(place, start, width));
        assert!((0..65536).contains(&n));
        assert_eq!(n * i64::from(width) / 65536, i64::from(place - start));
    }
}

#[test]
fn the_way_to_confirm_does_not_count_after_it() {
    let (desk, screen, guard, ticket) = working();
    let (hand, inbox) = (desk.clone(), guard.clone());
    *screen.on_ask.lock().unwrap() = Some(Box::new(move || {
        hand.later(ms(20), move_by(40));
        hand.later(ms(30), Happens::Click(Whose::User, Press::Confirm(1)));
        // A small shake just after the click.
        hand.later(ms(40), move_by(2));
    }));
    assert_eq!(inbox.ask(ticket, "Delete it"), Ok(()));
    desk.sleep(ms(50));
    assert_eq!(guard.state(), State::Running);
}

#[test]
fn a_blinking_cursor_does_not_cancel_a_confirmed_action() {
    let (desk, screen, guard, ticket) = working();
    let hand = desk.clone();
    *screen.on_ask.lock().unwrap() = Some(Box::new(move || {
        // Different when Confirm is clicked, and the same again a bit later.
        hand.later(ms(10), change(|world| world.shade = 200));
        hand.later(ms(20), Happens::Click(Whose::User, Press::Confirm(1)));
        hand.later(ms(300), change(|world| world.shade = 100));
    }));
    assert!(act(&guard, ticket, Action::Keys("Delete".into())).is_ok());
    assert!(!desk.world().inputs().is_empty());
}

#[test]
fn a_change_of_course_lets_the_action_in_progress_finish_then_ends() {
    let (_, _, guard, ticket) = working();
    // An action runs.
    guard.hands_off(ticket).unwrap();
    guard.change_course();
    // It may finish: no half a word.
    assert_eq!(guard.state(), State::Running);
    guard.send(ticket, Input::Text('h')).unwrap();
    guard.send(ticket, Input::Text('i')).unwrap();
    assert!(guard.check(ticket).is_ok());
    // No next action.
    assert_eq!(guard.between_actions(ticket), Err(Trouble::Ended));
    assert_eq!(guard.state(), State::Ready);
    assert!(guard.changed_course(ticket));
    // A new request may begin.
    let new = guard.begin(Source::User).unwrap();
    assert!(!guard.changed_course(new));
}

#[test]
fn a_change_of_course_while_thinking_or_asking_ends_at_once() {
    let (_, _, guard, ticket) = working();
    guard.between_actions(ticket).unwrap();
    guard.change_course();
    assert_eq!(guard.check(ticket), Err(Trouble::Ended));
    assert_eq!(guard.state(), State::Ready);
    assert!(guard.changed_course(ticket));
    // Nothing runs: a new request is not a change, and resumes a pause.
    let (desk, _, guard, ticket) = working();
    desk.now_happens(user(Hand::Key));
    assert_eq!(guard.state(), State::Paused);
    guard.change_course();
    assert_eq!(guard.state(), State::Ready);
    assert!(!guard.changed_course(ticket));
}

#[test]
fn stop_still_wins_during_a_change_of_course() {
    let (desk, _, guard, ticket) = working();
    guard.hands_off(ticket).unwrap();
    guard.send(ticket, Input::KeyDown(Key::Ctrl)).unwrap();
    guard.change_course();
    desk.now_happens(Happens::Click(Whose::User, Press::Stop));
    assert_eq!(guard.state(), State::Stopped);
    assert_eq!(guard.check(ticket), Err(Trouble::Ended));
    assert!(!guard.changed_course(ticket));
    assert!(down(&desk).is_empty());
}

/// Ask to click "Send" with the box shown at once, and let `happens` answer.
/// Says whether Tab was offered.
fn sending(name: &str, happens: impl FnOnce(&Pretend)) -> (Result<(), Trouble>, State, bool) {
    let (desk, screen, guard, ticket) = working();
    let whole = desk.world().monitors[0].area;
    desk.world().names = vec![(whole, name.into())];
    let shower = guard.clone();
    *screen.on_ask.lock().unwrap() = Some(Box::new(move || shower.shown(1)));
    happens(&desk);
    let done = act(&guard, ticket, click((0.5, 0.5), name)).map(|_| ());
    let offered = *screen.tab.lock().unwrap();
    assert_eq!(desk.world().tab, None, "Tab is the user's own again");
    let clicked = desk
        .world()
        .inputs()
        .iter()
        .any(|input| matches!(input, Input::ButtonDown(_)));
    assert_eq!(clicked, done.is_ok());
    (done, guard.state(), offered)
}

#[test]
fn a_real_tab_sends() {
    let (done, _, offered) = sending("Send", |desk| desk.later(ms(1000), user(Hand::Tab)));
    assert_eq!((done, offered), (Ok(()), true));
}

/// A case, and what happens in it.
type Case = (&'static str, fn(&Pretend));

#[test]
fn the_mail_open_behind_a_new_one_does_not_matter() {
    let (done, _, offered) = sending("Send", |desk| {
        let mut world = desk.world();
        if let Some(front) = &mut world.front {
            front.title = "Your subscription access has been paused - Gmail".into();
        }
        drop(world);
        desk.later(ms(1000), user(Hand::Tab));
    });
    assert_eq!((done, offered), (Ok(()), true));
}

#[test]
fn no_other_tab_says_yes() {
    let cases: [Case; 8] = [
        ("a program's", |desk| {
            desk.later(ms(1000), Happens::Hand(Whose::Program, Hand::Tab));
        }),
        ("too early", |desk| desk.later(ms(300), user(Hand::Tab))),
        // Held down, or with Shift or Alt: the watcher reports it as a key.
        ("with another key", |desk| {
            desk.later(ms(1000), user(Hand::Key))
        }),
        ("while typing", |desk| {
            desk.later(ms(0), user(Hand::Key));
            desk.later(ms(1), user(Hand::Tab));
        }),
        ("after the time", |desk| {
            desk.later(ms(10_500), user(Hand::Tab))
        }),
        ("after Esc", |desk| {
            desk.later(ms(900), user(Hand::EscDown));
            desk.later(ms(1000), user(Hand::Tab));
        }),
        ("from Mikuda", |desk| {
            desk.later(ms(1000), Happens::Hand(Whose::Mikuda, Hand::Tab));
        }),
        ("then another key", |desk| {
            desk.later(ms(1000), user(Hand::Tab));
            desk.later(ms(1000), user(Hand::Key));
        }),
    ];
    for (case, happens) in cases {
        let (done, state, _) = sending("Send", happens);
        assert_eq!(done, Err(Trouble::Ended), "{case}");
        assert_eq!(state, State::Paused, "{case}");
    }
}

#[test]
fn tab_never_deletes_or_pays() {
    for name in ["Delete", "Pay now", "Submit order", "Allow"] {
        let (done, _, offered) = sending(name, |desk| desk.later(ms(1000), user(Hand::Tab)));
        assert_eq!((done, offered), (Err(Trouble::Ended), false), "{name}");
    }
    // Where Tab cannot be kept from the app, it is never offered.
    let (done, _, offered) = sending("Send", |desk| {
        desk.world().no_tab = true;
        desk.later(ms(1000), user(Hand::Tab));
    });
    assert_eq!((done, offered), (Err(Trouble::Ended), false));
}

#[test]
fn tab_waits_for_a_pause_in_typing_and_for_the_box() {
    let (desk, screen, guard, ticket) = working();
    guard.between_actions(ticket).unwrap();
    // A brain that only talks so far does not mind the user's typing.
    guard.finish(ticket);
    let ticket = guard.begin_talking().unwrap();
    desk.now_happens(user(Hand::Key));
    let typed = desk.now();
    let (shower, watched) = (guard.clone(), desk.clone());
    let seen = Arc::new(Mutex::new(None));
    let saw = seen.clone();
    *screen.on_ask.lock().unwrap() = Some(Box::new(move || {
        let hidden = watched.world().tab;
        shower.shown(1);
        *saw.lock().unwrap() = Some((hidden, watched.world().tab));
    }));
    desk.later(ms(1500), user(Hand::Tab));
    assert_eq!(guard.ask_here(ticket, "Click \"Send\"", true), Ok(()));
    let (hidden, shown) = seen.lock().unwrap().take().unwrap();
    assert_eq!(hidden, None, "not before the box is there");
    assert_eq!(shown.unwrap().0, typed + ms(1000));
}

#[test]
fn in_background_tab_is_the_users_own() {
    let (desk, screen, guard, _) = working();
    let ticket = guard.begin_talking().unwrap();
    guard.only_behind(ticket).unwrap();
    let shower = guard.clone();
    *screen.on_ask.lock().unwrap() = Some(Box::new(move || shower.shown(1)));
    desk.later(ms(1000), user(Hand::Tab));
    let done = guard.ask_here(ticket, "Click \"Send\"", true);
    assert_eq!(done, Err(Trouble::Ended), "the time ran out");
    assert!(!*screen.tab.lock().unwrap());
}

#[test]
fn in_a_design_app_removing_asks_nothing_but_the_rest_still_asks() {
    let (desk, screen, guard, ticket) = working();
    // A question would be refused here, so what is done asked nothing.
    *screen.no_button.lock().unwrap() = true;
    desk.world().front = Some(crate::pretend::front("1", "Figma"));
    let with = |action: Action, reason: &str| {
        let shot = look(&guard, ticket).unwrap().shot.id;
        let request = Request {
            action,
            shot,
            reason: reason.into(),
        };
        run(&guard, ticket, &request).map(|_| ())
    };
    assert_eq!(
        with(Action::Keys("Delete".into()), "remove the circle"),
        Ok(())
    );
    assert_eq!(with(Action::Keys("Backspace".into()), ""), Ok(()));
    assert!(with(Action::Keys("Shift+Delete".into()), "").is_err());
    assert!(with(Action::Keys("Delete".into()), "pay for the plan").is_err());
    // A Delete or Remove button on an element asks nothing either, but one
    // that deletes an account or empties the trash still asks.
    let mut at = 0.1;
    let mut button = |name: &str| {
        at += 0.05;
        let whole = Rect {
            x: 0,
            y: 0,
            width: 1280,
            height: 720,
        };
        desk.world().names = vec![(whole, name.into())];
        with(click((at, 0.5), name), "")
    };
    for name in ["Delete", "Remove layer", "Move to trash", "Delete clip"] {
        assert_eq!(button(name), Ok(()), "{name}");
    }
    for name in [
        "Delete account",
        "Empty trash",
        "Delete forever",
        "Remove member",
        "Share",
        "Publish",
    ] {
        assert!(button(name).is_err(), "{name}");
    }
    desk.world().names.clear();
    // A web page called Figma is not Figma; a browser tab of Figma is.
    desk.world().front = Some(crate::pretend::front("2", "chrome"));
    desk.world().front.as_mut().unwrap().title = "How to use Figma - Google Search".into();
    assert!(with(Action::Keys("Delete".into()), "").is_err());
    desk.world().front.as_mut().unwrap().title = "Clock \u{2013} Figma".into();
    assert_eq!(with(Action::Keys("Delete".into()), ""), Ok(()));
    // Anywhere else, Delete still asks.
    desk.world().front = Some(crate::pretend::front("3", "notepad"));
    assert!(with(Action::Keys("Delete".into()), "").is_err());
}

#[test]
fn the_screen_gets_ready_once_when_the_user_starts_to_talk_or_type() {
    let desk = Arc::new(Pretend::new());
    let guard = Guard::new(desk.clone(), Arc::new(Screen::default()));
    assert!(guard.listen(true));
    assert!(guard.listen(true));
    assert_eq!(desk.world().screen_readied, 1, "once, not for every sound");
    guard.listen(false);
    assert!(guard.start_typing());
    assert!(guard.start_typing());
    assert_eq!(desk.world().screen_readied, 2);
}

#[test]
fn what_the_users_words_ordered_asks_nothing_once_and_the_rest_still_asks() {
    let (desk, screen, guard, ticket) = working();
    // A question would be refused here, so what is done asked nothing.
    *screen.no_button.lock().unwrap() = true;
    desk.world().front = Some(crate::pretend::front("1", "Mail"));
    let whole = Rect {
        x: 0,
        y: 0,
        width: 1280,
        height: 720,
    };
    let mut at = 0.1;
    let mut press = |real: &str, called: &str, reason: &str| {
        at += 0.05;
        desk.world().names = vec![(whole, real.into())];
        let shot = look(&guard, ticket).unwrap().shot.id;
        let request = Request {
            action: click((at, 0.5), called),
            shot,
            reason: reason.into(),
        };
        run(&guard, ticket, &request).is_ok()
    };
    let order = |request: &str| guard.said(ticket, crate::said::read(request));
    assert!(!press("Send", "Send", "send the mail"), "nothing was said");
    order("write a mail to Rafi about the logo and send it");
    assert!(!press("Pay now", "Send", "send the mail"), "money");
    assert!(!press("Delete", "Delete", "delete the draft"), "not said");
    assert!(press("Send", "Send", "send the mail"));
    assert!(!press("Send", "Send", "send the mail"), "only once");
    order("delete this mail");
    assert!(!press("Delete account", "Delete", ""));
    assert!(press("Delete", "Delete", "delete the mail"));
    assert!(!press("Delete", "Delete", "delete the mail"));
    order("pay the bill and buy the milk");
    assert!(!press("Pay", "Pay", "pay the bill"));
    assert!(!press("Buy", "Buy", "buy the milk"));
}
