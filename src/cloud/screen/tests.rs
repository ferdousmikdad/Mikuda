//! The live screen with a pretend desk and a pretend line. The real cloud
//! program and the real phone code come together in `cloud/look.mjs`.

use std::{collections::VecDeque, sync::Mutex};

use super::*;
use crate::{
    guard::Hand as Touch,
    input::{Button, Input, Key},
    pretend::{Pretend, user},
    screen::Rect,
    sight::Layer,
    ui::Panel,
};

const KEY: [u8; 32] = [7; 32];
const SESSION: [u8; 16] = [9; 16];

type Turn = Box<dyn FnOnce(&Pretend, &Guard) + Send>;

enum Does {
    /// The phone says this.
    Says(Value),
    /// The same, about the picture it has now.
    Points(Value),
    /// The phone sends these bytes as they are.
    Sends(Vec<u8>),
    /// Somebody with this key comes straight to the door.
    Knocks([u8; 32]),
    /// They go away again. What they got is kept.
    Leaves,
    /// Something happens at the computer.
    Here(Turn),
    /// This much time passes. A phone that is there answers meanwhile.
    Waits(u64),
}

/// The phone's side, played from a list.
struct Phone<'a> {
    desk: &'a Pretend,
    guard: &'a Guard,
    /// Another one after the first word of the computer.
    key: [u8; 32],
    ours: Lock,
    theirs: Lock,
    plays: VecDeque<Does>,
    waits: u64,
    answers: bool,
    unseen: Option<u64>,
    words: Vec<Value>,
    pictures: Vec<Vec<u8>>,
    parts: Vec<Vec<u8>>,
    /// The last picture or part it got.
    last: u64,
    door: Option<std::net::TcpStream>,
    straight: Vec<u8>,
}

impl Line for Phone<'_> {
    fn send(&mut self, message: Vec<u8>) -> Result<(), String> {
        let plain = self.theirs.open(&message).expect("locked for the phone");
        if self.key == KEY {
            let word: Value = serde_json::from_slice(&plain[1..]).unwrap();
            self.key = mixed(&KEY, word["fresh"].as_str().unwrap());
            self.ours = Lock::new(&self.key, SESSION, FROM_PHONE);
            self.theirs = Lock::new(&self.key, SESSION, FROM_PC);
            self.words.push(word);
            return Ok(());
        }
        match plain[0] {
            b'P' => {
                self.last = self.theirs.last;
                self.pictures.push(plain[1..].to_vec());
            }
            b'R' => {
                self.last = self.theirs.last;
                self.parts.push(plain[1..].to_vec());
            }
            b'J' => self
                .words
                .push(serde_json::from_slice(&plain[1..]).unwrap()),
            other => panic!("{other}"),
        }
        self.unseen = Some(self.theirs.last);
        Ok(())
    }

    fn next(&mut self) -> Result<Option<Vec<u8>>, String> {
        if let Some(number) = self.unseen.take().filter(|_| self.answers) {
            let word = json!({ "seen": number }).to_string();
            return Ok(self.ours.close(word.as_bytes()));
        }
        if self.waits > 0 {
            self.desk.sleep(LISTEN);
            self.waits = self.waits.saturating_sub(LISTEN.as_millis() as u64);
            return Ok(None);
        }
        match self.plays.pop_front() {
            Some(Does::Knocks(key)) => {
                use std::io::Write;
                let near = self
                    .words
                    .iter()
                    .rev()
                    .find_map(|word| word["near"].as_str());
                let mut door = std::net::TcpStream::connect(near.unwrap()).unwrap();
                let key = if key == KEY { self.key } else { key };
                let mut ours = Lock::new(&key, SESSION, NEAR_PHONE);
                let hello = ours.close(br#"{"hello":true,"parts":true}"#).unwrap();
                door.write_all(&(hello.len() as u32).to_be_bytes()).unwrap();
                door.write_all(&hello).unwrap();
                self.door = Some(door);
                // The clock here is pretended, the network is not.
                std::thread::sleep(Duration::from_millis(50));
                Ok(None)
            }
            Some(Does::Leaves) => {
                use std::io::Read;
                let mut door = self.door.take().unwrap();
                door.set_read_timeout(Some(Duration::from_millis(50)))
                    .unwrap();
                let _ = door.read_to_end(&mut self.straight);
                drop(door);
                std::thread::sleep(Duration::from_millis(50));
                Ok(None)
            }
            Some(Does::Points(mut word)) => {
                word["on"] = self.last.into();
                Ok(self.ours.close(word.to_string().as_bytes()))
            }
            Some(Does::Says(word)) => Ok(self.ours.close(word.to_string().as_bytes())),
            Some(Does::Sends(bytes)) => Ok(Some(bytes)),
            Some(Does::Here(turn)) => {
                turn(self.desk, self.guard);
                Ok(None)
            }
            Some(Does::Waits(ms)) => {
                self.waits = ms;
                Ok(None)
            }
            None => Err("The phone is done.".into()),
        }
    }
}

