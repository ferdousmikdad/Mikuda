//! Instant commands from the words to what happens, on a pretend desktop and
//! in a temporary folder. Nothing real is touched.

use std::{
    fs,
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool, mpsc::channel},
};

use super::*;
use crate::{
    brain::Worker,
    door::Service,
    guard::{Hand, Press, Source, State, Whose},
    history::History,
    input::{Input, Key},
    pretend::{Drawer, Happens, Pretend, Screen, change, ms, rig, user},
    system::{Abilities, OpenWindow},
    window::story::Story,
};

struct Rig {
    desk: Arc<Pretend>,
    screen: Arc<Screen>,
    guard: Arc<Guard>,
    instant: Instant,
    _dir: tempfile::TempDir,
    root: PathBuf,
    drawer: &'static Drawer,
}

fn explorer() -> OpenWindow {
    OpenWindow {
        id: "1".into(),
        title: "Work".into(),
        app: "explorer".into(),
        minimized: false,
        front: true,
        elsewhere: false,
    }
}

fn setup() -> Rig {
    let (desk, screen, guard) = rig();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_owned();
    let drawer = Drawer::kept(&root);
    {
        let mut world = desk.world();
        world.drawer = Some(drawer);
        world.folder = Some(root.join("data"));
        world.open = vec![explorer()];
    }
    let system: Arc<dyn System> = desk.clone();
    let timers = Arc::new(Timers::new(system.clone()));
    let instant = Instant::new(guard.clone(), system, timers);
    Rig {
        desk,
        screen,
        guard,
        instant,
        _dir: dir,
        root,
        drawer,
    }
}

impl Rig {
    /// A file in a work folder, selected in the pretend Explorer.
    fn select(&self, name: &str) -> PathBuf {
        let folder = self.root.join("work");
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join(name);
        fs::write(&file, "kept").unwrap();
        *self.drawer.selected.lock().unwrap() = Ok(vec![file.clone()]);
        file
    }

    fn run(&self, words: &str) -> Result<String, Trouble> {
        let order = self.instant.understand(words).expect(words);
        let ticket = self.guard.begin(Source::User).unwrap();
        let done = self.instant.run(ticket, order);
        if done.is_ok() {
            self.guard.finish(ticket);
        }
        done
    }

    fn inputs(&self) -> Vec<Input> {
        self.desk.world().inputs()
    }
}

fn confirm(number: u64) -> Happens {
    Happens::Click(Whose::User, Press::Confirm(number))
}

#[test]
fn a_risky_key_asks_first() {
    let rig = setup();
    rig.desk.later(ms(1000), confirm(1));
    assert!(rig.run("press delete").is_ok());
    assert_eq!(rig.screen.asked.lock().unwrap().len(), 1);
    let deletes = rig
        .inputs()
        .iter()
        .filter(|input| **input == Input::KeyDown(Key::Delete))
        .count();
    assert_eq!(deletes, 1);

    // Without a yes, nothing is pressed.
    let rig = setup();
    assert_eq!(rig.run("press delete"), Err(Trouble::Ended));
    assert!(rig.inputs().is_empty());
}

#[test]
fn keys_go_to_the_users_window_not_ours() {
    let rig = setup();
    {
        let mut world = rig.desk.world();
        world.ours = vec!["1".into()];
        world.open = vec![OpenWindow {
            id: "7".into(),
            title: "Notes".into(),
            app: "notepad".into(),
            minimized: false,
            front: true,
            elsewhere: false,
        }];
    }
    rig.run("save").unwrap();
    let acts = rig.desk.world().window_acts.clone();
    assert_eq!(acts.first(), Some(&(WindowAction::Show, "7".into())));
    assert!(!rig.inputs().is_empty());

    // With no window of the user's behind ours, nothing is pressed.
    let rig = setup();
    {
        let mut world = rig.desk.world();
        world.ours = vec!["1".into()];
        world.open.clear();
    }
    assert!(matches!(rig.run("save"), Err(Trouble::Refused(_))));
    assert!(rig.inputs().is_empty());
}

#[test]
fn a_delete_needs_a_real_confirm_and_can_be_undone() {
    let rig = setup();
    let file = rig.select("report.txt");
    rig.desk.later(ms(1000), confirm(1));
    let said = rig.run("delete these").unwrap();
    assert!(!file.exists(), "{said}");
    let question = rig.screen.asked.lock().unwrap()[0].1.clone();
    assert!(question.contains("Recycle Bin") && question.contains("report.txt"));
    assert!(
        rig.root
            .join("$bin")
            .join("work")
            .join("report.txt")
            .exists()
    );

    rig.run("undo").unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "kept");
    assert!(rig.instant.understand("undo").is_none() || rig.run("undo").is_err());
}

#[test]
fn up_to_20_files_on_a_drive_with_a_recycle_bin_go_there_with_no_question() {
    let rig = setup();
    rig.desk.world().bin_here = true;
    let file = rig.select("report.txt");
    // A question would be refused here, so what is done asked nothing.
    *rig.screen.no_button.lock().unwrap() = true;
    let said = rig.run("delete these").unwrap();
    assert!(!file.exists() && said.contains("undo"), "{said}");
    assert!(rig.screen.asked.lock().unwrap().is_empty());
    rig.run("undo").unwrap();
    assert!(file.exists());

    // More than 20 still asks.
    let folder = rig.root.join("work");
    let many: Vec<PathBuf> = (0..21)
        .map(|n| {
            let file = folder.join(format!("{n}.txt"));
            fs::write(&file, "kept").unwrap();
            file
        })
        .collect();
    *rig.drawer.selected.lock().unwrap() = Ok(many.clone());
    assert!(rig.run("delete these").is_err());
    assert!(many.iter().all(|file| file.exists()));

    // On a USB or network drive it still asks.
    rig.desk.world().bin_here = false;
    let file = rig.select("report.txt");
    assert!(rig.run("delete these").is_err());
    assert!(file.exists());
}

#[test]
fn nothing_but_a_real_confirm_deletes() {
    let nobody: [fn(&Pretend); 4] = [
        |_| {},
        |desk| desk.later(ms(1000), Happens::Click(Whose::Program, Press::Confirm(1))),
        |desk| desk.later(ms(1000), Happens::Click(Whose::User, Press::Cancel(1))),
        |desk| desk.later(ms(1000), user(Hand::EscDown)),
    ];
    for (index, happens) in nobody.into_iter().enumerate() {
        let rig = setup();
        let file = rig.select("report.txt");
        happens(&rig.desk);
        assert!(rig.run("delete these").is_err(), "case {index}");
        assert!(file.exists(), "case {index}");
        assert!(!rig.root.join("$bin").exists(), "case {index}");
    }
}

#[test]
fn files_that_changed_while_asking_are_left_alone() {
    let rig = setup();
    let file = rig.select("report.txt");
    let changed = file.clone();
    rig.desk.later(
        ms(500),
        change(move |_| fs::write(&changed, "a longer text now").unwrap()),
    );
    rig.desk.later(ms(1000), confirm(1));
    assert!(matches!(rig.run("delete these"), Err(Trouble::Refused(_))));
    assert!(file.exists());
}

#[test]
fn a_harmless_file_action_needs_no_question() {
    let rig = setup();
    let file = rig.select("notes.txt");
    rig.run("copy this to my documents").unwrap();
    assert!(rig.screen.asked.lock().unwrap().is_empty());
    assert!(file.exists());
    assert!(rig.root.join("Documents").join("notes.txt").exists());
}

#[test]
fn a_timer_is_set_without_touching_anything() {
    let rig = setup();
    let said = rig.run("set a timer for 5 minutes").unwrap();
    assert!(said.contains('5'), "{said}");
    assert!(rig.inputs().is_empty());
}

/// The whole way, as a typed request goes.
fn worker(rig: &Rig, instant: Instant, request: &str) -> Arc<Story> {
    worker_with(rig, instant, &[request], false).0
}

