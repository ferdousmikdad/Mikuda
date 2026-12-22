//! Work in Photoshop with a pretend script at the other end of the folder.
//! No Photoshop.

use std::time::Instant;

use super::*;
use crate::{
    guard::{Hand, Press, Whose},
    hands::{self, Design, Hands},
    pretend::{self, Pretend, Screen, change, front, ms},
    system::{OpenWindow, WindowAction},
};

const SCRIPT: &str = "// ours";

struct Rig {
    desk: Arc<Pretend>,
    screen: Arc<Screen>,
    guard: Arc<Guard>,
    photoshop: Arc<Photoshop>,
    _folder: tempfile::TempDir,
}

fn window(id: &str, app: &str) -> OpenWindow {
    OpenWindow {
        id: id.into(),
        title: "x".into(),
        app: app.into(),
        minimized: false,
        front: false,
        elsewhere: false,
    }
}

fn rig() -> Rig {
    let (desk, screen, guard) = pretend::rig();
    let folder = tempfile::tempdir().unwrap();
    {
        let mut world = desk.world();
        world.folder = Some(folder.path().to_path_buf());
        world.front = Some(front("1", "Safari"));
        world.open = vec![window("2", "Adobe Photoshop 2027")];
        // The pretend clock stands still; only tests move it.
        world.frozen = true;
    }
    trust(&*desk, SCRIPT).unwrap();
    Rig {
        photoshop: Photoshop::new(guard.clone()),
        desk,
        screen,
        guard,
        _folder: folder,
    }
}

/// Wait in real time for something another thread does.
fn until(what: impl Fn() -> bool) {
    let start = Instant::now();
    while !what() {
        assert!(start.elapsed() < Duration::from_secs(10), "it never came");
        thread::sleep(Duration::from_millis(1));
    }
}

/// The script's side.
struct Pretended {
    folder: PathBuf,
    said: usize,
    heard: usize,
}

impl Pretended {
    /// The next script that Mikuda opens.
    fn opened(desk: &Pretend, count: usize) -> Self {
        until(|| desk.world().scripts.len() >= count);
        let script = desk.world().scripts[count - 1].clone();
        assert!(script.ends_with("mikuda.psjs"));
        Self {
            folder: script.parent().unwrap().into(),
            said: 0,
            heard: 0,
        }
    }

    fn start(&self) -> Value {
        let text = fs::read_to_string(self.folder.join("mikuda.psjs")).unwrap();
        let line = text.lines().next().unwrap();
        let line = line.strip_prefix("const MIKUDA = ").unwrap();
        serde_json::from_str(line.strip_suffix(';').unwrap()).unwrap()
    }

    fn say(&mut self, what: &Value) {
        self.said += 1;
        let file = self.folder.join(format!("heard-{}.json", self.said));
        settings::write_safely(&file, &what.to_string()).unwrap();
    }

    fn hello(&mut self) {
        self.say(&json!({"hello": true, "speaks": SPEAKS}));
    }

    fn hear(&mut self) -> Value {
        self.heard += 1;
        let file = self.folder.join(format!("say-{}.json", self.heard));
        until(|| file.exists());
        serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
    }

    fn stopped(&self) -> bool {
        self.folder.join("stop").exists()
    }

    /// Do a plan as asked.
    fn plan(&mut self, mine: &Value) -> Value {
        let plan = self.hear();
        let number = &plan["number"];
        for step in plan["steps"].as_array().unwrap() {
            let mut step = step.clone();
            step["id"] = 4.into();
            step["jpeg"] = JPEG.into();
            self.say(&json!({"number": number, "step": step}));
        }
        self.say(&json!({"number": number, "result": {"how": "finished"}, "mine": mine}));
        plan
    }
}

/// The smallest start of a JPEG.
const JPEG: &str = "/9j/4AAQ";

fn hands(rig: &Rig) -> Hands {
    Hands::new(rig.guard.clone(), rig.screen.clone(), None).with_photoshop(Design {
        agent: "Photoshop Expert".into(),
        line: rig.photoshop.clone(),
        script: SCRIPT.into(),
        recipes: vec![("label-box".into(), "A filled box.".into())],
    })
}

