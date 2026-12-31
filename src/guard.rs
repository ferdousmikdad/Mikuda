//! The one place that decides the state, and the only way to the mouse and
//! keyboard. See `docs/describe/safety.md`.
//!
//! Everything that happens arrives in the [`Inbox`]. The guard reads it before
//! every single thing it sends, under the same lock, so nothing can be pressed
//! after a stop.

use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use crate::{
    character::fun::Fun,
    input::{Button, Input, Key},
    said::{Said, What},
    screen::{Monitor, Rect},
    sight::Eyes,
    system::{Front, System},
};

/// Two presses of Esc this close together stop everything.
const ESC_TWICE: Duration = Duration::from_millis(400);
/// A hand that moved further than this has taken over.
const MOVED: i64 = 6;
/// Small moves are added up over this long.
const MOVE_WINDOW: Duration = Duration::from_millis(300);
/// A button in the app window counts this soon after a real press.
const PRESSED_LATELY: Duration = Duration::from_millis(1500);
/// How long a question waits for Confirm.
pub const QUESTION_TIME: Duration = Duration::from_secs(10);
/// The same in Background, where the user is busy with something else.
pub const QUESTION_TIME_BEHIND: Duration = Duration::from_secs(30);
/// Yes counts only after the question was shown this long: time to read it.
pub const READ_FIRST: Duration = Duration::from_millis(400);
/// After the user's last key, Tab says yes only this much later. Until then
/// it may belong to what they were typing.
const TYPED_LATELY: Duration = Duration::from_secs(1);
/// Quiet hands needed before work starts, and the longest wait for them.
const QUIET: Duration = Duration::from_millis(300);
const QUIET_AT_MOST: Duration = Duration::from_millis(2500);
/// The hands at the computer must be still for so long before the phone may
/// have the mouse and keyboard.
const PHONE_WAITS: Duration = Duration::from_secs(3);
const PHONE_HAND: &str = "Somebody uses your computer, so your phone lets go.";
const PHONE_STOPPED: &str = "Stopped on your computer.";
const PHONE_ENDED: &str = "Your phone does not control this computer.";
const PHONE_BLIND: &str =
    "I cannot see the mouse and keyboard there, so your phone may not use them.";
const PHONE_REFUSED: &str = "Your computer did not take it.";
/// How many screenshots stay usable.
const SHOTS: usize = 16;
/// The 4th same action in a row is refused.
const SAME_AT_MOST: u32 = 3;
/// More unread events than this means the watcher cannot be trusted.
#[allow(dead_code)] // Only the watchers use it, and Mac and Linux have none yet.
const INBOX_AT_MOST: usize = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Ready,
    /// Hearing the user, or waiting for the next words.
    Listening,
    Running,
    Asking,
    Paused,
    Typing,
    Stopped,
}

/// Whose input it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // Some are first used by a later phase.
pub enum Whose {
    /// A real hand.
    User,
    /// Sent by Mikuda.
    Mikuda,
    /// Sent by some other program. Neither pauses nor confirms.
    Program,
}

/// What a watcher saw. It never says which key, except Esc, and Tab while a
/// question waits for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // Only the watchers use it, and Mac and Linux have none yet.
pub enum Hand {
    EscDown,
    EscUp,
    /// Some other key was pressed.
    Key,
    /// Tab, pressed alone while a question waits for it. The app in front
    /// did not get it.
    Tab,
    /// A mouse button was pressed, here. Guide uses the place to see that
    /// the user clicked what it points at.
    Press {
        on_mikuda: bool,
        at: (i32, i32),
    },
    Scroll,
    Move {
        dx: i32,
        dy: i32,
    },
}

/// A button on Mikuda's own window.
#[allow(dead_code)] // Some are first used by a later phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Confirm(u64),
    Cancel(u64),
    Stop,
}

/// Who asks for work or for a resume.
#[allow(dead_code)] // Some are first used by a later phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The user's own click, key, voice or typing.
    User,
    Model,
    Tool,
}

/// What Mikuda's add-on says about its own Chrome window, in Background.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Browser {
    /// The user brought it to the front: they take over.
    Front,
    /// The user closed it.
    Closed,
    /// The user pressed Cancel on Chrome's own bar.
    Cancelled,
    /// The add-on or Chrome is gone.
    Lost,
}

#[allow(dead_code)] // Some are first used by a later phase.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// For this piece of work only.
    Browser(Ticket, Browser),
    Hand {
        from: Whose,
        what: Hand,
        at: Duration,
    },
    Click {
        from: Whose,
        press: Press,
        at: Duration,
    },
    /// A watcher stopped or fell behind.
    Lost,
    Resume(Source),
}

impl Event {
    /// What is handled first when several things arrive at once.
    fn rank(&self) -> u8 {
        match self {
            Self::Lost => 0,
            Self::Hand { .. } | Self::Browser(..) => 1,
            Self::Click { .. } => 2,
            Self::Resume(_) => 3,
        }
    }
}

/// Where watchers and windows put what happened. Adding never waits for work.
#[derive(Clone, Default)]
pub struct Inbox(Arc<Mutex<Vec<Event>>>);

impl Inbox {
    #[allow(dead_code)] // Only the watchers use it, and Mac and Linux have none yet.
    pub fn push(&self, event: Event) {
        let mut events = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if events.len() < INBOX_AT_MOST {
            events.push(event);
        } else if events.last() != Some(&Event::Lost) {
            events.push(Event::Lost);
        }
    }

    pub fn take(&self) -> Vec<Event> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

/// Mikuda's own window with Stop and Confirm. Every method must return at once:
/// a stuck window must never hold up a stop.
pub trait Display: Send + Sync {
    /// Whether a Confirm button can be shown at all.
    fn can_ask(&self) -> bool;
    /// Show the question. False if it could not be shown.
    fn ask(&self, number: u64, asked: &Asked) -> bool;
    /// What the user asked for, when work on it starts. The bar makes its
    /// title from it.
    fn title(&self, _request: &str) {}
    /// Work ended: drop the question, the drawings and the queued voice, and
    /// show Mikuda's windows again if they were hidden.
    fn clear(&self);
    /// Work ended well. What was said and drawn may stay for a while.
    fn finished(&self) {
        self.clear();
    }
    /// Show the answer as far as it has come. Replaces the last one.
    fn say(&self, _words: &str) {}
    /// The same, but only to read, never spoken.
    fn note(&self, words: &str) {
        self.say(words);
    }
    /// What Mikuda is doing now, in a few words, from `live`. Shown, never
    /// spoken.
    fn step(&self, _words: &str) {}
    /// Add a drawing, or with `None` remove them all. False if it could not
    /// be shown.
    fn draw(&self, _drawing: Option<Drawing>) -> bool {
        false
    }
    /// Tell the user something went wrong. One plain sentence.
    fn problem(&self, what: &str);
    /// Mikuda is about to act at these places. `area` is what is at the
    /// first one. True if one of Mikuda's windows is in the way and will let
    /// the click through.
    fn aim(&self, _places: &[(i32, i32)], _area: Option<Rect>) -> bool {
        false
    }
    /// Show only and Guide point at this area without acting, with an
    /// outline that is amber when the step is risky. `None` hides it.
    fn point(&self, _at: Option<(Rect, bool)>) {}
    /// A sentence of a lesson: shown, and spoken when Mikuda speaks.
    fn teach(&self, words: &str) {
        self.step(words);
    }
    /// Whether something is still being spoken.
    fn speaking(&self) -> bool {
        false
    }
    /// "Now do it" beside the answer, after something was only shown.
    fn offer(&self, _on: bool) {}
    /// The names of what can be pressed, each beside its thing. An empty
    /// list hides them.
    fn tags(&self, _tags: &[crate::tags::Tag]) {}
    /// The site Mikuda works on in Background. The bar shows it all the time.
    fn site(&self, _name: &str) {}
    /// The agent that does this work from now on, by its name, when it is not
    /// Mikuda: only once it really starts.
    fn agent(&self, _name: &str) {}
    /// Show a fun face for a while. Only the look changes.
    fn play(&self, _fun: Fun) {}
}

/// A question, and where it belongs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asked<'a> {
    pub what: &'a str,
    /// It is about the place that was just aimed at, so it may show there.
    pub here: bool,
    /// A real press of Tab will do too, if the question shows there.
    pub tab: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Circle,
    Box,
    Arrow,
    Words,
    /// A small name beside a thing, filling its box.
    Tag,
}