/// The same for several requests, with the history kept in the rig's folder.
fn worker_with(
    rig: &Rig,
    instant: Instant,
    requests: &[&str],
    answer_only: bool,
) -> (Arc<Story>, Arc<History>) {
    worker_showing(rig, instant, requests, answer_only, Arc::default(), false)
}

fn worker_showing(
    rig: &Rig,
    instant: Instant,
    requests: &[&str],
    answer_only: bool,
    showing: Arc<crate::brain::Showing>,
    brains: bool,
) -> (Arc<Story>, Arc<History>) {
    worker_undoing(rig, instant, requests, answer_only, showing, brains, None)
}

/// The same, after the user clicked Undo on the task `wanted` in History.
fn worker_undoing(
    rig: &Rig,
    instant: Instant,
    requests: &[&str],
    answer_only: bool,
    showing: Arc<crate::brain::Showing>,
    brains: bool,
    wanted: Option<&str>,
) -> (Arc<Story>, Arc<History>) {
    let story = Arc::new(Story::default());
    let history = Arc::new(History::new(&*rig.desk));
    if let Some(id) = wanted {
        history.want_undo(id);
    }
    let worker = Worker {
        guard: rig.guard.clone(),
        service: Service::new(rig.guard.clone(), rig.screen.clone()),
        system: rig.desk.clone(),
        instant: Some(Arc::new(instant)),
        brains,
        story: story.clone(),
        history: history.clone(),
        answer_only: Arc::new(AtomicBool::new(answer_only)),
        showing,
        routines: Arc::new(crate::routines::Routines::new(&*rig.desk)),
        skills: Arc::new(crate::skills::Skills::new(&*rig.desk)),
        memory: Arc::new(crate::memory::Memory::new(&*rig.desk)),
        life: crate::life::Life::for_test(),
        controls: Default::default(),
        jobs: None,
        watching: Default::default(),
        small: Default::default(),
    };
    // One at a time, as the user would: queued ones count only the newest.
    for request in requests {
        let (ask, asked) = channel();
        ask.send((*request).to_owned()).unwrap();
        drop(ask);
        worker.run(&asked);
    }
    (story, history)
}

#[test]
fn without_the_abilities_it_only_says_so() {
    let rig = setup();
    rig.desk.world().abilities = Abilities::NONE;
    let system: Arc<dyn System> = rig.desk.clone();
    let instant = Instant::new(
        rig.guard.clone(),
        system.clone(),
        Arc::new(Timers::new(system)),
    );
    worker(&rig, instant, "press enter");
    assert!(rig.inputs().is_empty());
    assert_eq!(rig.screen.said.lock().unwrap().as_slice(), [NOT_ALLOWED]);
    assert_eq!(rig.guard.state(), State::Ready);

    // Words alone still work.
    let system: Arc<dyn System> = rig.desk.clone();
    let instant = Instant::new(
        rig.guard.clone(),
        system.clone(),
        Arc::new(Timers::new(system)),
    );
    worker(&rig, instant, "set a timer for 2 minutes");
    assert_eq!(rig.screen.said.lock().unwrap().len(), 2);
}

#[test]
fn what_is_not_a_command_goes_nowhere_without_a_brain() {
    let rig = setup();
    let system: Arc<dyn System> = rig.desk.clone();
    let instant = Instant::new(
        rig.guard.clone(),
        system.clone(),
        Arc::new(Timers::new(system)),
    );
    let story = worker(&rig, instant, "write me a poem about rain");
    assert!(rig.inputs().is_empty());
    assert_eq!(rig.screen.problems.lock().unwrap().len(), 1);
    assert_eq!(story.since(0).len(), 1, "only the request");
}

fn video(name: &str, address: &str, y: i32) -> crate::system::Thing {
    crate::system::Thing {
        kind: "link",
        name: name.into(),
        address: Some(address.into()),
        keys: None,
        area: crate::screen::Rect {
            x: 200,
            y,
            width: 300,
            height: 40,
        },
    }
}

fn plain_instant(rig: &Rig) -> Instant {
    let system: Arc<dyn System> = rig.desk.clone();
    Instant::new(
        rig.guard.clone(),
        system.clone(),
        Arc::new(Timers::new(system)),
    )
}

#[test]
fn one_clear_name_on_the_screen_is_clicked_with_no_brain() {
    let rig = setup();
    rig.desk.reacts();
    rig.desk.world().things = vec![
        video(
            "Funny Cats Compilation 2024",
            "https://youtube.com/watch?v=1",
            200,
        ),
        video("Dogs being dogs", "https://youtube.com/watch?v=2", 300),
    ];
    let story = worker(
        &rig,
        plain_instant(&rig),
        "Open the funny cat compilation video.",
    );
    let clicks = rig
        .inputs()
        .iter()
        .filter(|input| matches!(input, Input::ButtonDown(_)))
        .count();
    assert_eq!(clicks, 1);
    // It clicked the middle of the first video: x 350, y 220.
    assert!(
        rig.inputs().contains(&Input::MoveTo(350, 220)),
        "{:?}",
        rig.inputs()
    );
    let said = rig.screen.said.lock().unwrap().clone();
    assert!(
        said.iter().any(|s| s.starts_with("Opened \"Funny Cats")),
        "{said:?}"
    );
    assert_eq!(story.since(0).len(), 2);
    assert!(rig.screen.problems.lock().unwrap().is_empty());
}

#[test]
fn an_unclear_name_is_left_to_the_brain() {
    let rig = setup();
    rig.desk.world().things = vec![
        video(
            "Funny Cats Compilation",
            "https://youtube.com/watch?v=1",
            200,
        ),
        video("Funny Cats Fails", "https://youtube.com/watch?v=3", 300),
    ];
    worker(&rig, plain_instant(&rig), "open funny cats");
    assert!(rig.inputs().is_empty());
    // With no brain in this test, it says it does not know the command.
    assert_eq!(rig.screen.problems.lock().unwrap().len(), 1);
    assert_eq!(rig.guard.state(), State::Ready);
}

#[test]
fn a_risky_name_still_asks_first_with_no_brain() {
    let rig = setup();
    let mut button = video("Delete account", "", 200);
    button.kind = "button";
    button.address = None;
    rig.desk.world().things = vec![button];
    worker(&rig, plain_instant(&rig), "click delete account");
    let asked = rig.screen.asked.lock().unwrap().clone();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(asked[0].1.contains("Delete account"), "{asked:?}");
    // Without a yes, nothing is clicked.
    assert!(
        !rig.inputs()
            .iter()
            .any(|input| matches!(input, Input::ButtonDown(_)))
    );
}

fn listed(name: &str) -> crate::system::Thing {
    crate::system::Thing {
        kind: "button",
        name: name.into(),
        address: None,
        keys: None,
        area: crate::screen::Rect {
            x: 300,
            y: 200,
            width: 100,
            height: 30,
        },
    }
}

#[test]
fn saved_steps_are_done_again_with_no_brain() {
    use crate::routines::Routines;
    let rig = setup();
    rig.desk.reacts();
    rig.desk.world().things = vec![listed("Export")];
    let steps = vec![
        serde_json::json!({"action": "keys", "keys": "Ctrl+Shift+E"}),
        serde_json::json!({"action": "click", "name": "Export"}),
    ];
    assert!(Routines::new(&*rig.desk).keep("notepad", "export the picture for the web", steps));
    let story = worker(&rig, rig_instant(&rig), "Export the picture for the web.");
    let pressed: Vec<Input> = rig.inputs();
    assert!(
        pressed.contains(&Input::KeyDown(Key::Char('e'))),
        "{pressed:?}"
    );
    assert!(pressed.contains(&Input::MoveTo(350, 215)), "{pressed:?}");
    let said = rig.screen.said.lock().unwrap().clone();
    assert!(said.iter().any(|s| s.contains("with no brain")), "{said:?}");
    assert!(
        story
            .since(0)
            .iter()
            .any(|line| line.text.contains("with no brain"))
    );
    assert_eq!(rig.guard.state(), State::Ready);
}