fn steps(names: &[&str]) -> Value {
    let steps: Vec<Value> = names
        .iter()
        .map(|name| json!({"do": "shape.box", "as": name}))
        .collect();
    json!({"steps": steps})
}

fn touch(rig: &Rig, what: Hand) {
    rig.desk.now_happens(pretend::user(what));
    rig.guard.tick();
    rig.desk.world().clock += ms(200);
    rig.guard.tick();
}

const PRESS: Hand = Hand::Press {
    on_mikuda: false,
    at: (5, 5),
};

#[test]
fn the_script_builds_then_ends_and_only_then_the_mouse_is_free() {
    let rig = rig();
    let ticket = rig.guard.begin_talking().unwrap();
    let hands = hands(&rig);
    let run = |tool: &str, input: &Value| hands.run(ticket, hands::read(tool, input)).unwrap();
    let read = run("photoshop", &json!({"read": ["label-box", "none"]}));
    assert!(
        rig.screen.agents.lock().unwrap().is_empty(),
        "reading is not designing yet"
    );
    assert!(read.text.contains("A filled box.") && read.text.contains("Not there"));
    assert!(
        run("photoshop", &json!({"finish": true})).failed,
        "nothing is open"
    );
    let mine = json!([{"doc": 7, "names": {"title": 4}, "layers": [[4, "Title"]]}]);

    thread::scope(|scope| {
        let (desk, kept) = (&rig.desk, &mine);
        let script = scope.spawn(move || {
            let mut script = Pretended::opened(desk, 1);
            assert_eq!(script.start()["mine"], Value::Null);
            // Photoshop came in front to start it.
            desk.world().front = Some(front("2", "Adobe Photoshop 2027"));
            script.hello();
            let first = script.plan(kept);
            let second = script.plan(kept);
            assert_eq!(script.hear()["do"], "bye");
            script.say(&json!({"ended": true}));
            // So the three seconds of notice pass.
            desk.world().frozen = false;
            (first, second)
        });
        let answer = run("photoshop", &steps(&["title", "label"]));
        assert!(!answer.failed && answer.text.starts_with("All 2 steps done"));
        assert!(answer.text.contains("\"id\":4") && !answer.text.contains("jpeg"));
        assert_eq!(answer.pictures.len(), 2);
        // The user's own window came back.
        let shown = (WindowAction::Show, "1".to_string());
        assert!(rig.desk.world().window_acts.contains(&shown));
        for (tool, input) in [
            ("look", json!({})),
            ("act", json!({"action": "keys", "keys": "Ctrl+S"})),
        ] {
            assert!(run(tool, &input).text.contains("only the photoshop tool"));
        }
        assert!(matches!(
            rig.guard.hands_off(ticket),
            Err(Trouble::Refused(_))
        ));
        assert!(!run("photoshop", &steps(&["spot"])).failed);
        let asked_at = rig.desk.now();
        assert!(!run("photoshop", &json!({"finish": true})).failed);
        assert!(rig.desk.now() - asked_at >= Duration::from_secs(3));
        let (first, second) = script.join().unwrap();
        assert_eq!(first["work"], json!(ticket));
        assert_ne!(first["number"], second["number"]);
    });
    assert_eq!(rig.desk.world().scripts.len(), 1, "one script for one work");
    assert_eq!(*rig.screen.agents.lock().unwrap(), ["Photoshop Expert"]);
    let told = rig.screen.steps.lock().unwrap().join("|");
    assert!(
        told.contains("Design ready. I'll use the mouse now"),
        "{told}"
    );
    rig.guard.hands_off(ticket).unwrap();
    assert!(rig.desk.world().sent.is_empty());
    assert!(hands.recorded().is_none());
    assert!(hands.done()[0].contains("title, label"));
    // Now a hand anywhere takes over, as in any work.
    touch(&rig, PRESS);
    assert_eq!(rig.guard.state(), State::Paused);
    assert!(rig.photoshop.has_design());
}