/// Something shown on the screen to point the user to it. In real pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    pub shape: Shape,
    /// One corner, where an arrow starts, or the top left of words.
    pub from: (i32, i32),
    /// The other corner, or where an arrow points.
    pub to: (i32, i32),
    pub words: String,
}

/// How things stand, for the character, bar and cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub state: State,
    pub run: Ticket,
    /// When something was last sent, in this piece of work.
    pub acted: Option<Duration>,
    /// When and where the mouse was last clicked.
    pub clicked: Option<(Duration, (i32, i32))>,
    /// When work last ended well.
    pub done: Option<Duration>,
    /// Background: the work is in Mikuda's own Chrome window.
    pub behind: bool,
    /// How long a question waits for Confirm in this work.
    pub question_time: Duration,
}

/// What was on the screen when a screenshot was taken.
#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub monitor: Monitor,
    pub monitors: Vec<Monitor>,
    pub front: Option<Front>,
    /// Why nothing of the screen may be shown, if it may not.
    pub hidden: Option<String>,
    /// A closer look: only this part of the monitor, as places on the screen.
    pub part: Option<Rect>,
}

impl Shot {
    /// What its picture shows, as places on the screen.
    pub fn area(&self) -> Rect {
        self.part.unwrap_or(self.monitor.area)
    }

    /// The place on the screen of a point in its picture.
    pub fn place(&self, at: (f32, f32)) -> (i32, i32) {
        self.area().place(at.0, at.1)
    }

    /// The point in its picture of a place on the screen.
    pub fn point(&self, (x, y): (i32, i32)) -> (f32, f32) {
        self.area().part(x, y)
    }
}

/// Why something was not done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Not done, and the work goes on. Says why.
    Refused(String),
    /// The work is over: stopped, paused, replaced or broken.
    Ended,
}

/// How much a hand counts while work runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Care {
    /// An action runs: everything in section 3 of safety.md takes over.
    Full,
    /// The brain thinks between two actions. Moving the mouse is fine then;
    /// keys, clicks and scrolling still take over.
    Between,
    /// Nothing on the screen was used yet, so the user may go on working.
    /// Stop and Esc twice still end it.
    Talking,
}

/// The number of one piece of work. Old numbers are refused.
pub type Ticket = u64;

/// One time the phone was given the mouse and keyboard. Old numbers are
/// refused.
pub type Grip = u64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Held {
    Key(Key),
    Button(Button),
}

impl Held {
    fn up(self) -> Input {
        match self {
            Self::Key(key) => Input::KeyUp(key),
            Self::Button(button) => Input::ButtonUp(button),
        }
    }
}

struct Question {
    number: u64,
    until: Duration,
    yes: bool,
    /// Tab may say yes too.
    tab: bool,
    /// Since when it can be read beside the target.
    shown: Option<Duration>,
}

const WORDS_ONLY: &str = "This work may only answer, not use the computer.";
const ONLY_POINTS: &str = "Show only and Guide never use the mouse or keyboard.";
const ONLY_BEHIND: &str = "Background never uses your mouse, keyboard or screen.";
const ONLY_DESIGNS: &str = "Mikuda's script works in Photoshop now, so the mouse, keyboard and \
                            screen are not used. To use them, end it with {\"finish\": true}.";
const NO_BAR: &str = "Mikuda's bar cannot be shown, so nothing runs in Photoshop.";
const NOT_DESIGN: &str = "Only work in Photoshop may use its script.";
/// After a touch, how long until the window it brought up is in front.
const TOUCH_SETTLES: Duration = Duration::from_millis(80);
const NOBODY: &str = "The person is not here now, so this risky step is not done. Leave it, do the \
                      rest, and say in your answer what waits for them.";
const LEFT_AT_MOST: usize = 20;
const NOT_BEHIND: &str = "Only Background works in Mikuda's own Chrome window.";
/// Most of the user's hands kept while pointing.
const SEEN_AT_MOST: usize = 256;

/// What two actions share when they count as the same.
#[derive(Clone, Debug)]
pub struct Sameness {
    pub what: String,
    /// Parts of the picture, for anything done at a place.
    pub at: Option<(f32, f32)>,
}

impl Sameness {
    fn matches(&self, other: &Self) -> bool {
        const CLOSE: f32 = 0.008;
        self.what == other.what
            && match (self.at, other.at) {
                (Some(a), Some(b)) => (a.0 - b.0).abs() < CLOSE && (a.1 - b.1).abs() < CLOSE,
                (a, b) => a == b,
            }
    }
}

struct Inner {
    state: State,
    run: Ticket,
    /// Keys and buttons now down. Kept here, outside the work, so they can be
    /// let go even if the work dies.
    held: Vec<Held>,
    /// A release failed and is still being tried.
    stuck: bool,
    question: Option<Question>,
    questions: u64,
    shots: VecDeque<Shot>,
    shot_count: u64,
    last_same: Option<(Sameness, u32)>,
    /// What the user's own words ordered, for this work only.
    said: Said,
    /// Waiting for the hands to come off: nothing counts as a takeover yet.
    settling: bool,
    care: Care,
    /// This work may only answer: nothing can be looked at or sent.
    words_only: bool,
    last_hand: Option<Duration>,
    /// When a real hand last pressed a key or a mouse button.
    last_press: Option<Duration>,
    /// Whether the watcher has ever reported any key or mouse event at all.
    heard_any: bool,
    /// When a real hand last pressed a key.
    last_key: Option<Duration>,
    /// When Tab counts, as the watcher was last told.
    tab_told: Option<(Duration, Duration)>,
    esc_down: bool,
    last_esc: Option<Duration>,
    moves: VecDeque<(Duration, i32, i32)>,
    acted: Option<Duration>,
    clicked: Option<(Duration, (i32, i32))>,
    done: Option<Duration>,
    /// The state from before the user started typing.
    before_typing: State,
    /// The same for listening.
    before_listening: State,
    /// The user changed course: the action in progress finishes, then the
    /// work ends.
    winding: bool,
    /// The last work that ended because the user changed course.
    changed: Option<Ticket>,
    /// Show only or Guide: this work only points. Nothing is ever sent, and
    /// the user's hands are free.
    pointing: bool,
    /// Background: this work happens in Mikuda's own Chrome window. Nothing
    /// is ever sent to the computer, and the user's hands are free.
    behind: bool,
    /// Nobody is there to say yes: every question is a no, at once.
    alone: bool,
    /// What such work would have asked.
    left: Vec<String>,
    /// The user let the brain see the whole screen, for this work only.
    everything: bool,
    /// The same as `behind`, but in Photoshop through Mikuda's script. `behind` is true
    /// too. Only a touch in Photoshop pauses it.
    designing: bool,
    /// The first and the last time the user pressed or scrolled somewhere
    /// since the front app was last looked at, while designing.
    touched: Option<(Duration, Duration)>,
    /// The script runs. Before that Photoshop came in front by itself, so a
    /// hand there was not meant for it.
    design_runs: bool,
    /// What the user's hands did while this work points, for Guide. Kinds
    /// only: never which key.
    seen: VecDeque<(Duration, Hand)>,
    /// How many times everything was stopped. A job beside the work hears it.
    stops: u64,
    /// The user's phone has the mouse and keyboard: which time that is, and
    /// how often it was given.
    phone: Option<Grip>,
    grips: Grip,
    /// What the phone holds down.
    phone_held: Vec<Held>,
    last_phone: Option<Duration>,
    /// Why the phone lost it last.
    phone_lost: &'static str,
}