#[test]
fn nothing_is_called_done_when_nothing_changed() {
    let rig = setup();
    rig.desk.world().things = vec![video("Funny Cats", "https://youtube.com/watch?v=1", 200)];
    worker(&rig, plain_instant(&rig), "open funny cats");
    let said = rig.screen.said.lock().unwrap().clone();
    assert!(
        said.iter().any(|s| s.contains("but nothing changed")),
        "{said:?}"
    );
    assert!(!said.iter().any(|s| s.starts_with("Opened")), "{said:?}");
    // Saved steps that end in nothing go to the brain.
    let rig = setup();
    rig.desk.world().things = vec![listed("Export")];
    let steps = vec![serde_json::json!({"action": "click", "name": "Export"})];
    let kept = crate::routines::Routines::new(&*rig.desk);
    assert!(kept.keep("notepad", "export the picture for the web", steps));
    worker(&rig, rig_instant(&rig), "export the picture for the web");
    let said = rig.screen.said.lock().unwrap().clone();
    assert!(!said.iter().any(|s| s.contains("Done")), "{said:?}");
}

#[test]
fn a_harder_repeat_uses_saved_steps_with_no_brain_through_every_check() {
    use crate::routines::Routines;
    let rig = setup();
    rig.desk.world().things = vec![listed("Export")];
    let steps = vec![serde_json::json!({"action": "click", "name": "Export"})];
    assert!(Routines::new(&*rig.desk).keep("notepad", "click export", steps));
    let service = Service::new(rig.guard.clone(), rig.screen.clone());
    let instant = rig_instant(&rig).with_player(crate::brain::player(rig.guard.clone(), service));
    let story = worker(&rig, instant, "click export every 3 seconds 3 times");
    let clicks = rig
        .inputs()
        .iter()
        .filter(|input| matches!(input, Input::ButtonDown(_)))
        .count();
    assert_eq!(clicks, 3, "the same click three times is no circle");
    let said = rig.screen.said.lock().unwrap().clone();
    assert!(
        said.iter().any(|s| s == "Done: click export, 3 times."),
        "{said:?}"
    );
    assert!(
        story
            .since(0)
            .iter()
            .any(|line| line.text.contains("worked before"))
    );
}

#[test]
fn a_harder_repeat_with_no_brain_and_nothing_saved_repeats_nothing() {
    let rig = setup();
    worker(&rig, rig_instant(&rig), "click next every 5 seconds");
    assert!(rig.inputs().is_empty());
    assert!(
        rig.screen
            .problems
            .lock()
            .unwrap()
            .iter()
            .any(|p| p.contains("asks no brain"))
    );
}

#[test]
fn saved_steps_that_do_not_work_any_more_are_dropped_and_go_to_the_brain() {
    use crate::routines::Routines;
    let rig = setup();
    let steps = vec![
        serde_json::json!({"action": "keys", "keys": "Ctrl+Shift+E"}),
        serde_json::json!({"action": "click", "name": "Export"}),
    ];
    assert!(Routines::new(&*rig.desk).keep("notepad", "export the picture for the web", steps));
    // The app changed: no "Export" any more.
    worker(&rig, rig_instant(&rig), "export the picture for the web");
    assert!(
        !rig.inputs()
            .iter()
            .any(|input| matches!(input, Input::ButtonDown(_)))
    );
    // This test asks no brain, so it says so.
    assert!(
        rig.screen
            .problems
            .lock()
            .unwrap()
            .iter()
            .any(|p| p.contains("asks no brain"))
    );
    // Once may be bad luck. After the second time they are forgotten.
    let there = || Routines::new(&*rig.desk).find("notepad", "export the picture for the web");
    assert_eq!(there().map(|one| one.failed), Some(1));
    worker(&rig, rig_instant(&rig), "export the picture for the web");
    assert!(there().is_none());
    // And "forget saved steps" says how many there were.
    assert!(Routines::new(&*rig.desk).keep(
        "notepad",
        "a",
        vec![serde_json::json!({"action": "keys", "keys": "Ctrl+S"})]
    ));
    worker(&rig, rig_instant(&rig), "forget the saved steps");
    let said = rig.screen.said.lock().unwrap().clone();
    assert!(said.iter().any(|s| s.contains("of 1 request")), "{said:?}");
    assert!(Routines::new(&*rig.desk).find("notepad", "a").is_none());
}

/// Learned steps, done by a pretend player that counts its rounds and fails
/// from round `fails_at` on.
fn run_learned(
    rig: &Rig,
    first_done: bool,
    times: u32,
    fails_at: u32,
) -> (Result<String, Trouble>, u32) {
    let played = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let player: Player = {
        let played = played.clone();
        Arc::new(move |_, steps| {
            assert_eq!(steps.len(), 2);
            let round = played.fetch_add(1, Ordering::Relaxed) + 1;
            if round >= fails_at {
                return Err(Trouble::Refused(
                    "The steps did not work this time (no button named Next).".into(),
                ));
            }
            Ok(())
        })
    };
    let instant = rig_instant(rig).with_player(player);
    let harder = repeat::harder("click next and like it every 2 seconds")
        .unwrap()
        .unwrap();
    let mut repeat = harder.with(
        vec![
            serde_json::json!({"action": "click", "name": "Next"}),
            serde_json::json!({"action": "click", "name": "Like"}),
        ],
        first_done,
    );
    repeat.times = times;
    let ticket = rig.guard.begin(Source::User).unwrap();
    let done = instant.run(ticket, Order::Command(Command::Repeat(repeat)));
    if done.is_ok() {
        rig.guard.finish(ticket);
    }
    (done, played.load(Ordering::Relaxed))
}

#[test]
fn learned_steps_are_repeated_with_no_model_after_the_brains_round() {
    let rig = setup();
    let start = rig.desk.world().clock;
    let (done, played) = run_learned(&rig, true, 4, u32::MAX);
    assert_eq!(done.unwrap(), "Done: click next and like it, 4 times.");
    // The brain did the first round: three more, each after a rest.
    assert_eq!(played, 3);
    assert!(rig.desk.world().clock - start >= ms(6000));

    let rig = setup();
    let (done, played) = run_learned(&rig, false, 3, u32::MAX);
    assert_eq!(done.unwrap(), "Done: click next and like it, 3 times.");
    assert_eq!(played, 3);
}

#[test]
fn new_steps_that_never_worked_end_the_repeat_and_say_so() {
    // The brain just did them, and the first replay fails: asking it again
    // would go round in circles.
    let rig = setup();
    let (done, played) = run_learned(&rig, true, 10, 1);
    assert_eq!(
        done,
        Err(Trouble::Refused(
            "The steps did not work this time (no button named Next). So I stopped after 1 \
             time."
                .into()
        ))
    );
    assert_eq!(played, 1);
}

#[test]
fn steps_that_stop_working_wait_for_the_brain_to_look_again() {
    let rig = setup();
    // Round 3 and later fail, until new steps come.
    let played = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let player: Player = {
        let played = played.clone();
        Arc::new(move |_, steps| {
            let round = played.fetch_add(1, Ordering::Relaxed) + 1;
            if steps[0]["name"] == "Next" && round >= 3 {
                return Err(Trouble::Refused(
                    "The steps did not work this time (gone).".into(),
                ));
            }
            Ok(())
        })
    };
    let instant = rig_instant(&rig).with_player(player);
    let mut repeat = repeat::harder("click next every 2 seconds")
        .unwrap()
        .unwrap()
        .with(
            vec![serde_json::json!({"action": "click", "name": "Next"})],
            false,
        );
    repeat.times = 6;
    let ticket = rig.guard.begin(Source::User).unwrap();
    let done = instant
        .run(ticket, Order::Command(Command::Repeat(repeat)))
        .unwrap();
    rig.guard.finish(ticket);
    assert!(done.contains("asking the brain to look again"), "{done}");
    assert_eq!(
        instant.failed_why().as_deref(),
        Some("The steps did not work this time (gone).")
    );
    // The brain did it once more (round 3), and its steps go on.
    let ticket = rig.guard.begin(Source::User).unwrap();
    let steps = vec![serde_json::json!({"action": "click", "name": "Next video"})];
    let done = instant.resume_with(ticket, steps).unwrap();
    rig.guard.finish(ticket);
    assert_eq!(done, "Done: click next, 6 times.");
    assert_eq!(instant.failed_why(), None);
    // 2 good rounds, 1 failed, then 3 with the new steps.
    assert_eq!(played.load(Ordering::Relaxed), 6);
}