#[test]
fn a_step_that_failed_says_what_is_done_and_wrong_calls_are_refused() {
    let rig = rig();
    let ticket = rig.guard.begin_talking().unwrap();
    let hands = hands(&rig);
    for bad in [
        json!({}),
        json!({"read": ["a"], "steps": [{"do": "x"}]}),
        json!({"steps": []}),
        json!({"steps": [{"as": "x"}]}),
        json!({"steps": ["shape.box"]}),
        json!({"steps": [{"do": "x"}], "code": "1"}),
        json!({"finish": false}),
        json!({"finish": true, "steps": [{"do": "x"}]}),
    ] {
        assert!(hands::read("photoshop", &bad).is_err(), "{bad}");
    }
    thread::scope(|scope| {
        scope.spawn(|| {
            let mut script = Pretended::opened(&rig.desk, 1);
            script.hello();
            let number = script.hear()["number"].clone();
            // An answer to something else counts for nothing.
            script.say(&json!({"number": 99, "result": {"how": "finished"}}));
            script.say(&json!({"number": number, "step": {"do": "shape.box", "as": "a"}}));
            script.say(&json!({"number": number, "result": {"how": "failed", "why": "no font"}}));
        });
        let answer = hands
            .run(ticket, hands::read("photoshop", &steps(&["a", "b"])))
            .unwrap();
        assert!(answer.failed && answer.text.contains("Step 2 was not done: no font"));
        assert!(answer.text.contains("never repeat"));
    });
}

/// Start a plan that the script never answers, end it somehow, and look that
/// the script was told to stop.
fn cut_off(rig: &Rig, end: impl FnOnce(&Rig, &mut Pretended)) -> Pretended {
    let ticket = rig.guard.begin_talking().unwrap();
    let hands = hands(rig);
    let count = rig.desk.world().scripts.len() + 1;
    thread::scope(|scope| {
        let work = scope.spawn(|| hands.run(ticket, hands::read("photoshop", &steps(&["a"]))));
        let mut script = Pretended::opened(&rig.desk, count);
        script.hello();
        assert_eq!(script.hear()["do"], "plan");
        end(rig, &mut script);
        assert!(matches!(work.join().unwrap(), Err(Trouble::Ended)));
        until(|| script.stopped());
        script
    })
}

#[test]
fn stop_reaches_the_script_and_so_does_the_end_of_the_work() {
    let rig = rig();
    cut_off(&rig, |rig, _| rig.guard.press(Whose::User, Press::Stop));
    assert_eq!(rig.guard.state(), State::Stopped);

    // The work ends while nothing runs: the watcher tells the script.
    let files = rig.photoshop.files_folder().unwrap();
    let folder = rig.photoshop.folder().unwrap();
    let ticket = rig.guard.begin_talking().unwrap();
    let run = Run::new(&rig.guard, ticket, &folder, &files, SCRIPT, &Value::Null).unwrap();
    let place = run.script().parent().unwrap().to_path_buf();
    let alive = || fs::read_to_string(place.join("alive")).unwrap();
    until(|| alive() != "0");
    assert!(!place.join("stop").exists());
    rig.guard.finish(ticket);
    until(|| place.join("stop").exists());
}

#[test]
fn a_script_that_ends_or_stays_silent_ends_the_work() {
    let gone = rig();
    cut_off(&gone, |_, script| script.say(&json!({"ended": true})));
    assert_eq!(gone.screen.problems.lock().unwrap().as_slice(), [GONE]);
    let silent = rig();
    cut_off(&silent, |rig, _| rig.desk.world().clock += SILENT);
    assert_eq!(silent.screen.problems.lock().unwrap().as_slice(), [UNKNOWN]);
}

#[test]
fn after_a_pause_the_next_script_knows_the_document() {
    let rig = rig();
    let mine = json!([{"doc": 7, "names": {}, "layers": [[4, "Title"]]}]);
    let mut script = cut_off(&rig, |rig, _| {
        rig.desk.world().front = Some(front("2", "Photoshop"));
        touch(rig, PRESS);
    });
    assert_eq!(rig.guard.state(), State::Paused);
    // It ends its step, and says what is there.
    script.say(&json!({"number": 1, "result": {"how": "stopped"}, "mine": mine}));
    script.say(&json!({"ended": true}));
    rig.guard.resume();
    let ticket = rig.guard.begin_talking().unwrap();
    thread::scope(|scope| {
        scope.spawn(|| {
            let mut script = Pretended::opened(&rig.desk, 2);
            assert_eq!(script.start()["mine"], mine);
            script.hello();
            script.plan(&mine);
        });
        let done = hands(&rig).run(ticket, hands::read("photoshop", &steps(&["a"])));
        assert!(!done.unwrap().failed);
    });
}

