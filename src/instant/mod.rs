//! Commands that need no model: what they mean, and doing them through the
//! same safety rules as everything else. See
//! `docs/describe/instant-and-direct.md`.

pub mod actions;
pub mod bangla;
pub mod direct;
pub mod everyday;
pub mod files;
pub mod repeat;
pub mod said;
pub mod timers;
pub mod words;

use std::{
    sync::{
        Arc, Mutex, MutexGuard, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc::{RecvTimeoutError, channel},
    },
    thread,
    time::Duration,
};

use crate::{
    act::{self, Action, Request},
    finder::{self, Finder, Searched},
    guard::{Guard, Ticket, Trouble},
    system::{Launch, Media, System, Volume, WindowAction},
    trail::{self, Trail, Want, What},
};
use actions::{Kept, Undone};
use files::Ask;
use timers::Timers;
use words::{Around, Command, Side};

/// Asked of the user when a clear command may not be done here.
pub const NOT_ALLOWED: &str = "I understood, but I am not allowed to use this computer yet.";
/// How long stopped file work may take to finish its current file.
const FINISHING: Duration = Duration::from_secs(10);
/// How long a window gets to close before the answer says it may be waiting.
const CLOSING: Duration = Duration::from_secs(1);
/// How often the brain may look again for one repeat.
const MOST_FIXES: u32 = 3;
/// At most this many things go to the Recycle Bin with no question.
const QUIET_RECYCLE: usize = 20;

pub enum Order {
    Timer(timers::Ask),
    Command(Command),
}

impl Order {
    /// Whether this uses the screen, the files, the mouse or the keyboard.
    pub fn acts(&self) -> bool {
        matches!(self, Self::Command(command) if command.acts())
    }
}

fn refused<T>(why: &str) -> Result<T, Trouble> {
    Err(Trouble::Refused(why.into()))
}

/// Does saved steps once, each through every check, as a brain's would be.
/// `Err` when the work is over or a step did not work.
pub type Player = Arc<dyn Fn(Ticket, &[serde_json::Value]) -> Result<(), Trouble> + Send + Sync>;

/// A repeat on its way, or paused by the user's hand.
#[derive(Clone)]
struct Going {
    repeat: repeat::Repeat,
    done: u32,
    /// Wait before the first round: the brain just did one.
    rest_first: bool,
    /// How often the brain looked again after the steps stopped working.
    fixes: u32,
    /// The steps came from the brain and were not repeated well yet.
    fresh: bool,
    /// Time it ran before this run.
    used: Duration,
    /// The app it works in, from its first round.
    app: Option<String>,
    /// Esc twice since the pause forgets it.
    stops: u64,
}

pub struct Instant {
    guard: Arc<Guard>,
    system: Arc<dyn System>,
    apps: Arc<OnceLock<Vec<(String, Launch)>>>,
    kept: Arc<Mutex<Kept>>,
    timers: Arc<Timers>,
    /// How to undo what the last file action did, for the history.
    fresh: Mutex<Option<Undone>>,
    began: Mutex<Option<Duration>>,
    /// A file action is still finishing.
    busy: Arc<AtomicBool>,
    /// A repeat the user's hand paused.
    paused: Mutex<Option<Going>>,
    /// What Watch mode noted, for "open my last project".
    trail: Option<Arc<Trail>>,
    /// The names of the user's files, for "find my cv".
    finder: Option<Arc<Finder>>,
    /// Does the steps of a harder repeat.
    player: Option<Player>,
    /// A harder repeat whose steps stopped working, waiting for the brain to
    /// look again, and why they stopped.
    failed: Mutex<Option<(Going, String)>>,
    /// The window the user themself was in last, and where the last request
    /// ended. A request that starts where the last one ended was not moved by
    /// the user, so their own place stays the older one.
    home: Mutex<Option<Place>>,
    ended: Mutex<Option<Place>>,
    /// Asked in this request: go back there once the task is done.
    returns: Mutex<Option<Place>>,
}

/// A window the user was in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub id: String,
    pub app: String,
}

/// How long the next screen may take to slide in.
const SLIDE: Duration = Duration::from_millis(1500);
const SETTLES: Duration = Duration::from_millis(500);