#[test]
fn the_brain_looks_again_at_most_three_times() {
    let rig = setup();
    let player: Player = Arc::new(|_, steps| {
        // Each set of steps works once, then stops working.
        static USED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
        let name = steps[0]["name"].as_str().unwrap().to_string();
        let mut used = USED.lock().unwrap();
        if used.contains(&name) {
            return Err(Trouble::Refused("Gone.".into()));
        }
        used.push(name);
        Ok(())
    });
    let instant = rig_instant(&rig).with_player(player);
    let repeat = repeat::harder("click more every 2 seconds")
        .unwrap()
        .unwrap()
        .with(
            vec![serde_json::json!({"action": "click", "name": "more 0"})],
            false,
        );
    let ticket = rig.guard.begin(Source::User).unwrap();
    assert!(
        instant
            .run(ticket, Order::Command(Command::Repeat(repeat)))
            .is_ok()
    );
    rig.guard.finish(ticket);
    let mut asked = 0;
    while instant.failed_why().is_some() {
        asked += 1;
        let ticket = rig.guard.begin(Source::User).unwrap();
        let steps = vec![serde_json::json!({"action": "click", "name": format!("more {asked}")})];
        let done = instant.resume_with(ticket, steps);
        if done.is_ok() {
            rig.guard.finish(ticket);
        }
    }
    assert_eq!(asked, 3);
}

#[test]
fn learned_steps_are_not_repeated_without_a_player() {
    let rig = setup();
    let repeat = repeat::harder("click next every 5 seconds")
        .unwrap()
        .unwrap()
        .with(
            vec![serde_json::json!({"action": "keys", "keys": "j"})],
            false,
        );
    let ticket = rig.guard.begin(Source::User).unwrap();
    assert!(matches!(
        rig.instant
            .run(ticket, Order::Command(Command::Repeat(repeat))),
        Err(Trouble::Refused(_))
    ));
    assert!(rig.inputs().is_empty());
}

fn rig_instant(rig: &Rig) -> Instant {
    let system: Arc<dyn System> = rig.desk.clone();
    Instant::new(
        rig.guard.clone(),
        system.clone(),
        Arc::new(Timers::new(system)),
    )
}

#[test]
fn answer_only_never_acts_and_every_task_goes_in_the_history() {
    let rig = setup();
    let (_, history) = worker_with(&rig, plain_instant(&rig), &["press enter"], true);
    assert!(rig.inputs().is_empty(), "answer only never acts");
    assert_eq!(
        rig.screen.said.lock().unwrap().as_slice(),
        [crate::brain::ANSWER_ONLY]
    );
    let (_, history_again) = worker_with(
        &rig,
        plain_instant(&rig),
        &["press enter", "set a timer for 2 minutes"],
        false,
    );
    assert!(!rig.inputs().is_empty(), "without it, it acts");
    // Kept in the folder, so all three are there.
    let all = history_again.all();
    assert_eq!(all.len(), 3);
    assert_eq!(all[2].request, "press enter");
    assert_eq!(all[2].answer, crate::brain::ANSWER_ONLY);
    assert_eq!(all[0].brain, "instant");
    assert_eq!(all[0].how, "finished");
    drop(history);
}

#[test]
fn show_only_once_changes_nothing_and_then_lets_go() {
    let rig = setup();
    let showing = Arc::new(crate::brain::Showing::default());
    showing.once.store(true, Ordering::Relaxed);
    worker_showing(
        &rig,
        plain_instant(&rig),
        &["press enter"],
        false,
        showing.clone(),
        false,
    );
    assert!(rig.inputs().is_empty(), "show only never acts");
    assert_eq!(
        rig.screen.said.lock().unwrap().as_slice(),
        [crate::brain::SHOW_ONLY]
    );
    assert!(!showing.once.load(Ordering::Relaxed), "only once");
    worker_showing(
        &rig,
        plain_instant(&rig),
        &["press enter"],
        false,
        showing,
        false,
    );
    assert!(!rig.inputs().is_empty(), "the next request acts again");
}

#[test]
fn guide_without_a_brain_does_nothing_and_says_so() {
    let rig = setup();
    let showing = Arc::new(crate::brain::Showing::default());
    showing.choose(&AtomicBool::new(false), "guide");
    worker_showing(
        &rig,
        plain_instant(&rig),
        &["press enter"],
        false,
        showing.clone(),
        true,
    );
    assert!(rig.inputs().is_empty(), "guide never acts");
    assert_eq!(
        rig.screen.said.lock().unwrap().as_slice(),
        [crate::brain::GUIDE_ONLY]
    );
    // Words alone still work in guide.
    worker_showing(
        &rig,
        plain_instant(&rig),
        &["set a timer for 2 minutes"],
        false,
        showing,
        true,
    );
    assert_eq!(rig.screen.said.lock().unwrap().len(), 2);
}

#[test]
fn private_mode_keeps_every_cloud_brain_out() {
    let rig = setup();
    crate::settings::set(
        &*rig.desk,
        &[
            ("private", Some("on".into())),
            ("brain", Some("claude".into())),
        ],
    )
    .unwrap();
    for (choice, problem) in crate::brain::choices(&*rig.desk) {
        if choice.cloud() {
            assert!(problem.is_some(), "{choice:?}");
        }
    }
    worker_showing(
        &rig,
        plain_instant(&rig),
        &["write me a poem about rain"],
        false,
        Arc::default(),
        true,
    );
    assert_eq!(
        rig.screen.problems.lock().unwrap().as_slice(),
        [crate::settings::PRIVATE]
    );
}

#[test]
fn forget_everything_deletes_the_history_and_forget_that_does_not() {
    let rig = setup();
    let (_, history) = worker_with(
        &rig,
        plain_instant(&rig),
        &["set a timer for 2 minutes", "forget that"],
        false,
    );
    assert_eq!(history.count(), 1);
    let (_, history) = worker_with(&rig, plain_instant(&rig), &["forget everything"], false);
    assert_eq!(history.count(), 0);
    assert_eq!(History::new(&*rig.desk).count(), 0);
}

fn undo_from_history(rig: &Rig, id: &str) -> Arc<History> {
    let undoing = [crate::history::UNDO_MARK];
    worker_undoing(
        rig,
        plain_instant(rig),
        &undoing,
        false,
        Arc::default(),
        false,
        Some(id),
    )
    .1
}

#[test]
fn a_move_is_undone_from_the_history_even_after_a_restart() {
    let rig = setup();
    let file = rig.select("notes.txt");
    let (_, history) = worker_with(
        &rig,
        plain_instant(&rig),
        &["move this to my documents"],
        false,
    );
    let moved = rig.root.join("Documents").join("notes.txt");
    assert!(moved.exists() && !file.exists());
    let task = history.all()[0].clone();
    assert!(task.can_undo(), "{task:?}");
    // A new Instant each time: the spoken "undo" is gone, as after a restart.
    let history = undo_from_history(&rig, &task.id);
    assert!(file.exists() && !moved.exists());
    let all = history.all();
    assert_eq!(all[0].request, "Undo: move this to my documents");
    assert!(all[1].undone && !all[1].can_undo());
    // Undoing the undo moves it again.
    assert!(all[0].can_undo());
    undo_from_history(&rig, &all[0].id);
    assert!(moved.exists() && !file.exists());
    // A task that was undone cannot be undone again.
    undo_from_history(&rig, &all[1].id);
    assert!(moved.exists());
    assert!(
        rig.screen
            .problems
            .lock()
            .unwrap()
            .iter()
            .any(|problem| problem.contains("nothing left")),
    );
}