/// Things to tell the display, after the lock is let go.
#[derive(Default)]
struct Tell {
    clear: bool,
    /// The work ended well, so what it said may stay for a while.
    finished: bool,
    problem: Option<&'static str>,
}

pub struct Guard {
    system: Arc<dyn System>,
    display: Arc<dyn Display>,
    inbox: Inbox,
    inner: Mutex<Inner>,
    /// One of the `try` commands, which test what `Abilities` still says "no" to.
    trial: bool,
    /// A job runs beside the work.
    beside: AtomicBool,
    /// "Watch me" runs: the user works, and Mikuda only watches.
    learning: AtomicBool,
    /// What a brain may see: see `sight`.
    pub eyes: Eyes,
    /// The work this one is a part of, when helpers work side by side.
    whole: Option<(Arc<Guard>, Ticket)>,
}

impl Guard {
    pub fn new(system: Arc<dyn System>, display: Arc<dyn Display>) -> Self {
        Self {
            system,
            display,
            trial: false,
            eyes: Eyes::default(),
            whole: None,
            inbox: Inbox::default(),
            inner: Mutex::new(Inner {
                state: State::Ready,
                run: 0,
                held: Vec::new(),
                stuck: false,
                question: None,
                questions: 0,
                shots: VecDeque::new(),
                shot_count: 0,
                last_same: None,
                said: Said::default(),
                settling: false,
                care: Care::Full,
                words_only: false,
                last_hand: None,
                last_press: None,
                heard_any: false,
                last_key: None,
                tab_told: None,
                esc_down: false,
                last_esc: None,
                moves: VecDeque::new(),
                acted: None,
                clicked: None,
                done: None,
                before_typing: State::Ready,
                before_listening: State::Ready,
                winding: false,
                changed: None,
                pointing: false,
                behind: false,
                alone: false,
                left: Vec::new(),
                everything: false,
                designing: false,
                touched: None,
                design_runs: false,
                seen: VecDeque::new(),
                stops: 0,
                phone: None,
                grips: 0,
                phone_held: Vec::new(),
                last_phone: None,
                phone_lost: PHONE_ENDED,
            }),
            beside: AtomicBool::new(false),
            learning: AtomicBool::new(false),
        }
    }

    /// A guard for one of up to 255 helpers that work side by side, as a part
    /// of this work of `whole`. It can only ever work in a Chrome window of its
    /// own, nobody can say yes to it, and it ends when the whole ends.
    pub fn part_of(whole: Arc<Guard>, ticket: Ticket, lane: u8, display: Arc<dyn Display>) -> Self {
        let mut part = Self::new(whole.system.clone(), display);
        part.trial = whole.trial;
        // Its numbers are its own: the add-on knows work by them.
        part.lock().run = ((ticket << 8) | u64::from(lane)) << 20;
        part.whole = Some((whole, ticket));
        part
    }

    /// Whether the work this is a part of has ended.
    fn whole_over(&self) -> bool {
        self.whole
            .as_ref()
            .is_some_and(|(whole, ticket)| whole.is_over(*ticket))
    }

    /// For the `try` commands only. The watchers are still needed.
    pub fn for_trial(mut self) -> Self {
        self.trial = true;
        self
    }

    pub fn system(&self) -> &dyn System {
        &*self.system
    }