#[test]
fn a_start_that_got_lost_is_tried_once_more_and_then_it_says_so() {
    let rig = rig();
    rig.desk.world().frozen = false;
    let ticket = rig.guard.begin_talking().unwrap();
    let done = hands(&rig).run(ticket, hands::read("photoshop", &steps(&["a"])));
    assert!(matches!(done, Err(Trouble::Ended)));
    assert_eq!(rig.desk.world().scripts.len(), 2);
    let problems = rig.screen.problems.lock().unwrap().clone();
    assert_eq!(problems, [NOT_STARTED]);
    // The first one finds its folder gone if it starts late.
    assert!(!rig.desk.world().scripts[0].exists());
}

fn question() -> AskBox {
    AskBox {
        words: QUESTION.into(),
        buttons: vec!["No".into(), "Yes".into()],
    }
}

/// Start a design while Photoshop asks this, and go on once `then` is done.
fn asked(rig: &Rig, box_: AskBox, then: impl FnOnce(&Rig)) {
    rig.desk.world().asks_about_script = Some(box_);
    let ticket = rig.guard.begin_talking().unwrap();
    let hands = hands(rig);
    thread::scope(|scope| {
        let work = scope.spawn(|| hands.run(ticket, hands::read("photoshop", &steps(&["a"]))));
        let mut script = Pretended::opened(&rig.desk, 1);
        then(rig);
        script.hello();
        script.plan(&Value::Null);
        assert!(!work.join().unwrap().unwrap().failed);
    });
    assert_eq!(rig.desk.world().scripts.len(), 1, "never opened twice");
}

fn told(rig: &Rig, words: &str) -> bool {
    let steps = rig.screen.steps.lock().unwrap();
    steps.iter().any(|step| step.contains(words))
}

#[test]
fn yes_is_pressed_once_on_photoshops_question_when_the_user_allowed_it() {
    let rig = rig();
    rig.photoshop.set_yes(true).unwrap();
    // A box of the user's that was open before is left alone.
    let other = AskBox {
        words: "Save changes?".into(),
        buttons: vec!["Cancel".into(), "Yes".into()],
    };
    rig.desk.world().asks = Some(vec![other.clone()]);
    asked(&rig, question(), |rig| {
        until(|| !rig.desk.world().answered.is_empty());
    });
    let world = rig.desk.world();
    assert_eq!(world.answered, [(question(), "Yes".to_string())]);
    assert_eq!(world.asks, Some(vec![other]));
    assert!(world.sent.is_empty(), "the mouse does not move");
    drop(world);
    assert!(told(&rig, "Pressed Yes in Photoshop"));
}

#[test]
fn without_leave_or_with_another_box_the_user_is_asked_and_nothing_is_pressed() {
    let off = rig();
    asked(&off, question(), |rig| {
        until(|| told(rig, ASKS_YES));
        // Longer than a start may take: it waits and opens no second one.
        rig.desk.world().clock += COLD;
        thread::sleep(Duration::from_millis(30));
        rig.desk.world().asks = Some(Vec::new());
    });
    assert!(off.desk.world().answered.is_empty());

    let mut longer = question();
    longer.words += " Delete all files too?";
    let mut buttons = question();
    buttons.buttons.push("Always".into());
    for box_ in [longer, buttons] {
        let rig = rig();
        rig.photoshop.set_yes(true).unwrap();
        asked(&rig, box_, |rig| until(|| told(rig, ASKS_SOMETHING)));
        assert!(rig.desk.world().answered.is_empty());
    }
}

#[test]
fn two_new_boxes_are_never_answered() {
    let rig = rig();
    rig.photoshop.set_yes(true).unwrap();
    let mut asking = Asking {
        before: Some(Vec::new()),
        ..Asking::default()
    };
    rig.desk.world().asks = Some(vec![question(), question()]);
    let ticket = rig.guard.begin_talking().unwrap();
    rig.guard.only_design(ticket).unwrap();
    rig.photoshop
        .look_for_question(ticket, &mut asking)
        .unwrap();
    assert!(rig.desk.world().answered.is_empty() && told(&rig, ASKS_YES));
}

