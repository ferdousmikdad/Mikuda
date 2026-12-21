//! Work in Photoshop through Mikuda's own script. See `docs/skills/script.md`
//! and `docs/describe/safety.md`, 12i.
//!
//! Mikuda opens one script for one piece of work. The script waits for plans
//! of named commands in a private folder, does them, and ends with the work.
//! It checks each command, and knows no other.

mod run;

#[cfg(test)]
mod tests;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
    thread,
    time::Duration,
};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::{
    guard::{Display, Guard, Source, State, Ticket, Trouble},
    settings,
    system::{AskBox, System},
};
use run::Run;

/// Changed only when the messages change.
const SPEAKS: u64 = 1;
/// SHA-256 of the script the user added with the skill.
const SETTING: &str = "photoshop_script";
/// "true" once the user let Mikuda press Yes on Photoshop's question.
const SAYS_YES: &str = "photoshop_yes";
/// Photoshop's question, word for word, and its buttons.
const QUESTION: &str = "You are about to load a JavaScript file. Are you sure you want to do \
                        this? To suppress this warning, add WarnRunningScripts 0 to the \
                        PSUserConfig.txt file in the Photoshop settings folder and restart \
                        Photoshop.";
const YES: &str = "Yes";
const NO: &str = "No";
/// How often it is looked for, how long the user may take to answer, and how
/// long it may stay after Yes was pressed.
const LOOKS: Duration = Duration::from_millis(250);
const ANSWERS: Duration = Duration::from_secs(180);
/// How long the script may take once the question is answered.
const AFTER: Duration = Duration::from_secs(30);
const STAYS: Duration = Duration::from_secs(3);
/// How long Photoshop may take to start our script, when it is open already
/// and when it must start first.
const STARTS: Duration = Duration::from_secs(12);
const COLD: Duration = Duration::from_secs(90);
/// No step takes longer. Removing a background can take a while.
const SILENT: Duration = Duration::from_secs(120);
/// Photoshop jumps in front a few times just after a script starts.
const JUMPS: Duration = Duration::from_secs(8);
const ENDS: Duration = Duration::from_secs(5);
/// A stopped script first ends the step it is in.
const LETS_GO: Duration = Duration::from_secs(20);
const TURN: Duration = Duration::from_millis(20);
pub const STEPS_AT_MOST: usize = 200;
/// The biggest file the user may give, and how many are kept.
pub const FILE_AT_MOST: usize = 30 * 1024 * 1024;
const FILES_AT_MOST: usize = 100;
/// What the bar shows while this work runs.
pub const NAME: &str = "Photoshop";

const NO_FOLDER: &str = "Work in Photoshop is not kept on this system.";
const CHANGED: &str = "Mikuda's Photoshop script is not the one that was added, so I do not open \
                       it. Delete the skill in Settings, Skills, and add it again.";
const OLDER: &str = "The Photoshop Expert skill and Mikuda do not fit together. Update both.";
const NOT_STARTED: &str = "Photoshop did not start my script, so nothing was made. Look whether a \
                           box is open in Photoshop, then say \"go on\".";
const ASKED_BEFORE: &str = "Photoshop already asks whether to run a script, and I did not open \
                            that one. Answer it, then say \"go on\".";
const PRESSED: &str = "✓ Pressed Yes in Photoshop, for my own script";
const ASKS_YES: &str = "Photoshop asks about my script. Click Yes";
const ASKS_SOMETHING: &str = "Photoshop is asking you something. Look at it";
const MAY_ASK: &str = "Photoshop may be asking you something. Look at it";
const GONE: &str = "My script in Photoshop ended, so I stopped.";
const UNKNOWN: &str = "Photoshop does not answer, and I cannot tell whether my last step worked, so \
                       I stopped. Please look at it.";
const STILL_OPEN: &str = "My script in Photoshop did not end, so I do not use the mouse.";
const BUSY: &str = "I am busy. Stop me first, or wait.";

#[derive(Clone, Default)]
struct Test {
    running: bool,
    good: bool,
    why: String,
    tried: usize,
    /// The Test's banner was made, and is open in Photoshop.
    banner: bool,
}

