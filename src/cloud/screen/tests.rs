//! The live screen with a pretend desk and a pretend line. The real cloud
//! program and the real phone code come together in `cloud/look.mjs`.

use std::{collections::VecDeque, sync::Mutex};

use super::*;
use crate::{
    guard::Hand,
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
    /// The phone sends these bytes as they are.
    Sends(Vec<u8>),
    /// Something happens at the computer.
    Here(Turn),
    /// This much time passes. A phone that is there answers meanwhile.
    Waits(u64),
}

/// The phone's side, played from a list.
struct Phone<'a> {
    desk: &'a Pretend,
    guard: &'a Guard,
    ours: Lock,
    theirs: Lock,
    plays: VecDeque<Does>,
    waits: u64,
    answers: bool,
    unseen: Option<u64>,
    words: Vec<Value>,
    pictures: Vec<Vec<u8>>,
}

impl Line for Phone<'_> {
    fn send(&mut self, message: Vec<u8>) -> Result<(), String> {
        let plain = self.theirs.open(&message).expect("locked for the phone");
        match plain[0] {
            b'P' => self.pictures.push(plain[1..].to_vec()),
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
    guard: Arc<Guard>,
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
        ours: Lock::new(&KEY, SESSION, FROM_PHONE),
        theirs: Lock::new(&KEY, SESSION, FROM_PC),
        plays: plays.into(),
        waits: 0,
        answers,
        unseen: None,
        words: Vec::new(),
        pictures: Vec::new(),
    };
    let may = || allowed(&*desk);
    let why = show(&*desk, &guard, &KEY, SESSION, &mut phone, &may);
    let (words, pictures) = (phone.words, phone.pictures);
    Seen {
        why,
        words,
        pictures,
        guard,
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
    let hand = || here(|desk, _| desk.now_happens(user(Hand::Key)));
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