#[test]
fn a_question_that_was_open_before_stops_the_start() {
    let rig = rig();
    rig.photoshop.set_yes(true).unwrap();
    rig.desk.world().asks = Some(vec![question()]);
    let ticket = rig.guard.begin_talking().unwrap();
    let done = hands(&rig).run(ticket, hands::read("photoshop", &steps(&["a"])));
    assert!(matches!(done, Err(Trouble::Ended)));
    let world = rig.desk.world();
    assert!(world.scripts.is_empty() && world.answered.is_empty());
    assert_eq!(*rig.screen.problems.lock().unwrap(), [ASKED_BEFORE]);
}

#[test]
fn after_stop_yes_is_never_pressed() {
    let rig = rig();
    rig.photoshop.set_yes(true).unwrap();
    let ticket = rig.guard.begin_talking().unwrap();
    rig.guard.only_design(ticket).unwrap();
    rig.guard.press(Whose::User, Press::Stop);
    rig.desk.world().asks = Some(vec![question()]);
    let mut asking = Asking {
        before: Some(Vec::new()),
        ..Asking::default()
    };
    let looked = rig.photoshop.look_for_question(ticket, &mut asking);
    assert_eq!(looked, Err(Trouble::Ended));
    assert!(rig.desk.world().answered.is_empty());
}

#[test]
fn where_boxes_cannot_be_read_the_script_is_opened_once_and_the_user_is_told() {
    let rig = rig();
    rig.desk.world().frozen = false;
    rig.desk.world().asks = None;
    rig.photoshop.set_yes(true).unwrap();
    let ticket = rig.guard.begin_talking().unwrap();
    let done = hands(&rig).run(ticket, hands::read("photoshop", &steps(&["a"])));
    assert!(matches!(done, Err(Trouble::Ended)));
    assert_eq!(rig.desk.world().scripts.len(), 1);
    assert!(told(&rig, MAY_ASK) && rig.desk.world().answered.is_empty());
}

#[test]
fn a_script_that_was_changed_is_never_opened() {
    let rig = rig();
    let ticket = rig.guard.begin_talking().unwrap();
    let done = rig
        .photoshop
        .plan(ticket, "// other", &[json!({"do": "x"})], |_| {});
    assert!(matches!(done, Err(Trouble::Refused(_))));
    assert!(rig.desk.world().scripts.is_empty());
}

#[test]
fn hands_are_free_everywhere_but_in_photoshop() {
    let rig = rig();
    let ticket = rig.guard.begin_talking().unwrap();
    rig.guard.only_design(ticket).unwrap();
    rig.desk.world().front = Some(front("2", "Adobe Photoshop 2027"));
    // Photoshop came in front by itself: this key was meant for another app.
    touch(&rig, Hand::Key);
    assert_eq!(rig.guard.state(), State::Running);
    rig.guard.design_started(ticket).unwrap();
    rig.desk.world().front = Some(front("1", "Safari"));
    for what in [Hand::Key, PRESS, Hand::Scroll, Hand::Move { dx: 90, dy: 0 }] {
        touch(&rig, what);
        assert_eq!(rig.guard.state(), State::Running, "{what:?}");
    }
    rig.desk.world().front = Some(front("2", "Adobe Photoshop 2027"));
    touch(&rig, Hand::Move { dx: 90, dy: 0 });
    touch(
        &rig,
        Hand::Press {
            on_mikuda: true,
            at: (5, 5),
        },
    );
    assert_eq!(
        rig.guard.state(),
        State::Running,
        "only moving, or on Mikuda"
    );
    touch(&rig, PRESS);
    assert_eq!(rig.guard.state(), State::Paused);
    assert_eq!(
        rig.guard.send_design(ticket, || panic!("sent")),
        Err(Trouble::Ended)
    );
}