struct Seen {
    why: String,
    words: Vec<Value>,
    pictures: Vec<Vec<u8>>,
    parts: Vec<Vec<u8>>,
    straight: Vec<u8>,
    guard: Arc<Guard>,
    desk: Arc<Pretend>,
    notes: Vec<String>,
}

impl Seen {
    fn inputs(&self) -> Vec<Input> {
        self.desk.world().inputs()
    }

    fn said(&self, name: &str) -> Vec<&str> {
        self.words
            .iter()
            .filter_map(|word| word[name].as_str())
            .collect()
    }
}

fn here(turn: impl FnOnce(&Pretend, &Guard) + Send + 'static) -> Does {
    Does::Here(Box::new(turn))
}

fn hello() -> Does {
    Does::Says(json!({"hello": true}))
}

fn play_on(desk: Pretend, answers: bool, plays: Vec<Does>) -> Seen {
    let desk = Arc::new(desk);
    settings::set(&*desk, &[(SCREEN, Some("true".into()))]).unwrap();
    let guard = Guard::new(desk.clone(), Arc::new(Panel::new(desk.clone())));
    let guard = Arc::new(guard);
    guard.start_watching().unwrap();
    let mut phone = Phone {
        desk: &desk,
        guard: &guard,
        key: KEY,
        ours: Lock::new(&KEY, SESSION, FROM_PHONE),
        theirs: Lock::new(&KEY, SESSION, FROM_PC),
        plays: plays.into(),
        waits: 0,
        answers,
        unseen: None,
        words: Vec::new(),
        pictures: Vec::new(),
        parts: Vec::new(),
        last: 0,
        door: None,
        straight: Vec::new(),
    };
    let notes = Mutex::new(Vec::new());
    let room = Room {
        system: &*desk,
        guard: &guard,
        may: &|| allowed(&*desk),
        computer: None,
        note: &|words| notes.lock().unwrap().push(words.to_owned()),
    };
    let why = show(room, &KEY, SESSION, &mut phone);
    let (words, pictures, parts) = (phone.words, phone.pictures, phone.parts);
    let straight = phone.straight;
    let notes = notes.into_inner().unwrap();
    Seen {
        why,
        words,
        pictures,
        parts,
        straight,
        guard,
        desk,
        notes,
    }
}

fn desk() -> (tempfile::TempDir, Pretend) {
    let dir = tempfile::tempdir().unwrap();
    let desk = Pretend::new();
    desk.world().folder = Some(dir.path().to_owned());
    (dir, desk)
}

fn play(plays: Vec<Does>) -> Seen {
    let (_dir, desk) = desk();
    // Small, so that many pictures are quick.
    {
        let area = &mut desk.world().monitors[0].area;
        (area.width, area.height) = (320, 180);
    }
    play_on(desk, true, plays)
}

#[test]
fn a_locked_word_opens_once_and_only_where_it_belongs() {
    let mut ours = Lock::new(&KEY, SESSION, FROM_PC);
    let one = ours.close(b"one").unwrap();
    let two = ours.close(b"two").unwrap();
    assert!(!one.windows(3).any(|part| part == b"one"));
    let mut theirs = Lock::new(&KEY, SESSION, FROM_PC);
    let mut changed = two.clone();
    *changed.last_mut().unwrap() ^= 1;
    assert_eq!(theirs.open(&one).unwrap(), b"one");
    assert!(theirs.open(&one).is_none(), "played again");
    assert!(theirs.open(&changed).is_none());
    assert_eq!(theirs.open(&two).unwrap(), b"two");
    assert!(theirs.open(b"short").is_none());
    let three = ours.close(b"three").unwrap();
    // Another direction, another look, another key.
    for mut other in [
        Lock::new(&KEY, SESSION, FROM_PHONE),
        Lock::new(&KEY, [1; 16], FROM_PC),
        Lock::new(&[8; 32], SESSION, FROM_PC),
    ] {
        assert!(other.open(&three).is_none());
    }
}