#[test]
fn what_was_made_and_changed_since_is_left_alone() {
    let rig = setup();
    rig.select("notes.txt");
    let (_, history) = worker_with(
        &rig,
        plain_instant(&rig),
        &["copy this to my documents"],
        false,
    );
    let copy = rig.root.join("Documents").join("notes.txt");
    fs::write(&copy, "changed by the user").unwrap();
    let id = history.all()[0].id.clone();
    let history = undo_from_history(&rig, &id);
    assert_eq!(fs::read_to_string(&copy).unwrap(), "changed by the user");
    assert!(rig.screen.asked.lock().unwrap().is_empty());
    assert!(!rig.root.join("$bin").exists());
    assert!(!history.find(&id).unwrap().undone);
}

#[test]
fn a_delete_is_undone_from_the_history_and_undoing_that_asks() {
    let rig = setup();
    let file = rig.select("report.txt");
    rig.desk.later(ms(1000), confirm(1));
    let (_, history) = worker_with(&rig, plain_instant(&rig), &["delete these"], false);
    assert!(!file.exists());
    let history = undo_from_history(&rig, &history.all()[0].id);
    assert_eq!(fs::read_to_string(&file).unwrap(), "kept");
    assert_eq!(rig.screen.asked.lock().unwrap().len(), 1);
    // Taking that back recycles, so it asks; with no yes, nothing happens.
    undo_from_history(&rig, &history.all()[0].id);
    assert_eq!(rig.screen.asked.lock().unwrap().len(), 2);
    assert!(file.exists());
}

#[test]
fn undo_from_the_history_needs_leave_to_act_and_a_click() {
    let rig = setup();
    let file = rig.select("notes.txt");
    let (_, history) = worker_with(
        &rig,
        plain_instant(&rig),
        &["move this to my documents"],
        false,
    );
    let id = history.all()[0].id.clone();
    let undoing = [crate::history::UNDO_MARK];
    let (_, history) = worker_undoing(
        &rig,
        plain_instant(&rig),
        &undoing,
        true,
        Arc::default(),
        false,
        Some(&id),
    );
    assert!(!file.exists(), "answer only changes nothing");
    assert!(history.find(&id).unwrap().can_undo());
    // The mark alone, with no click on Undo, does nothing.
    let (_, history) = worker_with(&rig, plain_instant(&rig), &undoing, false);
    assert!(!file.exists());
    assert!(history.find(&id).unwrap().can_undo());
}

#[test]
fn memory_is_kept_by_words_and_forget_everything_clears_it() {
    let rig = setup();
    let (_, history) = worker_with(
        &rig,
        plain_instant(&rig),
        &[
            "remember that my work folder is D:\\Work",
            "remember my password is hunter2",
            "what do you remember",
        ],
        false,
    );
    let memory = crate::memory::Memory::new(&*rig.desk);
    assert_eq!(memory.all(), ["My work folder is D:\\Work"]);
    let all = history.all();
    assert!(all[0].answer.contains("My work folder"), "{:?}", all[0]);
    assert!(all.iter().all(|task| !task.request.contains("hunter2")));
    let times = fs::read_to_string(rig.root.join("data").join("task-times.csv")).unwrap();
    assert!(
        !times.contains("hunter2") && times.contains("memory"),
        "{times}"
    );
    // How designs should look goes into the taste of the design skills.
    worker_with(
        &rig,
        plain_instant(&rig),
        &["Remember that my brand colour is #1E66F5."],
        false,
    );
    assert_eq!(memory.all().len(), 1);
    let taste = || crate::skills::Skills::new(&*rig.desk).taste();
    assert_eq!(taste(), "- My brand colour is #1E66F5");
    worker_with(&rig, plain_instant(&rig), &["forget my brand color"], false);
    assert_eq!(taste(), "");
    // "Forget" with no fact that matches is a request like any other.
    worker_with(&rig, plain_instant(&rig), &["forget that video"], false);
    assert_eq!(memory.all().len(), 1);
    worker_with(&rig, plain_instant(&rig), &["forget my work folder"], false);
    assert!(memory.all().is_empty());
    worker_with(
        &rig,
        plain_instant(&rig),
        &["remember I like dark mode", "forget everything"],
        false,
    );
    assert!(memory.all().is_empty());
}

#[test]
fn background_never_uses_the_real_keyboard() {
    let rig = setup();
    let showing = Arc::new(crate::brain::Showing::default());
    // For one task, by its first words.
    let run = |request: &str, way: &str| {
        showing.choose(&AtomicBool::new(false), way);
        rig.screen.said.lock().unwrap().clear();
        worker_showing(
            &rig,
            plain_instant(&rig),
            &[request],
            false,
            showing.clone(),
            true,
        );
        rig.screen.said.lock().unwrap().clone()
    };
    let only = [crate::brain::BACKGROUND_ONLY];
    assert_eq!(run("in the background, press enter", "do"), only);
    assert_eq!(run("press enter", "background"), only);
    // Show and guide never turn into Background by words.
    for way in ["show", "guide"] {
        rig.screen.problems.lock().unwrap().clear();
        assert!(run("In the background, press enter", way).is_empty());
        assert_eq!(rig.screen.problems.lock().unwrap().len(), 1, "{way}");
    }
    assert!(rig.inputs().is_empty(), "the real keyboard is never used");
    // Words alone still work, and the next request in Do it acts again.
    assert!(run("set a timer for 2 minutes", "background")[0].contains('2'));
    run("press enter", "do");
    assert!(!rig.inputs().is_empty());
}

fn downs(rig: &Rig) -> usize {
    rig.inputs()
        .iter()
        .filter(|input| **input == Input::KeyDown(Key::Down))
        .count()
}

#[test]
fn a_repeat_runs_with_no_model_and_ends_at_its_limit() {
    let rig = setup();
    let done = rig.run("press down every 2 seconds 5 times").unwrap();
    assert_eq!(done, "Done: press down, 5 times.");
    // The same key five times is no circle: the user asked for it.
    assert_eq!(downs(&rig), 5);

    let rig = setup();
    let start = rig.desk.world().clock;
    let done = rig
        .run("scroll down every 10 seconds for 30 seconds")
        .unwrap();
    assert!(done.starts_with("Done: scroll down"), "{done}");
    assert!(rig.desk.world().clock - start <= ms(42_000));
}

#[test]
fn a_repeat_stops_when_another_app_comes_to_the_front() {
    let rig = setup();
    rig.desk.later(
        ms(3000),
        change(|world| world.front = Some(crate::pretend::front("2", "chrome"))),
    );
    let done = rig.run("press down every 2 seconds");
    assert_eq!(
        done,
        Err(Trouble::Refused(
            "notepad is not in front any more, so I stopped after 2 times.".into()
        ))
    );
    assert_eq!(downs(&rig), 2);
}

#[test]
fn the_hand_pauses_a_repeat_and_continue_goes_on() {
    let rig = setup();
    rig.desk.later(ms(3000), user(Hand::Move { dx: 60, dy: 0 }));
    assert_eq!(
        rig.run("press down every 2 seconds 5 times"),
        Err(Trouble::Ended)
    );
    assert_eq!(rig.guard.state(), State::Paused);
    assert_eq!(downs(&rig), 2);
    assert_eq!(
        rig.instant.paused_note().unwrap(),
        "Paused after 2 times. Say or type \"continue\" to go on."
    );
    assert_eq!(rig.run("continue").unwrap(), "Done: press down, 5 times.");
    assert_eq!(downs(&rig), 5);
    // Nothing is left to go on with.
    assert!(rig.instant.understand("continue").is_none());
}