    /// Start the watchers. Without them nothing may act.
    pub fn start_watching(&self) -> Result<(), String> {
        self.system.watch(self.inbox.clone())
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Read the inbox, then run `then`, under one lock.
    fn with<T>(&self, then: impl FnOnce(&mut Inner, &mut Tell) -> T) -> T {
        self.with_whole(self.whole_over(), then)
    }

    /// The same, when it is known whether the whole work is over.
    fn with_whole<T>(&self, over: bool, then: impl FnOnce(&mut Inner, &mut Tell) -> T) -> T {
        let mut tell = Tell::default();
        let result = {
            let mut inner = self.lock();
            self.read(&mut inner, &mut tell);
            if over && matches!(inner.state, State::Running | State::Asking) {
                self.end(&mut inner, &mut tell, State::Stopped);
            }
            let result = then(&mut inner, &mut tell);
            // However a question ended, Tab is the user's own again.
            let tab = Self::tab_time(&inner);
            if inner.tab_told != tab {
                inner.tab_told = tab;
                self.system.watch_tab(tab);
            }
            result
        };
        if tell.finished {
            self.display.finished();
        } else if tell.clear {
            self.display.clear();
        }
        if let Some(problem) = tell.problem {
            self.display.problem(problem);
        }
        result
    }

    /// Handle what has happened. Call often while nothing else does.
    pub fn tick(&self) {
        self.with(|_, _| ());
    }

    pub fn state(&self) -> State {
        self.with(|inner, _| inner.state)
    }

    /// How many times everything was stopped: by Stop, Esc twice, a spoken
    /// "stop", or a watcher that failed.
    pub fn stops(&self) -> u64 {
        self.with(|inner, _| inner.stops)
    }

    /// "Stop" was said while nothing ran. What waits for an answer ends.
    pub fn said_stop(&self) {
        self.with(|inner, _| inner.stops += 1);
    }

    /// Whether a job or "Watch me" runs beside the work. It never touches the
    /// screen, but Stop and a spoken "stop" must reach it.
    pub fn beside(&self) -> bool {
        self.beside.load(Ordering::Relaxed) || self.learning()
    }

    /// Whether "Watch me" runs.
    pub fn learning(&self) -> bool {
        self.learning.load(Ordering::Relaxed)
    }

    pub fn set_learning(&self, runs: bool) {
        self.learning.store(runs, Ordering::Relaxed);
    }

    pub fn set_beside(&self, runs: bool) {
        self.beside.store(runs, Ordering::Relaxed);
    }

    fn read(&self, inner: &mut Inner, tell: &mut Tell) {
        let now = self.system.now();
        // Time limits first.
        if inner.state == State::Asking && inner.question.as_ref().is_some_and(|q| now >= q.until) {
            self.end(inner, tell, State::Paused);
        }
        // Who cannot see a real hand cannot give way to it.
        if inner.phone.is_some() && !self.system.watching() {
            self.phone_off(inner, PHONE_BLIND);
        }
        let working = matches!(inner.state, State::Running | State::Asking);
        if working && !self.system.watching() {
            self.end(inner, tell, State::Stopped);
            tell.problem = Some("I can no longer see your mouse and keyboard, so I stopped.");
        }
        let mut events = self.inbox.take();
        events.sort_by_key(Event::rank);
        for event in events {
            match event {
                Event::Lost => {
                    self.end(inner, tell, State::Stopped);
                    tell.problem = Some("I fell behind your mouse and keyboard, so I stopped.");
                }
                Event::Hand {
                    from: Whose::User,
                    what,
                    at,
                } => {
                    inner.heard_any = true;
                    self.hand(inner, tell, what, at)
                }
                Event::Click {
                    from: Whose::User,
                    press,
                    at,
                } => match press {
                    Press::Stop => self.end(inner, tell, State::Stopped),
                    Press::Cancel(number) => {
                        if inner.question.as_ref().is_some_and(|q| q.number == number) {
                            self.end(inner, tell, State::Paused);
                        }
                    }
                    Press::Confirm(number) => {
                        let asked = inner.state == State::Asking;
                        match &inner.question {
                            Some(q) if asked && q.number == number && at < q.until => {
                                Self::yes(inner);
                            }
                            Some(q) if q.number == number && at >= q.until => {
                                self.end(inner, tell, State::Paused);
                            }
                            _ => {}
                        }
                    }
                },
                // Input and clicks that no hand made are not the user.
                Event::Hand { .. } => inner.heard_any = true,
                Event::Click { .. } => {}
                Event::Browser(run, what) => {
                    let working = matches!(inner.state, State::Running | State::Asking);
                    if !working || !inner.behind || inner.run != run {
                        continue;
                    }
                    let (next, problem) = match what {
                        Browser::Front => (State::Paused, None),
                        Browser::Closed => (
                            State::Stopped,
                            Some("My Chrome window was closed, so I stopped."),
                        ),
                        Browser::Cancelled => (
                            State::Stopped,
                            Some("You pressed Cancel in Chrome, so I stopped."),
                        ),
                        Browser::Lost => (
                            State::Stopped,
                            Some("My Chrome add-on went away, so I stopped."),
                        ),
                    };
                    self.end(inner, tell, next);
                    if tell.problem.is_none() {
                        tell.problem = problem;
                    }
                }
                Event::Resume(source) => {
                    if source == Source::User
                        && matches!(inner.state, State::Paused | State::Stopped)
                        && !inner.stuck
                    {
                        inner.state = State::Ready;
                    }
                }
            }
        }
        // The user works in Photoshop now: it is theirs. Counted from the
        // first touch, so going on and on does not put it off.
        if let Some((first, last)) = inner.touched
            && inner.designing
            && now.saturating_sub(first) >= TOUCH_SETTLES
        {
            // A later touch may have brought up another window.
            inner.touched = (last > first).then_some((last, last));
            let front = self.system.front();
            if front.is_some_and(|front| crate::photoshop::is_it(&front.app)) {
                self.end(inner, tell, State::Paused);
            }
        }
        if inner.stuck {
            self.release(inner);
        }
    }

    /// When Tab says yes to the question now open, if it may at all.
    fn tab_time(inner: &Inner) -> Option<(Duration, Duration)> {
        let question = inner.question.as_ref()?;
        if inner.state != State::Asking || inner.behind || !question.tab || question.yes {
            return None;
        }
        let read = question.shown? + READ_FIRST;
        let from = inner
            .last_key
            .map_or(read, |last| read.max(last + TYPED_LATELY));
        (from < question.until).then_some((from, question.until))
    }

    /// A real hand said yes.
    fn yes(inner: &mut Inner) {
        if let Some(question) = &mut inner.question {
            question.yes = true;
            inner.state = State::Running;
            // The way to the button is not a takeover.
            inner.moves.clear();
        }
    }

    /// A real hand did something.
    fn hand(&self, inner: &mut Inner, tell: &mut Tell, what: Hand, at: Duration) {
        // Whoever sits at the computer comes before the phone, also with a
        // press on Mikuda. A mouse that only shakes is not a hand.
        if !matches!(what, Hand::EscUp | Hand::Move { .. }) {
            self.phone_off(inner, PHONE_HAND);
        }
        if matches!(
            what,
            Hand::EscDown | Hand::Key | Hand::Tab | Hand::Press { .. }
        ) {
            inner.last_press = Some(at);
        }
        if what == Hand::Tab
            && Self::tab_time(inner).is_some_and(|(from, until)| at >= from && at < until)
        {
            Self::yes(inner);
            return;
        }
        // Any other Tab is a key like all others, and takes over.
        let what = if what == Hand::Tab { Hand::Key } else { what };
        if matches!(what, Hand::EscDown | Hand::Key) {
            inner.last_key = Some(at);
        }
        if inner.pointing && inner.state == State::Running && !matches!(what, Hand::Move { .. }) {
            inner.seen.push_back((at, what));
            if inner.seen.len() > SEEN_AT_MOST {
                inner.seen.pop_front();
            }
        }
        let took_over = match what {
            Hand::EscUp => {
                inner.esc_down = false;
                false
            }
            // Holding Esc repeats it: that is still one press.
            Hand::EscDown if inner.esc_down => false,
            Hand::EscDown => {
                inner.esc_down = true;
                let twice = inner
                    .last_esc
                    .is_some_and(|last| at.saturating_sub(last) <= ESC_TWICE);
                inner.last_esc = (!twice).then_some(at);
                if twice {
                    inner.last_hand = Some(at);
                    self.end(inner, tell, State::Stopped);
                    return;
                }
                true
            }
            Hand::Key | Hand::Tab | Hand::Scroll => true,
            Hand::Press { on_mikuda, .. } => !on_mikuda,
            Hand::Move { dx, dy } => {
                inner.moves.push_back((at, dx, dy));
                while inner
                    .moves
                    .front()
                    .is_some_and(|first| at.saturating_sub(first.0) > MOVE_WINDOW)
                {
                    inner.moves.pop_front();
                }
                let (x, y) = inner.moves.iter().fold((0_i64, 0_i64), |sum, step| {
                    (sum.0 + i64::from(step.1), sum.1 + i64::from(step.2))
                });
                let moved = x * x + y * y > MOVED * MOVED;
                if !moved {
                    return;
                }
                self.phone_off(inner, PHONE_HAND);
                // While asking, the hand must be free to reach Confirm.
                let resting = inner.state == State::Running && inner.care != Care::Full;
                if inner.state == State::Asking || resting {
                    inner.last_hand = Some(at);
                    return;
                }
                true
            }
        };
        if !took_over {
            return;
        }
        inner.last_hand = Some(at);
        if inner.behind {
            // The user works elsewhere: only Esc answers a question.
            if what == Hand::EscDown && inner.state == State::Asking {
                self.end(inner, tell, State::Paused);
            } else if inner.design_runs && !matches!(what, Hand::Move { .. }) {
                let first = inner.touched.map_or(at, |(first, _)| first);
                inner.touched = Some((first, at));
            }
            return;
        }
        if inner.state == State::Running && inner.care == Care::Talking {
            return;
        }
        if matches!(inner.state, State::Running | State::Asking) && !inner.settling {
            self.end(inner, tell, State::Paused);
        }
    }

    /// The same steps for every ending.
    fn end(&self, inner: &mut Inner, tell: &mut Tell, next: State) {
        inner.run += 1;
        inner.winding = false;
        inner.question = None;
        inner.shots.clear();
        inner.last_same = None;
        inner.said = Said::default();
        inner.settling = false;
        inner.moves.clear();
        inner.acted = None;
        inner.clicked = None;
        inner.done = None;
        inner.pointing = false;
        inner.behind = false;
        inner.designing = false;
        inner.design_runs = false;
        inner.touched = None;
        inner.seen.clear();
        inner.state = next;
        if next == State::Stopped {
            inner.stops += 1;
            self.phone_off(inner, PHONE_STOPPED);
        }
        self.release(inner);
        if inner.stuck {
            if next != State::Stopped {
                inner.state = State::Paused;
            }
            tell.problem = Some("I could not let go of a key or button. Press it once yourself.");
        }
        tell.clear = true;
    }

    /// Let go of everything, the last one pressed first. One that fails stays
    /// on the list and is tried again.
    fn release(&self, inner: &mut Inner) {
        let mut failed = Vec::new();
        while let Some(held) = inner.held.pop() {
            if self.system.send(held.up()).is_err() {
                failed.push(held);
            }
        }
        failed.reverse();
        inner.held = failed;
        inner.stuck = !inner.held.is_empty();
    }

    // ---- The phone's hand (safety.md 12zh) ----

    /// The phone loses the mouse and keyboard, and nothing stays held.
    fn phone_off(&self, inner: &mut Inner, why: &'static str) {
        if inner.phone.take().is_some() {
            inner.phone_lost = why;
        }
        self.phone_release(inner);
    }

    fn phone_release(&self, inner: &mut Inner) {
        while let Some(held) = inner.phone_held.pop() {
            if self.system.send(held.up()).is_err() {
                // Tried again until it works, as everything that is held.
                inner.held.push(held);
                inner.stuck = true;
            }
        }
    }

    /// Give the mouse and keyboard to the user's phone. Never while a real
    /// hand uses them.
    pub fn phone_takes(&self) -> Result<Grip, String> {
        if !self.may_act() || self.whole.is_some() {
            return Err("This computer cannot be controlled yet.".into());
        }
        let now = self.system.now();
        let down = self.system.hands_down();
        self.with(|inner, _| {
            if !self.system.watching() {
                return Err(PHONE_BLIND.into());
            }
            let last = inner.last_hand.max(inner.last_press);
            if down || last.is_some_and(|at| now.saturating_sub(at) < PHONE_WAITS) {
                return Err("Somebody uses your computer now. Try again in a moment.".into());
            }
            if inner.stuck {
                return Err("A key or button is still stuck.".into());
            }
            inner.grips += 1;
            inner.phone = Some(inner.grips);
            Ok(inner.grips)
        })
    }

    fn phone_check(inner: &Inner, grip: Grip) -> Result<(), &'static str> {
        match inner.phone {
            Some(now) if now == grip => Ok(()),
            _ => Err(inner.phone_lost),
        }
    }

