//! Two pretend computers and a pretend line between them. Both sides are the
//! real ones. The real cloud program is between them in `together.mjs`.

use std::sync::mpsc::{self, Receiver, Sender};

use super::*;
use crate::{
    cloud::{
        CONTROL, PC_CONTROL, PC_SCREEN, SCREEN,
        screen::{LOST, Room, allowed, allowed_to_computers, show},
    },
    guard::{Guard, Hand},
    input::{Button, Input, Key},
    pretend::{Pretend, user},
    sight::Layer,
    ui::Panel,
};

const KEY: [u8; 32] = [7; 32];
const SESSION: [u8; 16] = [9; 16];

/// Real time, as both sides run beside each other.
struct Wire(Arc<Pretend>, Sender<Vec<u8>>, Receiver<Vec<u8>>, Kept);
type Kept = Arc<Mutex<Vec<Vec<u8>>>>;

impl Line for Wire {
    fn send(&mut self, message: Vec<u8>) -> Result<(), String> {
        self.3.lock().unwrap().push(message.clone());
        self.1.send(message).map_err(|_| LOST.into())
    }

    fn next(&mut self) -> Result<Option<Vec<u8>>, String> {
        match self.2.recv_timeout(Duration::from_millis(1)) {
            Ok(message) => Ok(Some(message)),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                self.0.sleep(LISTEN);
                Ok(None)
            }
            Err(_) => Err(LOST.into()),
        }
    }
}

fn desk() -> (tempfile::TempDir, Arc<Pretend>) {
    let dir = tempfile::tempdir().unwrap();
    let desk = Pretend::new();
    desk.world().folder = Some(dir.path().to_owned());
    desk.world().real = true;
    (dir, Arc::new(desk))
}

struct Two {
    there: Arc<Pretend>,
    guard: Arc<Guard>,
    here: Arc<Cloud>,
    id: u32,
    /// It said once that both speak straight.
    direct: std::cell::Cell<bool>,
}

impl Two {
    /// Asks like the page, until this comes.
    fn until(&self, what: &str, fits: impl Fn(&Came) -> bool) -> Came {
        let began = Instant::now();
        while began.elapsed() < Duration::from_secs(20) {
            let came = self.here.visit_next(self.id);
            if came.kind == b'J' && json(&came)["straight"] == true {
                self.direct.set(true);
            }
            if fits(&came) {
                return came;
            }
            assert_ne!(came.kind, b'O', "{what}: {}", read(&came.body));
        }
        panic!("{what} did not come");
    }

    fn word(&self, name: &str, value: Value) -> Value {
        let came = self.until(name, |came| came.kind == b'J' && json(came)[name] == value);
        json(&came)
    }

    /// A picture that is newer than all before.
    fn fresh(&self) -> Came {
        let waits = || {
            let visit = self.here.visits.find(self.id).unwrap();
            !visit.lock().comes.is_empty()
        };
        while waits() {
            self.here.visit_next(self.id);
        }
        let mut world = self.there.world();
        world.shade = world.shade.wrapping_sub(60);
        drop(world);
        self.until("a new picture", |came| matches!(came.kind, b'P' | b'R'))
    }

    fn says(&self, word: Value) {
        self.here.visit_says(self.id, &json!([word])).unwrap();
    }

    fn inputs(&self) -> Vec<Input> {
        self.there.world().inputs()
    }

