use std::sync::{Arc, mpsc::channel};

use super::*;
use crate::{
    brain::Worker,
    door::Service,
    history::History,
    pretend::{self, Pretend},
    routines::Routines,
};

#[test]
fn clear_sentences_are_read() {
    for (said, change) in [
        ("Private mode on.", Change::Private(true)),
        (
            "Hey Mikuda, turn on private mode, please",
            Change::Private(true),
        ),
        ("enable privacy mode", Change::Private(true)),
        ("switch to private mode", Change::Private(true)),
        ("go private", Change::Private(true)),
        ("private mode off", Change::Private(false)),
        ("turn private mode off", Change::Private(false)),
        ("Turn off spoken replies.", Change::Speak(false)),
        ("stop talking out loud", Change::Speak(false)),
        ("don't speak your answers", Change::Speak(false)),
        ("mute your voice", Change::Speak(false)),
        ("turn spoken replies on", Change::Speak(true)),
        ("speak answers", Change::Speak(true)),
        ("wake word off", Change::Wake(false)),
        ("turn on the wake word", Change::Wake(true)),
        ("Only answer to my voice.", Change::OnlyMe(true)),
        ("turn on voice ID", Change::OnlyMe(true)),
        ("turn voice id off", Change::OnlyMe(false)),
        ("listen to everyone", Change::OnlyMe(false)),
        ("delete my voice", Change::MyVoice),
        ("use the boy voice", Change::Boy(true)),
        ("switch to a female voice", Change::Boy(false)),
        ("dark theme", Change::Theme("dark")),
        ("switch to notch mode", Change::Style("notch")),
        ("Mikuda, use the notch style.", Change::Style("notch")),
        ("go floating mode", Change::Style("floating")),
        ("floating mode", Change::Style("floating")),
        ("Use dark mode.", Change::Theme("dark")),
        ("turn on dark mode", Change::Theme("dark")),
        ("turn off dark mode", Change::Theme("light")),
        ("switch to light mode", Change::Theme("light")),
        ("follow the system theme", Change::Theme("system")),
        ("start with Windows", Change::Startup(true)),
        ("turn on start with windows", Change::Startup(true)),
        ("don't start with Windows", Change::Startup(false)),
        ("stop starting with windows", Change::Startup(false)),
        ("answer only", Change::Way(Way::Answer)),
        ("switch to show only mode", Change::Way(Way::Show)),
        ("show only", Change::Way(Way::Show)),
        ("guide me", Change::Way(Way::Guide)),
        ("switch to guide mode", Change::Way(Way::Guide)),
        ("use guide", Change::Way(Way::Guide)),
        ("use my mouse", Change::Way(Way::Do)),
        ("switch to do it mode", Change::Way(Way::Do)),
        ("use the local brain", Change::Local),
        ("switch to the local model", Change::Local),
        ("go local", Change::Local),
        ("use Claude Code", Change::Cloud("Claude Code")),
        ("switch to the codex brain", Change::Cloud("Codex")),
        ("change the brain to gemini", Change::Cloud("Gemini Live")),
        ("use the cloud brain", Change::Cloud("A cloud brain")),
        ("change the talk key to alt m", Change::TalkKey),
    ] {
        assert_eq!(read(said), Some(change), "{said}");
    }
}

#[test]
fn other_requests_are_left_alone() {
    for said in [
        "do it",
        "yes do it",
        "switch to codex",
        "switch to claude",
        "open the settings",
        "start chrome",
        "stop",
        "what is private mode",
        "turn on the lights in the living room please now and also",
        "write a dark theme for my website",
        "private",
        "dark",
        "",
    ] {
        assert_eq!(read(said), None, "{said}");
    }
}