/// The maker's photo, for the Test's banner. The user agreed that it ships.
const MAKER: &[u8] = include_bytes!("../../assets/test/maker.jpg");
/// Its name in the script's folder while the Test runs.
const MAKER_FILE: &str = "mikuda-test-person.jpg";
/// Mikuda's own face, for the banner too.
const LOGO: &[u8] = include_bytes!("../../assets/test/logo.png");
const LOGO_FILE: &str = "mikuda-test-logo.png";

#[derive(Default)]
struct Inner {
    run: Option<Arc<Run>>,
    /// The script before that, until it said that it ended: what it made
    /// last is still to be heard.
    last: Option<Arc<Run>>,
    number: u64,
    /// Mikuda's documents as the script last told them, for the next time.
    mine: Value,
    test: Option<Test>,
    /// Why the last work ended, when it ended here.
    why: Option<String>,
}

pub struct Photoshop {
    guard: Arc<Guard>,
    inner: Mutex<Inner>,
}

/// What was seen of Photoshop's questions while a script starts.
#[derive(Default)]
struct Asking {
    /// The boxes that were open before. `None` where they cannot be read.
    before: Option<Vec<AskBox>>,
    looked: Option<Duration>,
    /// When the script was opened, or Yes was pressed.
    since: Duration,
    until: Duration,
    /// A question came with this work, and one is open now.
    seen: bool,
    open: bool,
    pressed: bool,
    told: bool,
}

impl Asking {
    fn opened(&mut self, now: Duration, waits: Duration) {
        (self.since, self.until) = (now, now + waits);
    }
}

/// Photoshop's own question before it runs a script, and no other. In
/// another language it is not known, so the user answers.
fn about_a_script(asked: &AskBox) -> bool {
    asked.words == QUESTION && asked.buttons == [NO, YES]
}

/// Whether the user let Mikuda press Yes on that question.
fn says_yes(system: &dyn System) -> bool {
    settings::get(system, SAYS_YES).as_deref() == Some("true")
}

