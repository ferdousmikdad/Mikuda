//! Background with a pretend add-on. Nothing real is touched, and nothing
//! may be sent even to the pretend mouse, keyboard or clipboard.

use std::sync::Arc;

use serde_json::json;

use super::*;
use crate::{
    guard::{Browser, Guard, Hand, Press as Button_, State, Whose},
    hands,
    input::Input,
    pretend::{self, Happens, Pretend, Screen, ms, user},
    web::pretend::{AddOn, Part, part},
};

struct Rig {
    desk: Arc<Pretend>,
    screen: Arc<Screen>,
    guard: Arc<Guard>,
    add_on: Arc<AddOn>,
    ticket: Ticket,
    hands: Hands,
}

const NEXT: (i32, i32, i32, i32) = (100, 100, 100, 40);
const SEND: (i32, i32, i32, i32) = (300, 100, 100, 40);
const FIELD: (i32, i32, i32, i32) = (100, 300, 300, 40);

fn page() -> Vec<Part> {
    vec![
        part("button", "Next", NEXT),
        part("button", "Send", SEND),
        part("field", "Message", FIELD),
    ]
}

fn rig(parts: Vec<Part>) -> Rig {
    let (desk, screen, guard) = pretend::rig();
    let web = Web::new(guard.clone());
    let add_on = AddOn::new(&web, parts);
    let ticket = guard.begin_talking().unwrap();
    guard.only_behind(ticket).unwrap();
    let hands = Hands::new(guard.clone(), screen.clone(), Some(256)).behind(web);
    Rig {
        desk,
        screen,
        guard,
        add_on,
        ticket,
        hands,
    }
}

impl Rig {
    /// Looks first, as a brain must.
    fn act(&self, mut parts: Value) -> Result<Answer, Trouble> {
        if parts["picture"].is_null() {
            self.hands
                .run(self.ticket, hands::read("look", &json!({})))?;
            parts["picture"] = self.hands.behind.as_ref().unwrap().pages().count.into();
        }
        self.hands.run(self.ticket, hands::read("act", &parts))
    }

    fn click(&self, name: &str) -> Result<Answer, Trouble> {
        self.act(json!({"action": "steps", "steps": [{"action": "click", "name": name}]}))
    }

    /// A click at a place in the page, as the brain names it.
    fn click_at(&self, at: (i32, i32, i32, i32), name: &str) -> Result<Answer, Trouble> {
        let look = self.hands.run(self.ticket, hands::read("look", &json!({})));
        look.unwrap();
        let picture = self.hands.behind.as_ref().unwrap().pages().count;
        let (x, y) = (at.0 + at.2 / 2, at.1 + at.3 / 2);
        self.act(json!({
            "action": "click", "picture": picture, "name": name,
            "x": f64::from(x) / 1000.0, "y": f64::from(y) / 800.0,
        }))
    }

    /// The user's answer, this long after the question shows.
    fn on_ask(&self, then: impl FnOnce(&Rig_) + Send + 'static) {
        let rig = Rig_ {
            desk: self.desk.clone(),
            screen: self.screen.clone(),
            add_on: self.add_on.clone(),
        };
        *self.screen.on_ask.lock().unwrap() = Some(Box::new(move || then(&rig)));
    }

    fn asked(&self) -> Vec<String> {
        let asked = self.screen.asked.lock().unwrap();
        asked.iter().map(|(_, what)| what.clone()).collect()
    }

    /// The rule above all: nothing on the user's computer was used.
    fn nothing_real(&self) {
        let world = self.desk.world();
        assert!(world.sent.is_empty(), "{:?}", world.sent);
        assert!(world.opened.is_empty() && world.copied.is_empty());
        assert!(world.window_acts.is_empty());
    }
}

/// What a question's answer may use, from inside the question.
struct Rig_ {
    desk: Arc<Pretend>,
    screen: Arc<Screen>,
    add_on: Arc<AddOn>,
}

impl Rig_ {
    fn number(&self) -> u64 {
        self.screen.asked.lock().unwrap().last().unwrap().0
    }

    fn confirm(&self, from: Whose, after: u64) {
        let press = Button_::Confirm(self.number());
        self.desk.later(ms(after), Happens::Click(from, press));
    }
}

fn elsewhere() -> [Hand; 4] {
    [
        Hand::Key,
        Hand::Scroll,
        Hand::Press {
            on_mikuda: false,
            at: (5, 5),
        },
        Hand::Move { dx: 300, dy: 200 },
    ]
}