#[test]
fn going_on_and_on_in_photoshop_still_pauses() {
    let rig = rig();
    let ticket = rig.guard.begin_talking().unwrap();
    rig.guard.only_design(ticket).unwrap();
    rig.guard.design_started(ticket).unwrap();
    rig.desk.world().front = Some(front("2", "Adobe Photoshop 2027"));
    for _ in 0..12 {
        rig.desk.now_happens(pretend::user(Hand::Scroll));
        rig.guard.tick();
        rig.desk.world().clock += ms(10);
    }
    assert_eq!(rig.guard.state(), State::Paused);
}

#[test]
fn a_second_touch_that_brings_photoshop_up_pauses_too() {
    let rig = rig();
    let ticket = rig.guard.begin_talking().unwrap();
    rig.guard.only_design(ticket).unwrap();
    rig.guard.design_started(ticket).unwrap();
    for _ in 0..2 {
        rig.desk.now_happens(pretend::user(Hand::Key));
        rig.guard.tick();
        rig.desk.world().clock += ms(70);
    }
    rig.guard.tick();
    assert_eq!(rig.guard.state(), State::Running);
    rig.desk.now_happens(change(|world| {
        world.front = Some(front("2", "Photoshop"));
        world.clock += ms(80);
    }));
    rig.guard.tick();
    assert_eq!(rig.guard.state(), State::Paused);
}

#[test]
fn with_no_bar_nothing_runs_in_photoshop() {
    let rig = rig();
    *rig.screen.no_button.lock().unwrap() = true;
    let ticket = rig.guard.begin_talking().unwrap();
    assert!(matches!(
        rig.guard.only_design(ticket),
        Err(Trouble::Refused(_))
    ));
    assert!(rig.guard.send_design(ticket, || panic!("sent")).is_err());
}

#[test]
fn only_work_in_photoshop_may_send_and_background_never_turns_into_it() {
    let rig = rig();
    let ticket = rig.guard.begin_talking().unwrap();
    let sent = rig.guard.send_design(ticket, || panic!("sent"));
    assert!(matches!(sent, Err(Trouble::Refused(_))));
    rig.guard.only_behind(ticket).unwrap();
    assert!(matches!(
        rig.guard.only_design(ticket),
        Err(Trouble::Refused(_))
    ));
    // Nor does the end of a design free the hands of Background.
    rig.guard.design_over(ticket).unwrap();
    assert!(rig.guard.hands_off(ticket).is_err());
    let other = rig.guard.begin_talking().unwrap();
    rig.guard.only_design(other).unwrap();
    let sent = rig.guard.send_behind(other, || panic!("sent"));
    assert!(matches!(sent, Err(Trouble::Refused(_))));
}

#[test]
fn the_test_button_tells_how_it_went() {
    let rig = rig();
    rig.photoshop
        .test(rig.screen.clone(), SCRIPT.into())
        .unwrap();
    assert!(
        rig.photoshop
            .test(rig.screen.clone(), SCRIPT.into())
            .is_err(),
        "one at a time"
    );
    let mut script = Pretended::opened(&rig.desk, 1);
    script.hello();
    let asked = script.hear();
    assert_eq!(asked["do"], "test");
    // The maker's photo is there for the banner while the test runs.
    assert_eq!(asked["person"], MAKER_FILE);
    assert_eq!(asked["logo"], LOGO_FILE);
    let photo = rig.photoshop.files_folder().unwrap().join(MAKER_FILE);
    let logo = rig.photoshop.files_folder().unwrap().join(LOGO_FILE);
    assert_eq!(fs::read(&photo).unwrap(), MAKER);
    assert_eq!(fs::read(&logo).unwrap(), LOGO);
    for name in ["shape.box", "shape.box", "text.add"] {
        script.say(&json!({"number": asked["number"], "step": {"do": name}}));
    }
    script.say(&json!({"number": asked["number"], "result": {"good": true, "banner": true}}));
    assert_eq!(script.hear()["do"], "bye");
    script.say(&json!({"ended": true}));
    until(|| rig.photoshop.view()["test"]["running"] == false);
    let test = rig.photoshop.view()["test"].clone();
    assert_eq!((&test["good"], &test["tried"]), (&json!(true), &json!(2)));
    assert_eq!(test["banner"], true);
    assert!(!photo.exists() && !logo.exists(), "gone after the test");
    until(|| rig.guard.state() == State::Ready);
}