#[test]
fn only_safer_changes_need_no_click() {
    for change in [
        Change::Private(true),
        Change::Speak(true),
        Change::Speak(false),
        Change::Wake(false),
        Change::OnlyMe(true),
        Change::Boy(true),
        Change::Theme("dark"),
        Change::Startup(true),
        Change::Startup(false),
        Change::Way(Way::Show),
        Change::Way(Way::Guide),
        Change::Way(Way::Answer),
        Change::Local,
    ] {
        assert!(change.needs_click().is_none(), "{change:?}");
    }
    for (change, place) in [
        (Change::Private(false), "privacy"),
        (Change::Wake(true), "voice"),
        (Change::TalkKey, "voice"),
        (Change::OnlyMe(false), "voice"),
        (Change::MyVoice, "voice"),
        (Change::Way(Way::Do), "way"),
        (Change::Cloud("Codex"), "picker"),
    ] {
        assert_eq!(
            change.needs_click().map(|(p, _)| p),
            Some(place),
            "{change:?}"
        );
    }
}

struct Desk {
    desk: Arc<Pretend>,
    _dir: tempfile::TempDir,
    controls: Controls,
    answer_only: AtomicBool,
    showing: Showing,
    story: Story,
}

impl Desk {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let desk = Arc::new(Pretend::new());
        desk.world().folder = Some(dir.path().to_owned());
        Self {
            _dir: dir,
            controls: Controls::for_tests(desk.clone(), true, true),
            answer_only: AtomicBool::new(false),
            showing: Showing::default(),
            story: Story::default(),
            desk,
        }
    }

    fn apply(&self, said: &str) -> Done {
        let change = read(said).unwrap_or_else(|| panic!("not read: {said}"));
        apply(
            change,
            &Here {
                system: &*self.desk,
                controls: Some(&self.controls),
                answer_only: &self.answer_only,
                showing: &self.showing,
                story: &self.story,
            },
        )
    }
}

#[test]
fn private_mode_goes_on_by_words_and_off_only_by_a_click() {
    let desk = Desk::new();
    let done = desk.apply("private mode on");
    assert!(done.private_now);
    assert!(settings::private(&*desk.desk));
    assert!(desk.apply("private mode on").said.contains("already"));
    assert_eq!(desk.story.opened().0, 0, "nothing to click for");

    let done = desk.apply("turn off private mode");
    assert!(!done.private_now);
    assert!(settings::private(&*desk.desk), "still on");
    assert!(done.said.contains("click"), "{}", done.said);
    assert_eq!(desk.story.opened(), (1, "privacy"));
}

#[test]
fn private_mode_says_when_the_brain_is_a_cloud_one() {
    let desk = Desk::new();
    Choice::ClaudeCode.save(&*desk.desk).unwrap();
    let said = desk.apply("go private").said;
    assert!(said.contains("Claude Code is a cloud brain"), "{said}");
}

#[test]
fn a_cloud_brain_is_never_chosen_by_words() {
    let desk = Desk::new();
    let done = desk.apply("use codex");
    assert_eq!(Choice::saved(&*desk.desk), None);
    assert!(done.said.contains("click"), "{}", done.said);
    assert_eq!(desk.story.opened(), (1, "picker"));
}

#[test]
fn the_local_brain_is_chosen_when_there_is_one() {
    let desk = Desk::new();
    Choice::Claude.save(&*desk.desk).unwrap();
    let said = desk.apply("use the local brain").said;
    assert!(said.contains("No local model"), "{said}");
    assert_eq!(Choice::saved(&*desk.desk), Some(Choice::Claude));

    let models = desk._dir.path().join("models");
    let one = models.join("small");
    std::fs::create_dir_all(&one).unwrap();
    std::fs::write(one.join("small.gguf"), b"").unwrap();
    settings::set(
        &*desk.desk,
        &[("models_folder", Some(models.display().to_string()))],
    )
    .unwrap();
    let said = desk.apply("switch to the local model").said;
    assert!(said.contains("local model now"), "{said}");
    assert_eq!(Choice::saved(&*desk.desk), Some(Choice::Local(one)));
    assert!(desk.apply("go local").said.contains("already"));
}