#[test]
fn it_works_in_its_window_while_the_users_hands_never_rest() {
    let rig = rig(page());
    for at in 0..400 {
        rig.desk
            .later(ms(at * 25), user(elsewhere()[at as usize % 4]));
    }
    let answer = rig
        .act(json!({"action": "steps", "steps": [
            {"action": "website", "target": "https://mail.example.com/new"},
            {"action": "click", "name": "Message"},
            {"action": "type", "text": "Hello বাংলা"},
            {"action": "paste", "text": "long text"},
            {"action": "keys", "keys": "Tab"},
            {"action": "click", "name": "Next"},
        ]}))
        .unwrap();
    assert!(!answer.failed, "{}", answer.text);
    assert!(answer.text.contains("All 6 steps done"), "{}", answer.text);
    assert_eq!(
        rig.add_on.did(),
        ["open", "click", "type", "type", "key", "click"]
    );
    assert_eq!(rig.guard.state(), State::Running);
    rig.nothing_real();
    // The bar always knows the site.
    let sites = rig.screen.sites.lock().unwrap();
    assert!(!sites.is_empty() && sites.iter().all(|site| site == "mail.example.com"));
    assert!(rig.guard.snapshot().behind);
}

#[test]
fn the_guard_refuses_every_real_input_and_every_look_at_the_screen() {
    let rig = rig(page());
    for input in [
        Input::MoveTo(1, 1),
        Input::ButtonDown(Button::Left),
        Input::KeyDown(Key::Enter),
        Input::Text('a'),
        Input::Scroll(1),
    ] {
        assert!(matches!(
            rig.guard.send(rig.ticket, input),
            Err(Trouble::Refused(_))
        ));
    }
    assert!(act::look(&rig.guard, rig.ticket).is_err());
    assert!(rig.guard.hands_off(rig.ticket).is_err());
    for parts in [
        json!({"action": "app", "target": "notepad"}),
        json!({"action": "close", "window": "1"}),
        json!({"action": "keys", "keys": "Win+D"}),
        json!({"action": "keys", "keys": "Ctrl+C"}),
        json!({"action": "keys", "keys": "Ctrl+V"}),
        json!({"action": "keys", "keys": "Shift+Delete"}),
        json!({"action": "keys", "keys": "Ctrl+T"}),
        json!({"action": "website", "target": "file:///c:/x"}),
    ] {
        let answer = rig.act(parts.clone()).unwrap();
        assert!(answer.failed, "{parts}");
        let why = &answer.text;
        assert!(
            why.contains("Background") || why.contains("Only http and https"),
            "{why}"
        );
    }
    assert!(rig.add_on.did().is_empty());
    rig.nothing_real();
}

#[test]
fn each_way_to_stop_stops_at_once() {
    type End = fn(&Rig);
    let ways: [(&str, End, State); 7] = [
        ("stop", |rig| rig.guard.stop(), State::Stopped),
        (
            "esc twice",
            |rig| {
                for hand in [Hand::EscDown, Hand::EscUp, Hand::EscDown] {
                    rig.desk.now_happens(user(hand));
                }
            },
            State::Stopped,
        ),
        (
            "watchers",
            |rig| rig.desk.now_happens(Happens::Lost),
            State::Stopped,
        ),
        ("closed", |rig| rig.add_on.news("closed"), State::Stopped),
        (
            "cancelled",
            |rig| rig.add_on.news("cancelled"),
            State::Stopped,
        ),
        (
            "gone",
            |rig| rig.add_on.web.leave(*rig.add_on.line.lock().unwrap()),
            State::Stopped,
        ),
        ("front", |rig| rig.add_on.news("front"), State::Paused),
    ];
    for (name, end, state) in ways {
        let rig = rig(page());
        rig.click("Next").unwrap();
        end(&rig);
        assert!(matches!(rig.click("Next"), Err(Trouble::Ended)), "{name}");
        assert_eq!(rig.guard.state(), state, "{name}");
        assert_eq!(rig.add_on.did(), ["click"], "{name}");
        rig.nothing_real();
    }
}

