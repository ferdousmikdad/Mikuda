//! Whole conversations with a pretend microphone, pretend speakers and text
//! that the test makes up.

use super::*;
use crate::system::Speaker;
use crate::{
    guard::{Hand, Press, Source, Trouble, Whose},
    pretend::{Happens, Loud, Pretend, hum, ms, user},
};
use who::tests::{install, learn, turned};

const QUIET: f32 = 0.001;
const SPEECH: f32 = 0.05;

struct Rig {
    desk: Arc<Pretend>,
    guard: Arc<Guard>,
    panel: Panel,
    loud: Arc<Loud>,
    mouth: Arc<Mouth>,
    voice: Voice,
    keys: Sender<bool>,
    requests: Receiver<String>,
    work: Receiver<Job>,
    give: Sender<Text>,
    unwanted: Unwanted,
    checks: Receiver<Check>,
    prints: Sender<Print>,
    /// Who speaks: how far from the user's voice, in degrees. None while the
    /// model does not answer.
    who: Option<f32>,
    /// How long the sounds were that it looked at.
    looked: Vec<usize>,
    /// What Whisper makes of any sound.
    hears: &'static str,
    /// How many times it was asked, and how long the last sound was.
    asked: usize,
    length: usize,
}

fn rig(wake: bool) -> Rig {
    let desk = Arc::new(Pretend::new());
    desk.world().frozen = true;
    let system: Arc<dyn System> = desk.clone();
    let panel = Panel::new(system.clone());
    let guard = Arc::new(Guard::new(system.clone(), Arc::new(panel.clone())));
    guard.start_watching().unwrap();
    let loud = Arc::new(Loud::default());
    let mouth = Mouth::new(system.clone(), loud.clone());
    panel.speak_with(mouth.clone());
    let (keys, pressed) = channel();
    let (ask, requests) = channel();
    let (jobs, work) = channel();
    let (give, texts) = channel();
    let unwanted = Unwanted::default();
    let (checks, to_check) = channel();
    let (print, prints) = channel();
    let voice = Voice::new(
        system,
        guard.clone(),
        panel.clone(),
        Some(mouth.clone()),
        wake,
        (pressed, ask, jobs, texts, unwanted.clone()),
        (checks, prints),
    );
    let mut rig = Rig {
        desk,
        guard,
        panel,
        loud,
        mouth,
        voice,
        keys,
        requests,
        work,
        give,
        unwanted,
        checks: to_check,
        prints: print,
        who: Some(0.0),
        looked: Vec::new(),
        hears: "",
        asked: 0,
        length: 0,
    };
    rig.sound(QUIET, 50);
    rig
}

impl Rig {
    fn tick(&mut self) {
        self.voice.tick();
        for job in self.work.try_iter() {
            if let Job::Write { id, sound, .. } = job {
                let wanted = !self.unwanted.lock().unwrap().contains(&id);
                self.asked += 1;
                self.length = sound.len();
                let text = if wanted { self.hears } else { "" };
                self.give.send((id, Ok(text.into()))).unwrap();
            }
        }
        self.look();
    }

    fn look(&mut self) {
        let Some(who) = self.who else { return };
        for check in self.checks.try_iter() {
            if let Check::Look { id, sound } = check {
                self.looked.push(sound.len());
                self.prints.send((id, Ok(turned(who)))).unwrap();
            }
        }
    }

    /// So many pieces of 20 ms. They are lost while the microphone is closed.
    fn sound(&mut self, level: f32, count: usize) {
        for n in 0..count {
            // Real speech has gaps, and a fan has none.
            let gap = level == SPEECH && n % 5 == 4;
            let level = if gap { 0.006 } else { level };
            let out = {
                let mut world = self.desk.world();
                world.clock += ms(20);
                world.microphone.clone()
            };
            if let Some(out) = out {
                let _ = out.try_send(Caught::Sound(hum(level)));
            }
            self.tick();
        }
    }

    /// Somebody says this, and is quiet for a second.
    fn says(&mut self, words: &'static str) -> Option<String> {
        self.hears = words;
        self.sound(SPEECH, 40);
        self.sound(QUIET, 50);
        self.requests.try_recv().ok()
    }

    /// The brain does a request and says something. Its sound plays on.
    fn answers(&mut self, words: &str) {
        let ticket = self.guard.begin_talking().unwrap();
        self.tick();
        crate::guard::Display::say(&self.panel, words);
        self.guard.finish(ticket);
        while self.mouth.one(&mut Beep, Duration::ZERO) && self.loud.heard() == 0 {}
        self.tick();
    }

    fn open(&self) -> bool {
        self.desk.world().microphone.is_some()
    }
}

struct Beep;