    fn came(&self, fits: impl Fn(&[Input]) -> bool) {
        for _ in 0..300 {
            if fits(&self.inputs()) {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("{:?}", self.inputs());
    }
}

fn read(body: &[u8]) -> String {
    String::from_utf8_lossy(body).into_owned()
}

fn json(came: &Came) -> Value {
    serde_json::from_slice(&came.body).unwrap()
}

/// What the other side said in the chat, and why it ended on both sides.
struct Ended {
    notes: Vec<String>,
    there: String,
    here: String,
    heard: Vec<Vec<u8>>,
}

/// Who has a door in the home network.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Door {
    None,
    There,
    Here,
}

fn play(settings_there: &[&'static str], door: Door, test: impl FnOnce(&Two)) -> Ended {
    let ((_one, there), (_two, mine)) = (desk(), desk());
    let own = |side| (door == side).then(|| std::net::Ipv4Addr::LOCALHOST.into());
    mine.world().near = own(Door::Here);
    {
        let mut world = there.world();
        let area = &mut world.monitors[0].area;
        (area.width, area.height) = (320, 180);
        let area = *area;
        world.near = own(Door::There);
        world.layers = Some(vec![Layer {
            id: "1".into(),
            program: 1,
            app: "notepad".into(),
            title: "x".into(),
            area,
            part: false,
            owner: None,
        }]);
    }
    let on: Vec<_> = settings_there
        .iter()
        .map(|name| (*name, Some("true".to_owned())))
        .collect();
    settings::set(&*there, &on).unwrap();
    let guard = Guard::new(there.clone(), Arc::new(Panel::new(there.clone())));
    let guard = Arc::new(guard);
    guard.start_watching().unwrap();
    let here = Arc::new(Cloud::new(mine.clone()));
    let visit = here.visits.begin(mine.now());
    let ((to_here, hears), (to_there, answers)) = (mpsc::channel(), mpsc::channel());
    let (heard, other) = (Kept::default(), Kept::default());
    let notes = Mutex::new(Vec::new());
    let two = Two {
        there: there.clone(),
        guard: guard.clone(),
        here: here.clone(),
        id: visit.id,
        direct: false.into(),
    };
    let (why_there, why_here) = thread::scope(|scope| {
        let line = (there.clone(), to_here, answers, other);
        let (desk, guard, notes) = (&*there, &*guard, &notes);
        let shows = scope.spawn(move || {
            let mut line = Wire(line.0, line.1, line.2, line.3);
            let room = Room {
                system: desk,
                guard,
                may: &|| allowed_to_computers(desk),
                computer: Some("Farm Mac"),
                note: &|words| notes.lock().unwrap().push(words.to_owned()),
            };
            show(room, &KEY, SESSION, &mut line)
        });
        let (mine, seen, heard) = (mine.clone(), visit.clone(), heard.clone());
        let looks = scope.spawn(move || {
            let mut line = Wire(mine.clone(), to_there, hears, heard);
            let why = look(&*mine, &seen, &KEY, SESSION, &mut line);
            let why = why.err().unwrap_or_default();
            seen.end(&why);
            why
        });
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| test(&two)));
        here.visit_end(two.id);
        let ended = (shows.join().unwrap(), looks.join().unwrap());
        done.unwrap_or_else(|why| std::panic::resume_unwind(why));
        ended
    });
    Ended {
        notes: notes.into_inner().unwrap(),
        there: why_there,
        here: why_here,
        heard: std::mem::take(&mut heard.lock().unwrap()),
    }
}

#[test]
fn a_computer_sees_and_steers_another_one() {
    for door in [Door::None, Door::There, Door::Here] {
        let ended = play(&[PC_SCREEN, PC_CONTROL], door, |two| {
            two.word("may", true.into());
            let picture = two.until("a picture", |came| came.kind == b'P');
            assert!(picture.body.starts_with(&[0xFF, 0xD8]));
            let tap = |on: u64| json!({"tap": [0.25, 0.5], "on": on});
            two.says(tap(picture.number));
            thread::sleep(Duration::from_millis(100));
            assert!(two.inputs().is_empty(), "it only looks");
            two.says(json!({"control": true}));
            two.word("control", true.into());
            assert!(two.guard.phone_controls());
            // The straight way brings a whole one again.
            two.there.world().shade = 200;
            let picture = two.until("the next", |came| matches!(came.kind, b'P' | b'R'));
            two.says(tap(picture.number));
            two.came(|all| all.contains(&Input::ButtonUp(Button::Left)));
            assert!(two.inputs().contains(&Input::MoveTo(80, 90)));
            if door != Door::None && !two.direct.get() {
                two.word("straight", true.into());
            }
            assert_eq!(two.direct.get(), door != Door::None);
            let picture = two.fresh();
            two.says(json!({"text": "hi", "on": picture.number}));
            two.came(|all| all.ends_with(&[Input::Text('h'), Input::Text('i')]));
            two.says(json!({"press": "ctrl+c", "on": picture.number}));
            two.came(|all| all.ends_with(&[Input::KeyUp(Key::Ctrl)]));
            // A real hand there always wins.
            two.there.now_happens(user(Hand::Key));
            let lost = two.until("lost", |came| {
                came.kind == b'J' && json(came)["lost"].is_string()
            });
            let lost = json(&lost)["lost"].as_str().unwrap().to_owned();
            assert_eq!(
                lost,
                "Somebody uses that computer, so your other computer lets go."
            );
            let before = two.inputs().len();
            two.says(tap(picture.number));
            thread::sleep(Duration::from_millis(100));
            assert_eq!(two.inputs().len(), before);
        });
        assert!(ended.notes[0].contains("Farm Mac controls this computer now."));
        assert!(ended.notes[1].contains("Farm Mac no longer controls this computer."));
        assert_eq!(ended.here, "");
    }
}