#[test]
fn a_risky_name_asks_whatever_the_brain_calls_it() {
    let rig = rig(page());
    rig.on_ask(|rig| {
        // Busy hands and clicks elsewhere are no answer.
        for (n, hand) in elsewhere().into_iter().enumerate() {
            rig.desk.later(ms(100 + n as u64), user(hand));
        }
        // A program cannot say yes.
        rig.confirm(Whose::Program, 5_000);
        rig.confirm(Whose::User, 25_000);
    });
    let start = rig.desk.world().clock;
    let answer = rig.click_at(SEND, "Send it on").unwrap();
    assert!(!answer.failed, "{}", answer.text);
    assert!(
        rig.desk.world().clock - start >= ms(25_000),
        "30 s to answer"
    );
    assert_eq!(rig.asked(), ["Click \"Send\" on mail.example.com"]);
    assert_eq!(rig.screen.said.lock().unwrap().as_slice(), [NEED_OK]);
    assert_eq!(rig.add_on.did(), ["click"]);
    rig.nothing_real();
}

#[test]
fn a_send_the_user_ordered_asks_nothing_and_the_next_one_asks() {
    let rig = rig(page());
    rig.guard
        .said(rig.ticket, said::read("write to Mina and send it"));
    let answer = rig.click_at(SEND, "Send").unwrap();
    assert!(!answer.failed, "{}", answer.text);
    assert!(rig.asked().is_empty());
    assert_eq!(rig.add_on.did(), ["click"]);
    assert!(rig.click_at(SEND, "Send").is_err(), "nobody says yes");
    assert_eq!(rig.asked(), ["Click \"Send\" on mail.example.com"]);
}

#[test]
fn with_no_answer_or_esc_the_step_is_not_done() {
    let silent = rig(page());
    assert!(matches!(silent.click("Send"), Err(Trouble::Ended)));
    assert_eq!(silent.guard.state(), State::Paused);
    assert!(silent.add_on.did().is_empty());

    let esc = rig(page());
    esc.on_ask(|rig| rig.desk.later(ms(50), user(Hand::EscDown)));
    assert!(matches!(esc.click("Send"), Err(Trouble::Ended)));
    assert_eq!(esc.guard.state(), State::Paused);
    assert!(esc.add_on.did().is_empty());
}

#[test]
fn a_page_that_changes_while_asking_is_left_alone() {
    type Change = fn(&mut crate::web::pretend::Chrome);
    let changes: [Change; 3] = [
        |chrome| chrome.shade = 200,
        |chrome| chrome.url = "https://mail.example.com/other".into(),
        |chrome| chrome.parts[1].names = vec!["Delete all".into()],
    ];
    for change in changes {
        let rig = rig(page());
        rig.on_ask(move |rig| {
            change(&mut rig.add_on.chrome());
            rig.confirm(Whose::User, 1_000);
        });
        let answer = rig.click("Send").unwrap();
        assert!(answer.failed && answer.text.contains("changed"));
        assert!(rig.add_on.did().is_empty());
    }
}

#[test]
fn a_thing_without_a_name_or_with_another_is_refused() {
    let mut parts = page();
    parts[0].names = vec!["Archive".into()];
    parts.push(Part {
        names: Vec::new(),
        ..part("button", "", (600, 100, 40, 40))
    });
    parts.push(Part {
        frame: true,
        ..part("text", "Pay here", (700, 100, 40, 40))
    });
    parts.push(Part {
        address: Some("mailto:someone@example.com".into()),
        ..part("link", "Write us", (800, 100, 40, 40))
    });
    parts.push(part("file", "Choose a file", (900, 100, 40, 40)));
    let rig = rig(parts);
    for (at, name, why) in [
        (NEXT, "Next", "The page calls that \"Archive\""),
        ((600, 100, 40, 40), "Close", "gives no name"),
        ((700, 100, 40, 40), "Pay here", "separate frame"),
        ((800, 100, 40, 40), "Write us", "another program"),
        ((900, 100, 40, 40), "Choose a file", "Choosing files"),
        ((500, 700, 10, 10), "Empty place", "gives no name"),
    ] {
        let answer = rig.click_at(at, name).unwrap();
        assert!(
            answer.failed && answer.text.contains(why),
            "{}",
            answer.text
        );
    }
    assert!(rig.add_on.did().is_empty());
}

#[test]
fn a_name_that_changes_just_before_the_click_is_refused() {
    let rig = rig(page());
    rig.add_on.chrome().when = Some((
        "click",
        Box::new(|chrome| chrome.parts[0].names = vec!["Delete all".into()]),
    ));
    let answer = rig.click("Next").unwrap();
    assert!(answer.failed, "{}", answer.text);
    assert!(rig.add_on.did().is_empty());
}