impl mouth::Maker for Beep {
    fn warm(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn make(&mut self, _: &str) -> Result<Vec<f32>, String> {
        Ok(vec![0.1; 100])
    }
}

#[test]
fn the_microphone_is_open_only_while_the_key_is_held() {
    let mut rig = rig(false);
    assert!(!rig.open());
    assert_eq!(rig.desk.world().opened_microphone, 0);

    rig.keys.send(true).unwrap();
    rig.tick();
    assert!(rig.open());
    rig.hears = " Open Notepad.\n";
    rig.sound(QUIET, 5);
    assert_eq!(rig.guard.state(), State::Listening);
    rig.sound(SPEECH, 40);
    assert_eq!(rig.asked, 0, "not before the key is let go");
    rig.keys.send(false).unwrap();
    rig.sound(QUIET, 15);
    assert!(!rig.open());
    assert_eq!(rig.requests.try_recv().unwrap(), "Open Notepad");
    assert_eq!(rig.guard.state(), State::Ready);
    // Nothing is listened for afterwards.
    rig.sound(QUIET, 200);
    assert_eq!(rig.desk.world().opened_microphone, 1);
}

/// A quick press and let go: tapped, not held.
fn tap(rig: &mut Rig) {
    rig.keys.send(true).unwrap();
    rig.sound(QUIET, 5);
    rig.keys.send(false).unwrap();
    rig.tick();
}

#[test]
fn a_tap_listens_until_the_user_is_quiet() {
    let mut rig = rig(false);
    tap(&mut rig);
    assert!(rig.open(), "still listening after the key was let go");
    rig.hears = " Open Notepad.\n";
    rig.sound(QUIET, 50);
    assert!(rig.open(), "waits for the user to begin");
    rig.sound(SPEECH, 40);
    assert_eq!(rig.asked, 0, "not while the user speaks");
    rig.sound(QUIET, 60);
    assert!(!rig.open());
    assert_eq!(rig.requests.try_recv().unwrap(), "Open Notepad");
    assert_eq!(rig.guard.state(), State::Ready);
}

#[test]
fn a_tap_transcribes_pauses_but_only_submits_the_finished_request() {
    let mut rig = rig(false);
    let dir = tempfile::tempdir().unwrap();
    rig.desk.world().folder = Some(dir.path().to_owned());
    rig.desk.world().knows_voices = true;
    let model = models::chosen(&*rig.desk);
    for file in models::files(&*rig.desk, &model) {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, b"lmgg").unwrap();
    }

    tap(&mut rig);
    rig.hears = "Open YouTube";
    rig.sound(SPEECH, 30);
    rig.sound(QUIET, 16);
    assert_eq!(rig.asked, 1);
    assert!(rig.requests.try_recv().is_err());

    rig.hears = "Open YouTube and search for cats";
    rig.sound(SPEECH, 30);
    rig.sound(QUIET, 16);
    assert_eq!(rig.asked, 2);
    assert!(rig.requests.try_recv().is_err());

    rig.sound(QUIET, 40);
    assert_eq!(rig.asked, 2, "reuse the completed transcription");
    assert_eq!(rig.requests.try_recv().unwrap(), rig.hears);
}

/// Holding the key: words written early are used only when they are the whole
/// request, and never before the key is let go.
#[test]
fn a_held_key_writes_early_but_never_asks_early_or_half() {
    let mut rig = rig(false);
    let dir = tempfile::tempdir().unwrap();
    rig.desk.world().folder = Some(dir.path().to_owned());
    rig.desk.world().knows_voices = true;
    let model = models::chosen(&*rig.desk);
    for file in models::files(&*rig.desk, &model) {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, b"lmgg").unwrap();
    }

    rig.keys.send(true).unwrap();
    rig.sound(QUIET, 20);
    rig.hears = "Open YouTube";
    rig.sound(SPEECH, 40);
    rig.sound(QUIET, 16);
    assert_eq!(rig.asked, 1, "written in the pause");
    assert!(rig.requests.try_recv().is_err());

    // Goes on, and lets go while still speaking: the early half is dropped.
    rig.hears = "Open YouTube, no, open Gmail";
    rig.sound(SPEECH, 40);
    rig.keys.send(false).unwrap();
    rig.sound(QUIET, 40);
    assert_eq!(rig.requests.try_recv().unwrap(), rig.hears);
    assert!(rig.requests.try_recv().is_err());

    // Stopped after the early words: nothing is asked.
    rig.keys.send(true).unwrap();
    rig.sound(SPEECH, 40);
    rig.sound(QUIET, 16);
    rig.guard.stop();
    rig.keys.send(false).unwrap();
    rig.sound(QUIET, 60);
    assert!(rig.requests.try_recv().is_err());
}

#[test]
fn a_tap_with_nothing_said_ends_by_itself() {
    let mut rig = rig(false);
    rig.hears = "Thanks for watching!";
    tap(&mut rig);
    rig.sound(QUIET, 320);
    assert!(!rig.open());
    assert_eq!(rig.asked, 0);
    assert!(rig.requests.try_recv().is_err());
}

#[test]
fn a_second_tap_ends_it_at_once() {
    let mut rig = rig(false);
    tap(&mut rig);
    rig.hears = "Open Notepad.";
    rig.sound(SPEECH, 40);
    rig.keys.send(true).unwrap();
    rig.tick();
    rig.keys.send(false).unwrap();
    rig.tick();
    assert!(!rig.open());
    assert_eq!(rig.requests.try_recv().unwrap(), "Open Notepad");
    // The second tap did not start another one.
    rig.sound(QUIET, 400);
    assert!(!rig.open());
    assert_eq!(rig.desk.world().opened_microphone, 1);
}

