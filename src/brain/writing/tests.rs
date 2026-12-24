use std::sync::Arc;

use super::*;
use crate::{
    door::Service,
    guard::{Guard, Hand},
    history::History,
    input::Input,
    pretend::{self, Pretend, user},
    routines::Routines,
    voice::Controls,
    window::story::Story,
};

struct Rig {
    desk: Arc<Pretend>,
    guard: Arc<Guard>,
    worker: Worker,
    controls: Arc<Controls>,
    kept: super::super::Kept,
    _dir: tempfile::TempDir,
}

const BOX: TextBox = TextBox {
    secret: false,
    lines: true,
    terminal: false,
};

fn rig() -> Rig {
    let (desk, screen, guard) = pretend::rig();
    let dir = tempfile::tempdir().unwrap();
    {
        let mut world = desk.world();
        world.folder = Some(dir.path().to_owned());
        world.text_box = Some(BOX);
    }
    let controls = Arc::new(Controls::for_tests(desk.clone(), true, true));
    let late = crate::voice::Late::default();
    late.put(&controls);
    let worker = Worker {
        guard: guard.clone(),
        service: Service::new(guard.clone(), screen),
        system: desk.clone(),
        instant: None,
        brains: false,
        story: Arc::new(Story::default()),
        history: Arc::new(History::new(&*desk)),
        answer_only: Arc::default(),
        showing: Arc::default(),
        routines: Arc::new(Routines::new(&*desk)),
        skills: Arc::new(crate::skills::Skills::none()),
        memory: Arc::new(crate::memory::Memory::new(&*desk)),
        life: crate::life::Life::for_test(),
        controls: late,
        jobs: None,
        watching: Default::default(),
        small: Default::default(),
    };
    let kept = worker.fresh();
    Rig {
        desk,
        guard,
        worker,
        controls,
        kept,
        _dir: dir,
    }
}

impl Rig {
    fn ask(&mut self, request: &str) {
        self.worker.one(&mut self.kept, request);
    }

    fn says(&self, words: &str) {
        let now = self.desk.world().clock;
        assert!(self.controls.writing.say(words.into(), now), "it is off");
        self.worker.write_heard();
    }

    fn on(&self) -> bool {
        self.controls.writing.on()
    }

    /// What the box holds: letters, and Backspace takes one out.
    fn text(&self) -> String {
        let mut text = String::new();
        for (_, input) in &self.desk.world().sent {
            match input {
                Input::Text(letter) => text.push(*letter),
                Input::KeyDown(Key::Enter) => text.push('\n'),
                Input::KeyDown(Key::Backspace) => {
                    text.pop();
                }
                _ => {}
            }
        }
        text
    }

    fn pressed(&self, key: Key) -> usize {
        let world = self.desk.world();
        world
            .sent
            .iter()
            .filter(|(_, input)| *input == Input::KeyDown(key))
            .count()
    }
}

#[test]
fn what_is_said_is_typed_and_nothing_of_it_is_kept() {
    let mut rig = rig();
    rig.ask("Writing mode.");
    assert!(rig.on());
    rig.says("I'm coming late.");
    rig.says("See you at five.");
    assert_eq!(rig.text(), "I'm coming late. See you at five.");
    rig.says("New line.");
    assert_eq!(rig.pressed(Key::Shift), 1, "Enter alone would send");
    rig.says("Thanks!");
    assert_eq!(rig.text(), "I'm coming late. See you at five.\nThanks!");
    rig.says("Delete that.");
    assert_eq!(rig.text(), "I'm coming late. See you at five.\n");
    // It never sends.
    rig.says("Send it.");
    assert_eq!(rig.pressed(Key::Enter), 1);
    rig.says("The end. Stop writing.");
    assert!(!rig.on());
    assert!(rig.text().ends_with("The end."));

    let story: String = rig
        .worker
        .story
        .since(0)
        .into_iter()
        .map(|l| l.text)
        .collect();
    assert!(
        !story.contains("coming late") && !story.contains("The end"),
        "{story}"
    );
    for file in std::fs::read_dir(rig._dir.path()).unwrap().flatten() {
        if let Ok(text) = std::fs::read_to_string(file.path()) {
            assert!(!text.contains("coming late"), "{:?}", file.path());
        }
    }
}