#[test]
fn passwords_codes_and_cards_are_never_filled_in() {
    for hints in [
        "type=password",
        "type=text; autocomplete=cc-number",
        "type=tel; label=Security code",
        "type=text; autocomplete=one-time-code",
    ] {
        let mut parts = page();
        parts[2].hints = hints.into();
        let rig = rig(parts);
        rig.click("Message").unwrap();
        for parts in [
            json!({"action": "steps", "steps": [{"action": "type", "text": "1234"}]}),
            json!({"action": "keys", "keys": "1"}),
            json!({"action": "keys", "keys": "Enter"}),
        ] {
            let answer = rig.act(parts).unwrap();
            assert!(answer.failed, "{hints}");
            assert!(answer.text.contains(SECRET), "{}", answer.text);
        }
        // Moving on is fine.
        assert!(
            !rig.act(json!({"action": "keys", "keys": "Tab"}))
                .unwrap()
                .failed
        );
        assert_eq!(rig.add_on.did(), ["click", "key"], "{hints}");
    }
}

#[test]
fn enter_on_a_risky_button_and_a_line_in_chat_ask() {
    let on_send = rig(page());
    on_send.add_on.chrome().focus = Some(1);
    assert!(
        on_send
            .act(json!({"action": "keys", "keys": "Enter"}))
            .is_err()
    );
    assert_eq!(
        on_send.asked(),
        ["Click \"Send\" with Enter on mail.example.com"]
    );

    // Enter sends in mail and chat.
    let in_field = rig(page());
    in_field.add_on.chrome().focus = Some(2);
    assert!(
        in_field
            .act(json!({"action": "keys", "keys": "Enter"}))
            .is_err()
    );
    assert_eq!(in_field.asked(), ["Press Enter on mail.example.com"]);

    let search = rig(page());
    search.add_on.chrome().url = "https://shop.example.com/".into();
    search.add_on.chrome().focus = Some(2);
    let answer = search
        .act(json!({"action": "keys", "keys": "Enter"}))
        .unwrap();
    assert!(!answer.failed && search.asked().is_empty());
}

#[test]
fn a_step_nobody_can_tell_about_is_never_done_again() {
    type Break = fn(&mut crate::web::pretend::Chrome);
    let breaks: [Break; 2] = [
        |chrome| chrome.breaks_at = Some("click"),
        |chrome| chrome.hangs_at = Some("click"),
    ];
    for how in breaks {
        let rig = rig(page());
        how(&mut rig.add_on.chrome());
        assert!(matches!(rig.click("Next"), Err(Trouble::Ended)));
        assert_eq!(rig.screen.problems.lock().unwrap().as_slice(), [UNKNOWN]);
        let clicks = rig.add_on.chrome().asked.clone();
        assert_eq!(clicks.iter().filter(|one| one["do"] == "click").count(), 1);
        assert_eq!(clicks.last().unwrap()["do"], "end");
    }
}

#[test]
fn a_hanging_add_on_never_holds_up_a_stop() {
    let rig = rig(page());
    rig.add_on.chrome().hangs_at = Some("click");
    let start = rig.desk.world().clock;
    for (at, hand) in [
        (200, Hand::EscDown),
        (250, Hand::EscUp),
        (300, Hand::EscDown),
    ] {
        rig.desk.later(ms(at), user(hand));
    }
    assert!(matches!(rig.click("Next"), Err(Trouble::Ended)));
    assert_eq!(rig.guard.state(), State::Stopped);
    assert!(rig.desk.world().clock - start < ms(400));
}

#[test]
fn taking_over_while_a_question_waits_pauses_too() {
    let rig = rig(page());
    let (guard, ticket) = (rig.guard.clone(), rig.ticket);
    *rig.screen.on_ask.lock().unwrap() =
        Some(Box::new(move || guard.browser(ticket, Browser::Front)));
    assert!(matches!(rig.click("Send"), Err(Trouble::Ended)));
    assert_eq!(rig.guard.state(), State::Paused);
    assert!(rig.add_on.did().is_empty());
}

#[test]
fn with_no_bar_nothing_runs() {
    let rig = rig(page());
    *rig.screen.no_button.lock().unwrap() = true;
    assert!(rig.click("Next").unwrap().failed);
    assert!(rig.add_on.did().is_empty());
}