#[test]
fn esc_twice_forgets_a_paused_repeat() {
    let rig = setup();
    rig.desk.later(ms(3000), user(Hand::Move { dx: 60, dy: 0 }));
    assert!(rig.run("press down every 2 seconds").is_err());
    assert!(rig.instant.understand("continue").is_some());
    rig.guard.stop();
    assert!(rig.instant.understand("continue").is_none());
}

#[test]
fn a_repeat_that_could_send_or_delete_is_refused_before_anything_happens() {
    let rig = setup();
    let answer = rig.run("press enter every 5 seconds").unwrap();
    assert!(answer.contains("needs your click"), "{answer}");
    assert!(rig.inputs().is_empty());
}

#[test]
fn a_repeat_is_understood_as_people_say_it() {
    let rig = setup();
    for text in [
        "hey mikuda look at the reel and set timer for scroll every after 10s will be one scroll",
        "Hey Mikuda, scroll down every 10 seconds.",
        "scroll every 10s",
        "scroll the reels after every 10 sec",
        "keep scrolling each 10 seconds",
    ] {
        match rig.instant.understand(text) {
            Some(Order::Command(Command::Repeat(repeat))) => {
                assert_eq!(repeat.what, "scroll down", "{text}");
                assert_eq!(repeat.every.0, Duration::from_secs(10), "{text}");
                let reels = text.contains("reel") || text.contains("one scroll");
                let steps = if reels { 1 } else { words::SCROLL_STEPS };
                assert_eq!(repeat.step, repeat::Step::Scroll(-steps), "{text}");
            }
            _ => panic!("not a repeat: {text}"),
        }
    }
    // Something else in the same sentence goes to the brain, never half done.
    for text in [
        "delete this and scroll every 10 seconds",
        "send a message and scroll down every 10 seconds",
    ] {
        assert!(
            !matches!(
                rig.instant.understand(text),
                Some(Order::Command(Command::Repeat(_)))
            ),
            "{text}"
        );
    }
}

/// What Watch mode noted, newest last.
fn noted(rig: Rig, visits: Vec<crate::trail::Visit>) -> Rig {
    let trail = Arc::new(crate::trail::Trail::none());
    for visit in visits {
        trail.note(visit);
    }
    let Rig {
        desk,
        screen,
        guard,
        instant,
        _dir,
        root,
        drawer,
    } = rig;
    Rig {
        desk,
        screen,
        guard,
        instant: instant.with_trail(trail),
        _dir,
        root,
        drawer,
    }
}

fn seen(from: u64, what: crate::trail::What) -> crate::trail::Visit {
    crate::trail::Visit {
        from,
        until: from + 60,
        app: "notepad".into(),
        title: "plan.txt - Notepad".into(),
        what,
    }
}

#[test]
fn the_last_project_opens_again_with_the_usual_checks() {
    use crate::trail::What;
    let rig = setup();
    let plan = rig.select("plan.txt");
    let rig = noted(
        rig,
        vec![
            seen(100, What::Page("https://youtube.com/watch?v=cats".into())),
            seen(200, What::File(plan.clone())),
        ],
    );
    assert_eq!(
        rig.run("open my last project"),
        Ok("Opened plan.txt.".into())
    );
    assert_eq!(*rig.drawer.opened.lock().unwrap(), vec![plan.clone()]);
    assert!(
        rig.screen.asked.lock().unwrap().is_empty(),
        "a text file asks nothing"
    );

    assert!(rig.run("open the last video").is_ok());
    assert_eq!(
        rig.desk.world().opened,
        vec![Launch::Website("https://youtube.com/watch?v=cats".into())]
    );

    // A file that is gone is not opened.
    fs::remove_file(&plan).unwrap();
    assert!(matches!(
        rig.run("open my last project"),
        Err(Trouble::Refused(_))
    ));
    assert_eq!(rig.drawer.opened.lock().unwrap().len(), 1);
}

#[test]
fn a_program_from_the_trail_asks_first() {
    use crate::trail::What;
    let rig = setup();
    let program = rig.select("setup.exe");
    let rig = noted(rig, vec![seen(100, What::File(program))]);
    assert_eq!(rig.run("open my last project"), Err(Trouble::Ended));
    assert_eq!(rig.screen.asked.lock().unwrap().len(), 1);
    assert!(rig.drawer.opened.lock().unwrap().is_empty());
}

#[test]
fn with_nothing_noted_it_says_why() {
    let rig = noted(setup(), Vec::new());
    let said = rig.run("where was i").unwrap();
    assert!(said.contains("Watch mode is off"), "{said}");
    // Without Watch mode at all, it is not an instant command.
    assert!(setup().instant.understand("open my last project").is_none());
}

#[test]
fn a_file_is_found_by_its_name_and_shown_in_its_folder() {
    let rig = setup();
    let cv = rig.select("cv.pdf");
    rig.select("cv old.docx");
    rig.desk.world().search_folders = vec![rig.root.join("work")];
    let finder = Arc::new(crate::finder::Finder::default());
    let Rig {
        desk,
        screen,
        guard,
        instant,
        _dir,
        root,
        drawer,
    } = rig;
    let rig = Rig {
        desk,
        screen,
        guard,
        instant: instant.with_finder(finder.clone()),
        _dir,
        root,
        drawer,
    };
    let said = rig.run("find my cv").unwrap();
    assert!(said.contains("still making the list"), "{said}");
    assert!(rig.drawer.opened.lock().unwrap().is_empty());

    finder.refresh(&*rig.desk, &|| false);
    let said = rig.run("find my cv").unwrap();
    assert!(said.starts_with("Found cv.pdf in work."), "{said}");
    assert!(said.contains("Also: cv old.docx (work)"), "{said}");
    // Shown, not opened, and nothing asked.
    assert_eq!(*rig.drawer.opened.lock().unwrap(), vec![cv]);
    assert!(rig.screen.asked.lock().unwrap().is_empty());

    let said = rig.run("where is my tax return").unwrap();
    assert!(said.contains("found nothing"), "{said}");
    // A web search stays a web search.
    assert!(matches!(
        rig.instant.understand("search for cats"),
        Some(Order::Command(Command::Open { .. }))
    ));
}

fn problems(rig: &Rig) -> Vec<String> {
    rig.screen.problems.lock().unwrap().clone()
}

#[test]
fn what_a_reel_says_is_heard_from_the_pc_only_when_it_can_be() {
    // Not in a browser, and the PC's sound cannot be heard here.
    let rig = setup();
    worker(&rig, rig_instant(&rig), "what is this reel saying");
    assert!(
        problems(&rig)[0].contains("Open the video in Chrome"),
        "{:?}",
        problems(&rig)
    );

    // It can be heard, but there is no brain to sum it up: nothing is heard.
    let rig = setup();
    rig.desk.world().played = vec![vec![0.2; crate::system::PIECE]; 50];
    worker(&rig, rig_instant(&rig), "what is this reel saying");
    assert_eq!(problems(&rig), [crate::brain::NO_BRAIN]);
    assert_eq!(rig.desk.world().heard_playing, 0);

    // A brain, but no speech model: still nothing is heard.
    crate::settings::set(&*rig.desk, &[("brain", Some("claude".into()))]).unwrap();
    worker(&rig, rig_instant(&rig), "what is this video saying");
    assert_eq!(rig.desk.world().heard_playing, 0);
    assert!(rig.inputs().is_empty(), "nothing is touched");
}