/// Whether this program is Photoshop: "Photoshop" on Windows, "Adobe
/// Photoshop 2027" on a Mac.
pub fn is_it(app: &str) -> bool {
    crate::skills::plain_app(app) == "photoshop"
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// From now on this script may be opened. Only when the user adds the skill.
pub fn trust(system: &dyn System, script: &str) -> Result<(), String> {
    let sum = hex(&Sha256::digest(script.as_bytes()));
    settings::set(system, &[(SETTING, Some(sum))])
}

pub fn trusted(system: &dyn System, script: &str) -> bool {
    settings::get(system, SETTING).is_some_and(|sum| sum == hex(&Sha256::digest(script.as_bytes())))
}

/// A file name that the script accepts too.
fn plain_name(name: &str) -> Option<String> {
    let (stem, kind) = name.rsplit_once('.')?;
    let kind = kind.to_lowercase();
    if !matches!(kind.as_str(), "jpg" | "jpeg" | "png") {
        return None;
    }
    let stem: String = stem
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .take(60)
        .collect();
    let stem = stem.trim_matches('-');
    let stem = if stem.is_empty() { "picture" } else { stem };
    Some(format!("{stem}.{kind}"))
}

impl Photoshop {
    pub fn new(guard: Arc<Guard>) -> Arc<Self> {
        Arc::new(Self {
            guard,
            inner: Mutex::default(),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn system(&self) -> &dyn System {
        self.guard.system()
    }

    fn folder(&self) -> Result<PathBuf, String> {
        let folder = self.system().data_folder().ok_or(NO_FOLDER)?;
        Ok(folder.join("photoshop"))
    }

    /// Where the user's logo and photos are, and what the script saves.
    pub fn files_folder(&self) -> Result<PathBuf, String> {
        let folder = self.folder()?.join("files");
        fs::create_dir_all(&folder).map_err(|_| "I could not make my Photoshop folder.")?;
        Ok(folder)
    }

    /// The pictures the script can use, by name.
    pub fn files(&self) -> Vec<String> {
        let Ok(folder) = self.folder() else {
            return Vec::new();
        };
        let mut names: Vec<String> = fs::read_dir(folder.join("files"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| plain_name(name).as_ref() == Some(name))
            .take(FILES_AT_MOST)
            .collect();
        names.sort();
        names
    }

    /// Keep a copy of a logo or photo. Never replaces one. The name it got.
    pub fn add_file(&self, name: &str, bytes: &[u8]) -> Result<String, String> {
        let name = plain_name(name).ok_or("Only JPG and PNG pictures.")?;
        let jpeg = bytes.starts_with(&[0xff, 0xd8, 0xff]);
        let png = bytes.starts_with(b"\x89PNG\r\n\x1a\n");
        if bytes.len() > FILE_AT_MOST || !(jpeg || png) || png != name.ends_with(".png") {
            return Err("That is not a JPG or PNG picture of at most 30 MB.".into());
        }
        if self.files().len() >= FILES_AT_MOST {
            return Err("There are too many files. Remove some first.".into());
        }
        let folder = self.files_folder()?;
        let (stem, kind) = name.rsplit_once('.').unwrap_or((&name, "jpg"));
        for number in 1..=FILES_AT_MOST + 1 {
            let free = match number {
                1 => name.clone(),
                _ => format!("{stem}-{number}.{kind}"),
            };
            let file = fs::File::create_new(folder.join(&free));
            let Ok(mut file) = file else { continue };
            return match std::io::Write::write_all(&mut file, bytes) {
                Ok(()) => Ok(free),
                Err(_) => {
                    let _ = fs::remove_file(folder.join(&free));
                    Err("I could not save it.".into())
                }
            };
        }
        Err("I could not save it.".into())
    }

    /// Remove Mikuda's copy. The user's own file is somewhere else.
    pub fn remove_file(&self, name: &str) -> Result<(), String> {
        if !self.files().iter().any(|known| known == name) {
            return Err("That file is not there any more.".into());
        }
        fs::remove_file(self.files_folder()?.join(name))
            .map_err(|_| "I could not remove it.".into())
    }

    /// Whether a design of Mikuda's was made since Mikuda started.
    pub fn has_design(&self) -> bool {
        self.lock()
            .mine
            .as_array()
            .is_some_and(|mine| !mine.is_empty())
    }

    /// Whether the script of this work is open, so Photoshop is busy.
    pub fn open(&self, ticket: Ticket) -> bool {
        self.lock()
            .run
            .as_ref()
            .is_some_and(|run| run.ticket == ticket)
    }

    /// Stop the script and remember it, as it tells what is there when it ends.
    fn put_away(&self) {
        let mut inner = self.lock();
        if let Some(run) = inner.run.take() {
            run.stop();
            inner.last = Some(run);
        }
    }

    /// Hear the end of the script before, so "go on" knows its document and
    /// two scripts are never open together.
    fn settle(&self, ticket: Ticket) -> Result<(), Trouble> {
        let Some(run) = self.lock().last.take() else {
            return Ok(());
        };
        let until = self.system().now() + LETS_GO;
        while self.system().now() < until {
            self.guard.check(ticket)?;
            match run.hear() {
                Some(mut said) => {
                    if said["mine"].is_array() {
                        self.lock().mine = said["mine"].take();
                    }
                    if said["ended"] == true {
                        break;
                    }
                }
                None => self.system().sleep(TURN),
            }
        }
        Ok(())
    }

    /// Open the script and wait until it says hello. Photoshop comes in front
    /// for that; then the user's own window comes back.
    fn start(&self, ticket: Ticket, script: &str) -> Result<Arc<Run>, Trouble> {
        let system = self.system();
        if !trusted(system, script) {
            return Err(Trouble::Refused(CHANGED.into()));
        }
        let files = self.files_folder().map_err(Trouble::Refused)?;
        let folder = self.folder().map_err(Trouble::Refused)?;
        let front = system.front().filter(|front| !is_it(&front.app));
        let here = system.windows().iter().any(|window| is_it(&window.app));
        let mut asking = Asking {
            before: system.photoshop_asks(),
            ..Asking::default()
        };
        if asking.before.iter().flatten().any(about_a_script) {
            self.gave_up(ticket, ASKED_BEFORE);
            return Err(Trouble::Ended);
        }
        // A start can get lost when the user changes the app at that moment,
        // so it is tried twice, but only where it can be seen that Photoshop
        // asks nothing. The first one is told to do nothing.
        let tries = if here && asking.before.is_some() {
            2
        } else {
            1
        };
        for _ in 0..tries {
            let mine = self.lock().mine.clone();
            let mut run = Run::new(&self.guard, ticket, &folder, &files, script, &mine)
                .map_err(Trouble::Refused)?;
            self.guard.check(ticket)?;
            system
                .open_photoshop(&run.script())
                .map_err(Trouble::Refused)?;
            asking.opened(system.now(), if tries == 2 { STARTS } else { COLD });
            while system.now() < asking.until {
                self.guard.check(ticket)?;
                let Some(said) = run.hear() else {
                    self.look_for_question(ticket, &mut asking)?;
                    system.sleep(TURN);
                    continue;
                };
                if said["speaks"].as_u64() != Some(SPEAKS) {
                    return Err(Trouble::Refused(OLDER.into()));
                }
                // From here on a hand in Photoshop is the user's wish.
                self.guard.design_started(ticket)?;
                run.back = front.map(|front| (front.id, system.now() + JUMPS));
                self.give_back(ticket, &run);
                return Ok(Arc::new(run));
            }
            // Opened again, it would ask again.
            if asking.seen {
                break;
            }
        }
        self.gave_up(ticket, NOT_STARTED);
        Err(Trouble::Ended)
    }

    /// While the script has not started: whether Photoshop asks something.
    /// Yes is pressed only as `safety.md` 12i, 12 says. Else the user is told.
    fn look_for_question(&self, ticket: Ticket, asking: &mut Asking) -> Result<(), Trouble> {
        let system = self.system();
        let now = system.now();
        if asking.looked.is_some_and(|at| now < at + LOOKS) {
            return Ok(());
        }
        asking.looked = Some(now);
        let Some(before) = &asking.before else {
            // It cannot be read here, so it is only said that it may ask.
            if !asking.told && now >= asking.since + STARTS {
                asking.told = true;
                self.guard.tell(ticket, MAY_ASK);
            }
            return Ok(());
        };
        // A busy Photoshop gives no answer. That says nothing.
        let Some(mut open) = system.photoshop_asks() else {
            return Ok(());
        };
        open.retain(|asked| !before.contains(asked));
        if open.is_empty() {
            if asking.open {
                asking.open = false;
                asking.until = now + AFTER;
            }
            return Ok(());
        }
        if !asking.seen {
            asking.until = now + ANSWERS;
        }
        (asking.seen, asking.open) = (true, true);
        if let [asked] = open.as_slice()
            && about_a_script(asked)
            && !asking.pressed
            && says_yes(system)
        {
            self.guard
                .send_design(ticket, || system.answer_photoshop(asked, YES))?;
            asking.pressed = true;
            asking.since = now;
            self.guard.tell(ticket, PRESSED);
        } else if !asking.told && (!asking.pressed || now >= asking.since + STAYS) {
            asking.told = true;
            let known = open.iter().all(about_a_script);
            self.guard
                .tell(ticket, if known { ASKS_YES } else { ASKS_SOMETHING });
        }
        Ok(())
    }

    /// End the work and say why, also to the Test.
    fn gave_up(&self, ticket: Ticket, why: &str) {
        self.lock().why = Some(why.into());
        self.guard.give_up(ticket, why);
    }

    /// Photoshop jumped in front by itself: the user's window comes back.
    fn give_back(&self, ticket: Ticket, run: &Run) {
        let Some((id, until)) = &run.back else { return };
        let system = self.system();
        if system.now() < *until
            && !self.guard.design_touched(ticket)
            && system.front().is_some_and(|front| is_it(&front.app))
        {
            system.window(crate::system::WindowAction::Show, id);
        }
    }

    /// Run a plan, and wait for its end. `seen` hears about each step that
    /// is done. Nothing is sent once the work is over, and then the script
    /// ends.
    pub fn plan(
        &self,
        ticket: Ticket,
        script: &str,
        steps: &[Value],
        seen: impl FnMut(Value),
    ) -> Result<Value, Trouble> {
        self.ask(ticket, script, json!({"do": "plan", "steps": steps}), seen)
    }

    fn ask(
        &self,
        ticket: Ticket,
        script: &str,
        mut message: Value,
        seen: impl FnMut(Value),
    ) -> Result<Value, Trouble> {
        let open = self.lock().run.clone().filter(|run| run.ticket == ticket);
        let run = match open {
            Some(run) => run,
            None => {
                self.put_away();
                self.settle(ticket)?;
                let run = self.start(ticket, script)?;
                self.lock().run = Some(run.clone());
                run
            }
        };
        let number = {
            let mut inner = self.lock();
            inner.number += 1;
            inner.number
        };
        message["number"] = number.into();
        message["work"] = ticket.into();
        let done = self.ask_now(ticket, &run, number, &message, seen);
        if done.is_err() {
            self.put_away();
        }
        done
    }

    fn ask_now(
        &self,
        ticket: Ticket,
        run: &Run,
        number: u64,
        message: &Value,
        mut seen: impl FnMut(Value),
    ) -> Result<Value, Trouble> {
        let system = self.system();
        let mut written = Ok(());
        self.guard
            .send_design(ticket, || written = run.say(message))?;
        if written.is_err() {
            return Err(Trouble::Refused("I could not reach my script.".into()));
        }
        let mut last = system.now();
        let mut looked = last;
        loop {
            self.guard.check(ticket)?;
            if system.now().saturating_sub(looked) >= Duration::from_millis(200) {
                looked = system.now();
                self.give_back(ticket, run);
            }
            let why = match run.hear() {
                Some(said) if said["ended"] == true => GONE,
                Some(mut said) => {
                    last = system.now();
                    if said["number"].as_u64() != Some(number) {
                        continue;
                    }
                    if said["mine"].is_array() {
                        self.lock().mine = said["mine"].take();
                    }
                    if said["result"].is_object() {
                        return Ok(said["result"].take());
                    }
                    seen(said["step"].take());
                    continue;
                }
                None if system.now().saturating_sub(last) >= SILENT => UNKNOWN,
                None => {
                    system.sleep(TURN);
                    continue;
                }
            };
            self.gave_up(ticket, why);
            return Err(Trouble::Ended);
        }
    }

    /// End the script, so Photoshop is free again. An error if it is not
    /// sure that it ended.
    pub fn close(&self, ticket: Ticket) -> Result<(), Trouble> {
        let Some(run) = self.lock().run.take() else {
            return Ok(());
        };
        let system = self.system();
        let sent = run.say(&json!({"do": "bye"}));
        let until = system.now() + ENDS;
        while sent.is_ok() && system.now() < until {
            self.guard.check(ticket)?;
            match run.hear() {
                Some(said) if said["ended"] == true => return Ok(()),
                Some(_) => {}
                None => system.sleep(TURN),
            }
        }
        Err(Trouble::Refused(STILL_OPEN.into()))
    }

    /// Photoshop's window, in front, for the user to see the design.
    pub fn show(&self) {
        let system = self.system();
        if let Some(window) = system.windows().iter().find(|w| is_it(&w.app)) {
            system.window(crate::system::WindowAction::Show, &window.id);
        }
    }

    /// The Test button: the script tries every command in a document of its
    /// own and closes it. Goes on beside; `view` tells how it went.
    pub fn test(self: &Arc<Self>, display: Arc<dyn Display>, script: String) -> Result<(), String> {
        if matches!(self.guard.state(), State::Running | State::Asking) {
            return Err(BUSY.into());
        }
        let ticket = self.guard.begin(Source::User)?;
        self.guard.only_design(ticket).map_err(|why| match why {
            Trouble::Refused(why) => why,
            Trouble::Ended => BUSY.into(),
        })?;
        self.lock().why = None;
        self.lock().test = Some(Test {
            running: true,
            ..Test::default()
        });
        display.site(NAME);
        display.step(&crate::live::now(None, "Testing every command"));
        let ours = self.clone();
        // With no photo, the test still tries every command.
        let pictures: Vec<PathBuf> = self
            .files_folder()
            .ok()
            .map(|folder| {
                [(MAKER_FILE, MAKER), (LOGO_FILE, LOGO)]
                    .into_iter()
                    .map(|(name, bytes)| (folder.join(name), bytes))
                    .filter(|(file, bytes)| fs::write(file, bytes).is_ok())
                    .map(|(file, _)| file)
                    .collect()
            })
            .unwrap_or_default();
        let message = if pictures.len() == 2 {
            json!({"do": "test", "person": MAKER_FILE, "logo": LOGO_FILE})
        } else {
            json!({"do": "test"})
        };
        thread::spawn(move || {
            let mut tried = std::collections::BTreeSet::new();
            let mut banner = false;
            let done = ours.ask(ticket, &script, message, |step| {
                if let Some(name) = step["do"].as_str()
                    && tried.insert(name.to_owned())
                {
                    display.step(&crate::live::now(None, &step_words(name)));
                }
            });
            let (good, why) = match done {
                Ok(result) if result["good"] == true => {
                    banner = result["banner"] == true;
                    (true, String::new())
                }
                Ok(result) => {
                    let why = result["why"].as_str();
                    let why = why.unwrap_or("Not every command was tried.");
                    (false, why.chars().take(300).collect())
                }
                Err(Trouble::Refused(why)) => (false, why),
                Err(Trouble::Ended) => {
                    let why = ours.lock().why.take();
                    let paused = ours.guard.state() == State::Paused;
                    (false, why.unwrap_or_else(|| ended_why(paused).into()))
                }
            };
            let _ = ours.close(ticket);
            for file in &pictures {
                let _ = fs::remove_file(file);
            }
            display.note(&if good && banner {
                format!(
                    "Photoshop test: everything works, {} commands. Your banner is open in \
                     Photoshop.",
                    tried.len()
                )
            } else if good {
                format!(
                    "Photoshop test: everything works, {} commands.",
                    tried.len()
                )
            } else {
                format!("Photoshop test: not everything works. {why}")
            });
            ours.lock().test = Some(Test {
                running: false,
                good,
                why,
                tried: tried.len(),
                banner,
            });
            ours.guard.finish(ticket);
        });
        Ok(())
    }

    /// Whether Mikuda may press Yes on Photoshop's question. Only by a real
    /// click in Settings.
    pub fn set_yes(&self, on: bool) -> Result<(), String> {
        settings::set(self.system(), &[(SAYS_YES, on.then(|| "true".into()))])
    }

    /// How it stands, for Settings.
    pub fn view(&self) -> Value {
        let files = self.files();
        let inner = self.lock();
        json!({
            "files": files,
            "yes": says_yes(self.system()),
            "canYes": self.system().photoshop_asks().is_some(),
            "test": inner.test.as_ref().map(|test| json!({
                "running": test.running,
                "good": test.good,
                "why": test.why,
                "tried": test.tried,
                "banner": test.banner,
            })),
        })
    }
}

/// A command, in a few plain words for the bar while the test runs.
fn step_words(command: &str) -> String {
    let words = match command {
        "document.new" => "Making a new document",
        "photo.place" => "Placing the photo",
        "photo.cutout" => "Cutting out the photo",
        "photo.match" => "Matching the light",
        "photo.edges" => "Cleaning the edges",
        "effect.glass" => "Making the glass box",
        "text.add" | "text.change" => "Writing the words",
        "layer.blur" => "Blurring",
        "style.set" => "Adding glow and shadows",
        "document.picture" => "Looking at the design",
        "document.save_copy" | "document.export" => "Saving a test copy",
        other => return format!("Trying {other}"),
    };
    words.into()
}

/// Why a test ended that the guard ended: the user's own click or key in
/// Photoshop hands it back to them.
fn ended_why(paused: bool) -> &'static str {
    if paused {
        "You clicked or typed in Photoshop, so I stopped and left it to you. Keep your hands off \
         Photoshop until the test is done. If Photoshop asks something, answer it, then press \
         Test again."
    } else {
        "It was stopped."
    }
}

/// Folders of work that is over. A script that starts late finds nothing.
fn sweep(folder: &Path) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with("run-") {
            let _ = fs::write(entry.path().join("stop"), b"");
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}