#[test]
fn with_no_page_it_says_so_and_what_pages_ask_is_told() {
    let rig = rig(page());
    rig.add_on.chrome().open = false;
    let look = rig.hands.run(rig.ticket, hands::read("look", &json!({})));
    let look = look.unwrap();
    assert!(look.text.contains("No page is open") && look.pictures.is_empty());
    let (_, blank) = rig.hands.frame(rig.ticket, 256).unwrap();
    assert!(!blank.is_empty());

    rig.add_on.chrome().said = vec![
        json!({"kind": "alert", "words": "Saved"}),
        json!({"kind": "confirm", "words": "Really?"}),
    ];
    let open = json!({"action": "website", "target": "https://example.com/"});
    let answer = rig.act(open).unwrap();
    assert!(answer.text.contains("The page said \"Saved\""));
    assert!(answer.text.contains("answered no"));
    assert_eq!(answer.pictures.len(), 1);
    assert!(rig.hands.surroundings().is_empty(), "no list of windows");
}

#[test]
fn keys_that_a_page_may_have() {
    let press = |keys: &str| press_of(&combination(keys).unwrap());
    assert_eq!(press("Alt+Left"), Some(Press::History(-1)));
    assert_eq!(press("F5"), Some(Press::Reload));
    let a = Press::Key {
        key: "a".into(),
        modifiers: 2,
    };
    assert_eq!(press("Ctrl+A"), Some(a));
    for never in [
        "Ctrl+X",
        "Ctrl+C",
        "Ctrl+V",
        "Shift+Insert",
        "Ctrl+Insert",
        "Ctrl+W",
        "Ctrl+S",
        "Win+R",
        "Alt+F4",
        "F12",
        "Ctrl+Shift+I",
        "Ctrl",
        "Ctrl+J",
    ] {
        assert_eq!(press(never), None, "{never}");
    }
}

#[test]
fn a_thing_that_moved_while_the_page_loaded_is_looked_up_again() {
    let rig = rig(page());
    rig.add_on.chrome().when = Some((
        "at",
        Box::new(|chrome| chrome.parts[0].at = (100, 500, 100, 40)),
    ));
    let answer = rig.click("Next").unwrap();
    assert!(!answer.failed, "{}", answer.text);
    let y = rig.add_on.chrome().done[0]["y"].as_i64().unwrap();
    assert!((500..540).contains(&y), "{y}");
}

#[test]
fn a_private_page_shows_nothing_and_nothing_is_done_in_it() {
    let rig = rig(page());
    rig.add_on.chrome().url = "https://www.paypal.com/send".into();
    let look = rig
        .hands
        .run(rig.ticket, hands::read("look", &json!({})))
        .unwrap();
    assert!(look.pictures.is_empty() && look.text.contains("private"));
    assert!(!look.text.contains("Message"), "{}", look.text);
    for act in [
        json!({"action": "scroll", "x": 0.5, "y": 0.5, "steps": -1}),
        json!({"action": "type", "text": "100"}),
        json!({"action": "keys", "keys": "enter"}),
        json!({"action": "click", "x": 0.15, "y": 0.15, "name": "Next"}),
    ] {
        let answer = rig.act(act).unwrap();
        assert!(
            answer.failed && answer.text.contains("private"),
            "{}",
            answer.text
        );
    }
    // Going on to another page works.
    let open = json!({"action": "website", "target": "https://example.com/"});
    assert!(!rig.act(open).unwrap().failed);
    rig.nothing_real();
}

#[test]
fn a_page_says_whether_a_click_did_something() {
    let file = |shade: u8, dot: Option<Rect>| {
        let mut picture = Picture::plain(200, 100, shade);
        if let Some(dot) = dot {
            for y in dot.y..dot.y + dot.height {
                for x in dot.x..dot.x + dot.width {
                    let at = ((y * 200 + x) * 4) as usize;
                    picture.pixels[at..at + 3].fill(0);
                }
            }
        }
        jpeg::shrink(&picture, 200)
    };
    let seen = |words: &str, file| (words.to_string(), file);
    let box_ = |width, height| {
        Some(Rect {
            x: 40,
            y: 30,
            width,
            height,
        })
    };
    let before = seen("list", file(200, None));
    let after = |now| compared(Some(&before), &now);
    assert_eq!(after(seen("list", file(200, None))), Effect::Nothing);
    assert_eq!(after(seen("other", file(200, None))), Effect::Changed);
    assert_eq!(
        after(seen("list", file(200, box_(80, 40)))),
        Effect::Changed
    );
    assert_eq!(
        after(seen("list", file(200, box_(1, 16)))),
        Effect::CannotTell
    );
    // Words alone do not say that nothing moved.
    assert_eq!(after(seen("list", None)), Effect::CannotTell);
    assert_eq!(compared(None, &before), Effect::CannotTell);
}