/// A worker that stays between requests, with its own saved steps and skills.
fn teacher(rig: &Rig) -> (Worker, Arc<Story>) {
    let story = Arc::new(Story::default());
    let worker = Worker {
        guard: rig.guard.clone(),
        service: Service::new(rig.guard.clone(), rig.screen.clone()),
        system: rig.desk.clone(),
        instant: Some(Arc::new(rig_instant(rig))),
        brains: false,
        story: story.clone(),
        history: Arc::new(History::new(&*rig.desk)),
        answer_only: Arc::default(),
        showing: Arc::default(),
        routines: Arc::new(crate::routines::Routines::new(&*rig.desk)),
        skills: Arc::new(crate::skills::Skills::new(&*rig.desk)),
        memory: Arc::new(crate::memory::Memory::new(&*rig.desk)),
        life: crate::life::Life::for_test(),
        controls: Default::default(),
        jobs: None,
        watching: Default::default(),
        small: Default::default(),
    };
    (worker, story)
}

fn ask(worker: &Worker, request: &str) {
    let (ask, asked) = channel();
    ask.send(request.to_owned()).unwrap();
    drop(ask);
    worker.run(&asked);
}

fn told(story: &Story) -> String {
    let lines: Vec<String> = story.since(0).into_iter().map(|line| line.text).collect();
    lines.join("\n")
}

#[test]
fn watch_me_learns_a_job_and_does_it_again_after_keep() {
    use crate::system::saw::Saw;
    let rig = setup();
    let (worker, story) = teacher(&rig);
    ask(&worker, "watch me export the picture");
    assert!(worker.watching.on(), "{}", told(&story));
    let out = rig.desk.world().learner.clone().unwrap();
    out.send(Saw::Keys("Ctrl+Shift+E".into())).unwrap();
    drop(out);
    // Nothing else is done meanwhile.
    ask(&worker, "press enter");
    assert!(rig.inputs().is_empty());
    ask(&worker, "done");
    assert!(!worker.watching.on());
    let said = told(&story);
    assert!(said.contains("1. Press Ctrl+Shift+E"), "{said}");
    assert!(
        worker
            .routines
            .find("notepad", "export the picture")
            .is_none(),
        "not before Keep"
    );
    worker.routines.keep_waiting().unwrap();
    ask(&worker, "export the picture");
    assert!(rig.inputs().contains(&Input::KeyDown(Key::Char('e'))));
    let kept = worker.routines.find("notepad", "export the picture");
    assert_eq!(kept.map(|one| one.worked), Some(1));
}

/// What a window's text inputs were sent, in order.
fn letters(rig: &Rig) -> String {
    let inputs = rig.inputs();
    inputs
        .iter()
        .filter_map(|input| match input {
            Input::Text(letter) => Some(*letter),
            _ => None,
        })
        .collect()
}

#[test]
fn saved_steps_with_blanks_type_the_new_values_with_no_brain() {
    use serde_json::json;
    let rig = setup();
    rig.desk.reacts();
    let (worker, story) = teacher(&rig);
    let steps = vec![
        json!({"action": "keys", "keys": "f"}),
        json!({"action": "type", "text": "1080\t"}),
        json!({"action": "type", "text": "1350\n"}),
    ];
    assert!(
        worker
            .routines
            .keep("notepad", "make a frame 1080 by 1350", steps)
    );
    ask(&worker, "make a frame 800 by 600");
    assert_eq!(letters(&rig), "800600", "{}", told(&story));
    let done: Vec<Input> = rig.inputs();
    assert!(done.contains(&Input::KeyDown(Key::Tab)) && done.contains(&Input::KeyDown(Key::Enter)));
    assert_eq!(worker.routines.all()[0].worked, 1);
    // Another request is not taken for it.
    ask(&worker, "make a frame 800 by 600 in red");
    assert_eq!(letters(&rig), "800600");
}

#[test]
fn saved_steps_stop_when_another_window_comes_to_the_front() {
    use serde_json::json;
    let rig = setup();
    let (worker, story) = teacher(&rig);
    let steps = vec![
        json!({"action": "keys", "keys": "f"}),
        json!({"action": "type", "text": "1080"}),
        json!({"action": "keys", "keys": "Tab"}),
    ];
    assert!(worker.routines.keep("notepad", "make a frame 1080", steps));
    // Another window comes up after the first key.
    rig.desk.after_inputs(
        2,
        crate::pretend::change(|world| {
            world.front = Some(crate::pretend::front("2", "mail"));
        }),
    );
    ask(&worker, "make a frame 800");
    assert_eq!(letters(&rig), "", "{}", told(&story));
    assert_eq!(worker.routines.all()[0].failed, 1);
    assert!(!told(&story).contains("Done, from the steps"));
}

#[test]
fn watch_me_refuses_typed_text_private_mode_and_a_job_with_no_name() {
    use crate::system::saw::Saw;
    let rig = setup();
    let (worker, story) = teacher(&rig);
    ask(&worker, "watch me");
    assert!(!worker.watching.on());
    assert!(told(&story).contains("What should I call it?"));
    ask(&worker, "watch me fill the form");
    let out = rig.desk.world().learner.clone().unwrap();
    out.send(Saw::Keys("Ctrl+N".into())).unwrap();
    out.send(Saw::Typed).unwrap();
    drop(out);
    ask(&worker, "I'm done");
    assert!(told(&story).contains("which I never keep"));
    assert!(worker.routines.waiting().is_none());

    crate::settings::set(&*rig.desk, &[("private", Some("on".into()))]).unwrap();
    ask(&worker, "watch me fill the form");
    ask(&worker, "learn this app");
    assert!(!worker.watching.on());
    assert!(rig.desk.world().learner.is_none());
    assert!(worker.skills.waiting().is_none());
    assert!(told(&story).contains("Private mode is on"));
}

#[test]
fn learning_an_app_reads_its_menus_and_touches_nothing() {
    let rig = setup();
    rig.desk.world().menus = Some(vec![crate::system::Command {
        path: vec!["File".into(), "Export".into()],
        keys: Some("Shift+Cmd+E".into()),
    }]);
    let (worker, story) = teacher(&rig);
    // Not an app here: a request like any other.
    ask(&worker, "learn french");
    assert!(worker.skills.waiting().is_none());
    ask(&worker, "learn this app");
    assert!(
        told(&story).contains("I read 1 command"),
        "{}",
        told(&story)
    );
    assert_eq!(story.opened().1, "skills");
    let waiting = worker.skills.waiting().unwrap();
    assert_eq!(waiting.guide, "## Menu: File\n- Export: Shift+Cmd+E");
    assert!(rig.inputs().is_empty() && rig.desk.world().window_acts.is_empty());
    assert_eq!(rig.guard.state(), State::Ready);
}

/// Orca in front, and Notes and Chrome on screens of their own.
fn screens() -> Rig {
    let rig = setup();
    let window = |id: &str, app: &str| OpenWindow {
        id: id.into(),
        title: app.into(),
        app: app.into(),
        minimized: false,
        front: false,
        elsewhere: true,
    };
    {
        let mut world = rig.desk.world();
        world.open = vec![
            window("1", "Orca"),
            window("2", "Notes"),
            window("3", "Chrome"),
        ];
        world.comes_forward = true;
        world.go("1");
    }
    rig
}

impl Rig {
    fn in_front(&self) -> String {
        self.desk.world().front.clone().unwrap().app
    }

    fn said(&self) -> String {
        self.screen.said.lock().unwrap().last().unwrap().clone()
    }
}

#[test]
fn it_stays_where_the_task_ended_until_told_to_go_back() {
    let rig = screens();
    worker_with(&rig, rig_instant(&rig), &["go to notes"], false);
    assert_eq!(rig.in_front(), "Notes");

    // The user's own place stays Orca, also after a second task from there.
    let rig = screens();
    let asked = ["go to notes", "go to chrome", "go back to my screen"];
    worker_with(&rig, rig_instant(&rig), &asked, false);
    assert_eq!(rig.in_front(), "Orca");
    assert_eq!(rig.said(), "Back in Orca.");

    // By its name.
    let rig = screens();
    let asked = ["go to notes", "go back to orca"];
    worker_with(&rig, rig_instant(&rig), &asked, false);
    assert_eq!(rig.in_front(), "Orca");
}