#[test]
fn photoshop_is_known_by_its_name_on_every_system() {
    for app in [
        "Photoshop",
        "photoshop",
        "Adobe Photoshop 2027",
        "Adobe Photoshop 2025",
    ] {
        assert!(is_it(app), "{app}");
    }
    for app in [
        "Photos",
        "Safari",
        "Adobe Illustrator 2025",
        "Photoshop notes",
        "",
    ] {
        assert!(!is_it(app), "{app}");
    }
}

/// The real script of the `mikuda-skills` folder beside this one, in Node,
/// with a pretend Photoshop and real files.
#[test]
#[ignore = "needs Node and the mikuda-skills repository"]
fn the_real_script_tests_itself_makes_the_example_and_knows_it_again() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../mikuda-skills");
    let script = fs::read_to_string(repository.join("photoshop-expert/script.js")).unwrap();
    let example = fs::read_to_string(repository.join("photoshop-expert/examples/hiring.json"));
    let plan: Vec<Value> = serde_json::from_str(&example.unwrap()).unwrap();
    let rig = rig();
    // A place with a space, as on a Mac.
    let home = rig._folder.path().join("Application Support");
    rig.desk.world().folder = Some(home);
    trust(&*rig.desk, &script).unwrap();
    let files = rig.photoshop.files_folder().unwrap();
    for name in ["person.jpg", "camera.jpg", "ring-light.jpg"] {
        fs::write(files.join(name), b"x").unwrap();
    }
    let node = |count: usize| {
        let place = Pretended::opened(&rig.desk, count).folder;
        std::process::Command::new("node")
            .arg(repository.join("tools/pretend-photoshop.js"))
            .arg(place.join("mikuda.psjs"))
            .spawn()
            .unwrap()
    };
    let tested = thread::scope(|scope| {
        rig.photoshop
            .test(rig.screen.clone(), script.clone())
            .unwrap();
        let first = scope.spawn(|| node(1).wait().unwrap());
        until(|| rig.photoshop.view()["test"]["running"] == false);
        assert!(first.join().unwrap().success());
        rig.photoshop.view()["test"].clone()
    });
    assert_eq!(
        (&tested["good"], &tested["tried"]),
        (&json!(true), &json!(25)),
        "{tested}"
    );
    until(|| rig.guard.state() == State::Ready);
    let ticket = rig.guard.begin_talking().unwrap();
    thread::scope(|scope| {
        let second = scope.spawn(|| node(2).wait().unwrap());
        rig.guard.only_design(ticket).unwrap();
        let mut count = 0;
        let made = rig
            .photoshop
            .plan(ticket, &script, &plan, |_| count += 1)
            .unwrap();
        assert_eq!(
            (&made["how"], count),
            (&json!("finished"), plan.len()),
            "{made}"
        );
        let look = [json!({"do": "document.read"})];
        let read = rig.photoshop.plan(ticket, &script, &look, |_| {}).unwrap();
        assert_eq!(read["how"], "finished");
        rig.photoshop.close(ticket).unwrap();
        assert!(second.join().unwrap().success());
    });
    assert!(rig.photoshop.has_design());
}

#[test]
fn ideas_are_words_alone_and_never_looked_for_in_private_mode_or_while_designing() {
    for bad in [
        json!({"ideas": ""}),
        json!({"ideas": "?!"}),
        json!({"ideas": 5}),
        json!({"ideas": "banner", "steps": [{"do": "x"}]}),
    ] {
        assert!(hands::read("photoshop", &bad).is_err(), "{bad}");
    }
    let rig = rig();
    let ticket = rig.guard.begin_talking().unwrap();
    let hands = hands(&rig);
    let run = |input: &Value| hands.run(ticket, hands::read("photoshop", input)).unwrap();
    // No hidden browser here: nothing is asked on the web.
    let none = run(&json!({"ideas": "hiring banner"}));
    assert!(
        none.failed && none.text.contains("no Chrome or Edge"),
        "{}",
        none.text
    );
    settings::set(&*rig.desk, &[("private", Some("true".into()))]).unwrap();
    let private = run(&json!({"ideas": "hiring banner"}));
    assert!(private.failed && private.text.contains("Private mode"));
    assert!(private.pictures.is_empty());
}