#[test]
fn nothing_is_shown_before_the_phone_proves_its_key() {
    let seen = play(vec![Does::Waits(3000)]);
    assert!(seen.pictures.is_empty());
    let mut stranger = Lock::new(&[8; 32], SESSION, FROM_PHONE);
    let hello = stranger.close(br#"{"hello":true}"#).unwrap();
    let seen = play(vec![Does::Sends(hello), Does::Waits(3000)]);
    assert!(seen.pictures.is_empty());
    assert!(seen.why.contains("could not be opened"), "{}", seen.why);
    // Stop needs it too.
    let seen = play(vec![Does::Says(json!({"stop": true})), Does::Waits(100)]);
    assert_ne!(seen.guard.state(), State::Stopped);
}

#[test]
fn a_picture_goes_only_when_something_changed() {
    let shade = |shade| here(move |desk, _| desk.world().shade = shade);
    let seen = play(vec![
        hello(),
        Does::Waits(4000),
        shade(200),
        Does::Waits(1000),
        shade(40),
        Does::Waits(12_000),
    ]);
    assert_eq!(seen.pictures.len(), 3);
    assert!(
        seen.pictures
            .iter()
            .all(|one| one.starts_with(&[0xFF, 0xD8]))
    );
    // Between them a word now and then, so the phone knows the line is good.
    assert!((3..8).contains(&seen.words.len()), "{:?}", seen.words);
    assert_eq!(seen.words[1]["hidden"], false);
}

#[test]
fn a_private_window_is_never_in_it() {
    let bank = |front: bool| {
        let (dir, desk) = desk();
        let area = |x, width| Rect {
            x,
            y: 0,
            width,
            height: 720,
        };
        let layer = |id: &str, program, app: &str, area| Layer {
            id: id.into(),
            program,
            app: app.into(),
            title: "x".into(),
            area,
            part: false,
            owner: None,
        };
        {
            let mut world = desk.world();
            world.layers = Some(vec![
                layer("1", 1, "notepad", area(0, 640)),
                layer("2", 2, "1Password", area(640, 640)),
            ]);
            world.paint = vec![(area(640, 640), [255, 0, 0])];
            if front {
                let now = world.front.as_mut().unwrap();
                (now.id, now.app) = ("2".into(), "1Password".into());
            }
        }
        (dir, desk)
    };
    let (_dir, desk) = bank(false);
    let seen = play_on(desk, true, vec![hello(), Does::Waits(1000)]);
    let picture = jpeg::open(&seen.pictures[0]).unwrap();
    let pixel = ((300 * picture.width + 1000) * 4) as usize;
    let [red, green, blue] = picture.pixels[pixel..pixel + 3] else {
        panic!()
    };
    assert!(red.abs_diff(green) < 20 && red.abs_diff(blue) < 20, "grey");
    let (_dir, desk) = bank(true);
    let seen = play_on(desk, true, vec![hello(), Does::Waits(2000)]);
    assert!(seen.pictures.is_empty());
    assert_eq!(seen.words[1]["private"], true);
}

#[test]
fn stop_on_the_phone_ends_the_work_and_stop_here_ends_the_look() {
    let ticket = Arc::new(Mutex::new(0));
    let (begun, after) = (ticket.clone(), ticket.clone());
    let seen = play(vec![
        hello(),
        here(move |_, guard| *begun.lock().unwrap() = guard.begin_talking().unwrap()),
        Does::Waits(1000),
        Does::Says(json!({"stop": true})),
        here(move |_, guard| assert!(guard.is_over(*after.lock().unwrap()))),
        Does::Waits(1000),
        here(|desk, _| desk.world().shade = 200),
        Does::Waits(1000),
        here(|_, guard| guard.stop()),
        Does::Waits(1000),
    ]);
    assert_eq!(seen.why, "Stopped on your computer.");
    assert!(seen.words.iter().any(|word| word["stopped"] == true));
    assert!(seen.words.iter().any(|word| word["works"] == true));
    assert_eq!(seen.words.last().unwrap()["over"], seen.why);
    assert_eq!(seen.pictures.len(), 2, "it went on after the phone's stop");
}

#[test]
fn it_ends_when_it_is_switched_off_in_private_mode_and_after_15_minutes() {
    for (name, value) in [(SCREEN, None), ("private", Some("true"))] {
        let seen = play(vec![
            hello(),
            Does::Waits(1000),
            here(move |desk, _| {
                settings::set(desk, &[(name, value.map(str::to_owned))]).unwrap();
                desk.world().shade = 200;
            }),
            Does::Waits(2000),
        ]);
        assert_eq!(seen.why, "The live screen was switched off.");
        assert_eq!(seen.pictures.len(), 1, "{name}");
    }
    let mut long = vec![hello()];
    for _ in 0..95 {
        long.push(here(|desk, _| {
            desk.world().clock += Duration::from_secs(10)
        }));
        long.push(Does::Waits(100));
    }
    let seen = play(long);
    assert_eq!(seen.why, "15 minutes are over.");
}

#[test]
fn a_phone_that_is_gone_gets_no_more() {
    let (_dir, desk) = desk();
    let change = || here(|desk, _| desk.world().shade ^= 100);
    let plays = vec![
        hello(),
        Does::Waits(2000),
        change(),
        Does::Waits(2000),
        change(),
        Does::Waits(60_000),
    ];
    let seen = play_on(desk, false, plays);
    assert_eq!(seen.why, LOST);
    assert!(seen.pictures.len() <= 1, "the last one never arrived");
}

#[test]
fn the_users_own_hands_do_not_end_it() {
    let hand = || here(|desk, _| desk.now_happens(user(Touch::Key)));
    let seen = play(vec![hello(), hand(), Does::Waits(1000), hand()]);
    assert_eq!(seen.why, "The phone is done.");
}

#[test]
fn a_key_is_for_one_phone_and_goes_with_it() {
    let (_dir, desk) = desk();
    let (one, two) = (new_key(&desk).unwrap(), new_key(&desk).unwrap());
    assert_ne!(one, two);
    let asked = |device: &str, key: &str| Asked {
        device: device.into(),
        key: name_of(key),
        session: "0".repeat(32),
        computer: None,
    };
    assert_eq!(key_for(&desk, &asked("a", &one)), bytes(&one));
    assert_eq!(key_for(&desk, &asked("a", &one)), bytes(&one));
    assert!(key_for(&desk, &asked("b", &one)).is_none(), "not its own");
    assert!(key_for(&desk, &asked("b", &"0".repeat(64))).is_none());
    forget(&desk, Some("a")).unwrap();
    assert!(key_for(&desk, &asked("a", &one)).is_none());
    assert_eq!(key_for(&desk, &asked("b", &two)), bytes(&two));
    forget(&desk, None).unwrap();
    assert!(keys(&desk).is_empty());
    // Not without end.
    for _ in 0..KEYS_AT_MOST + 5 {
        new_key(&desk).unwrap();
    }
    assert_eq!(keys(&desk).len(), KEYS_AT_MOST);
}

#[test]
fn off_until_the_user_switches_it_on() {
    let (_dir, desk) = desk();
    assert!(!allowed(&desk));
    settings::set(&desk, &[(SCREEN, Some("true".into()))]).unwrap();
    assert!(allowed(&desk));
    settings::set(&desk, &[("private", Some("true".into()))]).unwrap();
    assert!(!allowed(&desk));
    let view = json!({"device": "0123456789ab", "key": "0".repeat(16), "session": "../../etc"});
    assert!(Asked::read(&view).is_none());
    assert!(Asked::read(&Value::Null).is_none());
    assert!(connect("http://home.example/screen", "k").is_err());
}

// ---- The phone as mouse and keyboard ----

fn layer(id: &str, app: &str, area: (i32, i32, i32, i32)) -> Layer {
    Layer {
        id: id.into(),
        program: id.parse().unwrap(),
        app: app.into(),
        title: app.into(),
        area: Rect {
            x: area.0,
            y: area.1,
            width: area.2,
            height: area.3,
        },
        part: false,
        owner: None,
    }
}

/// A look by a phone that knows how to control, on a small screen with the
/// app "notepad" on the left and a password manager on the right.
fn steer_on(on: bool, plays: Vec<Does>) -> Seen {
    let (_dir, desk) = desk();
    {
        let mut world = desk.world();
        let area = &mut world.monitors[0].area;
        (area.width, area.height) = (320, 180);
        world.layers = Some(vec![
            layer("1", "notepad", (0, 0, 200, 180)),
            layer("2", "1Password", (200, 0, 120, 180)),
        ]);
    }
    if on {
        settings::set(&desk, &[(CONTROL, Some("true".into()))]).unwrap();
    }
    let mut all = vec![
        Does::Says(json!({"hello": true, "parts": true})),
        Does::Waits(600),
        Does::Says(json!({"control": true})),
        Does::Waits(600),
    ];
    all.extend(plays);
    play_on(desk, true, all)
}

fn steer(plays: Vec<Does>) -> Seen {
    steer_on(true, plays)
}

fn points(word: Value) -> Does {
    Does::Points(word)
}

fn presses(seen: &Seen) -> usize {
    let down = |input: &&Input| matches!(input, Input::ButtonDown(_) | Input::KeyDown(_));
    seen.inputs().iter().filter(down).count()
}

/// The last word before the end that says who has control.
fn has_control(seen: &Seen) -> bool {
    let last = seen
        .words
        .iter()
        .rev()
        .find(|word| !word["control"].is_null());
    last.unwrap()["control"] == true
}

#[test]
fn it_controls_only_after_the_switch_and_only_when_asked() {
    let tap = || points(json!({"tap": [0.25, 0.5]}));
    let seen = steer_on(false, vec![tap(), Does::Waits(500)]);
    assert!(seen.inputs().is_empty());
    assert_eq!(seen.said("no"), ["Switch it on at your computer first."]);
    assert!(!has_control(&seen));
    let state = seen.words.iter().find(|word| !word["may"].is_null());
    assert_eq!(state.unwrap()["may"], false);
    // On, but nobody asked for it in this look, or it was given back.
    let seen = steer(vec![
        Does::Says(json!({"control": false})),
        tap(),
        Does::Waits(500),
    ]);
    assert!(seen.inputs().is_empty());
    assert!(!seen.guard.phone_controls());
    let seen = steer(vec![tap(), Does::Waits(500)]);
    assert_eq!(
        seen.inputs(),
        [
            Input::MoveTo(80, 90),
            Input::ButtonDown(Button::Left),
            Input::ButtonUp(Button::Left)
        ]
    );
    assert!(has_control(&seen));
    assert!(!seen.guard.phone_controls(), "the look ended");
    assert_eq!(seen.notes[0], "Your phone controls this computer now.");
    // Switched off there in the middle.
    let off = here(|desk, _| settings::set(desk, &[(CONTROL, None)]).unwrap());
    let seen = steer(vec![off, Does::Waits(200), tap(), Does::Waits(500)]);
    assert!(seen.inputs().is_empty());
    assert_eq!(seen.said("lost"), ["It was switched off on your computer."]);
    assert_eq!(seen.why, "The phone is done.", "it may still look");
}

#[test]
fn a_real_hand_takes_it_back_at_once_and_nothing_stays_held() {
    let hands = [
        Touch::Key,
        Touch::EscDown,
        Touch::Scroll,
        Touch::Press {
            on_mikuda: true,
            at: (1, 1),
        },
        Touch::Move { dx: 9, dy: 0 },
    ];
    for hand in hands {
        let seen = steer(vec![
            points(json!({"down": [0.25, 0.5]})),
            points(json!({"move": [0.3, 0.5]})),
            here(move |desk, _| desk.now_happens(user(hand))),
            points(json!({"move": [0.4, 0.5]})),
            points(json!({"tap": [0.25, 0.5]})),
            points(json!({"text": "hello"})),
            // Not while they still use it.
            Does::Says(json!({"control": true})),
            Does::Waits(500),
            points(json!({"tap": [0.25, 0.5]})),
            Does::Waits(500),
        ]);
        assert_eq!(
            seen.inputs(),
            [
                Input::MoveTo(80, 90),
                Input::ButtonDown(Button::Left),
                Input::MoveTo(96, 90),
                Input::ButtonUp(Button::Left)
            ],
            "{hand:?}"
        );
        assert_eq!(seen.said("lost").len(), 1, "{hand:?}");
        assert!(seen.said("no")[0].starts_with("Somebody uses"), "{hand:?}");
        assert_eq!(seen.why, "The phone is done.", "it may still look");
    }
    // A mouse that only shakes is no hand, and other programs are none.
    let seen = steer(vec![
        here(|desk, _| {
            desk.now_happens(user(Touch::Move { dx: 3, dy: 0 }));
            desk.now_happens(crate::pretend::Happens::Hand(
                crate::guard::Whose::Program,
                Touch::Key,
            ));
        }),
        points(json!({"tap": [0.25, 0.5]})),
    ]);
    assert_eq!(presses(&seen), 1);
    // Asked again when it is quiet there.
    let seen = steer(vec![
        here(|desk, _| desk.now_happens(user(Touch::Key))),
        Does::Waits(4000),
        Does::Says(json!({"control": true})),
        Does::Waits(500),
        points(json!({"tap": [0.25, 0.5]})),
    ]);
    assert_eq!(presses(&seen), 1);
}

#[test]
fn stop_here_and_a_blind_watcher_end_it_and_stop_on_the_phone_does_not() {
    let drag = || points(json!({"down": [0.25, 0.5]}));
    let tap = || points(json!({"tap": [0.25, 0.5]}));
    let seen = steer(vec![drag(), here(|_, guard| guard.stop()), tap()]);
    assert_eq!(seen.why, "Stopped on your computer.");
    assert_eq!(presses(&seen), 1);
    assert_eq!(seen.inputs().last(), Some(&Input::ButtonUp(Button::Left)));
    let blind = here(|desk, _| desk.world().watching = false);
    let seen = steer(vec![drag(), blind, tap(), Does::Waits(200)]);
    assert_eq!(presses(&seen), 1);
    assert_eq!(seen.inputs().last(), Some(&Input::ButtonUp(Button::Left)));
    assert_eq!(seen.said("lost").len(), 1);
    // Mikuda's work ends. The user goes on with their own hand.
    let seen = steer(vec![
        here(|_, guard| {
            guard.begin_talking().unwrap();
        }),
        Does::Says(json!({"stop": true})),
        Does::Waits(200),
        tap(),
    ]);
    assert_eq!(presses(&seen), 1);
    assert_eq!(seen.guard.state(), State::Stopped);
}

#[test]
fn it_never_touches_a_private_window_or_mikuda() {
    let seen = steer(vec![
        points(json!({"tap": [0.8, 0.5]})),
        points(json!({"down": [0.8, 0.5]})),
        points(json!({"scroll": 3, "at": [0.8, 0.5]})),
        points(json!({"move": [0.8, 0.5]})),
        Does::Waits(200),
    ]);
    assert!(seen.inputs().is_empty(), "{:?}", seen.inputs());
    assert_eq!(seen.said("no").len(), 3);
    assert!(seen.said("no")[0].contains("private"));
    // It came to the front after the last picture: no letter goes in, and
    // the way out is to put it away.
    let bank = || {
        here(|desk, _| {
            let mut world = desk.world();
            let now = world.front.as_mut().unwrap();
            (now.id, now.app) = ("2".into(), "1Password".into());
        })
    };
    let seen = steer(vec![
        bank(),
        points(json!({"text": "x"})),
        points(json!({"press": "cmd+v"})),
        points(json!({"tap": [0.25, 0.5]})),
        Does::Waits(600),
        points(json!({"text": "x"})),
        Does::Says(json!({"away": true})),
    ]);
    assert!(seen.inputs().is_empty(), "{:?}", seen.inputs());
    let acts = seen.desk.world().window_acts.clone();
    assert_eq!(acts, [(crate::system::WindowAction::Minimize, "2".into())]);
    // Only a private one goes away like that.
    let seen = steer(vec![Does::Says(json!({"away": true}))]);
    assert!(seen.desk.world().window_acts.is_empty());
    // Mikuda's own window: no switch and no Confirm from the phone.
    let ours = here(|desk, _| desk.world().ours = vec!["1".into()]);
    let seen = steer(vec![
        ours,
        points(json!({"tap": [0.25, 0.5]})),
        points(json!({"text": "x"})),
        points(json!({"press": "enter"})),
        Does::Waits(200),
    ]);
    assert!(seen.inputs().is_empty(), "{:?}", seen.inputs());
    assert_eq!(seen.said("no").len(), 3);
}

#[test]
fn a_tap_is_never_a_press_on_confirm_or_on_a_switch() {
    let seen = steer(vec![
        points(json!({"tap": [0.25, 0.5]})),
        points(json!({"press": "tab"})),
        points(json!({"press": "enter"})),
    ]);
    assert_eq!(presses(&seen), 3);
    assert!(!seen.guard.pressed_lately());
    assert!(!seen.guard.heard_any());
}

#[test]
fn nothing_is_done_when_the_screen_changed_just_before() {
    let tap = || points(json!({"tap": [0.25, 0.5]}));
    let patch = |x, color| {
        let area = Rect {
            x,
            y: 70,
            width: 60,
            height: 40,
        };
        here(move |desk, _| desk.world().paint.push((area, color)))
    };
    // Something else came to where the finger is.
    let seen = steer(vec![patch(60, [250, 0, 0]), tap(), Does::Waits(600), tap()]);
    assert_eq!(seen.said("no"), [frames::CHANGED]);
    assert_eq!(presses(&seen), 1, "the second look was the right one");
    // Something far away.
    let seen = steer(vec![patch(140, [250, 0, 0]), tap()]);
    assert_eq!(presses(&seen), 1);
    // Another window there, looking the same.
    let other = here(|desk, _| {
        let window = layer("3", "mail", (0, 0, 200, 180));
        desk.world().layers.as_mut().unwrap().insert(0, window);
    });
    let seen = steer(vec![other, tap(), Does::Waits(100)]);
    assert_eq!(presses(&seen), 0);
    // Another window in front: no letter goes there.
    let front = here(|desk, _| desk.world().front.as_mut().unwrap().id = "3".into());
    let seen = steer(vec![front, points(json!({"text": "x"})), Does::Waits(100)]);
    assert!(seen.inputs().is_empty());
    assert_eq!(seen.said("no"), [frames::CHANGED]);
    // About no picture at all.
    let seen = steer(vec![Does::Says(json!({"tap": [0.25, 0.5]}))]);
    assert_eq!(presses(&seen), 0);
}

#[test]
fn it_types_drags_scrolls_and_knows_a_double_click() {
    let seen = steer(vec![
        points(json!({"text": "আ!\n"})),
        points(json!({"press": "cmd+v"})),
    ]);
    assert_eq!(
        seen.inputs(),
        [
            Input::Text('আ'),
            Input::Text('!'),
            Input::KeyDown(Key::Enter),
            Input::KeyUp(Key::Enter),
            Input::KeyDown(Key::Win),
            Input::KeyDown(Key::Char('v')),
            Input::KeyUp(Key::Char('v')),
            Input::KeyUp(Key::Win),
        ]
    );
    let tap = || points(json!({"tap": [0.25, 0.5]}));
    // The first tap chose it, which changed how it looks.
    let chosen = here(|desk, _| desk.world().shade = 200);
    let seen = steer(vec![tap(), chosen, tap()]);
    assert_eq!(presses(&seen), 2);
    let seen = steer(vec![
        points(json!({"tap": [0.25, 0.5], "button": "right"})),
        points(json!({"scroll": -2, "at": [0.5, 0.5]})),
        points(json!({"down": [0.5, 0.5]})),
        points(json!({"move": [0.25, 0.5]})),
        points(json!({"up": [0.25, 0.25]})),
    ]);
    assert_eq!(
        seen.inputs()[1..],
        [
            Input::ButtonDown(Button::Right),
            Input::ButtonUp(Button::Right),
            Input::MoveTo(160, 90),
            Input::Scroll(-1),
            Input::Scroll(-1),
            Input::MoveTo(160, 90),
            Input::ButtonDown(Button::Left),
            Input::MoveTo(80, 90),
            Input::MoveTo(80, 45),
            Input::ButtonUp(Button::Left),
        ]
    );
    // A drag whose finger is gone does not stay held.
    let seen = steer(vec![
        points(json!({"down": [0.25, 0.5]})),
        Does::Waits(3000),
    ]);
    assert_eq!(seen.inputs().last(), Some(&Input::ButtonUp(Button::Left)));
    // Broken words, too long ones, and keys that lock the user out.
    let seen = steer(vec![
        points(json!({"tap": [2, 0.5]})),
        points(json!({"tap": "x"})),
        points(json!({"text": "x".repeat(500)})),
        points(json!({"press": "ctrl+cmd+q"})),
        points(json!({"press": "banana"})),
    ]);
    assert!(seen.inputs().is_empty());
}

#[test]
fn a_password_is_not_typed_from_afar() {
    let secret = here(|desk, _| {
        desk.world().text_box = Some(crate::system::TextBox {
            secret: true,
            ..Default::default()
        });
    });
    let seen = steer(vec![
        secret,
        points(json!({"text": "hunter2"})),
        points(json!({"press": "cmd+v"})),
        points(json!({"press": "esc"})),
    ]);
    assert_eq!(
        seen.inputs(),
        [Input::KeyDown(Key::Esc), Input::KeyUp(Key::Esc)]
    );
    let all = format!("{:?} {:?}", seen.words, seen.notes);
    assert!(!all.contains("hunter2"));
}

#[test]
fn mikudas_hands_give_way_to_the_phone_and_only_they() {
    let ticket = Arc::new(Mutex::new(0));
    for hands in [true, false] {
        let begun = ticket.clone();
        let seen = steer(vec![
            here(move |_, guard| {
                *begun.lock().unwrap() = if hands {
                    guard.begin(crate::guard::Source::User).unwrap()
                } else {
                    guard.begin_talking().unwrap()
                };
            }),
            points(json!({"tap": [0.25, 0.5]})),
        ]);
        assert_eq!(presses(&seen), 1);
        assert_eq!(seen.guard.is_over(*ticket.lock().unwrap()), hands);
    }
}

#[test]
fn what_the_phone_does_starts_the_15_minutes_anew() {
    // The phone is there all the time.
    let later = |minutes: u64| {
        (0..minutes * 6).flat_map(|_| {
            let jump = here(|desk, _| desk.world().clock += Duration::from_secs(10));
            [jump, Does::Waits(100)]
        })
    };
    let mut plays = Vec::new();
    for _ in 0..3 {
        plays.extend(later(9));
        plays.push(points(json!({"move": [0.25, 0.5]})));
        plays.extend([Does::Waits(600), points(json!({"move": [0.3, 0.5]}))]);
    }
    plays.extend(later(16));
    let seen = steer(plays);
    assert_eq!(seen.why, "15 minutes are over.");
    assert_eq!(seen.inputs().len(), 6);
}

#[test]
fn only_the_part_that_changed_goes_to_a_phone_that_can_use_it() {
    let dot = |x| {
        let area = Rect {
            x,
            y: 10,
            width: 4,
            height: 4,
        };
        here(move |desk, _| desk.world().paint.push((area, [250, 0, 0])))
    };
    let seen = steer(vec![dot(10), Does::Waits(600), dot(100), Does::Waits(600)]);
    assert_eq!((seen.pictures.len(), seen.parts.len()), (1, 2));
    let part = &seen.parts[1];
    let number = |at: usize| u16::from_be_bytes([part[at], part[at + 1]]);
    assert_eq!(
        [number(0), number(2), number(4), number(6)],
        [96, 0, 32, 32]
    );
    let long = u32::from_be_bytes(part[8..12].try_into().unwrap()) as usize;
    assert_eq!(part.len(), 12 + long);
    assert!(jpeg::open(&part[12..]).is_some());
    // An older phone gets all of it.
    let seen = play(vec![hello(), Does::Waits(600), dot(10), Does::Waits(600)]);
    assert_eq!((seen.pictures.len(), seen.parts.len()), (2, 0));
    assert!(seen.words.iter().all(|word| word["may"].is_null()));
}

#[test]
fn the_picture_is_quick_only_while_something_moves() {
    let count = |plays: Vec<Does>| {
        let seen = steer(plays);
        seen.pictures.len() + seen.parts.len()
    };
    let shade = |i: u8| here(move |desk, _| desk.world().shade = i * 5);
    let mut plays = Vec::new();
    for i in 0..50 {
        plays.extend([shade(i), Does::Waits(40)]);
    }
    // Two seconds of moving, in a small picture.
    let moving = count(plays);
    assert!((12..40).contains(&moving), "{moving}");
}

#[test]
fn a_straight_line_knows_where_a_message_ends() {
    use std::{
        io::{Read, Write},
        net::TcpStream,
    };
    let door = Door::open(std::net::Ipv4Addr::LOCALHOST.into()).unwrap();
    let mut phone = TcpStream::connect(door.address).unwrap();
    let mut near = loop {
        if let Some(near) = door.knock() {
            break near;
        }
        std::thread::yield_now();
    };
    let next = |near: &mut Near| loop {
        match near.next() {
            Ok(None) => std::thread::yield_now(),
            other => break other,
        }
    };
    // In two pieces.
    phone.write_all(&[0, 0, 0, 3, b'a']).unwrap();
    assert_eq!(near.next(), Ok(None));
    phone.write_all(b"bc\0\0\0\x01d").unwrap();
    assert_eq!(next(&mut near), Ok(Some(b"abc".to_vec())));
    assert_eq!(next(&mut near), Ok(Some(b"d".to_vec())));
    near.send(b"back".to_vec()).unwrap();
    let mut got = [0; 8];
    phone.read_exact(&mut got).unwrap();
    assert_eq!(&got, b"\0\0\0\x04back");
    // Too long is not read at all.
    phone.write_all(&[1, 0, 0, 0]).unwrap();
    assert!(next(&mut near).is_err());
}

#[test]
fn whoever_knocks_needs_the_key_and_the_cloud_takes_over_again() {
    let look = |key: [u8; 32], after: Vec<Does>| {
        let (_dir, desk) = desk();
        {
            let mut world = desk.world();
            world.near = Some(std::net::Ipv4Addr::LOCALHOST.into());
            let area = &mut world.monitors[0].area;
            (area.width, area.height) = (320, 180);
        }
        settings::set(&desk, &[(CONTROL, Some("true".into()))]).unwrap();
        let mut plays = vec![
            Does::Says(json!({"hello": true, "parts": true})),
            Does::Waits(600),
            Does::Says(json!({"control": true})),
            Does::Waits(300),
            points(json!({"down": [0.25, 0.5]})),
            Does::Knocks(key),
            Does::Waits(300),
        ];
        plays.extend(after);
        play_on(desk, true, plays)
    };
    let move_on = || {
        vec![
            points(json!({"move": [0.3, 0.5]})),
            Does::Waits(100),
            Does::Leaves,
            Does::Waits(400),
            points(json!({"tap": [0.25, 0.5]})),
        ]
    };
    // A stranger gets nothing, and changes nothing.
    let seen = look([8; 32], move_on());
    assert!(seen.straight.is_empty());
    assert_eq!(seen.pictures.len(), 1);
    assert!(seen.inputs().contains(&Input::MoveTo(96, 90)));
    // The phone itself: from then on all goes there, and what was held over
    // the cloud is let go. When it breaks, the cloud's line has it all again.
    let seen = look(KEY, move_on());
    assert!(!seen.inputs().contains(&Input::MoveTo(96, 90)));
    let released = &seen.inputs()[1..3];
    assert_eq!(
        released,
        [
            Input::ButtonDown(Button::Left),
            Input::ButtonUp(Button::Left)
        ]
    );
    assert_eq!(seen.pictures.len(), 2);
    assert_eq!(presses(&seen), 2, "the tap over the cloud counts again");
    let key = mixed(&KEY, seen.said("fresh")[0]);
    let mut theirs = Lock::new(&key, SESSION, NEAR_PC);
    let (mut kinds, mut rest) = (Vec::new(), &seen.straight[..]);
    while let Some((long, more)) = rest.split_first_chunk::<4>() {
        let (message, more) = more.split_at(u32::from_be_bytes(*long) as usize);
        kinds.push(theirs.open(message).unwrap()[0]);
        rest = more;
    }
    assert_eq!(kinds[..2], [b'J', b'P'], "all of it, straight");
    // No door for a phone that cannot use it.
    let seen = play(vec![hello(), Does::Waits(600)]);
    assert!(seen.said("near").is_empty());
}