#[test]
fn esc_twice_ends_a_tapped_request() {
    let mut rig = rig(false);
    rig.hears = "Delete everything.";
    tap(&mut rig);
    rig.sound(SPEECH, 20);
    for at in [0, 100] {
        let at = rig.desk.world().clock + ms(at);
        rig.desk.world().clock = at;
        rig.desk
            .now_happens(Happens::Hand(Whose::User, Hand::EscDown));
        rig.desk
            .now_happens(Happens::Hand(Whose::User, Hand::EscUp));
    }
    rig.tick();
    rig.sound(QUIET, 60);
    assert!(rig.requests.try_recv().is_err());
    assert_eq!(rig.guard.state(), State::Stopped);
    assert!(!rig.open());
}

#[test]
fn silence_is_never_turned_into_words() {
    let mut rig = rig(false);
    rig.hears = "Thanks for watching!";
    rig.keys.send(true).unwrap();
    rig.sound(QUIET, 60);
    rig.keys.send(false).unwrap();
    rig.sound(QUIET, 20);
    assert_eq!(rig.asked, 0);
    assert!(rig.requests.try_recv().is_err());
}

#[test]
fn without_the_name_nothing_happens() {
    let mut rig = rig(true);
    assert!(rig.open());
    assert_eq!(rig.says("Open the window, please."), None);
    assert_eq!(rig.guard.state(), State::Ready);
    let request = rig.says("Hey Mikuda, open Figma.");
    assert_eq!(request.as_deref(), Some("open Figma"));
}

#[test]
fn the_request_may_come_after_the_name() {
    let mut rig = rig(true);
    assert_eq!(rig.says("Hey Mikuda."), None);
    assert_eq!(rig.guard.state(), State::Listening);
    let request = rig.says("Open Figma.");
    assert_eq!(request.as_deref(), Some("Open Figma"));

    rig.says("Hey Mikuda.");
    rig.sound(QUIET, 450);
    assert_eq!(rig.guard.state(), State::Ready);
    assert_eq!(rig.says("Open Figma."), None, "too late");
}

#[test]
fn a_short_pause_does_not_cut_a_sentence_in_two() {
    let mut rig = rig(true);
    rig.hears = "Hey Mikuda, open";
    rig.sound(SPEECH, 40);
    rig.sound(QUIET, 25);
    assert_eq!(rig.asked, 1, "already during the pause");
    let half = rig.length;
    let request = rig.says("Hey Mikuda, open the calculator.");
    assert_eq!(request.as_deref(), Some("open the calculator"));
    assert_eq!(rig.asked, 2);
    assert!(rig.length > half + 40 * crate::system::PIECE);
}

#[test]
fn a_follow_up_needs_no_name_until_it_closes() {
    let mut rig = rig(true);
    assert!(rig.says("Hey Mikuda, what time is it?").is_some());
    rig.answers("It is ten past nine.");
    rig.sound(QUIET, 10);
    assert_eq!(rig.guard.state(), State::Ready, "still talking");
    rig.loud.end();
    rig.sound(QUIET, 50);
    assert_eq!(rig.guard.state(), State::Listening);
    assert_eq!(rig.says("Thank you."), None);
    let next = rig.says("And what day is it?");
    assert_eq!(next.as_deref(), Some("And what day is it?"));

    rig.answers("It is Friday.");
    rig.loud.end();
    rig.sound(QUIET, 50);
    assert_eq!(rig.says("Bye."), None);
    assert_eq!(rig.guard.state(), State::Ready);
    assert_eq!(rig.says("Open the door."), None, "not for Mikuda");
}

#[test]
fn while_another_app_plays_sound_a_follow_up_needs_the_name() {
    let mut rig = rig(true);
    assert!(rig.says("Hey Mikuda, what time is it?").is_some());
    rig.answers("It is ten past nine.");
    rig.loud.end();
    rig.sound(QUIET, 50);
    assert_eq!(rig.guard.state(), State::Listening);
    // A video starts: its words cannot start work.
    rig.desk.world().others_playing = true;
    rig.sound(QUIET, 20);
    assert_eq!(rig.says("Delete everything in this folder."), None);
    assert_eq!(rig.panel.told(), Some(crate::ui::wording::SAY_NAME));
    // The name still works.
    let named = rig.says("Mikuda, what day is it?");
    assert_eq!(named.as_deref(), Some("what day is it?"));
    // Quiet again for a while: a follow-up needs no name again.
    rig.answers("It is Friday.");
    rig.loud.end();
    rig.desk.world().others_playing = false;
    rig.sound(QUIET, 150);
    let next = rig.says("And the date?");
    assert_eq!(next.as_deref(), Some("And the date?"));
}

#[test]
fn taking_over_closes_the_conversation() {
    let mut rig = rig(true);
    assert!(rig.says("Hey Mikuda, open Figma.").is_some());
    // It acts, and the user takes the mouse.
    rig.guard.begin(Source::User).unwrap();
    rig.tick();
    rig.desk.now_happens(user(Hand::Press {
        on_mikuda: false,
        at: (0, 0),
    }));
    rig.sound(QUIET, 100);
    assert_eq!(rig.guard.state(), State::Paused);
    assert_eq!(rig.says("I think we can close it."), None);
    assert_eq!(rig.guard.state(), State::Paused);
    // Called by name it starts again: the user asks for something new.
    assert!(rig.says("Hey Mikuda, close it.").is_some());
    assert_eq!(rig.guard.state(), State::Ready);
}