#[test]
fn its_switches_are_its_own() {
    // What the phone may is no yes for a computer.
    let (_dir, desk) = desk();
    let on = || Some("true".to_owned());
    settings::set(&*desk, &[(SCREEN, on()), (CONTROL, on())]).unwrap();
    assert!(allowed(&*desk) && !allowed_to_computers(&*desk));
    let ended = play(&[SCREEN, CONTROL], Door::None, |two| {
        two.until("the end", |came| came.kind == b'O');
    });
    assert_eq!(ended.here, "The live screen was switched off.");
    // Only to see, and the phone's yes for control does not count.
    play(&[PC_SCREEN, CONTROL], Door::None, |two| {
        two.word("may", false.into());
        two.says(json!({"control": true}));
        two.word("no", "Switch it on at that computer first.".into());
        assert!(!two.guard.phone_controls());
    });
    // Switched off there in the middle, and stopped there.
    let ended = play(&[PC_SCREEN], Door::None, |two| {
        two.until("a picture", |came| came.kind == b'P');
        settings::set(&*two.there, &[(PC_SCREEN, None)]).unwrap();
        two.until("the end", |came| came.kind == b'O');
    });
    assert_eq!(ended.there, "The live screen was switched off.");
    let ended = play(&[PC_SCREEN], Door::None, |two| {
        two.until("a picture", |came| came.kind == b'P');
        two.guard.stop();
        two.until("the end", |came| came.kind == b'O');
    });
    assert_eq!(ended.here, "Stopped on that computer.");
}

#[test]
fn a_look_played_again_does_nothing() {
    let ended = play(&[PC_SCREEN, PC_CONTROL], Door::None, |two| {
        let picture = two.until("a picture", |came| came.kind == b'P');
        two.says(json!({"control": true}));
        two.word("control", true.into());
        two.says(json!({"text": "x", "on": picture.number}));
        two.came(|all| all.contains(&Input::Text('x')));
    });
    // Somebody who owns the line says all of it once more, with the same name.
    let (_dir, there) = desk();
    let on = || Some("true".to_owned());
    settings::set(&*there, &[(PC_SCREEN, on()), (PC_CONTROL, on())]).unwrap();
    let guard = Guard::new(there.clone(), Arc::new(Panel::new(there.clone())));
    guard.start_watching().unwrap();
    let ((to_them, theirs), (again, hears)) = (mpsc::channel(), mpsc::channel());
    for message in &ended.heard {
        again.send(message.clone()).unwrap();
    }
    let mut line = Wire(there.clone(), to_them, hears, Kept::default());
    let room = Room {
        system: &*there,
        guard: &guard,
        may: &|| true,
        computer: Some("Farm Mac"),
        note: &|_| {},
    };
    let why = show(room, &KEY, SESSION, &mut line);
    assert!(why.contains("could not be opened"), "{why}");
    assert!(there.world().inputs().is_empty());
    assert_eq!(theirs.try_iter().count(), 1, "only the first word");
}

#[test]
fn the_page_may_say_only_what_a_hand_does() {
    let (_dir, mine) = desk();
    let cloud = Arc::new(Cloud::new(mine.clone()));
    let id = cloud.visits.begin(mine.now()).id;
    for bad in [
        json!({}),
        json!([{"hello": true}]),
        json!([{"tap": [0, 0], "seen": 3}]),
        json!([{"tap": [0, 0], "text": "x"}]),
        json!([{"text": "x".repeat(WORD_MOST)}]),
        json!([5]),
    ] {
        assert!(cloud.visit_says(id, &bad).is_err(), "{bad}");
    }
    let fine = json!([{"scroll": 2, "at": [0, 0], "on": 3}]);
    cloud.visit_says(id, &fine).unwrap();
    assert!(!needs_hand(&fine));
    for word in [
        json!({"tap": [0, 0]}),
        json!({"text": "x"}),
        json!({"press": "enter"}),
        json!({"down": [0, 0]}),
        json!({"control": true}),
    ] {
        assert!(needs_hand(&json!([{"move": [0, 0]}, word])));
    }
    // The next one ends the one before.
    let next = cloud.visits.begin(mine.now()).id;
    assert!(cloud.visit_says(id, &fine).is_err());
    assert_eq!(cloud.visit_next(id).kind, b'O');
    cloud.visit_end(next);
    assert_eq!(cloud.visit_next(next).kind, b'O');
}