#[test]
fn it_writes_only_in_a_box_that_is_no_secret() {
    let mut rig = rig();
    for no in [
        None,
        Some(TextBox {
            secret: true,
            ..BOX
        }),
    ] {
        rig.desk.world().text_box = no;
        rig.ask("writing mode");
        assert!(!rig.on());
        rig.ask("write this message: hello there");
        assert_eq!(rig.text(), "");
    }
    rig.desk.world().text_box = Some(BOX);
    rig.ask("write this message: hello there");
    assert_eq!(rig.text(), "hello there");
    assert!(!rig.on(), "one message is no mode");

    // The user goes on to a password: it ends.
    rig.ask("writing mode");
    rig.desk.world().text_box = Some(TextBox {
        secret: true,
        ..BOX
    });
    rig.says("my secret");
    assert_eq!(rig.text(), "hello there");
    assert!(!rig.on());
}

#[test]
fn it_waits_while_another_window_is_in_front() {
    let mut rig = rig();
    rig.ask("writing mode");
    rig.desk.world().front = Some(pretend::front("2", "browser"));
    rig.says("Not here.");
    assert_eq!(rig.text(), "");
    assert!(rig.on());
    rig.desk.world().front = Some(pretend::front("1", "notepad"));
    rig.says("Here.");
    assert_eq!(rig.text(), "Here.");
}

#[test]
fn a_hand_on_the_keyboard_cuts_the_sentence_and_esc_twice_ends_the_mode() {
    let mut rig = rig();
    rig.ask("writing mode");
    rig.desk.after_inputs(5, user(Hand::Key));
    rig.controls
        .writing
        .say("Hello my friend".into(), rig.desk.world().clock);
    rig.controls
        .writing
        .say("and more".into(), rig.desk.world().clock);
    rig.worker.write_heard();
    assert_eq!(rig.text(), "Hello");
    assert_eq!(rig.guard.state(), State::Paused);
    assert!(rig.on());
    // What is half there is the user's.
    rig.says("delete that");
    assert_eq!(rig.pressed(Key::Backspace), 0);
    rig.desk.after_inputs(2, user(Hand::EscDown));
    rig.desk.after_inputs(3, user(Hand::EscUp));
    rig.desk.after_inputs(4, user(Hand::EscDown));
    rig.says("Never mind this");
    rig.guard.stop();
    rig.controls.writing.say("x".into(), rig.desk.world().clock);
    assert!(rig.text().len() < "HelloNever mind this".len());
}

#[test]
fn what_the_user_typed_is_never_taken_out() {
    let mut rig = rig();
    rig.ask("writing mode");
    rig.says("One.");
    rig.desk.world().clock += pretend::ms(1000);
    rig.desk.now_happens(user(Hand::Key));
    rig.says("Delete that.");
    assert_eq!(rig.pressed(Key::Backspace), 0);
    assert!(rig.on());
}

#[test]
fn no_new_line_where_it_could_send_or_run() {
    for (app, field) in [
        (
            "notepad",
            TextBox {
                terminal: true,
                ..BOX
            },
        ),
        (
            "notepad",
            TextBox {
                lines: false,
                ..BOX
            },
        ),
        ("Messages", BOX),
    ] {
        let mut rig = rig();
        rig.desk.world().front = Some(pretend::front("1", app));
        rig.desk.world().text_box = Some(field);
        rig.ask("writing mode");
        rig.says("New line.");
        assert_eq!(rig.pressed(Key::Enter), 0, "{app}");
        assert!(rig.on());
    }
}

#[test]
fn other_work_and_other_ways_end_it_and_settings_do_not() {
    let mut rig = rig();
    rig.ask("writing mode");
    rig.ask("dark mode");
    assert!(rig.on());
    rig.ask("open notepad");
    assert!(!rig.on());

    rig.ask("writing mode");
    rig.ask("guide mode");
    rig.says("Not typed.");
    assert_eq!(rig.text(), "");
    assert!(!rig.on());
    rig.ask("writing mode");
    assert!(!rig.on(), "Guide never types");
}

#[test]
fn every_sentence_in_the_line_is_written_not_only_the_newest() {
    let mut rig = rig();
    rig.ask("writing mode");
    let (ask, asked) = std::sync::mpsc::channel();
    let now = rig.desk.world().clock;
    for words in ["One.", "Two.", "Three."] {
        rig.controls.writing.say(words.into(), now);
        ask.send(writing::MARK.to_owned()).unwrap();
    }
    drop(ask);
    rig.worker.run(&asked);
    assert_eq!(rig.text(), "One. Two. Three.");
}