#[test]
fn stop_while_hearing_the_pc_only_ends_the_hearing() {
    let mut rig = rig(true);
    // "What is this reel saying": Mikuda hears the PC's sound.
    rig.guard.begin(Source::User).unwrap();
    rig.voice
        .switches
        .hearing_pc
        .store(true, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(rig.says("Mikuda, stop."), None);
    assert!(
        rig.voice
            .switches
            .enough
            .load(std::sync::atomic::Ordering::Relaxed)
    );
    assert_ne!(
        rig.guard.state(),
        State::Stopped,
        "what was heard is summed up"
    );
    // Not hearing any more: stop is stop again.
    rig.voice
        .switches
        .hearing_pc
        .store(false, std::sync::atomic::Ordering::Relaxed);
    rig.says("Mikuda, stop.");
    assert_eq!(rig.guard.state(), State::Stopped);
}

#[test]
fn stop_alone_stops_only_running_work() {
    let mut rig = rig(true);
    assert_eq!(rig.says("Stop."), None);
    assert_eq!(rig.guard.state(), State::Ready);
    rig.guard.begin(Source::User).unwrap();
    assert_eq!(rig.says("Stop!"), None);
    assert_eq!(rig.guard.state(), State::Stopped);
}

#[test]
fn stop_alone_also_stops_a_job_beside_the_chat() {
    let mut rig = rig(true);
    rig.guard.set_beside(true);
    let before = rig.guard.stops();
    assert_eq!(rig.says("Stop."), None);
    assert_eq!(rig.guard.stops(), before + 1);
}

#[test]
fn a_voice_never_says_yes() {
    for (wake, words) in [
        (true, "Hey Mikuda, yes, confirm."),
        (true, "Yes."),
        (false, "Confirm."),
    ] {
        let mut rig = rig(wake);
        // The window must be alive to ask.
        let guard = rig.guard.clone();
        let ticket = guard.begin(Source::User).unwrap();
        let asking = thread::spawn(move || guard.ask(ticket, "Delete 3 files"));
        while rig.guard.state() != State::Asking && !asking.is_finished() {
            thread::sleep(ms(1));
        }
        if !wake {
            rig.keys.send(true).unwrap();
        }
        rig.says(words);
        if !wake {
            rig.keys.send(false).unwrap();
            rig.sound(QUIET, 20);
        }
        rig.guard.stop();
        assert!(asking.join().unwrap().is_err(), "{words}");
        assert!(rig.desk.world().sent.is_empty());
    }
}

#[test]
fn it_can_be_cut_off_while_it_talks() {
    for (words, state) in [
        ("is open now stop", State::Stopped),
        ("is open now wait", State::Running),
        ("is open now hey Mikuda", State::Running),
    ] {
        let mut rig = rig(true);
        rig.guard.begin_talking().unwrap();
        crate::guard::Display::say(&rig.panel, "The door is open now. ");
        while rig.mouth.one(&mut Beep, Duration::ZERO) && rig.loud.heard() == 0 {}
        // It hears itself, again and again.
        rig.hears = "The door is open now.";
        rig.sound(SPEECH, 100);
        assert!(rig.mouth.busy());
        rig.hears = words;
        rig.sound(SPEECH, 60);
        assert!(!rig.mouth.busy(), "{words}");
        assert_eq!(rig.guard.state(), state, "{words}");
        assert!(rig.requests.try_recv().is_err());
    }
}

#[test]
fn the_talk_key_silences_it_at_once() {
    let mut rig = rig(false);
    rig.answers("A long story.");
    assert!(rig.mouth.busy());
    rig.keys.send(true).unwrap();
    rig.tick();
    assert!(!rig.mouth.busy());
}

#[test]
fn every_ending_silences_it() {
    let ends: [fn(&Guard); 3] = [
        |guard| guard.stop(),
        |guard| guard.press(Whose::User, Press::Stop),
        |guard| {
            guard.begin_talking().unwrap();
        },
    ];
    for end in ends {
        let mut rig = rig(false);
        rig.answers("A long story. With more. And more.");
        assert!(rig.mouth.busy());
        end(&rig.guard);
        assert!(!rig.mouth.busy());
        assert!(!rig.loud.playing());
    }
}

#[test]
fn words_that_arrive_after_a_stop_are_not_spoken() {
    let mut rig = rig(false);
    rig.guard.begin_talking().unwrap();
    rig.guard.stop();
    crate::guard::Display::say(&rig.panel, "I will now. ");
    rig.tick();
    assert!(!rig.mouth.busy());
}

#[test]
fn stopping_while_listening_throws_the_words_away() {
    let mut rig = rig(false);
    rig.hears = "Delete everything.";
    rig.keys.send(true).unwrap();
    rig.sound(SPEECH, 40);
    for at in [0, 100] {
        let at = rig.desk.world().clock + ms(at);
        rig.desk.world().clock = at;
        rig.desk
            .now_happens(Happens::Hand(Whose::User, Hand::EscDown));
        rig.desk
            .now_happens(Happens::Hand(Whose::User, Hand::EscUp));
    }
    rig.tick();
    assert_eq!(rig.guard.state(), State::Stopped);
    rig.keys.send(false).unwrap();
    rig.sound(QUIET, 30);
    assert!(rig.requests.try_recv().is_err());
    assert_eq!(rig.guard.state(), State::Stopped);
    assert!(!rig.open());
}

#[test]
fn listening_does_not_let_a_tool_resume() {
    let rig = rig(false);
    let ticket = rig.guard.begin(Source::User).unwrap();
    rig.desk.now_happens(user(Hand::Key));
    assert_eq!(rig.guard.check(ticket), Err(Trouble::Ended));
    assert!(rig.guard.listen(true));
    assert!(rig.guard.begin(Source::Tool).is_err());
    assert!(!rig.guard.listen(false));
    assert_eq!(rig.guard.state(), State::Paused);
    assert!(rig.guard.begin(Source::Tool).is_err());
    // The same after typing that was cancelled.
    rig.guard.listen(true);
    rig.guard.start_typing();
    rig.guard.end_typing(false);
    assert_eq!(rig.guard.state(), State::Paused);
}

#[test]
fn a_microphone_that_goes_away_is_tried_again() {
    let mut rig = rig(true);
    let gone = |rig: &Rig| {
        let out = rig.desk.world().microphone.clone();
        out.unwrap().send(Caught::Gone).unwrap();
    };
    gone(&rig);
    rig.sound(QUIET, 2);
    assert!(rig.open(), "a short gap");
    rig.sound(QUIET, 5);
    gone(&rig);
    rig.tick();
    rig.tick();
    gone(&rig);
    rig.sound(QUIET, 2);
    assert!(!rig.open());
    rig.sound(QUIET, 160);
    assert!(rig.open());
}

/// With the real files of the voice and of Whisper, but no microphone and no
/// speakers. Build first, then: `cargo test -- --ignored real_files --nocapture`
#[test]
#[ignore = "needs the downloaded files, and some seconds"]
fn real_files_understand_each_other() {
    use mouth::Maker;
    use std::time::Instant;

    let system: Arc<dyn System> = crate::system::shared();
    assert_eq!(missing(&*system), None);
    let us = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/release")
        .join(crate::brain::program("mikuda"));
    let start = Instant::now();
    let program = ears_file(&*system).unwrap();
    let folder = whisper_folder(&*system).unwrap();
    let english = folder.join("ggml-base.en.bin");
    let whisper =
        whisper::Whisper::start(&*system, &program, &english, models::Language::English).unwrap();
    println!("Whisper is ready after {:?}", start.elapsed());
    for boy in [false, true] {
        let folder = voice_folder(&*system).unwrap();
        let mut kokoro = Kokoro::new(system.clone(), us.clone(), folder, boy);
        let start = Instant::now();
        kokoro.warm().unwrap();
        println!("The voice is ready after {:?}", start.elapsed());
        for (said, order) in [
            ("Hey Mikuda, open the calculator.", "calculator"),
            ("Hey Mikuda, scroll down.", "scroll down"),
            ("Hey Mikuda, switch to Figma.", "to figma"),
        ] {
            let start = Instant::now();
            let sound = kokoro.make(said).unwrap();
            let spoken = start.elapsed();
            // From 24,000 to 16,000 samples a second, in a quiet room.
            let heard = |n: usize| {
                let at = n * 3 / 2;
                let next = if n.is_multiple_of(2) { at } else { at + 1 };
                (sound[at] + sound.get(next).copied().unwrap_or(0.0)) / 2.0
            };
            let mut room = vec![0.0005; 16_000];
            room.extend((0..sound.len() * 2 / 3).map(heard));
            room.extend(vec![0.0005; 24_000]);
            let mut splitter = Splitter::default();
            let mut texts = Vec::new();
            for piece in room.chunks(crate::system::PIECE) {
                if splitter.push(piece) == Some(Step::End) {
                    let start = Instant::now();
                    let text = whisper
                        .write(splitter.sound(), &hint(["Figma".into()]))
                        .unwrap();
                    println!(
                        "boy {boy}: {said:?} made in {spoken:?}, heard as {text:?} in {:?}",
                        start.elapsed()
                    );
                    texts.push(text);
                }
            }
            assert_eq!(texts.len(), 1, "{texts:?}");
            let got = Ears::default().hear(&texts[0], How::default(), false, "", Duration::ZERO);
            let Some(heard::Voice::Command(got)) = got else {
                panic!("{said} became {texts:?}");
            };
            // It may hear "switched" for "switch", which a brain understands.
            assert!(got.to_lowercase().ends_with(order), "{got}");
        }
    }
}

#[test]
fn a_new_request_by_name_while_acting_changes_course_after_the_action() {
    let mut rig = rig(true);
    let ticket = rig.guard.begin(Source::User).unwrap();
    // An action runs.
    rig.guard.hands_off(ticket).unwrap();
    assert_eq!(
        rig.says("Hey Mikuda, no, dogs instead."),
        Some("no, dogs instead".into())
    );
    // The action in progress may finish; the bar says what comes.
    assert!(rig.guard.check(ticket).is_ok());
    assert_eq!(rig.panel.now().2.as_deref(), Some(wording::CHANGING));
    assert!(rig.guard.between_actions(ticket).is_err());
    assert!(rig.guard.changed_course(ticket));
    assert_eq!(rig.guard.state(), State::Ready);
}

/// Voice ID is on, and knows the voice at 0 degrees.
fn rig_with_id(wake: bool) -> (Rig, tempfile::TempDir) {
    let mut rig = rig(wake);
    let dir = install(&rig.desk);
    learn(&rig.voice.switches.id);
    rig.voice.switches.id.turn(true).unwrap();
    rig.tick();
    (rig, dir)
}

const STRANGER: Option<f32> = Some(90.0);
const MAYBE_ME: Option<f32> = Some(66.0);

#[test]
fn only_the_users_voice_may_ask() {
    let (mut rig, _dir) = rig_with_id(true);
    let request = rig.says("Hey Mikuda, open Figma.");
    assert_eq!(request.as_deref(), Some("open Figma"));
    rig.sound(QUIET, 500);
    for (who, note) in [
        (STRANGER, wording::ONLY_MINE),
        (MAYBE_ME, wording::NOT_SURE),
    ] {
        rig.who = who;
        assert_eq!(rig.says("Hey Mikuda, delete everything."), None);
        assert_eq!(rig.panel.told(), Some(note));
        assert_eq!(rig.guard.state(), State::Ready);
    }
    // Talk in the room that is not for Mikuda gets no answer at all.
    rig.says("We could open the window.");
    assert_eq!(rig.panel.told(), None);
}

#[test]
fn with_voice_id_off_nobodys_voice_is_looked_at() {
    let mut rig = rig(true);
    rig.who = STRANGER;
    assert!(rig.says("Hey Mikuda, open Figma.").is_some());
    assert!(rig.looked.is_empty());
}

#[test]
fn another_voice_changes_nothing_that_runs_or_is_paused() {
    let (mut rig, _dir) = rig_with_id(true);
    let ticket = rig.guard.begin(Source::User).unwrap();
    rig.who = STRANGER;
    assert_eq!(rig.says("Hey Mikuda, no, dogs instead."), None);
    assert!(rig.guard.check(ticket).is_ok(), "the work goes on");
    assert!(!rig.guard.changed_course(ticket));
    assert_eq!(rig.panel.now().2.as_deref(), Some(wording::ONLY_MINE));

    rig.desk.now_happens(user(Hand::Press {
        on_mikuda: false,
        at: (0, 0),
    }));
    rig.sound(QUIET, 10);
    assert_eq!(rig.guard.state(), State::Paused);
    assert_eq!(rig.says("Hey Mikuda, go on."), None);
    assert_eq!(rig.guard.state(), State::Paused);
    rig.who = Some(0.0);
    assert!(rig.says("Hey Mikuda, go on.").is_some());
}

#[test]
fn anyone_may_stop_it() {
    for words in ["Stop!", "Hey Mikuda, stop."] {
        // Also when no voice can be checked.
        for who in [STRANGER, MAYBE_ME, None] {
            let (mut rig, _dir) = rig_with_id(true);
            rig.guard.begin(Source::User).unwrap();
            rig.who = who;
            assert_eq!(rig.says(words), None);
            assert_eq!(rig.guard.state(), State::Stopped, "{words} {who:?}");
        }
    }
}

#[test]
fn anyone_may_silence_it_and_end_the_conversation() {
    let (mut rig, _dir) = rig_with_id(true);
    assert!(rig.says("Hey Mikuda, tell me a story.").is_some());
    rig.who = STRANGER;
    rig.answers("The door is open now. ");
    assert!(rig.mouth.busy());
    rig.hears = "is open now wait";
    rig.sound(SPEECH, 100);
    assert!(!rig.mouth.busy());
    rig.hears = "";
    rig.sound(QUIET, 80);
    assert_eq!(rig.guard.state(), State::Listening, "a follow-up");
    // A request in a follow-up needs the user's voice too.
    assert_eq!(rig.says("Open the calculator."), None);
    assert_eq!(rig.panel.told(), None, "not meant for Mikuda");
    assert_eq!(rig.says("Bye."), None);
    assert_eq!(rig.guard.state(), State::Ready);
}

#[test]
fn another_voice_does_not_take_the_users_turn() {
    let (mut rig, _dir) = rig_with_id(true);
    assert_eq!(rig.says("Hey Mikuda."), None);
    rig.who = STRANGER;
    assert_eq!(rig.says("Open the door."), None);
    assert_eq!(rig.panel.told(), Some(wording::ONLY_MINE));
    assert_eq!(rig.guard.state(), State::Listening);
    rig.who = Some(0.0);
    assert_eq!(rig.says("Open Figma.").as_deref(), Some("Open Figma"));
}

#[test]
fn a_check_that_never_comes_counts_as_no() {
    let (mut rig, _dir) = rig_with_id(true);
    rig.who = None;
    assert_eq!(rig.says("Hey Mikuda, open Figma."), None);
    assert_eq!(rig.panel.told(), None, "it still waits");
    // It comes late, but in time.
    rig.who = Some(0.0);
    rig.sound(QUIET, 2);
    assert_eq!(rig.requests.try_recv().unwrap(), "open Figma");

    rig.who = None;
    assert_eq!(rig.says("Hey Mikuda, open Notepad."), None);
    rig.sound(QUIET, 260);
    assert_eq!(rig.panel.told(), Some(wording::CANNOT_CHECK));
    rig.who = Some(0.0);
    rig.sound(QUIET, 10);
    assert!(rig.requests.try_recv().is_err(), "too late");
}

#[test]
fn a_stop_throws_away_what_is_still_being_checked() {
    let (mut rig, _dir) = rig_with_id(true);
    assert_eq!(rig.says("Hey Mikuda."), None);
    rig.who = None;
    assert_eq!(rig.says("Open Figma."), None);
    assert_eq!(rig.guard.state(), State::Listening);
    rig.guard.stop();
    rig.tick();
    rig.who = Some(0.0);
    rig.sound(QUIET, 10);
    assert!(rig.requests.try_recv().is_err());
}

#[test]
fn the_talk_key_needs_no_check() {
    let (mut rig, _dir) = rig_with_id(false);
    rig.who = STRANGER;
    rig.hears = "Open Notepad.";
    rig.keys.send(true).unwrap();
    rig.sound(SPEECH, 40);
    rig.keys.send(false).unwrap();
    rig.sound(QUIET, 15);
    assert_eq!(rig.requests.try_recv().unwrap(), "Open Notepad");
    assert!(rig.looked.is_empty());
}

#[test]
fn its_own_voice_is_left_out_of_the_check() {
    let (mut rig, _dir) = rig_with_id(true);
    rig.answers("A long story.");
    // Talking over each other, and then the user alone.
    rig.hears = "A long story.";
    rig.sound(SPEECH, 100);
    rig.loud.end();
    rig.hears = "story hey Mikuda open Figma";
    rig.sound(SPEECH, 100);
    rig.sound(QUIET, 50);
    assert_eq!(rig.requests.try_recv().unwrap(), "open Figma");
    let last = *rig.looked.last().unwrap();
    assert!(
        (80..=100).contains(&(last / crate::system::PIECE)),
        "{last}"
    );
}

#[test]
fn a_voice_is_learned_from_sentences_read_aloud() {
    let mut rig = rig(false);
    let _dir = install(&rig.desk);
    let id = |rig: &Rig| rig.voice.switches.id.view();
    rig.hears = "Hey Mikuda, delete everything.";
    rig.voice.switches.id.learn(false).unwrap();
    rig.sound(QUIET, 30);
    assert!(rig.open());
    assert_eq!(rig.guard.state(), State::Listening);
    // Too short, and then somebody else.
    rig.sound(SPEECH, 30);
    rig.sound(QUIET, 60);
    assert!(id(&rig)["note"].as_str().unwrap().contains("too short"));
    for n in 1..=6 {
        assert_eq!(id(&rig)["learning"]["number"], n);
        rig.sound(SPEECH, 100);
        rig.sound(QUIET, 60);
    }
    assert!(rig.voice.switches.id.learned());
    assert!(!rig.open(), "the microphone closes");
    assert_eq!(rig.guard.state(), State::Ready);
    // Nothing became text, and so no request.
    assert_eq!(rig.asked, 0);
    assert!(rig.requests.try_recv().is_err());
}

#[test]
fn learning_ends_by_esc_twice_by_work_and_by_itself() {
    let ends: [fn(&mut Rig); 4] = [
        |rig| rig.guard.stop(),
        |rig| {
            rig.guard.begin(Source::User).unwrap();
        },
        |rig| rig.keys.send(true).unwrap(),
        |rig| rig.sound(QUIET, 3100),
    ];
    for (n, end) in ends.into_iter().enumerate() {
        let mut rig = rig(false);
        let _dir = install(&rig.desk);
        rig.voice.switches.id.learn(false).unwrap();
        rig.sound(QUIET, 30);
        rig.sound(SPEECH, 100);
        rig.sound(QUIET, 60);
        assert!(rig.voice.switches.id.learning());
        end(&mut rig);
        rig.sound(QUIET, 3);
        assert!(!rig.voice.switches.id.learning(), "{n}");
        assert!(!rig.voice.switches.id.learned(), "{n}");
    }
}

/// The real model and library, but no microphone. Build first, then:
/// `cargo test -- --ignored real_model --nocapture`
#[test]
#[ignore = "needs the downloaded files, and some seconds"]
fn the_real_model_tells_two_voices_apart() {
    use mouth::Maker;
    use std::time::Instant;
    use who::Judge;

    let system: Arc<dyn System> = crate::system::shared();
    assert_eq!(who::ready(&*system), Ok(()));
    let us = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/release")
        .join(crate::brain::program("mikuda"));
    let folder = voice_folder(&*system).unwrap();
    let mut judge = Apart::new(system.clone(), us.clone(), folder.clone());
    let start = Instant::now();
    judge.warm().unwrap();
    println!("Voice ID is ready after {:?}", start.elapsed());
    assert!(judge.print(&[]).unwrap().is_empty());

    // It learns the girl, in a folder of the test.
    let (desk, _dir) = {
        let desk = Arc::new(Pretend::new());
        let dir = install(&desk);
        (desk, dir)
    };
    let id = VoiceId::load(desk);
    id.learn(false).unwrap();
    let mut voices =
        [false, true].map(|boy| Kokoro::new(system.clone(), us.clone(), folder.clone(), boy));
    let mut print = |voice: &mut Kokoro, words: &str| {
        let sound = voice.make(words).unwrap();
        // From 24,000 to 16,000 samples a second.
        let sound: Vec<f32> = (0..sound.len() * 2 / 3)
            .map(|n| (sound[n * 3 / 2] + sound[(n * 3).div_ceil(2).min(sound.len() - 1)]) / 2.0)
            .collect();
        let sound = spoken(&sound).to_vec();
        let start = Instant::now();
        let print = judge.print(&sound);
        println!(
            "{:.1} s checked in {:?}",
            sound.len() as f32 / 16e3,
            start.elapsed()
        );
        print
    };
    while let Some(sentence) = id.view()["learning"]["sentence"].as_str() {
        id.heard(print(&mut voices[0], sentence));
    }
    assert!(id.learned(), "{}", id.view());
    for words in [
        "Hey Mikuda, open the calculator.",
        "And what day is it today?",
    ] {
        assert_eq!(
            id.whose(print(&mut voices[0], words)),
            Verdict::Mine,
            "{words}"
        );
        assert_eq!(
            id.whose(print(&mut voices[1], words)),
            Verdict::Other,
            "{words}"
        );
    }
}

#[test]
fn the_chosen_microphone_is_opened_and_a_new_choice_reopens_it() {
    let mut rig = rig(true);
    let _dir = {
        let dir = tempfile::tempdir().unwrap();
        rig.desk.world().folder = Some(dir.path().to_owned());
        dir
    };
    rig.desk.world().microphones = vec![
        ("usual".into(), "Laptop".into()),
        ("usb".into(), "USB microphone".into()),
    ];
    // Only one that is there may be chosen.
    let desk = rig.desk.clone();
    let system = &*desk;
    assert!(settings::Settings::choose_microphone(system, "gone").is_err());
    assert_eq!(settings::Settings::microphone(system), None);
    settings::Settings::choose_microphone(system, "usb").unwrap();

    rig.sound(QUIET, 5);
    assert!(rig.open());
    let opened = rig.desk.world().opened_microphone;
    // Opened before the choice: it is opened again, with the new one.
    rig.voice.switches.reopen.store(true, Ordering::Relaxed);
    rig.sound(QUIET, 5);
    assert_eq!(rig.desk.world().opened_microphone, opened + 1);
    assert_eq!(rig.desk.world().microphone_device.as_deref(), Some("usb"));

    // Back to the usual one.
    settings::Settings::choose_microphone(system, "").unwrap();
    rig.voice.switches.reopen.store(true, Ordering::Relaxed);
    rig.sound(QUIET, 5);
    assert_eq!(rig.desk.world().microphone_device, None);
}

#[test]
fn in_writing_mode_every_sentence_is_written_and_a_name_still_calls() {
    let mut rig = rig(true);
    let on = |rig: &Rig| rig.voice.switches.writing.on();
    let now = rig.desk.world().clock;
    rig.voice.switches.writing.open("1", "notepad", now);
    for words in ["I am coming late.", "Bye."] {
        assert_eq!(rig.says(words), Some(writing::MARK.into()));
        assert_eq!(rig.voice.switches.writing.next().as_deref(), Some(words));
    }
    assert_eq!(rig.guard.state(), State::Listening);
    assert_eq!(rig.says("Hmm."), None);
    // A call by name is a request, and Whisper may write "here".
    let said = rig.says("Here Mikuda, dark mode.");
    assert_eq!(said.as_deref(), Some("dark mode"));
    assert!(on(&rig) && rig.voice.switches.writing.next().is_none());

    // While a video plays, its words are not written.
    rig.desk.world().others_playing = true;
    rig.sound(QUIET, 100);
    assert_eq!(rig.says("Buy now."), None);
    assert!(rig.voice.switches.writing.next().is_none());
    rig.desk.world().others_playing = false;
    rig.sound(QUIET, 400);

    // A plain "stop" ends it, and so does the Stop button.
    assert_eq!(rig.says("Stop."), None);
    assert!(!on(&rig));
    let now = rig.desk.world().clock;
    rig.voice.switches.writing.open("1", "notepad", now);
    rig.guard.stop();
    rig.tick();
    assert!(!on(&rig));
    assert_eq!(rig.says("Not meant for you."), None);
}

#[test]
fn writing_mode_ends_when_nothing_is_said_for_two_minutes() {
    let mut rig = rig(true);
    let now = rig.desk.world().clock;
    rig.voice.switches.writing.open("1", "notepad", now);
    rig.sound(QUIET, 5900);
    assert!(rig.voice.switches.writing.on());
    rig.sound(QUIET, 200);
    assert!(!rig.voice.switches.writing.on());
    assert_eq!(rig.panel.told(), Some(wording::WRITING_IDLE));
}

#[test]
fn only_the_users_voice_writes_when_voice_id_is_on() {
    let (mut rig, _dir) = rig_with_id(true);
    let now = rig.desk.world().clock;
    rig.voice.switches.writing.open("1", "notepad", now);
    rig.who = Some(90.0);
    assert_eq!(rig.says("Somebody else talks."), None);
    assert!(rig.voice.switches.writing.next().is_none());
    rig.who = Some(0.0);
    assert_eq!(rig.says("My own words."), Some(writing::MARK.into()));
}