    /// Whether the phone still has it, or why not.
    pub fn phone_has(&self, grip: Grip) -> Result<(), &'static str> {
        self.with(|inner, _| Self::phone_check(inner, grip))
    }

    /// Whether any phone controls this computer now.
    pub fn phone_controls(&self) -> bool {
        self.with(|inner, _| inner.phone.is_some())
    }

    /// The only way for the phone to send anything to the computer. It is the
    /// user's own hand, so Mikuda's work gives way to it, but it never counts
    /// as a press on Confirm or on a switch.
    pub fn phone_sends(&self, grip: Grip, input: Input) -> Result<(), &'static str> {
        self.with(|inner, tell| {
            Self::phone_check(inner, grip)?;
            let answers = inner.state == State::Running && inner.care == Care::Talking;
            if matches!(inner.state, State::Running | State::Asking)
                && !(inner.behind || inner.pointing || inner.settling || answers)
            {
                self.end(inner, tell, State::Paused);
            }
            if self.system.send(input).is_err() {
                self.phone_off(inner, PHONE_REFUSED);
                return Err(PHONE_REFUSED);
            }
            inner.last_phone = Some(self.system.now());
            match input {
                Input::ButtonDown(button) => inner.phone_held.push(Held::Button(button)),
                Input::KeyDown(key) => inner.phone_held.push(Held::Key(key)),
                Input::KeyUp(key) => inner.phone_held.retain(|held| *held != Held::Key(key)),
                Input::ButtonUp(button) => {
                    inner
                        .phone_held
                        .retain(|held| *held != Held::Button(button));
                }
                _ => {}
            }
            Ok(())
        })
    }

    /// The phone is about to press here. Mikuda's bar lets it through.
    pub fn phone_aims(&self, place: (i32, i32)) {
        if self.display.aim(&[place], None) {
            self.system.sleep(Duration::from_millis(60));
        }
    }

    /// What the phone holds down is let go. It keeps control.
    pub fn phone_drops(&self, grip: Grip) {
        self.with(|inner, _| {
            if inner.phone == Some(grip) {
                self.phone_release(inner);
            }
        });
    }

    /// The phone gives the mouse and keyboard back.
    pub fn phone_lets_go(&self, grip: Grip) {
        self.with(|inner, _| {
            if inner.phone == Some(grip) {
                self.phone_off(inner, PHONE_ENDED);
            }
        });
    }

    /// Stop was pressed on the phone: Mikuda's work ends, and the phone keeps
    /// the control it has.
    pub fn stop_from_phone(&self) {
        self.with(|inner, tell| {
            let phone = inner.phone;
            self.end(inner, tell, State::Stopped);
            inner.phone = phone;
        });
    }

    /// Start a piece of work. A newer request from the user ends the old one.
    pub fn begin(&self, source: Source) -> Result<Ticket, String> {
        self.start(source, Care::Full, false)
    }

    /// The same for a brain, which may turn out to only answer.
    pub fn begin_talking(&self) -> Result<Ticket, String> {
        self.start(Source::User, Care::Talking, false)
    }

    /// Work that may never look at or touch the computer.
    pub fn begin_words(&self) -> Result<Ticket, String> {
        self.start(Source::User, Care::Talking, true)
    }

    /// Whether work on the screen may be started at all.
    pub fn may_act(&self) -> bool {
        self.trial || self.system.abilities().may_act()
    }

    fn start(&self, source: Source, care: Care, words_only: bool) -> Result<Ticket, String> {
        self.with(|inner, tell| {
            if self.whole.is_some() && inner.state == State::Stopped {
                return Err("The whole work was stopped.".into());
            }
            if !words_only && !self.may_act() {
                return Err("Mikuda cannot control this computer yet.".into());
            }
            if !self.system.watching() {
                return Err("I cannot see your mouse and keyboard, so I will not act.".into());
            }
            if inner.stuck {
                return Err("A key or button is still stuck.".into());
            }
            let user = source == Source::User;
            match inner.state {
                State::Paused | State::Stopped if !user => {
                    return Err("Only the user can start again.".into());
                }
                State::Running | State::Asking if !user => {
                    return Err("I am already working.".into());
                }
                State::Listening if !user => {
                    return Err("The user is talking.".into());
                }
                State::Typing if !user => {
                    return Err("The user is typing.".into());
                }
                State::Running | State::Asking => self.end(inner, tell, State::Ready),
                _ => {}
            }
            // Two hands on one button would be none of them.
            self.phone_release(inner);
            inner.acted = None;
            inner.clicked = None;
            inner.done = None;
            inner.run += 1;
            inner.state = State::Running;
            inner.shots.clear();
            inner.last_same = None;
            inner.said = Said::default();
            inner.moves.clear();
            inner.settling = false;
            inner.care = care;
            inner.words_only = words_only;
            inner.pointing = false;
            // One of several side by side never uses the computer, and nobody
            // is asked.
            inner.behind = self.whole.is_some();
            inner.everything = false;
            inner.alone = self.whole.is_some();
            inner.designing = false;
            inner.design_runs = false;
            inner.touched = None;
            inner.seen.clear();
            // What the last work said or drew.
            tell.clear = true;
            Ok(inner.run)
        })
    }

    fn alive(inner: &Inner, ticket: Ticket) -> Result<(), Trouble> {
        if inner.run == ticket && inner.state == State::Running {
            Ok(())
        } else {
            Err(Trouble::Ended)
        }
    }

    /// Whether this work may still go on.
    pub fn check(&self, ticket: Ticket) -> Result<(), Trouble> {
        self.with(|inner, _| Self::alive(inner, ticket))
    }

    /// The work is done.
    pub fn finish(&self, ticket: Ticket) {
        self.with(|inner, tell| {
            if inner.run == ticket && matches!(inner.state, State::Running | State::Asking) {
                self.end(inner, tell, State::Ready);
                tell.finished = true;
                inner.done = Some(self.system.now());
            }
        });
    }

    /// The work cannot go on. Says why, in one plain sentence.
    pub fn give_up(&self, ticket: Ticket, why: &str) {
        if self.leave(ticket) {
            self.display.problem(why);
        }
    }

    /// Whoever asked for this work is gone. False if it was over already.
    pub fn leave(&self, ticket: Ticket) -> bool {
        self.with(|inner, tell| {
            let ours = inner.run == ticket && matches!(inner.state, State::Running | State::Asking);
            if ours {
                self.end(inner, tell, State::Ready);
            }
            ours
        })
    }

    /// Whether this work has ended, in any way. Waiting for Confirm is not
    /// the end.
    pub fn is_over(&self, ticket: Ticket) -> bool {
        self.with(|inner, _| {
            inner.run != ticket || !matches!(inner.state, State::Running | State::Asking)
        })
    }

    /// Stop everything. Anyone may ask for this.
    pub fn stop(&self) {
        self.with(|inner, tell| self.end(inner, tell, State::Stopped));
    }

    /// An action is about to start: wait until the hands are off, for at most
    /// 2.5 s, and from then on count every touch as taking over.
    pub fn hands_off(&self, ticket: Ticket) -> Result<(), Trouble> {
        let start = self.system.now();
        loop {
            let now = self.system.now();
            let quiet = self.with(|inner, tell| {
                Self::alive(inner, ticket)?;
                self.wound_down(inner, tell)?;
                let last = inner.last_hand.max(inner.last_phone);
                Ok(last.is_none_or(|last| now.saturating_sub(last) >= QUIET))
            })?;
            let free = quiet && !self.system.hands_down();
            if free || now.saturating_sub(start) >= QUIET_AT_MOST {
                return self.with(|inner, _| {
                    Self::alive(inner, ticket)?;
                    Self::hands_allowed(inner)?;
                    inner.moves.clear();
                    inner.care = Care::Full;
                    Ok(())
                });
            }
            self.system.sleep(Duration::from_millis(10));
        }
    }

    /// The brain has used the screen and is thinking again.
    pub fn between_actions(&self, ticket: Ticket) -> Result<(), Trouble> {
        if let Some((whole, whole_ticket)) = &self.whole {
            whole.between_actions(*whole_ticket)?;
        }
        self.with(|inner, tell| {
            Self::alive(inner, ticket)?;
            self.wound_down(inner, tell)?;
            // Pointing and Background leave the user's hands free all along.
            if !inner.pointing && !inner.behind {
                inner.care = Care::Between;
            }
            Ok(())
        })
    }

    /// From now on this work only points: Show only or Guide. Nothing can be
    /// sent, and the user's mouse and keys never pause it. Stop and Esc
    /// twice still end it.
    pub fn only_point(&self, ticket: Ticket) -> Result<(), Trouble> {
        self.with(|inner, _| {
            Self::alive(inner, ticket)?;
            inner.pointing = true;
            inner.care = Care::Talking;
            inner.seen.clear();
            Ok(())
        })
    }

    /// From now on this work is in Mikuda's own Chrome window: Background.
    /// Nothing can be sent to the computer and nothing on the screen can be
    /// looked at. The user's hands never pause it. Stop and Esc twice still
    /// end it, and so does anything the add-on says about that window.
    pub fn only_behind(&self, ticket: Ticket) -> Result<(), Trouble> {
        self.with(|inner, _| {
            Self::alive(inner, ticket)?;
            inner.behind = true;
            inner.care = Care::Talking;
            Ok(())
        })
    }

    /// A daily job: the user may be away. Whatever would ask them is refused
    /// at once and noted, and no yes can come for it.
    pub fn only_alone(&self, ticket: Ticket) -> Result<(), Trouble> {
        self.with(|inner, _| {
            Self::alive(inner, ticket)?;
            inner.alone = true;
            inner.left.clear();
            Ok(())
        })
    }

    /// What work with nobody there left for the user, once.
    pub fn take_left(&self) -> Vec<String> {
        self.with(|inner, _| std::mem::take(&mut inner.left))
    }

    /// Whether a real hand pressed a key within this time.
    pub fn typed_lately(&self, within: Duration) -> bool {
        let now = self.system.now();
        self.with(|inner, _| {
            inner
                .last_key
                .is_some_and(|at| now.saturating_sub(at) < within)
        })
    }

    /// Whether a real hand pressed a key or a button after this moment.
    pub fn pressed_since(&self, moment: Duration) -> bool {
        self.with(|inner, _| inner.last_press.is_some_and(|at| at > moment))
    }

    /// Whether the user's hands have been still for this long.
    pub fn rested(&self, long: Duration) -> bool {
        let now = self.system.now();
        self.with(|inner, _| {
            let last = inner.last_hand.max(inner.last_press);
            last.is_none_or(|at| now.saturating_sub(at) >= long)
        })
    }

    /// Send something to the add-on, only while this work may go on. `send`
    /// runs under the lock, so nothing can be sent after a stop. It must not
    /// wait.
    pub fn send_behind(&self, ticket: Ticket, send: impl FnOnce()) -> Result<(), Trouble> {
        let Some((whole, whole_ticket)) = &self.whole else {
            return self.send_now(ticket, false, send);
        };
        // Under both locks, so a stop of the whole stops this too.
        let mut sent = Err(Trouble::Ended);
        let mut send = Some(send);
        let mut now: Box<dyn FnMut() + '_> = Box::new(|| {
            if let Some(send) = send.take() {
                sent = self.send_now(ticket, false, send);
            }
        });
        whole.send_whole(*whole_ticket, &mut *now)?;
        drop(now);
        sent
    }

    fn send_whole(&self, ticket: Ticket, send: &mut dyn FnMut()) -> Result<(), Trouble> {
        self.send_now(ticket, false, send)
    }

    fn send_now(&self, ticket: Ticket, over: bool, send: impl FnOnce()) -> Result<(), Trouble> {
        self.with_whole(over, |inner, _| {
            Self::alive(inner, ticket)?;
            if !inner.behind || inner.designing {
                return Err(Trouble::Refused(NOT_BEHIND.into()));
            }
            send();
            inner.acted = Some(self.system.now());
            Ok(())
        })
    }

    /// From now on this work is in Photoshop, through Mikuda's script. The
    /// mouse, the keyboard and the screen are refused, as in Background. The
    /// user's hands pause it only when they use Photoshop.
    pub fn only_design(&self, ticket: Ticket) -> Result<(), Trouble> {
        // With no bar there is no Stop button, so nothing runs.
        if !self.display.can_ask() {
            return Err(Trouble::Refused(NO_BAR.into()));
        }
        if self.whole.is_some() {
            return Err(Trouble::Refused(ONLY_BEHIND.into()));
        }
        self.with(|inner, _| {
            Self::alive(inner, ticket)?;
            Self::hands_allowed(inner)
                .or_else(|why| if inner.designing { Ok(()) } else { Err(why) })?;
            if !inner.designing {
                inner.behind = true;
                inner.designing = true;
                inner.touched = None;
                inner.care = Care::Talking;
            }
            Ok(())
        })
    }

    /// The script runs: from now on a hand in Photoshop pauses the work.
    pub fn design_started(&self, ticket: Ticket) -> Result<(), Trouble> {
        self.with(|inner, _| {
            Self::alive(inner, ticket)?;
            inner.design_runs = inner.designing;
            inner.touched = None;
            Ok(())
        })
    }

    /// The user just did something, and it is not known yet where.
    pub fn design_touched(&self, ticket: Ticket) -> bool {
        self.with(|inner, _| inner.run == ticket && inner.touched.is_some())
    }

    /// The script has ended, so this work may use the mouse and keyboard,
    /// as any other.
    pub fn design_over(&self, ticket: Ticket) -> Result<(), Trouble> {
        self.with(|inner, _| {
            Self::alive(inner, ticket)?;
            if inner.designing {
                inner.behind = false;
                inner.designing = false;
                inner.design_runs = false;
                inner.touched = None;
                inner.care = Care::Between;
            }
            Ok(())
        })
    }

    /// Send a plan to the script, only while this work may go on. `send`
    /// runs under the lock, so nothing can be sent after a stop. It must not
    /// wait.
    pub fn send_design(&self, ticket: Ticket, send: impl FnOnce()) -> Result<(), Trouble> {
        self.with(|inner, _| {
            Self::alive(inner, ticket)?;
            if !inner.designing {
                return Err(Trouble::Refused(NOT_DESIGN.into()));
            }
            send();
            inner.acted = Some(self.system.now());
            Ok(())
        })
    }

    /// Tell the user how this work stands, on the bar.
    pub fn tell(&self, ticket: Ticket, words: &str) {
        if !self.is_over(ticket) {
            self.display.step(words);
        }
    }

    /// The add-on said something about its window. Never waits.
    pub fn browser(&self, ticket: Ticket, what: Browser) {
        self.inbox.push(Event::Browser(ticket, what));
    }

    /// Whether this work may use the mouse and keyboard at all.
    fn hands_allowed(inner: &Inner) -> Result<(), Trouble> {
        let why = if inner.words_only {
            WORDS_ONLY
        } else if inner.pointing {
            ONLY_POINTS
        } else if inner.designing {
            ONLY_DESIGNS
        } else if inner.behind {
            ONLY_BEHIND
        } else {
            return Ok(());
        };
        Err(Trouble::Refused(why.into()))
    }

    /// What the user's hands did since then, while this work points.
    pub fn hands_since(
        &self,
        ticket: Ticket,
        since: Duration,
    ) -> Result<Vec<(Duration, Hand)>, Trouble> {
        self.with(|inner, _| {
            Self::alive(inner, ticket)?;
            Ok(inner
                .seen
                .iter()
                .filter(|(at, _)| *at >= since)
                .copied()
                .collect())
        })
    }

    /// The user went another way: pause this work.
    pub fn pause(&self, ticket: Ticket) {
        self.with(|inner, tell| {
            if inner.run == ticket && matches!(inner.state, State::Running | State::Asking) {
                self.end(inner, tell, State::Paused);
            }
        });
    }

    pub fn snapshot(&self) -> Snapshot {
        self.with(|inner, _| Snapshot {
            state: inner.state,
            run: inner.run,
            acted: inner.acted,
            clicked: inner.clicked,
            done: inner.done,
            behind: inner.behind,
            question_time: Self::question_time(inner),
        })
    }

    fn question_time(inner: &Inner) -> Duration {
        if inner.behind {
            QUESTION_TIME_BEHIND
        } else {
            QUESTION_TIME
        }
    }

    /// A real hand let go of one of Mikuda's buttons.
    pub fn press(&self, from: Whose, press: Press) {
        let at = self.system.now();
        self.inbox.push(Event::Click { from, press, at });
        self.tick();
    }

    /// Whether a real hand pressed a key or a mouse button a moment ago. A
    /// button in the app window counts only then: another program cannot
    /// press it for the user.
    pub fn pressed_lately(&self) -> bool {
        let now = self.system.now();
        self.with(|inner, _| {
            inner
                .last_press
                .is_some_and(|at| now.saturating_sub(at) <= PRESSED_LATELY)
        })
    }

    /// Whether the watcher has reported any key or mouse event yet. If not,
    /// it is probably not allowed to see them.
    pub fn heard_any(&self) -> bool {
        self.with(|inner, _| inner.heard_any)
    }

    /// The user's own Resume button.
    pub fn resume(&self) {
        self.inbox.push(Event::Resume(Source::User));
        self.tick();
    }

    /// The user wants to type. Running work pauses first.
    pub fn start_typing(&self) -> bool {
        let mut began = false;
        let typing = self.with(|inner, tell| {
            if matches!(inner.state, State::Running | State::Asking) {
                self.end(inner, tell, State::Paused);
            }
            if inner.state != State::Typing {
                began = true;
                inner.before_typing = match inner.state {
                    State::Listening => inner.before_listening,
                    state => state,
                };
                inner.state = State::Typing;
                inner.done = None;
            }
            true
        });
        if began {
            self.system.ready_screen();
        }
        typing
    }

    /// Sending is a new request from the user. Canceling leaves things as they
    /// were, and paused work stays paused.
    pub fn end_typing(&self, sent: bool) {
        self.with(|inner, _| {
            if inner.state == State::Typing {
                inner.state = if sent && !inner.stuck {
                    State::Ready
                } else {
                    inner.before_typing
                };
            }
        });
    }

    /// Show that Mikuda listens, or that it no longer does. Paused work stays
    /// paused when nothing was said. True while it is the state.
    pub fn listen(&self, on: bool) -> bool {
        let mut began = false;
        let listening = self.with(|inner, _| {
            match inner.state {
                State::Ready | State::Paused | State::Stopped if on && !inner.stuck => {
                    inner.before_listening = inner.state;
                    inner.state = State::Listening;
                    inner.done = None;
                    began = true;
                }
                State::Listening if !on => inner.state = inner.before_listening,
                _ => {}
            }
            inner.state == State::Listening
        });
        // A request is coming: the first look at the screen will be quicker.
        if began {
            self.system.ready_screen();
        }
        listening
    }

    /// The user asked for something new: end the old work, and resume if it
    /// was paused. While Mikuda acts this changes course: the action in
    /// progress finishes first, never half a click or half a word, and then
    /// the work ends. While the brain thinks, or a question waits for
    /// Confirm, it ends at once.
    pub fn change_course(&self) {
        self.with(|inner, tell| {
            if inner.state == State::Running && inner.care == Care::Full {
                inner.winding = true;
                return;
            }
            if matches!(inner.state, State::Running | State::Asking) {
                inner.changed = Some(inner.run);
                self.end(inner, tell, State::Ready);
            }
            if !inner.stuck {
                inner.state = State::Ready;
            }
        });
    }

    /// Whether this work ended because the user changed course.
    pub fn changed_course(&self, ticket: Ticket) -> bool {
        self.with(|inner, _| inner.changed == Some(ticket))
    }

    /// Between two actions: end the work if the user changed course.
    fn wound_down(&self, inner: &mut Inner, tell: &mut Tell) -> Result<(), Trouble> {
        if inner.winding && inner.state == State::Running {
            inner.changed = Some(inner.run);
            self.end(inner, tell, State::Ready);
            return Err(Trouble::Ended);
        }
        Ok(())
    }

    /// Something is broken: stop everything and say so.
    pub fn fail(&self, what: &'static str) {
        self.with(|inner, tell| {
            self.end(inner, tell, State::Stopped);
            tell.problem = Some(what);
        });
    }

    /// Tell Mikuda's windows where it is about to act.
    pub fn aim(&self, ticket: Ticket, places: &[(i32, i32)]) -> Result<(), Trouble> {
        self.check(ticket)?;
        let area = places
            .first()
            .and_then(|(x, y)| self.system.area_at(*x, *y));
        if self.display.aim(places, area) {
            // Give the window a moment to get out of the way.
            self.wait(ticket, Duration::from_millis(60))?;
        }
        Ok(())
    }

    /// The only way to send anything to the computer.
    pub fn send(&self, ticket: Ticket, input: Input) -> Result<(), Trouble> {
        self.with(|inner, tell| {
            Self::alive(inner, ticket)?;
            Self::hands_allowed(inner)?;
            if self.system.send(input).is_err() {
                // What was typed is never written down.
                self.end(inner, tell, State::Ready);
                tell.problem = Some("Windows did not take my input, so I stopped that task.");
                return Err(Trouble::Ended);
            }
            inner.acted = Some(self.system.now());
            match input {
                Input::ButtonDown(button) => {
                    inner.clicked = Some((self.system.now(), self.system.pointer()));
                    inner.held.push(Held::Button(button));
                }
                Input::KeyDown(key) => inner.held.push(Held::Key(key)),
                Input::KeyUp(key) => inner.held.retain(|held| *held != Held::Key(key)),
                Input::ButtonUp(button) => {
                    inner.held.retain(|held| *held != Held::Button(button));
                }
                _ => {}
            }
            Ok(())
        })
    }

    /// Wait, ending early if the work ends.
    pub fn wait(&self, ticket: Ticket, time: Duration) -> Result<(), Trouble> {
        let until = self.system.now() + time;
        loop {
            self.check(ticket)?;
            let left = until.saturating_sub(self.system.now());
            if left.is_zero() {
                return Ok(());
            }
            self.system.sleep(left.min(Duration::from_millis(8)));
        }
    }

    /// Wait until the user's hands are off, before the first action.
    pub fn wait_for_hands_off(&self, ticket: Ticket) -> Result<(), Trouble> {
        let start = self.system.now();
        self.with(|inner, _| {
            Self::alive(inner, ticket)?;
            inner.settling = true;
            Ok(())
        })?;
        loop {
            let now = self.system.now();
            let quiet = self.with(|inner, _| {
                Self::alive(inner, ticket)?;
                let last = inner.last_hand.max(inner.last_phone);
                let since = last.map_or(start, |last| last.max(start));
                Ok(now.saturating_sub(since) >= QUIET)
            })?;
            let free = quiet && !self.system.hands_down();
            if free || now.saturating_sub(start) >= QUIET_AT_MOST {
                return self.with(|inner, _| {
                    inner.settling = false;
                    inner.moves.clear();
                    Self::alive(inner, ticket)
                });
            }
            self.system.sleep(Duration::from_millis(10));
        }
    }

    /// Remember a screenshot, and give it its number.
    pub fn keep_shot(&self, ticket: Ticket, mut shot: Shot) -> Result<Shot, Trouble> {
        self.with(|inner, _| {
            Self::alive(inner, ticket)?;
            if inner.words_only {
                return Err(Trouble::Refused(WORDS_ONLY.into()));
            }
            // With no screenshot, no action on the screen can even start.
            if inner.behind {
                let why = if inner.designing {
                    ONLY_DESIGNS
                } else {
                    ONLY_BEHIND
                };
                return Err(Trouble::Refused(why.into()));
            }
            inner.shot_count += 1;
            shot.id = inner.shot_count;
            inner.shots.push_back(shot.clone());
            if inner.shots.len() > SHOTS {
                inner.shots.pop_front();
            }
            Ok(shot)
        })
    }

    /// Ask with a real click whether this work may see the whole screen. Yes
    /// counts until the work ends. Private windows stay hidden.
    pub fn ask_everything(&self, ticket: Ticket) -> Result<(), Trouble> {
        if self.sees_everything() {
            return Ok(());
        }
        self.ask(
            ticket,
            "Let the AI see your whole screen for this task? Private windows stay hidden.",
        )?;
        self.with(|inner, _| {
            Self::alive(inner, ticket)?;
            inner.everything = true;
            Ok(())
        })
    }

    pub fn sees_everything(&self) -> bool {
        self.with(|inner, _| inner.everything)
    }

    pub fn shot(&self, ticket: Ticket, id: u64) -> Result<Shot, Trouble> {
        self.with(|inner, _| {
            Self::alive(inner, ticket)?;
            inner
                .shots
                .iter()
                .find(|shot| shot.id == id)
                .cloned()
                .ok_or_else(|| Trouble::Refused("That screenshot is too old. Look again.".into()))
        })
    }

    /// One round of a repeat the user asked for begins: like a new request,
    /// the same action counts from zero again. Only for repeats that are
    /// bounded and checked before each round (Repeat mode, safety.md 9).
    pub fn new_round(&self, ticket: Ticket) -> Result<(), Trouble> {
        self.with(|inner, _| {
            Self::alive(inner, ticket)?;
            inner.last_same = None;
            Ok(())
        })
    }

    /// What this work is doing now, in a few words. Shown, never spoken.
    pub fn step(&self, ticket: Ticket, words: &str) {
        if !self.is_over(ticket) {
            self.display.step(words);
        }
    }

    /// Count an action. Refuses the 4th same one in a row, and those after it.
    pub fn count_same(&self, ticket: Ticket, same: Sameness) -> Result<(), Trouble> {
        self.with(|inner, _| {
            Self::alive(inner, ticket)?;
            let times = match &inner.last_same {
                Some((last, times)) if last.matches(&same) => times + 1,
                _ => 1,
            };
            inner.last_same = Some((same, times));
            if times > SAME_AT_MOST {
                return Err(Trouble::Refused(
                    "That was asked 4 times in a row. Try something else.".into(),
                ));
            }
            Ok(())
        })
    }

    /// The user's own request ordered this, so it needs no question.
    pub fn said(&self, ticket: Ticket, said: Said) {
        self.with(|inner, _| {
            if Self::alive(inner, ticket).is_ok() {
                inner.said = said;
            }
        });
    }

    /// Whether the user ordered this one. It counts once, and never for work
    /// with nobody there.
    pub fn was_said(&self, ticket: Ticket, what: Option<What>) -> bool {
        what.is_some_and(|what| {
            self.with(|inner, _| {
                Self::alive(inner, ticket).is_ok() && !inner.alone && inner.said.take(what)
            })
        })
    }

    /// Show a question and wait for a real click on Confirm. `Ok` means yes,
    /// and it can only be used once.
    pub fn ask(&self, ticket: Ticket, what: &str) -> Result<(), Trouble> {
        self.question(ticket, what, false, false)
    }

    /// The same about the place that was just aimed at: the question shows
    /// beside it. With `tab` a real press of Tab will do too.
    pub fn ask_here(&self, ticket: Ticket, what: &str, tab: bool) -> Result<(), Trouble> {
        self.question(ticket, what, true, tab)
    }

    /// The question can now be read beside its target. Until this is said,
    /// Tab does nothing for it.
    pub fn shown(&self, number: u64) {
        let now = self.system.now();
        self.with(|inner, _| {
            if let Some(question) = &mut inner.question
                && question.number == number
            {
                question.shown.get_or_insert(now);
            }
        });
    }

    fn question(&self, ticket: Ticket, what: &str, here: bool, tab: bool) -> Result<(), Trouble> {
        if !self.display.can_ask() {
            return Err(Trouble::Refused(
                "This needs your Confirm, and there is no Confirm button yet, so I will not do it."
                    .into(),
            ));
        }
        // Where Tab cannot be watched and kept from the app, only a click will do.
        let can_watch = tab && self.system.watch_tab(None);
        let (number, tab) = self.with(|inner, _| {
            Self::alive(inner, ticket)?;
            if inner.alone {
                if inner.left.len() < LEFT_AT_MOST {
                    inner.left.push(what.chars().take(160).collect());
                }
                return Err(Trouble::Refused(NOBODY.into()));
            }
            let tab = can_watch && !inner.behind;
            inner.tab_told = None;
            inner.questions += 1;
            inner.question = Some(Question {
                number: inner.questions,
                until: self.system.now() + Self::question_time(inner),
                yes: false,
                tab,
                shown: None,
            });
            inner.state = State::Asking;
            Ok((inner.questions, tab))
        })?;
        if !self.display.ask(number, &Asked { what, here, tab }) {
            self.with(|inner, tell| {
                self.end(inner, tell, State::Stopped);
                tell.problem = Some("I could not show my window, so I stopped.");
            });
            return Err(Trouble::Ended);
        }
        loop {
            let answer = self.with(|inner, _| {
                if inner.run != ticket {
                    return Some(Err(Trouble::Ended));
                }
                match &inner.question {
                    Some(q) if q.number == number && q.yes => {
                        inner.question = None;
                        Some(Ok(()))
                    }
                    Some(q) if q.number == number => None,
                    _ => Some(Err(Trouble::Refused("The request was taken back.".into()))),
                }
            });
            if let Some(answer) = answer {
                return answer;
            }
            self.system.sleep(Duration::from_millis(10));
        }
    }

    /// The model took its request back: Confirm must not run it.
    pub fn withdraw(&self) {
        self.with(|inner, _| {
            if inner.question.take().is_some() && inner.state == State::Asking {
                inner.state = State::Running;
            }
        });
    }
}