#[test]
fn voice_switches_change_at_once() {
    let desk = Desk::new();
    desk.apply("turn off spoken replies");
    assert!(!desk.controls.speak.load(Ordering::Relaxed));
    assert_eq!(settings::on(&*desk.desk, "speak"), Some(false));
    desk.apply("speak answers");
    assert!(desk.controls.speak.load(Ordering::Relaxed));

    desk.apply("wake word off");
    assert!(!desk.controls.wake.load(Ordering::Relaxed));
    assert_eq!(settings::on(&*desk.desk, "wake_word"), Some(false));
    let said = desk.apply("wake word on").said;
    assert!(!desk.controls.wake.load(Ordering::Relaxed), "{said}");
    assert_eq!(desk.story.opened(), (1, "voice"));

    let said = desk.apply("use the boy voice").said;
    assert!(said.contains("next start"), "{said}");
    assert_eq!(settings::get(&*desk.desk, "voice").as_deref(), Some("boy"));
}

#[test]
fn the_way_of_working_only_narrows_by_words() {
    let desk = Desk::new();
    desk.apply("show only");
    assert!(desk.showing.always.load(Ordering::Relaxed));
    assert_eq!(settings::get(&*desk.desk, "way").as_deref(), Some("show"));
    desk.apply("guide me");
    assert!(desk.showing.guide.load(Ordering::Relaxed));
    assert!(!desk.showing.always.load(Ordering::Relaxed));
    assert_eq!(settings::get(&*desk.desk, "way").as_deref(), Some("guide"));
    desk.apply("answer only");
    assert!(desk.answer_only.load(Ordering::Relaxed));
    assert!(!desk.showing.always.load(Ordering::Relaxed));
    assert!(!desk.showing.guide.load(Ordering::Relaxed));
    desk.apply("use my mouse");
    assert!(
        desk.answer_only.load(Ordering::Relaxed),
        "still answer only"
    );
    assert_eq!(desk.story.opened(), (1, "way"));
    // Showing and guiding look at the screen; answer only never does.
    let said = desk.apply("guide me").said;
    assert!(said.contains("needs a"), "{said}");
    assert!(desk.answer_only.load(Ordering::Relaxed));
    assert!(!desk.showing.guide.load(Ordering::Relaxed));
    assert_eq!(desk.story.opened(), (2, "way"));
}

#[test]
fn look_and_start_with_the_system() {
    let desk = Desk::new();
    desk.apply("dark theme");
    assert_eq!(settings::get(&*desk.desk, "theme").as_deref(), Some("dark"));
    assert!(desk.apply("dark mode").said.contains("already"));
    desk.apply("start with windows");
    assert!(desk.desk.world().starts_with_system);
    desk.apply("don't start with windows");
    assert!(!desk.desk.world().starts_with_system);
}

#[test]
fn the_worker_changes_settings_with_no_brain() {
    let (desk, screen, guard) = pretend::rig();
    let dir = tempfile::tempdir().unwrap();
    desk.world().folder = Some(dir.path().to_owned());
    let story = Arc::new(Story::default());
    let worker = Worker {
        guard: guard.clone(),
        service: Service::new(guard.clone(), screen),
        system: desk.clone(),
        instant: None,
        brains: false,
        story: story.clone(),
        history: Arc::new(History::new(&*desk)),
        answer_only: Arc::default(),
        showing: Arc::default(),
        routines: Arc::new(Routines::new(&*desk)),
        skills: Arc::new(crate::skills::Skills::none()),
        memory: Arc::new(crate::memory::Memory::new(&*desk)),
        life: crate::life::Life::for_test(),
        controls: Default::default(),
        jobs: None,
        watching: Default::default(),
        small: Default::default(),
    };
    for request in ["Private mode on.", "private mode off"] {
        let (ask, asked) = channel();
        ask.send(request.to_owned()).unwrap();
        drop(ask);
        worker.run(&asked);
    }
    assert!(settings::private(&*desk));
    let said: Vec<String> = story
        .since(0)
        .into_iter()
        .filter(|line| line.who == Who::Mikuda)
        .map(|line| line.text)
        .collect();
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].starts_with("Private mode is on"), "{said:?}");
    assert!(said[1].contains("click"), "{said:?}");
    assert_eq!(story.opened(), (1, "privacy"));
}