#[test]
fn where_the_user_went_themself_is_their_screen_now() {
    let rig = screens();
    let instant = rig_instant(&rig);
    instant.starts();
    rig.desk.world().go("2");
    instant.ends();
    // By their own hand, to Chrome.
    rig.desk.world().go("3");
    instant.starts();
    rig.desk.world().go("2");
    instant.ends();
    let ticket = rig.guard.begin(Source::User).unwrap();
    let back = Order::Command(Command::Screen(Side::Back));
    assert_eq!(instant.run(ticket, back).unwrap(), "Back in Chrome.");
    assert_eq!(rig.in_front(), "Chrome");
}

#[test]
fn it_comes_back_when_the_request_says_so() {
    let rig = screens();
    let asked = ["go to notes and come back to this screen"];
    let (story, _) = worker_with(&rig, rig_instant(&rig), &asked, false);
    let shown: Vec<String> = rig
        .desk
        .world()
        .window_acts
        .iter()
        .map(|(_, id)| id.clone())
        .collect();
    assert_eq!(shown, ["2", "1"]);
    assert_eq!(rig.in_front(), "Orca");
    // The chat has the user's whole words.
    assert!(format!("{:?}", story.since(0)).contains(asked[0]));

    // The next request does not come back by itself.
    let rig = screens();
    let asked = ["go to notes and come back to this screen", "go to chrome"];
    worker_with(&rig, rig_instant(&rig), &asked, false);
    assert_eq!(rig.in_front(), "Chrome");
}

#[test]
fn stopped_work_does_not_come_back() {
    let rig = screens();
    let instant = rig_instant(&rig);
    let from = instant.starts();
    instant.return_to(from);
    let ticket = rig.guard.begin(Source::User).unwrap();
    rig.desk.world().go("2");
    rig.guard.finish(ticket);
    instant.come_back(ticket);
    assert_eq!(rig.in_front(), "Notes");
}

#[test]
fn the_next_screen_says_where_it_is_or_that_there_is_none() {
    let rig = screens();
    rig.desk.after_inputs(1, change(|world| world.go("2")));
    assert_eq!(rig.run("next screen").unwrap(), "Now in Notes.");
    let keys = rig.inputs();
    assert!(keys.contains(&Input::KeyDown(Key::Right)), "{keys:?}");

    let rig = screens();
    match rig.run("next screen") {
        Err(Trouble::Refused(why)) => assert!(why.contains("did not change"), "{why}"),
        other => panic!("{other:?}"),
    }
}

/// What everyday people say first, on the whole way of a request. None of it
/// needs a brain.
#[test]
fn everyday_words_need_no_brain() {
    let said = |request: &str| {
        let rig = setup();
        rig.desk.world().now_playing = Some(crate::system::Playing {
            title: "A song".into(),
            ..Default::default()
        });
        worker(&rig, rig_instant(&rig), request);
        let said = rig.screen.said.lock().unwrap().join(" ");
        let world = rig.desk.world();
        (said, world.volume, world.media_pressed.clone())
    };
    for (request, answer) in [
        ("What time is it?", "It is 10:00 AM."),
        ("How much battery is left?", "The battery is at 80 percent."),
        ("Hello Mikuda", "Hello! What can I do for you?"),
        ("What is 15 percent of 2,400?", "15% of 2400 is 360."),
        ("kota baje", "It is 10:00 AM."),
        ("এখন কয়টা বাজে?", "এখন 10:00 AM।"),
        ("wake me up at 7", "I will remind you at 7:00 AM tomorrow."),
        ("timer 10 minutes", "Timer set for 10 minutes."),
    ] {
        assert_eq!(said(request).0, answer, "{request}");
    }
    assert_eq!(said("volume up").1, (60, false));
    assert_eq!(said("awaj komao").1, (40, false));
    assert_eq!(said("mute").1, (50, true));
    use crate::system::Media;
    assert_eq!(said("pause the music").2, [Media::PlayPause]);
    // The button turns it over: a song that plays is not stopped by "play".
    assert!(said("play music").2.is_empty());
}

/// "My password is …" goes to no brain and stays nowhere.
#[test]
fn a_password_said_by_mistake_goes_nowhere() {
    let rig = setup();
    let (story, history) = worker_with(
        &rig,
        rig_instant(&rig),
        &["my mail password is hunter2, log me in"],
        false,
    );
    assert_eq!(
        rig.screen.problems.lock().unwrap().as_slice(),
        [crate::memory::SECRET_SAID]
    );
    assert!(history.all().is_empty());
    assert!(
        story
            .since(0)
            .iter()
            .all(|line| !line.text.contains("hunter2"))
    );
}

/// Said in many ways, by many kinds of people: a small command is known in
/// all of them, and a bigger wish with the same words is left to the brain.
#[test]
fn small_commands_in_other_words_and_bigger_wishes_left_alone() {
    let rig = setup();
    {
        let mut world = rig.desk.world();
        world.open = vec![crate::system::OpenWindow {
            id: "1".into(),
            title: "Cats - Google Chrome".into(),
            app: "Google Chrome".into(),
            minimized: false,
            front: true,
            elsewhere: false,
        }];
        let app = |name: &str| (name.to_owned(), crate::system::Launch::App(name.to_owned()));
        world.apps = ["google chrome", "whatsapp", "visual studio code", "figma"]
            .into_iter()
            .chain(["adobe photoshop 2025"])
            .map(app)
            .collect();
    }
    let instant = rig_instant(&rig);
    std::thread::sleep(Duration::from_millis(30));
    let shown = |order: &Order| match order {
        Order::Timer(ask) => format!("{ask:?}"),
        Order::Command(command) => format!("{command:?}"),
    };
    for (other, usual) in [
        ("open whats app", "open whatsapp"),
        ("open photo shop", "open photoshop"),
        ("launch adobe photoshop", "open photoshop"),
        ("open vscode", "open vs code"),
        ("get figma open", "open figma"),
        ("figma ta ektu kholo toh", "open figma"),
        ("take me to youtube", "open youtube"),
        ("find cats on youtube", "search youtube for cats"),
        ("whats todays date", "what's today's date"),
        ("how much charge is left", "battery"),
        ("a bit louder", "volume up"),
        ("it is too loud", "volume down"),
        ("change the volume to 30", "volume 30"),
        ("give me a 5 minute timer", "timer 5 minutes"),
        ("back to the top", "go to the top"),
        ("exit chrome", "quit chrome"),
        ("quick chrome", "quit chrome"),
        ("ctrl z", "press ctrl z"),
        ("close this page", "close this tab"),
        ("previous page", "go back"),
        ("hide everything", "show desktop"),
    ] {
        let known = instant.understand(usual);
        assert!(known.is_some(), "{usual}");
        assert_eq!(
            instant.understand(other).as_ref().map(shown),
            known.as_ref().map(shown),
            "{other}"
        );
    }
    for bigger in [
        "make the volume chart bigger",
        "undo the merge",
        "copy this and paste it in notes",
        "close all my tabs",
        "next song in my playlist should be calm",
        "type of cloth for summer",
        "google analytics open last month",
        "search Rafi's mail",
        "Rafi er mail ta search koro",
        "রাফির মেইল খোঁজো",
        "go to the desktop version of this site",
        "reload the css only",
        "exit full screen",
        "find cats",
        "figma khule notun design banao",
        "kota baje meeting",
        "set the sound to 30 in the video",
    ] {
        assert!(instant.understand(bigger).is_none(), "{bigger}");
    }
}

/// Whisper writes "um, dark mode" as "I'm Dark Mode".
#[test]
fn um_heard_as_i_am_is_still_the_setting() {
    use crate::setting_words::{Change, read};
    assert!(matches!(read("I'm Dark Mode"), Some(Change::Theme("dark"))));
    assert!(read("I'm in a dark room").is_none());
    assert!(read("I'm in the mode").is_none());
}