impl Instant {
    /// The list of apps is read beside, as it takes a moment.
    pub fn new(guard: Arc<Guard>, system: Arc<dyn System>, timers: Arc<Timers>) -> Self {
        let apps = Arc::new(OnceLock::new());
        {
            let (apps, system) = (apps.clone(), system.clone());
            thread::spawn(move || {
                let _ = apps.set(system.apps());
            });
        }
        Self {
            guard,
            system,
            apps,
            kept: Arc::default(),
            timers,
            busy: Arc::default(),
            fresh: Mutex::default(),
            began: Mutex::default(),
            paused: Mutex::default(),
            trail: None,
            finder: None,
            player: None,
            failed: Mutex::default(),
            home: Mutex::default(),
            ended: Mutex::default(),
            returns: Mutex::default(),
        }
    }

    /// With a way to do saved steps, for harder repeats.
    pub fn with_player(mut self, player: Player) -> Self {
        self.player = Some(player);
        self
    }

    /// With what Watch mode noted.
    pub fn with_trail(mut self, trail: Arc<Trail>) -> Self {
        self.trail = Some(trail);
        self
    }

    /// With the list of the user's files.
    pub fn with_finder(mut self, finder: Arc<Finder>) -> Self {
        self.finder = Some(finder);
        self
    }