#[test]
fn voice_id_goes_on_by_words_only_when_the_voice_is_learned() {
    let desk = Desk::new();
    let place = || desk.story.opened().1;
    let said = desk.apply("only answer to my voice").said;
    assert!(
        said.contains("not installed") || said.contains("not built"),
        "{said}"
    );
    assert_eq!(place(), "voice");
    assert!(!desk.controls.id.on());

    let _dir = crate::voice::who::tests::install(&desk.desk);
    crate::voice::who::tests::learn(&desk.controls.id);
    let said = desk.apply("only answer to my voice").said;
    assert!(said.contains("anyone can still say stop"), "{said}");
    assert!(desk.controls.id.on());
    // Off, and deleting, need a click.
    for words in ["turn off voice id", "answer to everyone", "delete my voice"] {
        assert!(desk.apply(words).said.contains("click"), "{words}");
        assert!(desk.controls.id.on() && desk.controls.id.learned());
    }
}

#[test]
fn background_by_words_works_only_from_do_it_and_once_it_is_set_up() {
    for said in [
        "background mode",
        "Switch to background mode",
        "work in the background",
    ] {
        assert_eq!(read(said), Some(Change::Way(Way::Background)), "{said}");
    }
    for said in [
        "background",
        "change the background",
        "play music in the background",
    ] {
        assert_ne!(read(said), Some(Change::Way(Way::Background)), "{said}");
    }
    let desk = Desk::new();
    let way = |desk: &Desk| desk.showing.way(&desk.answer_only);
    desk.apply("background mode");
    assert_eq!(way(&desk), "do", "the add-on was never asked for");
    assert!(desk.desk.world().helpers.is_empty());
    crate::web::setup::put(&*desk.desk).unwrap();
    desk.apply("background mode");
    assert_eq!(way(&desk), "background");
    assert_eq!(
        settings::get(&*desk.desk, "way").as_deref(),
        Some("background")
    );
    // Back to the real mouse only with a click.
    desk.apply("use my mouse");
    assert_eq!(way(&desk), "background");
    for other in ["show only", "guide me", "answer only"] {
        desk.showing.choose(&desk.answer_only, "do");
        desk.apply(other);
        let before = way(&desk);
        desk.apply("background mode");
        assert_eq!(way(&desk), before, "{other}");
    }
}

#[test]
fn the_worker_plays_a_fun_face_with_no_brain_and_does_nothing_else() {
    use crate::character::fun::Fun;
    let (desk, screen, guard) = pretend::rig();
    let dir = tempfile::tempdir().unwrap();
    desk.world().folder = Some(dir.path().to_owned());
    let story = Arc::new(Story::default());
    let worker = Worker {
        guard: guard.clone(),
        service: Service::new(guard.clone(), screen.clone()),
        system: desk.clone(),
        instant: None,
        brains: false,
        story: story.clone(),
        history: Arc::new(History::new(&*desk)),
        answer_only: Arc::default(),
        showing: Arc::default(),
        routines: Arc::new(Routines::new(&*desk)),
        skills: Arc::new(crate::skills::Skills::none()),
        memory: Arc::new(crate::memory::Memory::new(&*desk)),
        life: crate::life::Life::for_test(),
        controls: Default::default(),
        jobs: None,
        watching: Default::default(),
        small: Default::default(),
    };
    for request in ["Mikuda, dance!", "Thank you."] {
        let (ask, asked) = channel();
        ask.send(request.to_owned()).unwrap();
        drop(ask);
        worker.run(&asked);
    }
    assert_eq!(*screen.played.lock().unwrap(), [Fun::Dance, Fun::Happy]);
    let said = screen.said.lock().unwrap().clone();
    assert_eq!(said, ["Let's dance! 💃", "You're welcome! 😊"]);
    assert!(desk.world().sent.is_empty());
}