    /// "Forget everything" deletes it too.
    pub fn forget_trail(&self) {
        if let Some(trail) = &self.trail {
            trail.clear();
        }
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// What the request means, if it is a whole, clear command.
    pub fn understand(&self, request: &str) -> Option<Order> {
        // A clear Bangla command is read as the English one.
        let english = bangla::english(request);
        if english.is_none() && bangla::is_banglish(request) {
            return None;
        }
        let request = english.as_deref().unwrap_or(request);
        // Another way to say a short command.
        let usual = said::usual(&words::words(request));
        let request = usual.as_deref().unwrap_or(request);
        if let Some(trail) = &self.trail
            && let Some(want) = trail::asked(&words::words(request))
        {
            return Some(Order::Command(self.reopening(trail, want)));
        }
        if self.finder.is_some()
            && let Some(query) = finder::asked(&words::words(request))
        {
            return Some(Order::Command(Command::Find(query)));
        }
        // Before timers: "set a timer for scroll every 10s" is a repeat.
        if let Some(read) = repeat::parse(&words::words(request)) {
            return Some(Order::Command(match read {
                Ok(repeat) => Command::Repeat(repeat),
                Err(why) => Command::Say(why),
            }));
        }
        if let Some(ask) = timers::parse(&words::words(request)) {
            return Some(Order::Timer(ask));
        }
        let plain = words::words(request);
        if let Some(asked) = everyday::read(&plain)
            && let Some(command) = self.everyday(&asked)
        {
            return Some(Order::Command(command));
        }
        self.around(|around| words::parse(request, around))
            .map(Order::Command)
    }

    /// `None` where this computer cannot do it, so the brain may try.
    fn everyday(&self, asked: &everyday::Everyday) -> Option<Command> {
        match asked {
            everyday::Everyday::Sound(to) => Some(Command::Sound(*to)),
            everyday::Everyday::Song(song) => Some(match everyday::button(*song, &*self.system)? {
                Ok(button) => Command::Song(button),
                Err(why) => Command::Say(why),
            }),
            told => everyday::told(told, &*self.system).map(Command::Say),
        }
    }

    /// The sound of the computer, and the new level to say.
    fn sound(&self, ticket: Ticket, to: Volume) -> Result<String, Trouble> {
        self.guard.check(ticket)?;
        let Some(level) = self.system.volume(to) else {
            return refused("I cannot change the sound of this computer.");
        };
        Ok(match to {
            Volume::Mute => "The sound is off.".into(),
            Volume::Unmute => "The sound is on.".into(),
            _ => format!("The volume is {level} percent."),
        })
    }

    fn song(&self, ticket: Ticket, button: Media) -> Result<String, Trouble> {
        self.guard.check(ticket)?;
        if self.system.media(button) {
            Ok(words::done(&Command::Song(button)))
        } else {
            refused("The music app did not let me do that.")
        }
    }

    /// What to open again from what Watch mode noted. Titles and addresses
    /// are only shown and opened, never read as orders.
    fn reopening(&self, trail: &Trail, want: Want) -> Command {
        let Some(visit) = trail.last(want) else {
            let why = if !trail::on(&*self.system) && trail.count() == 0 {
                "Watch mode is off, so I do not know what you worked on. Turn it on in Settings, Privacy."
            } else {
                match want {
                    Want::Video => "I have not seen you watch a video yet.",
                    Want::Page => "I have not seen you on a web page yet.",
                    Want::Project | Want::Any => "I have not seen you work on anything yet.",
                }
            };
            return Command::Say(why.into());
        };
        let label = visit.label();
        match &visit.what {
            What::File(path) => Command::Reopen {
                path: path.clone(),
                label,
            },
            What::Page(address) => Command::Open {
                launch: Launch::Website(address.clone()),
                label,
            },
            What::App => {
                let apps = self.apps.get().map_or(&[][..], Vec::as_slice);
                match trail::app_launch(&visit, apps) {
                    Some(launch) => Command::Open { launch, label },
                    None => Command::Say(format!(
                        "Last you worked in {label}, but I cannot find it in the Start menu."
                    )),
                }
            }
        }
    }

    /// Open a file Watch mode noted, if it is still there. As any open: a
    /// file that can start a program asks first.
    fn reopen(&self, ticket: Ticket, path: std::path::PathBuf) -> Result<String, Trouble> {
        if self.system.files().is_none() {
            return refused("Opening files is not built on this system yet.");
        }
        if self.busy.load(Ordering::Relaxed) {
            return refused("I am still finishing the last file action.");
        }
        let name = actions::names([&path].into_iter());
        if !path.exists() {
            return refused(&format!(
                "{name} is not there any more, so I did not open it."
            ));
        }
        let plan = actions::Plan::new(actions::Op::Open(vec![path]), format!("Opened {name}."));
        self.carry_out(ticket, plan, true)
    }

    /// Find a file by its name in Mikuda's own list, and show the best one
    /// selected in its folder, so "open it" or "delete it" can follow.
    fn find(&self, ticket: Ticket, query: finder::Query) -> Result<String, Trouble> {
        let Some(finder) = self.finder.clone() else {
            return refused("Finding files is not built here.");
        };
        if self.system.files().is_none() || self.system.search_folders().is_empty() {
            return refused("Finding files is not built on this system yet.");
        }
        let what = query.in_words();
        let searched = self.beside(ticket, false, move |_| finder.search(&query))?;
        let found = match searched {
            Searched::NotYet => {
                return Ok(
                    "I am still making the list of your files. Ask again in a minute.".into(),
                );
            }
            Searched::Found(found) => found,
        };
        let Some(best) = found.first() else {
            return Ok(format!("I found nothing named \"{what}\" in your files."));
        };
        let place = |path: &std::path::Path| {
            path.parent()
                .and_then(std::path::Path::file_name)
                .map_or_else(String::new, |folder| folder.to_string_lossy().into_owned())
        };
        let name = actions::names([&best.path].into_iter());
        let mut done = format!("Found {name} in {}.", place(&best.path));
        let others: Vec<String> = found[1..]
            .iter()
            .map(|other| {
                format!(
                    "{} ({})",
                    actions::names([&other.path].into_iter()),
                    place(&other.path)
                )
            })
            .collect();
        if !others.is_empty() {
            done += &format!(" Also: {}.", others.join(", "));
        }
        done += " Say \"open it\" or \"delete it\".";
        let plan = actions::Plan::new(actions::Op::Reveal(best.path.clone()), done);
        self.carry_out(ticket, plan, true)
    }

    /// The app a longer request begins with, and its name.
    pub fn first_app(&self, request: &str) -> Option<(Action, String)> {
        self.around(|around| words::first_app(request, around))
    }

    fn around<T>(&self, read: impl FnOnce(&Around) -> T) -> T {
        let windows = self.system.windows();
        read(&Around {
            apps: self.apps.get().map_or(&[], Vec::as_slice),
            windows: &windows,
            main_key: self.system.main_key(),
            can_undo: self.kept().can_undo(self.system.now()),
            can_continue: self.can_continue(),
            desktop: self.system.files().is_some(),
        })
    }

    /// When the last command began to act, after waiting for hands off.
    pub fn began(&self) -> Option<Duration> {
        *self.began.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn set_began(&self, at: Option<Duration>) {
        *self.began.lock().unwrap_or_else(|e| e.into_inner()) = at;
    }

    /// Do it. The answer is what to tell the user.
    pub fn run(&self, ticket: Ticket, order: Order) -> Result<String, Trouble> {
        self.fresh().take();
        self.set_began(None);
        match order {
            Order::Timer(ask) => Ok(self.timers.handle(ask)),
            Order::Command(Command::Say(answer)) => Ok(answer),
            Order::Command(Command::Sound(to)) => self.sound(ticket, to),
            Order::Command(Command::Song(button)) => self.song(ticket, button),
            Order::Command(Command::File(ask)) => self.files(ticket, ask),
            Order::Command(Command::Reopen { path, .. }) => self.reopen(ticket, path),
            Order::Command(Command::Find(query)) => self.find(ticket, query),
            Order::Command(Command::Repeat(repeat)) => {
                self.drop_failed();
                self.repeat(
                    ticket,
                    Going {
                        done: u32::from(repeat.first_done),
                        rest_first: repeat.first_done,
                        fixes: 0,
                        fresh: repeat.first_done,
                        repeat,
                        used: Duration::ZERO,
                        app: None,
                        stops: 0,
                    },
                )
            }
            Order::Command(Command::Continue) => {
                // Taken first: the lock must be free while it runs.
                let paused = self.paused().take();
                match paused {
                    Some(going) => self.repeat(ticket, going),
                    None => refused("There is no repeat to go on with."),
                }
            }
            Order::Command(command) => self.act(ticket, command),
        }
    }

    fn paused(&self) -> MutexGuard<'_, Option<Going>> {
        self.paused.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A paused repeat that "continue" can go on with. Esc twice forgets it.
    fn can_continue(&self) -> bool {
        let mut paused = self.paused();
        if paused
            .as_ref()
            .is_some_and(|going| going.stops != self.guard.stops())
        {
            *paused = None;
        }
        paused.is_some()
    }

    /// What to tell the user when the hand paused a repeat.
    pub fn paused_note(&self) -> Option<String> {
        let paused = self.paused();
        let going = paused.as_ref()?;
        Some(format!(
            "Paused after {}. Say or type \"continue\" to go on.",
            plural(going.done)
        ))
    }

    /// Again and again, with no model. Each round checks that the same app is
    /// in front, and counts as a new request, so the same action may come
    /// back. Risky steps were refused when it was understood.
    fn repeat(&self, ticket: Ticket, mut going: Going) -> Result<String, Trouble> {
        *self.paused() = None;
        let started = self.system.now();
        let result = self.rounds(ticket, &mut going, started);
        going.used += self.system.now().saturating_sub(started);
        if let Some((failed, _)) = self.failed_lock().as_mut() {
            failed.used = going.used;
        }
        if matches!(result, Err(Trouble::Ended))
            && self.guard.state() == crate::guard::State::Paused
        {
            going.stops = self.guard.stops();
            *self.paused() = Some(going);
        }
        result
    }

    fn failed_lock(&self) -> MutexGuard<'_, Option<(Going, String)>> {
        self.failed.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Why the steps of the last harder repeat stopped working, if the brain
    /// should look again.
    pub fn failed_why(&self) -> Option<String> {
        self.failed_lock().as_ref().map(|(_, why)| why.clone())
    }

    /// The brain could not help: the repeat is over.
    pub fn drop_failed(&self) {
        self.failed_lock().take();
    }

    /// Go on with the repeat whose steps stopped working, with the steps the
    /// brain just did once more. That counts as a round.
    pub fn resume_with(
        &self,
        ticket: Ticket,
        steps: Vec<serde_json::Value>,
    ) -> Result<String, Trouble> {
        let Some((mut going, _)) = self.failed_lock().take() else {
            return refused("There is no repeat to go on with.");
        };
        going.repeat.step = repeat::Step::Saved(steps);
        going.done += 1;
        going.fixes += 1;
        going.fresh = true;
        going.rest_first = true;
        self.repeat(ticket, going)
    }

    fn rounds(
        &self,
        ticket: Ticket,
        going: &mut Going,
        started: Duration,
    ) -> Result<String, Trouble> {
        let guard = &self.guard;
        let repeat = going.repeat.clone();
        let what = &repeat.what;
        if going.rest_first {
            // The brain just did the first round, in the app in front now.
            going.rest_first = false;
            if going.app.is_none() {
                going.app = self
                    .system
                    .front()
                    .filter(|front| !self.system.is_ours(front))
                    .map(|front| front.app);
            }
            guard.step(
                ticket,
                &format!(
                    "Repeating: {what} {} · {} done",
                    repeat.every_in_words(),
                    going.done
                ),
            );
            self.rest(ticket, &repeat)?;
        }
        loop {
            let ran = going.used + self.system.now().saturating_sub(started);
            if going.done >= repeat.times || ran >= repeat.longest {
                return Ok(format!("Done: {what}, {}.", plural(going.done)));
            }
            guard.hands_off(ticket)?;
            if going.app.is_none() {
                act::leave_own(guard, ticket)?;
            }
            let front = self.system.front();
            if front
                .as_ref()
                .is_some_and(|front| self.system.is_ours(front))
            {
                return refused("My own window is in front, so I did not repeat anything.");
            }
            let app = front.map(|front| front.app);
            match (&going.app, &app) {
                (None, _) => going.app = app.clone(),
                (Some(was), Some(now)) if was == now => {}
                (Some(was), _) => {
                    return refused(&format!(
                        "{was} is not in front any more, so I stopped after {}.",
                        plural(going.done)
                    ));
                }
            }
            if self.began().is_none() {
                self.set_began(Some(self.system.now()));
            }
            guard.new_round(ticket)?;
            match &repeat.step {
                repeat::Step::Scroll(steps) => self.scroll(ticket, *steps)?,
                repeat::Step::Keys(keys) => self.one(ticket, Action::Keys(keys.clone()), "")?,
                repeat::Step::Saved(steps) => {
                    let Some(play) = &self.player else {
                        return refused("Repeating learned steps is not built here.");
                    };
                    match play(ticket, steps) {
                        // Steps that worked before: the brain may look again.
                        Err(Trouble::Refused(why)) if !going.fresh && going.fixes < MOST_FIXES => {
                            let why = why.trim_end().to_string();
                            *self.failed_lock() = Some((going.clone(), why.clone()));
                            return Ok(format!(
                                "{why} After {}, I am asking the brain to look again.",
                                plural(going.done)
                            ));
                        }
                        Err(Trouble::Refused(why)) => {
                            return refused(&format!(
                                "{} So I stopped after {}.",
                                why.trim_end(),
                                plural(going.done)
                            ));
                        }
                        other => other?,
                    }
                }
            }
            going.done += 1;
            going.fresh = false;
            guard.step(
                ticket,
                &format!(
                    "Repeating: {what} {} · {} done",
                    repeat.every_in_words(),
                    going.done
                ),
            );
            self.rest(ticket, &repeat)?;
        }
    }

    /// The time between two rounds.
    fn rest(&self, ticket: Ticket, repeat: &repeat::Repeat) -> Result<(), Trouble> {
        let mut random = [0_u8; 8];
        let _ = getrandom::fill(&mut random);
        self.guard
            .wait(ticket, repeat.pause(u64::from_le_bytes(random)))
    }

    /// Scroll the middle of the window in front.
    fn scroll(&self, ticket: Ticket, steps: i32) -> Result<(), Trouble> {
        let shot = act::look(&self.guard, ticket)?.shot;
        let area = shot.front.as_ref().map_or(shot.monitor.area, |f| f.area);
        let (x, y) = area.middle();
        let (x, y) = shot.monitor.part(x, y);
        let at = (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0));
        let request = Request {
            action: Action::Scroll { at, steps },
            shot: shot.id,
            reason: String::new(),
        };
        act::run_unseen(&self.guard, ticket, &request)
    }

    /// One action, on the newest picture, with every check.
    fn one(&self, ticket: Ticket, action: Action, reason: &str) -> Result<(), Trouble> {
        let seen = act::look(&self.guard, ticket)?;
        let request = Request {
            action,
            shot: seen.shot.id,
            reason: reason.into(),
        };
        // Nobody reads the picture after it, so it is not waited for.
        act::run_unseen(&self.guard, ticket, &request)
    }

    /// The user's window now, never one of Mikuda's.
    pub fn place(&self) -> Option<Place> {
        let front = self.system.front();
        if let Some(front) = front.filter(|front| !self.system.is_ours(front)) {
            return Some(Place {
                id: front.id,
                app: front.app,
            });
        }
        let window = self.system.windows().into_iter().find(|w| w.front)?;
        Some(Place {
            id: window.id,
            app: window.app,
        })
    }

    fn put(slot: &Mutex<Option<Place>>, place: Option<Place>) {
        *slot.lock().unwrap_or_else(|e| e.into_inner()) = place;
    }

    /// A request starts here. If the user came here themself, "go back to my
    /// screen" means this place from now on.
    pub fn starts(&self) -> Option<Place> {
        let here = self.place();
        let ended = self.ended.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if here.is_some() && here != ended {
            Self::put(&self.home, here.clone());
        }
        here
    }

    /// The request is over, wherever that is.
    pub fn ends(&self) {
        Self::put(&self.returns, None);
        Self::put(&self.ended, self.place());
    }

    /// Go back to `to` once this request is done.
    pub fn return_to(&self, to: Option<Place>) {
        Self::put(&self.returns, to);
    }

    /// The task is done: go back, if this request asked for it. Only a
    /// window is shown, nothing is pressed.
    pub fn come_back(&self, ticket: Ticket) {
        let to = self
            .returns
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if let Some(to) = to
            && self.place().as_ref() != Some(&to)
            && self.guard.check(ticket).is_ok()
        {
            self.system.window(WindowAction::Show, &to.id);
        }
    }

    /// What shows now, to see whether the screen changed.
    fn shown(&self) -> (Option<String>, Vec<String>) {
        let windows = self.system.windows().into_iter();
        (
            self.system.front().map(|front| front.id),
            windows
                .filter(|window| !window.elsewhere)
                .map(|window| window.id)
                .collect(),
        )
    }

    fn other_screen(&self, ticket: Ticket, side: Side) -> Result<String, Trouble> {
        if side == Side::Back {
            return self.back_home(ticket);
        }
        let Some(keys) = self.system.screen_keys(side == Side::Next) else {
            return refused("Going to another screen is not built on this system yet.");
        };
        let before = self.shown();
        self.one(ticket, Action::Keys(keys.into()), "")?;
        let until = self.system.now() + SLIDE;
        while self.shown() == before {
            if self.system.now() >= until {
                return refused(&format!(
                    "The screen did not change. Maybe there is none on that side, or the \
                     shortcut {keys} is off in the system's keyboard settings."
                ));
            }
            self.guard.wait(ticket, Duration::from_millis(60))?;
        }
        // Both screens are seen while it slides; the app is right after that.
        self.guard.wait(ticket, SETTLES)?;
        Ok(match self.place() {
            Some(place) => format!("Now in {}.", place.app),
            None => "Now on an empty desktop.".into(),
        })
    }

    fn back_home(&self, ticket: Ticket) -> Result<String, Trouble> {
        let home = self.home.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let Some(home) = home else {
            return refused("I did not move you to another screen, so I have none to go back to.");
        };
        if self.place().as_ref() == Some(&home) {
            return Ok(format!("You are in {} already.", home.app));
        }
        let windows = self.system.windows();
        // The same window, or another of its app if that one was closed.
        let found = windows
            .iter()
            .find(|window| window.id == home.id)
            .or_else(|| windows.iter().find(|window| window.app == home.app));
        let Some(found) = found else {
            return refused(&format!("{} has no window open any more.", home.app));
        };
        let action = Action::Window {
            action: WindowAction::Show,
            id: found.id.clone(),
        };
        self.one(ticket, action, "")?;
        Ok(format!("Back in {}.", home.app))
    }

    fn act(&self, ticket: Ticket, command: Command) -> Result<String, Trouble> {
        let guard = &self.guard;
        let done = words::done(&command);
        guard.hands_off(ticket)?;
        self.set_began(Some(self.system.now()));
        if command.needs_window() {
            act::leave_own(guard, ticket)?;
        }
        match command {
            Command::Scroll(steps) => {
                let shot = act::look(guard, ticket)?.shot;
                let area = shot.front.as_ref().map_or(shot.monitor.area, |f| f.area);
                let (x, y) = area.middle();
                let (x, y) = shot.monitor.part(x, y);
                let at = (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0));
                let request = Request {
                    action: Action::Scroll { at, steps },
                    shot: shot.id,
                    reason: String::new(),
                };
                act::run_unseen(guard, ticket, &request)?;
            }
            Command::Screen(side) => return self.other_screen(ticket, side),
            Command::Keys(keys) => self.one(ticket, Action::Keys(keys), "")?,
            Command::Type(text) => self.one(ticket, Action::Type(text), "")?,
            Command::Open { launch, label } => self.one(ticket, Action::Open(launch), &label)?,
            Command::Window { action, id, .. } => {
                self.one(
                    ticket,
                    Action::Window {
                        action,
                        id: id.clone(),
                    },
                    "",
                )?;
                if action == WindowAction::Close {
                    return Ok(self.closed(ticket, &[id], done));
                }
            }
            Command::Quit { ids, .. } => {
                for id in &ids {
                    let action = Action::Window {
                        action: WindowAction::Close,
                        id: id.clone(),
                    };
                    self.one(ticket, action, "")?;
                }
                return Ok(self.closed(ticket, &ids, done));
            }
            Command::Say(_)
            | Command::File(_)
            | Command::Reopen { .. }
            | Command::Find(_)
            | Command::Repeat(_)
            | Command::Sound(_)
            | Command::Song(_)
            | Command::Continue => {}
        }
        Ok(done)
    }

    /// The app may ask about unsaved work first, so look whether it closed.
    fn closed(&self, ticket: Ticket, ids: &[String], done: String) -> String {
        let open = || {
            self.system
                .windows()
                .iter()
                .any(|window| ids.contains(&window.id))
        };
        let until = self.system.now() + CLOSING;
        while open() && self.system.now() < until {
            if self.guard.wait(ticket, Duration::from_millis(100)).is_err() {
                break;
            }
        }
        if open() {
            "I asked it to close. It may be waiting for you, to save first.".into()
        } else {
            done
        }
    }

    /// Run `work` beside, and keep listening to the guard. When the work ends
    /// early, `finish` waits for it to stop at a safe place.
    fn beside<T: Send + 'static>(
        &self,
        ticket: Ticket,
        finish: bool,
        work: impl FnOnce(&AtomicBool) -> T + Send + 'static,
    ) -> Result<T, Trouble> {
        let stop = Arc::new(AtomicBool::new(false));
        let (send, result) = channel();
        {
            let stop = stop.clone();
            thread::spawn(move || {
                let _ = send.send(work(&stop));
            });
        }
        loop {
            match result.recv_timeout(Duration::from_millis(10)) {
                Ok(value) => return Ok(value),
                Err(RecvTimeoutError::Timeout) if self.guard.is_over(ticket) => {
                    stop.store(true, Ordering::Relaxed);
                    if finish {
                        let _ = result.recv_timeout(FINISHING);
                    }
                    return Err(Trouble::Ended);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return refused("That went wrong."),
            }
        }
    }

    fn files(&self, ticket: Ticket, ask: Ask) -> Result<String, Trouble> {
        self.fresh().take();
        if self.system.files().is_none() {
            return refused("File actions are not built on this system yet.");
        }
        if self.busy.load(Ordering::Relaxed) {
            return refused("I am still finishing the last file action.");
        }
        let plan = if ask == Ask::Undo {
            match self.kept().undo(self.system.now()) {
                Some(plan) => plan,
                None => return refused("There is nothing to undo."),
            }
        } else {
            let system = self.system.clone();
            let found = self.beside(ticket, false, move |_| {
                let windows = system.windows();
                let files = system.files().ok_or("File actions are not built here.")?;
                files::prepare(&ask, &windows, files)
            })?;
            found.map_err(Trouble::Refused)?
        };
        self.carry_out(ticket, plan, true)
    }

    /// Take back a task from the history, with the same checks and Confirm
    /// as a spoken "undo".
    pub fn undo_from_history(&self, ticket: Ticket, undone: &Undone) -> Result<String, Trouble> {
        self.fresh().take();
        if self.system.files().is_none() {
            return refused("File actions are not built on this system yet.");
        }
        if self.busy.load(Ordering::Relaxed) {
            return refused("I am still finishing the last file action.");
        }
        let mut plan = undone.plan().map_err(Trouble::Refused)?;
        plan.undoes = self.kept().number_of(&undone.undo);
        self.carry_out(ticket, plan, false)
    }

    /// Recycle what a job suggested, after the job, with Confirm as always.
    pub fn recycle(
        &self,
        ticket: Ticket,
        files: Vec<std::path::PathBuf>,
    ) -> Result<String, Trouble> {
        self.fresh().take();
        if self.system.files().is_none() {
            return refused("File actions are not built on this system yet.");
        }
        if self.busy.load(Ordering::Relaxed) {
            return refused("I am still finishing the last file action.");
        }
        let done = format!("Moved {} to the Recycle Bin.", actions::names(files.iter()));
        // What a job chose to recycle always asks: the brain chose it, not the user.
        self.carry_out(
            ticket,
            actions::Plan::new(actions::Op::Trash(files), done),
            false,
        )
    }

    fn fresh(&self) -> MutexGuard<'_, Option<Undone>> {
        self.fresh.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// How to undo what the last run did to files, for the history. Only
    /// set when that run ended while it was still waited for.
    pub fn take_undone(&self) -> Option<Undone> {
        self.fresh().take()
    }

    /// `said` is true when the user's own words asked for exactly this.
    fn carry_out(
        &self,
        ticket: Ticket,
        plan: actions::Plan,
        said: bool,
    ) -> Result<String, Trouble> {
        let touched = plan.touches();
        let before = actions::look(&touched);
        // Files the Recycle Bin can give back are recycled with no question.
        let quiet = said && plan.asks() && self.takes_back(&plan.op);
        let (question, asks, undoes) = (plan.question(), plan.asks() && !quiet, plan.undoes);
        let done = plan.done.clone();
        let number = self.kept().keep(plan);
        if asks {
            act::confirm(&self.guard, ticket, &question)?;
        }
        // Exactly what was shown runs, and only on the files as they were.
        if actions::look(&touched) != before {
            return refused("The files changed, so I did not do it.");
        }
        let Some(plan) = self.kept().take(&number) else {
            return refused("That action is no longer waiting.");
        };
        self.guard.check(ticket)?;
        self.busy.store(true, Ordering::Relaxed);
        let (system, kept, busy) = (self.system.clone(), self.kept.clone(), self.busy.clone());
        let result = self.beside(ticket, true, move |stop| {
            let mut outcome = match system.files() {
                Some(files) => actions::perform(plan.op, files, &|| stop.load(Ordering::Relaxed)),
                None => actions::Outcome {
                    undo: None,
                    result: Err("File actions are not built here.".into()),
                },
            };
            let undone = kept.lock().unwrap_or_else(|e| e.into_inner()).record(
                system.now(),
                undoes,
                &mut outcome,
            );
            busy.store(false, Ordering::Relaxed);
            (outcome.result, undone)
        })?;
        // Even what failed half way can be undone.
        let (result, undone) = result;
        *self.fresh() = undone;
        match result {
            Ok(note) if quiet => Ok(format!("{done}{note} Say \"undo\" to bring it back.")),
            Ok(note) => Ok(format!("{done}{note}")),
            Err(why) => Err(Trouble::Refused(why)),
        }
    }

    /// Up to 20 things, all on a drive whose Recycle Bin can give them back:
    /// recycled with no question (safety.md section 7, 2026-12-20). More, or on
    /// a USB or network drive, still asks.
    fn takes_back(&self, op: &actions::Op) -> bool {
        matches!(op, actions::Op::Trash(files)
            if (1..=QUIET_RECYCLE).contains(&files.len())
                && files.iter().all(|file| self.system.recycle_bin_here(file)))
    }
}

#[cfg(test)]
mod tests;

fn plural(times: u32) -> String {
    if times == 1 {
        "1 time".into()
    } else {
        format!("{times} times")
    }
}
