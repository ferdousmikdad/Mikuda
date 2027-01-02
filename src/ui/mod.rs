//! The character, the bar and our cursor: what they show, and what clicking and
//! typing on them does. See `docs/describe/character-and-bar.md`.
//!
//! It all runs on one thread. Work runs beside it and reaches it only through
//! [`Panel`], whose methods return at once.

pub mod demo;
pub mod draw;
pub mod layout;
mod mark;
pub mod side;
pub mod song;
pub mod wording;

#[cfg(test)]
mod tests;

use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex, MutexGuard, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use tiny_skia::Pixmap;
use unicode_segmentation::UnicodeSegmentation;

use crate::{
    character::{
        art::Head,
        face::{Face, Mood, character},
        fun::{Fun, Moments},
        motion::{fun_motion, motion, turned},
        own,
    },
    guard::{Asked, Display, Drawing, Guard, Press, READ_FIRST, Shape, Snapshot, State, Whose},
    instant::timers::Timers,
    life::Life,
    live,
    screen::{Monitor, Rect},
    settings,
    system::{Media, Piece, Stage, System, Touch, Typed},
    voice::mouth::Mouth,
    window::story::{Story, Who},
};
use draw::{Arrow, Words, Writer};
use layout::{Button, Kind};
use song::Song;

/// Working turns back into thinking this long after the last click or key.
const WORKING: Duration = Duration::from_millis(700);
const DONE: Duration = Duration::from_millis(1500);
/// A long answer shown in full has at most this many lines.
const FULL_MOST: u8 = 8;
/// How fast the notch goes from one size to the next: most of the way in this
/// time.
const MORPH: f32 = 0.07;
/// The notch is a thin line again this long after the mouse left it.
const REST: Duration = Duration::from_millis(450);
/// How long Mikuda's windows let a click through after aiming at them.
const AIM: Duration = Duration::from_millis(700);
const NOTE: Duration = Duration::from_secs(4);
/// How long an answer stays: a moment, and time to read each letter.
const REPLY: Duration = Duration::from_secs(4);
const LETTER: Duration = Duration::from_millis(60);
/// One row shows no more letters than this; the rest is in the chat.
const LETTERS_AT_MOST: usize = 90;
/// How long drawings stay after the work.
const DRAWN: Duration = Duration::from_secs(10);
const DRAWINGS_AT_MOST: usize = 20;
/// How long "Now do it" stays beside the answer.
const OFFERED: Duration = Duration::from_secs(30);
/// A move under this many pixels is a click, not a drag.
const DRAG: i32 = 5;
/// Two clicks on the character this close are a double click.
const DOUBLE_CLICK: Duration = Duration::from_millis(450);
const RING: Duration = Duration::from_millis(400);
const TRAIL: Duration = Duration::from_millis(120);
const LONGEST_REQUEST: usize = 2000;

/// When Mikuda aimed, at which places, and what is at the first.
type Aim = (Duration, Vec<(i32, i32)>, Option<Rect>);
/// The cursor as last drawn: its arrow, tip, outline and whether that is blue.
type DrawnCursor = (Arrow, (i32, i32), Option<Rect>, bool);

#[derive(Clone)]
struct Question {
    number: u64,
    what: String,
    since: Duration,
    /// It is about the place that was aimed at.
    here: bool,
    tab: bool,
}

fn time_to_read(words: &str) -> Duration {
    REPLY + LETTER * words.chars().count().min(LETTERS_AT_MOST) as u32
}

/// What the brain said, and until when it stays. `None` while it works.
struct Said {
    words: String,
    until: Option<Duration>,
    /// A timer: shown and said even while paused or stopped.
    ring: bool,
}

#[derive(Default)]
struct Shared {
    /// When the window thread last ran.
    beat: Duration,
    question: Option<Question>,
    problem: Option<String>,
    aim: Option<Aim>,
    said: Option<Said>,
    drawings: Vec<Drawing>,
    drawn_until: Option<Duration>,
    /// Where Mikuda's clickable windows are.
    covers: Vec<Rect>,
    /// How loud the user is speaking to Mikuda now, up to 100.
    hearing: Option<u8>,
    /// A short note for the bar.
    note: Option<&'static str>,
    /// Until when "Now do it" is offered beside the answer.
    offer: Option<Duration>,
    /// The names of "show me the names".
    tags: Vec<Drawing>,
    /// What Show only or Guide points at, and whether that step is risky.
    pointed: Option<(Rect, bool)>,
    /// The site Mikuda works on in Background.
    site: Option<String>,
    /// What this work is about, in a few words.
    title: Option<String>,
    /// The agent Mikuda gave this work to, until its last words are gone.
    agent: Option<String>,
    /// A fun face asked for in words, not yet seen by the window thread.
    fun_asked: Option<Fun>,
    /// The fun face shown now, for the app window.
    fun_shown: Option<Fun>,
}

/// What the guard tells the window.
#[derive(Clone)]
pub struct Panel {
    system: Arc<dyn System>,
    shared: Arc<Mutex<Shared>>,
    mouth: Arc<OnceLock<Arc<Mouth>>>,
    story: Arc<Story>,
    /// Timers, shown counting down under the notch.
    timers: Arc<OnceLock<Arc<Timers>>>,
    /// The helpers and what waits, for the bar at the right edge.
    life: Arc<OnceLock<Arc<Life>>>,
}

impl Panel {
    pub fn new(system: Arc<dyn System>) -> Self {
        Self {
            system,
            shared: Arc::default(),
            mouth: Arc::default(),
            story: Arc::default(),
            timers: Arc::default(),
            life: Arc::default(),
        }
    }

    /// From now on the notch shows these timers.
    pub fn timers_with(&self, timers: Arc<Timers>) {
        let _ = self.timers.set(timers);
    }

    /// From now on the bar at the right edge shows who works.
    pub fn side_with(&self, life: Arc<Life>) {
        let _ = self.life.set(life);
    }

    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// What the user marked on the screen.
    pub fn marks(&self) -> Option<&crate::life::marks::Marks> {
        self.life.get().map(|life| &life.marks)
    }

    /// From now on answers are also spoken.
    pub fn speak_with(&self, mouth: Arc<Mouth>) {
        let _ = self.mouth.set(mouth);
    }

    pub fn hearing(&self, level: Option<u8>) {
        self.lock().hearing = level;
    }

    /// Show a note for some seconds.
    pub fn tell(&self, note: &'static str) {
        self.lock().note = Some(note);
    }

    /// The note that was told last, once.
    #[cfg(test)]
    pub fn told(&self) -> Option<&'static str> {
        self.lock().note.take()
    }

    /// What happened, for the app window.
    pub fn story(&self) -> &Arc<Story> {
        &self.story
    }

    /// Say a timer's message now, shown and spoken, whatever the state.
    pub fn announce(&self, words: &str) {
        self.announce_if(words, true);
    }

    /// The same, but only shown while Mikuda should be `quiet`.
    pub fn announce_if(&self, words: &str, aloud: bool) {
        if let Some(mouth) = self.mouth.get().filter(|_| aloud) {
            mouth.cut();
            mouth.say(words);
            mouth.finish();
        }
        self.lock().said = Some(Said {
            words: words.into(),
            until: Some(self.system.now() + time_to_read(words)),
            ring: true,
        });
    }

    /// Whether a timer's message is still shown.
    pub fn ringing(&self) -> bool {
        self.lock().said.as_ref().is_some_and(|said| said.ring)
    }

    /// The question, the problem and the words on the bar now.
    pub fn now(&self) -> (Option<String>, Option<String>, Option<String>) {
        let shared = self.lock();
        (
            shared.question.as_ref().map(|q| q.what.clone()),
            shared.problem.clone(),
            shared.said.as_ref().map(|said| said.words.clone()),
        )
    }

    /// The fun face shown now, if any.
    /// The agent that works now, or just did.
    pub fn working_agent(&self) -> Option<String> {
        self.lock().agent.clone()
    }

    pub fn fun(&self) -> Option<Fun> {
        self.lock().fun_shown
    }

    /// Whether the user's phone sees this screen now.
    fn phone_sees(&self) -> bool {
        self.life.get().is_some_and(|life| life.cloud.seen())
    }

    /// The computer that does, when it is not the phone.
    fn computer_sees(&self) -> Option<String> {
        self.life.get().and_then(|life| life.cloud.seen_by())
    }

    /// Whether another device of the user's reads files here now.
    fn files_seen(&self) -> bool {
        let now = self.system.now();
        let life = self.life.get();
        life.is_some_and(|life| life.cloud.files.looks(now).is_some())
    }

    /// False when the window thread has not run for a while.
    pub fn alive(&self) -> bool {
        let beat = self.lock().beat;
        self.system.now().saturating_sub(beat) < Duration::from_secs(1)
    }
}

impl Display for Panel {
    fn can_ask(&self) -> bool {
        self.alive()
    }

    fn ask(&self, number: u64, asked: &Asked) -> bool {
        let note = format!("Look at Mikuda to confirm: {}", asked.what);
        self.story.add(Who::Note, &note, None);
        let mut shared = self.lock();
        if !asked.here {
            // The last place has nothing to do with this question.
            shared.aim = None;
        }
        shared.question = Some(Question {
            number,
            what: asked.what.into(),
            since: self.system.now(),
            here: asked.here,
            tab: asked.tab,
        });
        drop(shared);
        self.alive()
    }

    fn title(&self, request: &str) {
        let mut shared = self.lock();
        shared.title = live::title(request);
        shared.agent = None;
    }

    fn clear(&self) {
        if let Some(mouth) = self.mouth.get() {
            mouth.cut();
        }
        let mut shared = self.lock();
        shared.question = None;
        shared.problem = None;
        shared.aim = None;
        shared.said = None;
        shared.drawings.clear();
        shared.drawn_until = None;
        shared.offer = None;
        shared.tags.clear();
        shared.pointed = None;
        shared.site = None;
        shared.title = None;
        shared.agent = None;
    }

    fn finished(&self) {
        if let Some(mouth) = self.mouth.get() {
            mouth.finish();
        }
        let now = self.system.now();
        let mut shared = self.lock();
        shared.question = None;
        shared.problem = None;
        shared.aim = None;
        shared.pointed = None;
        shared.site = None;
        if let Some(said) = &mut shared.said {
            said.until = Some(now + time_to_read(&said.words));
        }
        shared.drawn_until = Some(now + DRAWN);
    }

    fn say(&self, words: &str) {
        if let Some(mouth) = self.mouth.get() {
            mouth.say(words);
        }
        self.note(words);
    }

    fn note(&self, words: &str) {
        self.lock().said = (!words.is_empty()).then(|| Said {
            words: words.into(),
            until: None,
            ring: false,
        });
    }

    fn step(&self, words: &str) {
        // Finished and failed steps also go to the app window.
        if words.starts_with(['✓', '✗']) {
            self.story.add(Who::Note, words, None);
        }
        self.note(words);
    }

    fn draw(&self, drawing: Option<Drawing>) -> bool {
        let mut shared = self.lock();
        match drawing {
            None => shared.drawings.clear(),
            Some(_) if shared.drawings.len() >= DRAWINGS_AT_MOST => return false,
            Some(drawing) => shared.drawings.push(drawing),
        }
        shared.drawn_until = None;
        drop(shared);
        self.alive()
    }

    fn problem(&self, what: &str) {
        self.story.add(Who::Note, what, None);
        self.lock().problem = Some(what.into());
    }

    fn point(&self, at: Option<(Rect, bool)>) {
        self.lock().pointed = at;
    }

    fn teach(&self, words: &str) {
        if let Some(mouth) = self.mouth.get() {
            mouth.say(words);
            mouth.finish();
        }
        self.note(words);
        self.story.add(Who::Note, words, None);
    }

    fn speaking(&self) -> bool {
        self.mouth.get().is_some_and(|mouth| mouth.busy())
    }

    fn offer(&self, on: bool) {
        let until = self.system.now() + OFFERED;
        let mut shared = self.lock();
        shared.offer = on.then_some(until);
        if on && let Some(said) = &mut shared.said {
            said.until = Some(until);
        }
    }

    fn tags(&self, tags: &[crate::tags::Tag]) {
        self.lock().tags = tags
            .iter()
            .map(|tag| Drawing {
                shape: Shape::Tag,
                from: (tag.at.x, tag.at.y),
                to: (tag.at.x + tag.at.width, tag.at.y + tag.at.height),
                words: tag.label.clone(),
            })
            .collect();
    }

    fn site(&self, name: &str) {
        self.lock().site = Some(name.into());
    }

    fn agent(&self, name: &str) {
        self.lock().agent = Some(name.into());
        // Once for each request: the story knows.
        self.story.hand_over(name);
    }

    fn play(&self, fun: Fun) {
        self.lock().fun_asked = Some(fun);
    }

    fn aim(&self, places: &[(i32, i32)], area: Option<Rect>) -> bool {
        let now = self.system.now();
        let mut shared = self.lock();
        shared.aim = Some((now, places.to_vec(), area));
        places
            .iter()
            .any(|(x, y)| shared.covers.iter().any(|cover| cover.contains(*x, *y)))
    }
}

/// What a press on Mikuda started on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Spot {
    Button(Button),
    Cloud,
    Words,
    /// The ✕ of a live line under the notch.
    Line(usize),
    /// Something on the bar at the right edge.
    Side(usize),
    /// A button of the bubble beside a mark.
    Mark(usize),
}

struct Down {
    spot: Spot,
    at: (i32, i32),
    /// Where the character was.
    from: (i32, i32),
    question: Option<u64>,
    dragging: bool,
}

/// Where our cursor is and what it looks like.
#[derive(Clone)]
pub struct Shown {
    pub tip: (i32, i32),
    pub arrow: Arrow,
    pub outline: Option<Rect>,
    /// The outline is blue, for Show only and Guide; else amber.
    pub blue: bool,
}

/// The small box beside a target or our cursor.
#[derive(Clone, Debug, PartialEq)]
pub struct Pill {
    pub words: String,
    /// Without its shadow.
    pub area: Rect,
    /// The question it asks, and how much time is left. Without one it is a
    /// message, which never takes a click.
    pub asks: Option<(u64, u8)>,
}

/// Everything on the screen at one moment.
#[derive(Clone)]
pub struct View {
    pub mood: Mood,
    /// A fun face, only while idle.
    pub fun: Option<Fun>,
    pub words: Option<Words>,
    pub cursor: Option<Shown>,
    pub pill: Option<Pill>,
}

/// What a small box is about: its words, its target, and whether it asks.
type About = (String, Rect, bool);

pub struct Ui {
    system: Arc<dyn System>,
    guard: Arc<Guard>,
    panel: Panel,
    stage: Box<dyn Stage>,
    writer: Option<Writer>,

    at: (i32, i32),
    scale: f32,
    free: Rect,
    /// The real notch of the screen Mikuda's notch is on.
    real_notch: Option<Rect>,
    looked: Option<Duration>,

    start: Duration,
    last: Duration,
    mood: Mood,
    mood_since: Duration,
    /// Whose head is shown.
    head: Head,
    angle: f32,

    down: Option<Down>,
    hover: bool,
    /// The mouse is over the bar.
    over_bar: bool,
    typed: String,
    typing: bool,
    note: Option<(&'static str, Duration)>,
    run: u64,
    /// The last place Mikuda worked at in this piece of work.
    spot: Option<(i32, i32)>,
    trail: VecDeque<(Duration, (i32, i32))>,
    error_since: Option<Duration>,

    drawn_face: Option<(Face, Mood, (i32, i32), bool)>,
    drawn_bar: Option<(Words, layout::Bar)>,
    drawn_cursor: Option<DrawnCursor>,
    drawn_pill: Option<Pill>,
    /// When Confirm was last clicked, and the box that was clicked.
    confirmed: Option<(Option<Pill>, Duration)>,
    /// The last question whose box was really shown, and since when.
    boxed: Option<(u64, Duration)>,
    /// A question whose box could not be shown: it is on the bar.
    no_box: Option<u64>,
    /// The last place looked for, so that a box never jumps.
    placed: Option<(About, Option<Rect>)>,
    /// How wide the last words are.
    measured: Option<(String, f32, f32)>,
    drawn: Vec<Drawing>,
    closed: bool,
    /// A request the user just sent.
    asked: Option<String>,
    /// When the character was last clicked, to see a double click.
    clicked: Option<Duration>,
    /// A double click on the character asked for the quick panel.
    quick: bool,
    /// The last answer measured for showing in full, and its lines.
    full: Option<((String, bool, u32), Option<u8>)>,
    /// The notch's size on its way to the next, and how much of it is only
    /// the thin line of the notch at rest.
    shell: Option<([f32; 4], f32)>,
    drawn_shell: Option<([i32; 4], u8)>,
    /// The small face on the same way: its middle and its size.
    small_face: [f32; 3],
    /// When the notch last had something to show, or the mouse on it.
    awake: Option<Duration>,
    /// The front app fills the notch's screen.
    full_screen: bool,
    side: side::Side,
    marking: mark::Marking,
    /// The voice, which also listens while the user marks something.
    pub controls: crate::voice::Late,
    /// Whether anybody answers requests.
    pub answers: bool,
    /// How loud the user speaks, for the head.
    voice: u8,
    /// The notch instead of the floating character, and its place and
    /// picture without the face.
    notch: bool,
    notch_drawn: Option<(layout::Bar, Pixmap)>,
    /// The live lines under the notch: where each and its ✕ are, the timer
    /// it is, and what it said when drawn.
    lines_drawn: Vec<LiveLine>,
    /// What chooses a fun face, and the one shown.
    moments: Moments,
    fun: Option<Fun>,
    /// The fun face whose message was shown last.
    noted: Option<Fun>,
    /// Whether other apps play sound, as last found beside this thread.
    sound: Arc<Sound>,
    sound_looked: Duration,
    pub busy: bool,
}

impl Ui {
    pub fn new(
        system: Arc<dyn System>,
        guard: Arc<Guard>,
        panel: Panel,
        stage: Box<dyn Stage>,
        writer: Option<Writer>,
    ) -> Self {
        let now = system.now();
        let mut ui = Self {
            system,
            guard,
            panel,
            stage,
            writer,
            at: (0, 0),
            scale: 1.0,
            free: Rect {
                x: 0,
                y: 0,
                width: 1280,
                height: 720,
            },
            looked: None,
            start: now,
            last: now,
            mood: Mood::Idle,
            mood_since: now,
            head: Head::default(),
            angle: 0.0,
            down: None,
            hover: false,
            over_bar: false,
            typed: String::new(),
            typing: false,
            note: None,
            run: 0,
            spot: None,
            trail: VecDeque::new(),
            error_since: None,
            drawn_face: None,
            drawn_bar: None,
            drawn_cursor: None,
            drawn_pill: None,
            confirmed: None,
            boxed: None,
            no_box: None,
            placed: None,
            measured: None,
            drawn: Vec::new(),
            closed: false,
            asked: None,
            clicked: None,
            quick: false,
            full: None,
            shell: None,
            drawn_shell: None,
            small_face: [0.0; 3],
            awake: None,
            full_screen: false,
            side: Default::default(),
            marking: Default::default(),
            controls: Default::default(),
            answers: false,
            voice: 0,
            notch: false,
            notch_drawn: None,
            real_notch: None,
            lines_drawn: Vec::new(),
            moments: Moments {
                used: now,
                ..Moments::default()
            },
            fun: None,
            noted: None,
            sound: Arc::default(),
            sound_looked: Duration::ZERO,
            busy: false,
        };
        ui.first_place();
        ui
    }

    fn monitor(&self, at: (i32, i32)) -> Option<Monitor> {
        let monitors = self.system.monitors().ok()?;
        let middle = |m: &Monitor| {
            let s = m.dpi as f32 / 96.0;
            let room = layout::room(at, s);
            let (x, y) = room.middle();
            m.area.contains(x, y)
        };
        monitors
            .iter()
            .find(|m| middle(m))
            .or_else(|| monitors.iter().find(|m| m.area.contains(0, 0)))
            .or_else(|| monitors.first())
            .cloned()
    }

    /// The saved place, or the bottom right.
    fn first_place(&mut self) {
        let saved = settings::get(&*self.system, "place").and_then(|text| {
            let mut parts = text.split_whitespace().map(|p| p.parse::<i32>().ok());
            Some((parts.next()??, parts.next()??))
        });
        let gone = saved.is_none_or(|at| {
            self.system.monitors().is_ok_and(|monitors| {
                let (x, y) = (at.0.saturating_add(60), at.1.saturating_add(60));
                !monitors.iter().any(|m| m.area.contains(x, y))
            })
        });
        self.at = saved.filter(|_| !gone).unwrap_or((0, 0));
        if let Some(monitor) = self.monitor(self.at) {
            self.scale = monitor.dpi as f32 / 96.0;
            self.free = self.system.free_area(&monitor);
            if gone {
                self.at = layout::first_place(self.free, self.scale);
            }
        }
        self.at = layout::keep_inside(self.at, self.free, self.scale);
    }

    fn save_place(&self) {
        let place = format!("{} {}", self.at.0, self.at.1);
        // Not remembering the place is no reason to stop.
        let _ = settings::set(&*self.system, &[("place", Some(place))]);
    }

    /// Follow changes of monitors and scaling.
    fn look_around(&mut self, now: Duration) {
        if self.looked.is_some_and(|at| now.saturating_sub(at) < DONE) {
            return;
        }
        self.looked = Some(now);
        let notch = settings::get(&*self.system, "style").as_deref() == Some("notch");
        if notch != self.notch {
            self.notch = notch;
            // Start again in the other style.
            self.stage.hide(Piece::Character);
            self.stage.hide(Piece::Bar);
            self.drawn_face = None;
            self.drawn_bar = None;
            self.notch_drawn = None;
            self.shell = None;
            self.lines_drawn.clear();
            self.placed = None;
        }
        self.full_screen = false;
        // Only when the user asked for it: people work in full screen too.
        let hides = settings::on(&*self.system, HIDE_FULL) == Some(true);
        let mut at = self.at;
        if self.notch {
            // The notch is on the main monitor, or on the one the mouse is on,
            // and never moves.
            let monitors = self.system.monitors().unwrap_or_default();
            let mouse = settings::get(&*self.system, "notch_screen").as_deref() == Some("mouse");
            let (x, y) = if mouse { self.system.pointer() } else { (0, 0) };
            let chosen = monitors
                .iter()
                .find(|m| m.area.contains(x, y))
                .or_else(|| monitors.first());
            if let Some(monitor) = chosen {
                self.scale = monitor.dpi as f32 / 96.0;
                self.free = self.system.notch_area(monitor);
                self.real_notch = self.system.notch(monitor);
                self.full_screen = hides && fills(&*self.system, monitor);
                at = monitor.area.middle();
            }
        } else if let Some(monitor) = self.monitor(self.at) {
            self.scale = monitor.dpi as f32 / 96.0;
            self.free = self.system.free_area(&monitor);
            self.at = layout::keep_inside(self.at, self.free, self.scale);
        }
        if let Some(monitor) = self.monitor(at) {
            let full = hides && fills(&*self.system, &monitor);
            let free = self.system.free_area(&monitor);
            self.look_at_side(free, full);
        }
    }

    /// Whether a double click asked for the quick panel, once.
    pub fn take_quick(&mut self) -> bool {
        std::mem::take(&mut self.quick)
    }

    /// The request the user just sent, once.
    pub fn take_request(&mut self) -> Option<String> {
        self.asked.take()
    }

    /// One picture's worth of time. False once the user closed Mikuda.
    pub fn frame(&mut self) -> bool {
        let now = self.system.now();
        self.panel.lock().beat = now;
        self.look_around(now);
        for typed in self.stage.pump() {
            self.typed(typed);
        }
        for touch in self.system.touches() {
            self.touch(touch);
        }
        self.drag();
        self.mark_frame(now);
        if self.closed {
            return false;
        }
        let snapshot = self.guard.snapshot();
        let view = self.view(&snapshot);
        self.render(&view);
        true
    }

    /// How wide words are, half bold, in real pixels.
    fn measure(&mut self, text: &str, size: f32) -> f32 {
        if let Some((last, at, wide)) = &self.measured
            && last == text
            && *at == size
        {
            return *wide;
        }
        let wide = match &mut self.writer {
            Some(writer) => writer.width(text, size, true),
            None => text.chars().count() as f32 * size * 0.55,
        };
        self.measured = Some((text.into(), size, wide));
        wide
    }

    fn bar(&mut self, words: &Words) -> layout::Bar {
        let s = self.scale;
        let empty = crate::tongue::shown(wording::EMPTY_BOX);
        let text = match words.kind {
            Kind::Typing if words.typed.is_empty() => &empty,
            Kind::Typing => &words.typed,
            _ => &words.main,
        };
        let wide = self.measure(text, draw::BAR_WORDS * s) + words.more() * s;
        // Under the user's hand the buttons stay where they are.
        let held = self
            .drawn_bar
            .as_ref()
            .filter(|(old, _)| self.over_bar && old.kind != Kind::Stopped)
            .map(|(_, bar)| bar.area.x + bar.area.width);
        if self.notch {
            self.notch_place(Some(words.kind), wide, words.resume, held)
        } else {
            layout::bar(words.kind, wide, words.resume, self.at, self.free, s, held)
        }
    }

    /// Where the notch goes: round the screen's real one, if it has one.
    fn notch_place(
        &self,
        kind: Option<Kind>,
        wide: f32,
        resume: bool,
        held: Option<i32>,
    ) -> layout::Bar {
        match self.real_notch {
            Some(real) => layout::around(real, kind, wide, resume, self.free, self.scale, held),
            None => layout::notch(kind, wide, resume, self.free, self.scale, held),
        }
    }

    /// How many lines a long answer needs to show in full; `None` when it
    /// fits on one.
    fn full_lines(&mut self, words: &Words) -> Option<u8> {
        let s = self.scale;
        let key = (words.main.clone(), self.notch, s.to_bits());
        if let Some((last, lines)) = &self.full
            && *last == key
        {
            return *lines;
        }
        let mut full = words.clone();
        full.kind = Kind::Full(2);
        let bar = self.bar(&full);
        let (left, right) = draw::text_room(&bar, s);
        let room = right - left;
        let size = draw::BAR_WORDS * s;
        let count = match &mut self.writer {
            Some(writer) => writer.lines(&words.main, size, true, room),
            None => (self.measure(&words.main, size) / room).ceil() as usize,
        };
        let lines = (count > 1).then(|| count.min(usize::from(FULL_MOST)) as u8);
        self.full = Some((key, lines));
        lines
    }

    /// Whether the mouse is on the words: on the bar, or on the notch.
    fn on_words(&self) -> bool {
        self.over_bar || (self.notch && self.hover)
    }

    /// Where Mikuda itself is: the character's room, or the notch.
    fn home(&self) -> Rect {
        match &self.notch_drawn {
            Some((place, _)) if self.notch => place.area,
            // The notch is hidden.
            None if self.notch => Rect {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            },
            _ => layout::room(self.at, self.scale),
        }
    }

    /// Put a small box close to what it is about. `None` when there is no
    /// room: then it is all on the bar.
    fn place(&mut self, about: &About) -> Option<Rect> {
        if let Some((last, place)) = &self.placed
            && last == about
        {
            return *place;
        }
        let s = self.scale;
        let (words, target, asks) = about;
        let wide = self.measure(words, draw::PILL_WORDS * s);
        let width = layout::pill_width(wide, *asks, s);
        let (x, y) = target.middle();
        let free = self
            .system
            .monitors()
            .ok()?
            .iter()
            .find(|m| m.area.contains(x, y))
            .map(|m| self.system.free_area(m))?;
        // Never over Mikuda, its bar, our cursor or the other places.
        let room = self.home();
        let mut avoid = vec![
            room,
            Rect {
                x: room.x + (room.width - (370.0 * s) as i32) / 2,
                y: room.y + (layout::BAR_TOP * s) as i32,
                width: (370.0 * s) as i32,
                height: (44.0 * s) as i32,
            },
            arrow_room((target.x + target.width, target.y + target.height), s),
        ];
        if *asks && self.notch {
            // The notch opens to its widest for the same question.
            let wide = (layout::WIDEST_ASKING * s) as i32;
            let real = self.real_notch.map_or(0, |real| real.height);
            avoid.push(Rect {
                x: self.free.x + (self.free.width - wide) / 2,
                y: self.free.y,
                width: wide,
                height: real + (layout::TALL * s) as i32,
            });
        }
        if *asks && let Some((_, places, _)) = &self.panel.lock().aim {
            let near = (20.0 * s) as i32;
            avoid.extend(places.iter().map(|(x, y)| Rect {
                x: x - near,
                y: y - near,
                width: 2 * near,
                height: 2 * near,
            }));
        }
        // With our cursor itself as the target, it is in the way already.
        let above = *asks || self.spot_area() != Some(*target);
        if !above {
            avoid.remove(2);
        }
        let place = layout::pill(*target, width, &avoid, free, s, above);
        self.placed = Some((about.clone(), place));
        place
    }

    /// Where our cursor waits, as big as it is drawn.
    fn spot_area(&self) -> Option<Rect> {
        self.spot.map(|spot| arrow_room(spot, self.scale))
    }

    fn spot_at(&self, x: i32, y: i32) -> Option<Spot> {
        if let Some(pill) = &self.drawn_pill
            && pill.asks.is_some()
            && pill.area.contains(x, y)
        {
            return Some(Spot::Button(Button::Confirm));
        }
        if self.marking.holds(x, y) {
            return self.marking.spot(x, y).map(Spot::Mark);
        }
        if self.side.holds(x, y) {
            return self.side.spot(x, y).map(Spot::Side);
        }
        if self.notch {
            if let Some(i) = self
                .lines_drawn
                .iter()
                .position(|line| line.close.contains(x, y))
            {
                return Some(Spot::Line(i));
            }
            let (place, _) = self.notch_drawn.as_ref()?;
            if let Some((button, _)) = place.buttons.iter().find(|(_, r)| r.contains(x, y)) {
                return Some(Spot::Button(*button));
            }
            // Anywhere on it is Mikuda: one click writes, two open the panel.
            return place.area.contains(x, y).then_some(Spot::Cloud);
        }
        if self.hover && layout::close(self.at, self.scale).contains(x, y) {
            return Some(Spot::Button(Button::Close));
        }
        if let Some((_, bar)) = &self.drawn_bar
            && let Some((button, _)) = bar.buttons.iter().find(|(_, r)| r.contains(x, y))
        {
            return Some(Spot::Button(*button));
        }
        if layout::on_cloud(self.at, self.scale, x, y) {
            return Some(Spot::Cloud);
        }
        self.drawn_bar
            .as_ref()
            .is_some_and(|(_, bar)| bar.area.contains(x, y))
            .then_some(Spot::Words)
    }

    /// In the demo clicks are only said, so they can be tried.
    fn demo_touch(&mut self, touch: Touch) {
        if touch.from != Whose::User {
            return;
        }
        if touch.down {
            self.down = self.spot_at(touch.x, touch.y).map(|spot| Down {
                spot,
                at: (touch.x, touch.y),
                from: self.at,
                question: None,
                dragging: false,
            });
        } else if let Some(down) = self.down.take() {
            if down.dragging {
                self.looked = None;
                self.save_place();
            } else if let Spot::Button(button) = down.spot
                && self.spot_at(touch.x, touch.y) == Some(down.spot)
            {
                println!("You pressed {button:?}.");
                self.closed = button == Button::Close;
            }
        }
    }

    fn touch(&mut self, touch: Touch) {
        // Only a real hand presses anything.
        if touch.from != Whose::User {
            return;
        }
        if touch.down {
            let question = self.panel.lock().question.as_ref().map(|q| q.number);
            if let Some(Spot::Side(at)) = self.spot_at(touch.x, touch.y) {
                self.hold_side(at);
            }
            self.down = self.spot_at(touch.x, touch.y).map(|spot| Down {
                spot,
                at: (touch.x, touch.y),
                from: self.at,
                question,
                dragging: false,
            });
            return;
        }
        let Some(down) = self.down.take() else {
            return;
        };
        if down.dragging {
            self.looked = None;
            self.save_place();
        } else if self.spot_at(touch.x, touch.y) == Some(down.spot) {
            match down.spot {
                Spot::Button(button) => self.press(button, down.question),
                // The second click of a double click on Confirm.
                Spot::Cloud if self.notch && self.just_confirmed() => {}
                Spot::Cloud => {
                    let now = self.system.now();
                    let double = self
                        .clicked
                        .is_some_and(|at| now.saturating_sub(at) < DOUBLE_CLICK);
                    self.clicked = (!double).then_some(now);
                    if double {
                        self.stop_typing(false);
                        self.quick = true;
                    } else {
                        self.start_typing();
                    }
                }
                // ✕ on a timer's line cancels that timer.
                Spot::Line(i) => {
                    if let (Some(line), Some(timers)) =
                        (self.lines_drawn.get(i), self.panel.timers.get())
                    {
                        timers.cancel(line.due, &line.message);
                    }
                }
                Spot::Side(at) => self.press_side(at),
                Spot::Mark(at) => self.press_mark(at),
                Spot::Words if !self.just_confirmed() => self.start_typing(),
                Spot::Words => {}
            }
        }
    }

    fn drag(&mut self) {
        let (x, y) = self.system.pointer();
        self.hover = self.home().contains(x, y);
        self.over_bar = self
            .drawn_bar
            .as_ref()
            .is_some_and(|(_, bar)| bar.area.contains(x, y));
        let Some(down) = &mut self.down else {
            return;
        };
        // The notch stays where it is.
        if down.spot != Spot::Cloud || self.notch {
            return;
        }
        let (dx, dy) = (x - down.at.0, y - down.at.1);
        if dx * dx + dy * dy >= DRAG * DRAG {
            down.dragging = true;
        }
        if !down.dragging {
            return;
        }
        let at = (down.from.0 + dx, down.from.1 + dy);
        // It may move to another monitor.
        if let Some(monitor) = self.monitor(at) {
            self.scale = monitor.dpi as f32 / 96.0;
            self.free = self.system.free_area(&monitor);
        }
        self.at = layout::keep_inside(at, self.free, self.scale);
    }

    fn press(&mut self, button: Button, question: Option<u64>) {
        let now = self.system.now();
        match button {
            // The song's player: only ever the user's own click (`touch`
            // takes no other). It goes to the app that plays, not through
            // the mouse or keyboard, so it waits for nothing here.
            Button::Previous | Button::PlayPause | Button::Next => {
                let key = match button {
                    Button::Previous => Media::Previous,
                    Button::Next => Media::Next,
                    _ => Media::PlayPause,
                };
                let (system, sound) = (self.system.clone(), self.sound.clone());
                let _ = std::thread::Builder::new()
                    .name("player".into())
                    .spawn(move || {
                        system.media(key);
                        // Then show what it does now.
                        std::thread::sleep(Duration::from_millis(300));
                        sound.look(&*system);
                    });
            }
            Button::Stop => {
                self.stop_typing(false);
                self.note = None;
                self.panel.lock().problem = None;
                self.guard.press(Whose::User, Press::Stop);
            }
            Button::Resume => {
                self.panel.lock().problem = None;
                self.guard.resume();
            }
            // Only a real hand comes here (`touch` takes no other).
            Button::DoIt => {
                if self.panel.lock().offer.take().is_some() {
                    self.asked = Some(crate::brain::teach::DO_MARK.into());
                }
            }
            Button::Confirm | Button::Cancel => {
                // Only the question that was on the screen when pressed.
                let asked = self
                    .panel
                    .lock()
                    .question
                    .as_ref()
                    .filter(|q| Some(q.number) == question)
                    .map(|q| {
                        let since = match self.boxed {
                            Some((number, at)) if number == q.number => at,
                            _ => q.since,
                        };
                        (q.number, now.saturating_sub(since) >= READ_FIRST)
                    });
                match (button, asked) {
                    (Button::Confirm, Some((number, true))) => {
                        self.guard.press(Whose::User, Press::Confirm(number));
                        self.panel.lock().question = None;
                        // A second click of a double click lands on nothing.
                        let pill = self.drawn_pill.clone().filter(|p| p.asks.is_some());
                        self.confirmed = Some((pill, now));
                    }
                    (Button::Cancel, Some((number, _))) => {
                        self.guard.press(Whose::User, Press::Cancel(number));
                    }
                    _ => {}
                }
            }
            Button::Close => {
                self.stop_typing(false);
                self.guard.press(Whose::User, Press::Stop);
                self.closed = true;
            }
        }
    }

    fn start_typing(&mut self) {
        if self.typing {
            return;
        }
        self.note = None;
        self.panel.clear();
        // Running work pauses before the bar takes the keyboard.
        self.guard.start_typing();
        if self.stage.take_keyboard() {
            self.typing = true;
            self.typed.clear();
        } else {
            self.guard.end_typing(false);
            self.say(wording::NO_KEYBOARD);
        }
    }

    fn stop_typing(&mut self, sent: bool) {
        if !self.typing {
            return;
        }
        self.typing = false;
        self.side.writes = false;
        self.typed.clear();
        self.guard.end_typing(sent);
        self.stage.give_keyboard_back();
    }

    fn say(&mut self, what: &'static str) {
        self.note = Some((what, self.system.now() + NOTE));
    }

    fn typed(&mut self, typed: Typed) {
        if !self.typing {
            return;
        }
        match typed {
            Typed::Text(text) => {
                for letter in text.chars() {
                    if self.typed.chars().count() >= LONGEST_REQUEST {
                        break;
                    }
                    if matches!(letter, '\n' | '\t') {
                        self.typed.push(' ');
                    } else if !letter.is_control() {
                        self.typed.push(letter);
                    }
                }
            }
            Typed::Backspace => {
                // One whole character, even one made of several parts.
                if let Some((start, _)) = self.typed.grapheme_indices(true).next_back() {
                    self.typed.truncate(start);
                }
            }
            Typed::Enter { real } => {
                if real {
                    self.send_typed();
                }
            }
            Typed::Escape => {
                self.side_escape();
                self.stop_typing(false);
            }
            Typed::Left => self.stop_typing(false),
        }
    }

    /// A real hand sent what is in the box.
    fn send_typed(&mut self) {
        let request = self.typed.trim().to_string();
        if !self.typing || request.is_empty() {
            return;
        }
        let request = self.side_request(request);
        self.stop_typing(true);
        if self.answers {
            let marks = self.panel.life.get().map(|life| &life.marks);
            self.asked = Some(match marks {
                Some(marks) => marks.claim(request),
                None => request,
            });
        } else {
            self.say(wording::ONLY_A_TEST);
        }
    }

    /// Decide what to show.
    fn view(&mut self, snapshot: &Snapshot) -> View {
        let now = self.system.now();
        let talking = self.panel.mouth.get().is_some_and(|mouth| mouth.busy());
        let (question, mut problem, aim, said, hearing, told, pointed, site, title) = {
            let mut shared = self.panel.lock();
            // The words stay at least as long as they are spoken, and while
            // the mouse is on them.
            if (talking || self.on_words())
                && let Some(Said {
                    until: Some(until), ..
                }) = &mut shared.said
            {
                *until = (*until).max(now + DONE);
            }
            let over = |until: Option<Duration>| until.is_some_and(|until| now >= until);
            if shared.said.as_ref().is_some_and(|said| over(said.until)) {
                shared.said = None;
            }
            if shared.said.is_none() && !matches!(snapshot.state, State::Running | State::Asking) {
                shared.agent = None;
            }
            self.head = if shared.agent.is_some() {
                Head::Own(own::DESIGNER)
            } else {
                Head::Mikuda
            };
            if over(shared.drawn_until) {
                shared.drawings.clear();
                shared.drawn_until = None;
            }
            (
                shared.question.clone(),
                shared.problem.clone(),
                shared.aim.clone(),
                shared
                    .said
                    .as_ref()
                    .map(|said| (said.words.clone(), said.ring)),
                shared.hearing,
                shared.note.take(),
                shared.pointed,
                shared.site.clone(),
                shared.title.clone(),
            )
        };
        self.voice = hearing.unwrap_or(0);
        if let Some(told) = told {
            self.say(told);
        }
        // Esc twice, or a newer request, ended the typing.
        if self.typing && snapshot.state != State::Typing {
            self.typing = false;
            self.typed.clear();
            self.stage.give_keyboard_back();
        }
        if snapshot.run != self.run {
            self.run = snapshot.run;
            if matches!(snapshot.state, State::Running) {
                self.spot = None;
                self.note = None;
                self.panel.lock().problem = None;
                problem = None;
            }
        }
        if self.note.is_some_and(|(_, until)| now >= until) {
            self.note = None;
        }
        let working = snapshot
            .acted
            .is_some_and(|at| now.saturating_sub(at) < WORKING);
        let done = snapshot
            .done
            .is_some_and(|at| now.saturating_sub(at) < DONE);
        let mood = match snapshot.state {
            State::Listening => Mood::Listening,
            State::Typing => Mood::Editing,
            // The talk key is held while the brain only thinks.
            State::Running if hearing.is_some() => Mood::Listening,
            State::Running if working => Mood::Working,
            State::Running => Mood::Thinking,
            State::Asking => Mood::Asking,
            _ if problem.is_some() => Mood::Error,
            State::Paused => Mood::Paused,
            State::Stopped => Mood::Stopped,
            State::Ready if done => Mood::Done,
            State::Ready => Mood::Idle,
        };
        let fun = self.choose_fun(mood, now, said.is_some() || self.note.is_some());
        let song = fun
            .filter(|fun| matches!(fun, Fun::Music | Fun::Dance))
            .and_then(|_| self.sound.song());

        let mut words = Words {
            kind: Kind::Busy,
            mood,
            main: String::new(),
            ring: 0,
            typed: String::new(),
            resume: false,
            beat: (now.as_millis() % 1100 * 1000 / 1100) as u16,
            song: None,
            crew: Vec::new(),
        };
        let at_work = matches!(snapshot.state, State::Running);
        // The bubble beside a mark says it already.
        let in_bubble = self.mark_speaks();
        // Where a small box goes, and the one that is there.
        // The box that was just clicked stays a moment, and does nothing.
        let mut pill = self
            .confirmed
            .as_ref()
            .filter(|_| self.just_confirmed())
            .and_then(|(pill, _)| pill.clone());
        // Our cursor stays while it has something to say.
        let mut speaks = false;
        let stopped_or_paused = matches!(snapshot.state, State::Paused | State::Stopped);
        let note = self.note.filter(|_| {
            matches!(
                snapshot.state,
                State::Ready | State::Listening | State::Paused | State::Stopped
            )
        });
        let phone = self.panel.phone_sees();
        let steers = self.guard.phone_controls();
        let computer = self.panel.computer_sees();
        // Always with the name of the computer.
        let named = |words: &str, name: &str| format!("{}: {name}", crate::tongue::shown(words));
        let files = self.panel.files_seen();
        let shown = if let Some((note, _)) = note {
            words.kind = Kind::Message;
            words.main = note.into();
            true
        } else if let Some((said, _)) = said.filter(|(_, ring)| {
            !in_bubble && (*ring && !matches!(mood, Mood::Asking | Mood::Editing))
                || match mood {
                    Mood::Thinking | Mood::Working | Mood::Done | Mood::Idle => true,
                    // A follow-up is open: the answer stays until the user speaks.
                    Mood::Listening => hearing.is_none(),
                    _ => false,
                }
        }) {
            let pointed = pointed.filter(|_| at_work).map(|(area, _)| area);
            let asks_user = !at_work && said.trim_end().ends_with('?');
            let target = pointed.or_else(|| self.spot_area().filter(|_| asks_user));
            let about = target
                .filter(|_| !snapshot.behind)
                .map(|target| (said.clone(), target, false));
            if let Some(about) = about
                && let Some(area) = self.place(&about)
            {
                // The box says it, right where the user looks.
                pill = Some(Pill {
                    words: about.0,
                    area,
                    asks: None,
                });
                speaks = asks_user;
                words.main = title.unwrap_or_else(|| wording::YOUR_TURN.into());
            } else if at_work && let Some(title) = title {
                // One title for the whole work. Each step is in the chat.
                words.main = title;
            } else {
                words.kind = Kind::Reply;
                words.main = said;
                words.resume = !at_work && self.panel.lock().offer.is_some_and(|until| now < until);
            }
            true
        } else {
            match mood {
                // A job or "Watch me" runs beside the chat: Stop stays in reach.
                Mood::Idle if self.guard.beside() => {
                    words.main = if self.guard.learning() {
                        wording::WATCHING.into()
                    } else {
                        wording::JOB.into()
                    };
                    true
                }
                // Said all the time, with Stop beside it.
                Mood::Idle if files && !steers => {
                    words.main = wording::FILES_SEEN.into();
                    true
                }
                Mood::Idle if phone => {
                    words.main = match &computer {
                        _ if steers => String::new(),
                        Some(name) => named(wording::COMPUTER_SEES, name),
                        None => wording::PHONE_SEES.into(),
                    };
                    true
                }
                Mood::Idle => match song {
                    // The song another app plays, while Mikuda dances to it.
                    Some(mut song) => {
                        // It opens into a player while the mouse is on it.
                        words.kind = if !song.only_name && (self.over_bar || self.hover) {
                            Kind::Player
                        } else {
                            Kind::Music
                        };
                        words.main = song.title.clone();
                        song.at = song.time(now);
                        song.found = now;
                        let paused = song.paused;
                        words.song = Some(song);
                        words.beat = if paused {
                            250
                        } else {
                            (now.as_millis() % 1600 * 1000 / 1600) as u16
                        };
                        true
                    }
                    None => false,
                },
                Mood::Error => {
                    words.kind = Kind::Message;
                    words.main = problem.unwrap_or_default();
                    words.resume = stopped_or_paused;
                    let target = self.spot_area().filter(|_| !snapshot.behind);
                    let about = target.map(|target| (words.main.clone(), target, false));
                    if let Some(about) = about
                        && let Some(area) = self.place(&about)
                    {
                        pill = Some(Pill {
                            words: about.0,
                            area,
                            asks: None,
                        });
                        words.main = wording::PROBLEM.into();
                    }
                    true
                }
                Mood::Paused => {
                    words.kind = Kind::Paused;
                    words.main = wording::PAUSED.into();
                    words.resume = true;
                    true
                }
                Mood::Stopped => {
                    words.kind = Kind::Stopped;
                    words.main = wording::STOPPED.into();
                    true
                }
                Mood::Asking => {
                    words.main = wording::ASKING.into();
                    if let Some(question) = question {
                        let waits = snapshot.question_time;
                        let left = waits.saturating_sub(now.saturating_sub(question.since));
                        let steps = f32::from(draw::RING_STEPS);
                        let left = (left.as_secs_f32() / waits.as_secs_f32() * steps).ceil() as u8;
                        pill = self.beside(&question, aim.as_ref(), snapshot.behind, left);
                        if pill.is_none() || self.notch {
                            // No place beside it: on the bar, and only a click.
                            // The notch asks it too, for who looks there.
                            words.kind = Kind::Asking;
                            words.main = format!("{}?", question.what);
                            words.ring = left;
                        }
                    }
                    true
                }
                Mood::Editing => {
                    words.kind = Kind::Typing;
                    words.typed = self.typed.clone();
                    // In the bubble at the right edge it is written there.
                    !self.side.writes
                }
                Mood::Listening | Mood::Thinking | Mood::Working | Mood::Done => {
                    words.main = match (mood, title) {
                        (Mood::Thinking | Mood::Working, Some(title)) => title,
                        (Mood::Listening, _) => wording::LISTENING.into(),
                        (Mood::Thinking, _) => wording::THINKING.into(),
                        (Mood::Working, _) => wording::WORKING.into(),
                        _ => wording::DONE.into(),
                    };
                    true
                }
            }
        };
        // Only thinking moves the dots, so nothing else is redrawn for them.
        if !matches!(words.kind, Kind::Music | Kind::Player)
            && (mood != Mood::Thinking || words.kind != Kind::Busy)
        {
            words.beat = 0;
        }
        words.main = crate::tongue::shown(&words.main);
        if self.notch && at_work {
            words.crew = self.side.at_work();
        }
        // Also at work and in a question the user sees that the phone looks.
        let mark = match &computer {
            Some(_) => wording::COMPUTER,
            None => wording::PHONE,
        };
        if steers {
            let sign = match &computer {
                Some(name) => named(wording::COMPUTER_CONTROLS, name),
                None => crate::tongue::shown(wording::PHONE_CONTROLS),
            };
            let dot = if words.main.is_empty() { "" } else { " · " };
            words.main = format!("{mark}{sign}{dot}{}", words.main);
        } else if phone {
            words.main = format!("{mark}{}", words.main);
        }
        if files {
            words.main = format!("{}{}", wording::FILES, words.main);
        }
        // In Background the bar always says where Mikuda is, and no cursor of
        // ours is on the user's screen.
        if snapshot.behind && matches!(words.kind, Kind::Busy | Kind::Reply) {
            let site = site.as_deref().unwrap_or(wording::BEHIND);
            let site = crate::tongue::shown(site);
            words.main = format!("{site} · {}", words.main);
        }
        // A long answer opens in full while the mouse is on it.
        if words.kind == Kind::Reply
            && self.on_words()
            && let Some(lines) = self.full_lines(&words)
        {
            words.kind = Kind::Full(lines);
        }
        let cursor = if let Some(ours) = self.mark_cursor() {
            Some(ours)
        } else if snapshot.behind {
            self.spot = None;
            None
        } else {
            self.cursor(snapshot, mood, aim, pointed)
                .or_else(|| self.speaking().filter(|_| speaks))
        };
        View {
            mood,
            fun,
            words: shown.then_some(words),
            cursor,
            pill,
        }
    }

    /// The box for a question about a place on the screen, if it can be shown
    /// there.
    fn beside(
        &mut self,
        question: &Question,
        aim: Option<&Aim>,
        behind: bool,
        left: u8,
    ) -> Option<Pill> {
        if !question.here || behind || self.no_box == Some(question.number) {
            return None;
        }
        let target = aimed_at(aim?, self.scale)?;
        let about = (
            wording::question(&question.what, question.tab),
            target,
            true,
        );
        let area = self.place(&about)?;
        Some(Pill {
            words: about.0,
            area,
            asks: Some((question.number, left)),
        })
    }

    fn just_confirmed(&self) -> bool {
        let now = self.system.now();
        self.confirmed
            .as_ref()
            .is_some_and(|(_, at)| now.saturating_sub(*at) < DOUBLE_CLICK)
    }

    /// Our cursor after the work, beside what it still says.
    fn speaking(&self) -> Option<Shown> {
        Some(Shown {
            tip: self.spot?,
            arrow: Arrow {
                mood: Mood::Working,
                trail: Vec::new(),
                ring: None,
                glow: 0.0,
                solid: 1.0,
            },
            outline: None,
            blue: false,
        })
    }

    fn cursor(
        &mut self,
        snapshot: &Snapshot,
        mood: Mood,
        aim: Option<Aim>,
        pointed: Option<(Rect, bool)>,
    ) -> Option<Shown> {
        let now = self.system.now();
        let s = self.scale;
        if mood == Mood::Error {
            self.error_since.get_or_insert(now);
        } else {
            self.error_since = None;
        }
        // Show only and Guide: our cursor waits beside the thing, which is
        // outlined. It never moves the user's pointer.
        if mood == Mood::Thinking
            && let Some((area, risky)) = pointed
        {
            let tip = (area.x + area.width, area.y + area.height);
            self.spot = Some(tip);
            return Some(Shown {
                tip,
                arrow: Arrow {
                    mood,
                    trail: Vec::new(),
                    ring: None,
                    glow: (now.as_millis() % 1600) as f32 / 1600.0,
                    solid: 1.0,
                },
                outline: Some(area),
                blue: !risky,
            });
        }
        if mood == Mood::Working {
            // A little behind the user's own, so both can be seen.
            let (x, y) = self.system.pointer();
            let behind = (mark::BEHIND * s) as i32;
            let place = (x + behind, y + behind);
            self.spot = Some(place);
            self.trail.push_back((now, place));
        }
        while self
            .trail
            .front()
            .is_some_and(|(at, _)| now.saturating_sub(*at) > TRAIL || mood != Mood::Working)
        {
            self.trail.pop_front();
        }
        let mut arrow = Arrow {
            mood,
            trail: Vec::new(),
            ring: None,
            glow: 0.0,
            solid: 1.0,
        };
        let mut outline = None;
        let tip = match mood {
            Mood::Working => {
                let tip = self.spot?;
                arrow.trail = self
                    .trail
                    .iter()
                    .map(|(_, (x, y))| (x - tip.0, y - tip.1))
                    .collect();
                arrow.ring = snapshot.clicked.and_then(|(at, _)| {
                    let age = now.saturating_sub(at);
                    (age < RING).then(|| age.as_secs_f32() / RING.as_secs_f32())
                });
                tip
            }
            Mood::Thinking => {
                arrow.glow = (now.as_millis() % 1600) as f32 / 1600.0;
                self.spot?
            }
            Mood::Asking => {
                let area = aimed_at(&aim?, s)?;
                outline = Some(area);
                (area.x + area.width, area.y + area.height)
            }
            Mood::Paused => self.spot?,
            Mood::Error => {
                let since = now.saturating_sub(self.error_since.unwrap_or(now));
                let (x, y) = self.spot?;
                let t = since.as_secs_f32() / 0.4;
                let shake = if t < 1.0 {
                    (t * TAU_3).sin() * (1.0 - t) * 7.0 * s
                } else {
                    0.0
                };
                (x + shake as i32, y)
            }
            Mood::Done => {
                let age = now.saturating_sub(snapshot.done?);
                arrow.solid = ((DONE - age.min(DONE)).as_secs_f32() / 0.6).min(1.0);
                self.spot?
            }
            _ => return None,
        };
        Some(Shown {
            tip,
            arrow,
            outline,
            blue: false,
        })
    }

    /// Put a view on the screen, redrawing only what changed.
    pub fn render(&mut self, view: &View) {
        let now = self.system.now();
        if view.mood != self.mood {
            self.mood = view.mood;
            self.mood_since = now;
        }
        // A stall must not make things jump.
        let elapsed = now.saturating_sub(self.last).as_secs_f32().min(0.1);
        self.last = now;

        let face = self.face(view.mood, view.fun, now, elapsed);
        self.render_side(view, face, now, elapsed);
        if self.notch {
            if self.full_screen && quiet(view) {
                self.hide_notch();
                self.render_rest(view, now);
                return;
            }
            self.render_notch(view, face, elapsed);
            let notch = self.home();
            self.render_lines(notch);
        } else {
            self.render_floating(view, face);
        }
        self.render_rest(view, now);
    }

    /// Out of the way of a full screen app, until there is something to say.
    fn hide_notch(&mut self) {
        if self.notch_drawn.is_none() && self.lines_drawn.is_empty() {
            return;
        }
        self.stage.hide(Piece::Bar);
        self.stage.hide(Piece::Character);
        self.notch_drawn = None;
        self.shell = None;
        self.drawn_bar = None;
        self.drawn_face = None;
        self.lines_drawn.clear();
    }

    /// The notch at the top of the screen: a thin line while there is nothing
    /// to say, and the bar with the small face in it when there is, or when
    /// the mouse comes. It grows and shrinks from one to the other.
    fn render_notch(&mut self, view: &View, face: Face, elapsed: f32) {
        let s = self.scale;
        let now = self.system.now();
        if self.hover || view.words.is_some() || view.mood != Mood::Idle || self.down.is_some() {
            self.awake = Some(now);
        }
        let rests = self
            .awake
            .is_none_or(|awake| now.saturating_sub(awake) >= REST);
        let bar = view
            .words
            .as_ref()
            .map(|words| (words.clone(), self.bar(words)));
        let place = match &bar {
            Some((_, place)) => place.clone(),
            None if rests => layout::resting(self.real_notch, self.free, s),
            None => self.notch_place(None, 0.0, false, None),
        };
        let same = self
            .notch_drawn
            .as_ref()
            .is_some_and(|(drawn, _)| *drawn == place);
        if bar != self.drawn_bar || !same {
            let empty = Words {
                kind: Kind::Message,
                mood: view.mood,
                main: String::new(),
                ring: 0,
                typed: String::new(),
                resume: false,
                beat: 0,
                song: None,
                crew: Vec::new(),
            };
            let words = view.words.as_ref().unwrap_or(&empty);
            self.notch_drawn = draw::bar(self.writer.as_mut(), words, &place, s)
                .map(|pixels| (place.clone(), pixels));
            self.drawn_bar = bar;
            self.drawn_face = None;
        }
        // One step on the way to its size.
        let area = place.area;
        let goal = [area.x, area.y, area.width, area.height].map(|side| side as f32);
        let line = if rests { 1.0 } else { 0.0 };
        let step = 1.0 - (-elapsed / MORPH).exp();
        let near = |from: f32, to: f32, close: f32| {
            let next = from + (to - from) * step;
            if (next - to).abs() < close { to } else { next }
        };
        // At rest the face waits in the middle of the line.
        let at = place.face.unwrap_or(Rect {
            x: area.x + area.width / 2,
            y: area.y,
            width: 0,
            height: 0,
        });
        let face_goal = [
            at.x as f32 + at.width as f32 / 2.0,
            at.y as f32 + at.height as f32 / 2.0,
            at.width.min(at.height) as f32,
        ];
        let (shell, rest) = match self.shell {
            Some((mut shell, rest)) if self.system.animations() => {
                for (side, goal) in shell.iter_mut().zip(goal) {
                    *side = near(*side, goal, 0.8);
                }
                for (side, goal) in self.small_face.iter_mut().zip(face_goal) {
                    *side = near(*side, goal, 0.8);
                }
                (shell, near(rest, line, 0.02))
            }
            _ => {
                self.small_face = face_goal;
                (goal, line)
            }
        };
        self.shell = Some((shell, rest));
        let [x, y, width, height] = shell.map(|side| side.round() as i32);
        let drawn = ([x, y, width, height], (rest * 255.0) as u8);
        // At rest nothing moves, so nothing is drawn again.
        let key = (face, view.mood, (x, y), false);
        if self.drawn_shell == Some(drawn)
            && (rest >= 1.0 || self.drawn_face.as_ref() == Some(&key))
            && self.drawn_face.is_some()
        {
            return;
        }
        let Some((place, base)) = &self.notch_drawn else {
            return;
        };
        let pixels = if shell != goal || rest > 0.0 || self.small_face != face_goal {
            // What it becomes slides down in it.
            let at = (area.x - x, (height - area.height).min(0));
            let [middle, down, side] = self.small_face;
            let corner = |at: f32| (at - side / 2.0).round() as i32;
            let mut moving = place.clone();
            moving.area = Rect {
                x,
                y,
                width,
                height,
            };
            moving.face = (side >= 4.0).then(|| Rect {
                x: corner(middle),
                y: corner(down),
                width: side as i32,
                height: side as i32,
            });
            let size = (width, height);
            let draw_face = |pixels: &mut Pixmap| {
                draw::notch_face(pixels, &moving, view.mood, face, s);
            };
            let ear = place.ear as f32;
            let seen = (rest, draw::words_seen(area.width - width, s));
            match draw::between(base, at, size, ear, seen, s, draw_face) {
                Some(pixels) => pixels,
                None => return,
            }
        } else {
            let mut pixels = base.clone();
            draw::notch_face(&mut pixels, place, view.mood, face, s);
            pixels
        };
        self.stage.show(Piece::Bar, (x, y), &draw::picture(pixels));
        self.drawn_shell = Some(drawn);
        self.drawn_face = Some(key);
    }

    /// The timers under the notch, counting down, in the cloud's own window,
    /// which the notch does not use. Drawn again only when a time changes.
    fn render_lines(&mut self, notch: Rect) {
        let s = self.scale;
        let now = self.system.calendar();
        let waiting = self
            .panel
            .timers
            .get()
            .map(|timers| timers.waiting())
            .unwrap_or_default()
            .into_iter()
            // A reminder for a later day is in the Planner, not counted down here.
            .filter(|(due, _)| due.saturating_sub(now) <= COUNTS_DOWN)
            .collect::<Vec<_>>();
        let places = layout::live_lines(notch, waiting.len(), self.free, s);
        let lines: Vec<LiveLine> = waiting
            .into_iter()
            .zip(places)
            .map(|((due, message), (area, close))| LiveLine {
                label: timer_label(&message),
                left: draw::clock(Duration::from_secs(due.saturating_sub(now))),
                due,
                message,
                area,
                close,
            })
            .collect();
        if lines == self.lines_drawn {
            return;
        }
        let Some(first) = lines.first() else {
            self.stage.hide(Piece::Character);
            self.lines_drawn = lines;
            return;
        };
        let top = first.area.y;
        let bottom = lines
            .iter()
            .map(|l| l.area.y + l.area.height)
            .max()
            .unwrap_or(top);
        let Some(mut pixels) = Pixmap::new(first.area.width as u32, (bottom - top) as u32) else {
            return;
        };
        for line in &lines {
            let close = (
                line.close.x - line.area.x,
                line.close.y - line.area.y,
                line.close.width,
            );
            let size = (line.area.width, line.area.height);
            if let Some(one) = draw::live_line(
                self.writer.as_mut(),
                &line.label,
                &line.left,
                size,
                close,
                s,
            ) {
                pixels.draw_pixmap(
                    0,
                    line.area.y - top,
                    one.as_ref(),
                    &tiny_skia::PixmapPaint::default(),
                    tiny_skia::Transform::identity(),
                    None,
                );
            }
        }
        self.stage.show(
            Piece::Character,
            (first.area.x, top),
            &draw::picture(pixels),
        );
        self.lines_drawn = lines;
    }

    fn render_floating(&mut self, view: &View, face: Face) {
        let s = self.scale;
        let key = (face, view.mood, self.at, self.hover);
        if self.drawn_face.as_ref() != Some(&key) {
            let room = layout::room(self.at, s);
            if let Some(mut pixels) = Pixmap::new(room.width as u32, room.height as u32) {
                let centre = (layout::CENTRE.0 * s, layout::CENTRE.1 * s);
                character(&mut pixels, centre, layout::CLOUD * s, view.mood, face, s);
                if self.hover {
                    draw::close(&mut pixels, s);
                }
                self.stage
                    .show(Piece::Character, self.at, &draw::picture(pixels));
                self.drawn_face = Some(key);
            }
        }

        let bar = view
            .words
            .as_ref()
            .map(|words| (words.clone(), self.bar(words)));
        if bar != self.drawn_bar {
            match &bar {
                Some((words, place)) => {
                    if let Some(pixels) = draw::bar(self.writer.as_mut(), words, place, s) {
                        let at = (place.area.x, place.area.y);
                        self.stage.show(Piece::Bar, at, &draw::picture(pixels));
                    }
                }
                None => self.stage.hide(Piece::Bar),
            }
            self.drawn_bar = bar;
        }
    }

    /// Our cursor, its outline, the small box and the drawings.
    fn render_rest(&mut self, view: &View, now: Duration) {
        let s = self.scale;
        let cursor = view
            .cursor
            .as_ref()
            .map(|c| (c.arrow.clone(), c.tip, c.outline, c.blue));
        if cursor != self.drawn_cursor {
            match &view.cursor {
                Some(shown) => {
                    if let Some(pixels) = draw::cursor(&shown.arrow, s) {
                        let half = pixels.width() as i32 / 2;
                        let at = (shown.tip.0 - half, shown.tip.1 - half);
                        self.stage.show(Piece::Cursor, at, &draw::picture(pixels));
                    }
                }
                None => self.stage.hide(Piece::Cursor),
            }
            match view
                .cursor
                .as_ref()
                .and_then(|c| c.outline.map(|o| (o, c.blue)))
            {
                Some((area, blue)) => {
                    if let Some(pixels) = draw::outline(area.width, area.height, s, !blue) {
                        let edge = (draw::OUTLINE_EDGE * s) as i32;
                        let at = (area.x - edge, area.y - edge);
                        self.stage.show(Piece::Outline, at, &draw::picture(pixels));
                    }
                }
                None => self.stage.hide(Piece::Outline),
            }
            self.drawn_cursor = cursor;
        }
        self.show_pill(view.pill.as_ref(), now);
        let drawings = {
            let shared = self.panel.lock();
            let mut all = shared.drawings.clone();
            all.extend(shared.tags.iter().cloned());
            all
        };
        let marked = self.render_mark(now);
        if marked {
            // Ours come back when the line is gone.
            self.drawn.clear();
        } else if drawings != self.drawn {
            match draw::drawings(self.writer.as_mut(), &drawings, s) {
                Some((pixels, at)) => {
                    self.stage.show(Piece::Drawing, at, &draw::picture(pixels));
                }
                None => self.stage.hide(Piece::Drawing),
            }
            self.drawn = drawings;
        }
        self.busy = matches!(view.mood, Mood::Working) || self.marking.draws;
        self.let_clicks_through(now);
    }

    /// The small box goes up, changes or goes away.
    fn show_pill(&mut self, pill: Option<&Pill>, now: Duration) {
        if pill == self.drawn_pill.as_ref() {
            return;
        }
        let s = self.scale;
        let Some(pill) = pill else {
            self.stage.hide(Piece::Pill);
            self.drawn_pill = None;
            return;
        };
        // Only a question takes a click. Set before it can be seen.
        self.stage.pass_through(Piece::Pill, pill.asks.is_none());
        let left = pill.asks.map(|(_, left)| left);
        let edge = (layout::PILL_EDGE * s).round() as i32;
        let at = (pill.area.x - edge, pill.area.y - edge);
        let drawn = draw::pill(self.writer.as_mut(), &pill.words, left, pill.area.width, s)
            .is_some_and(|pixels| self.stage.show(Piece::Pill, at, &draw::picture(pixels)));
        match pill.asks {
            Some((number, _)) if !drawn => {
                self.no_box = Some(number);
                self.stage.hide(Piece::Pill);
                self.drawn_pill = None;
                return;
            }
            Some((number, _)) if self.boxed.is_none_or(|(last, _)| last != number) => {
                self.boxed = Some((number, now));
                // From here the time to read it runs, also for Tab.
                self.guard.shown(number);
            }
            _ => {}
        }
        self.drawn_pill = Some(pill.clone());
    }

    /// Mikuda must be able to click what is under itself, for as short a time
    /// as possible.
    fn let_clicks_through(&mut self, now: Duration) {
        let room = self.home();
        // In the notch, the bar is all there is.
        let bar = if self.notch {
            Some(room)
        } else {
            self.drawn_bar.as_ref().map(|(_, bar)| bar.area)
        };
        // The phone does not see Mikuda's windows either.
        let running =
            matches!(self.mood, Mood::Working | Mood::Thinking) || self.guard.phone_controls();
        let places = {
            let mut shared = self.panel.lock();
            shared.covers = bar
                .into_iter()
                .chain([room])
                .chain(self.side.areas())
                .chain(self.marking.area())
                .collect();
            shared
                .aim
                .as_ref()
                .filter(|(at, ..)| running && now.saturating_sub(*at) < AIM)
                .map(|(_, places, _)| places.clone())
                .unwrap_or_default()
        };
        let under = |area: Rect| places.iter().any(|(x, y)| area.contains(*x, *y));
        self.stage.pass_through(Piece::Character, under(room));
        self.stage.pass_through(Piece::Bar, bar.is_some_and(under));
        let aimed = self.aimed_now(now);
        self.side_clicks(&aimed);
    }

    /// The fun face to show now, if any. `busy_bar`: the bar already says
    /// something, so a fun face starting adds no words.
    fn choose_fun(&mut self, mood: Mood, now: Duration, busy_bar: bool) -> Option<Fun> {
        let asked = self.panel.lock().fun_asked.take();
        if let Some(fun) = asked {
            self.moments.asked = Some((fun, now));
        }
        if self.hover || matches!(mood, Mood::Listening | Mood::Editing) {
            self.moments.woke(now);
        } else if mood != Mood::Idle {
            self.moments.busy(now);
        }
        if mood == Mood::Done {
            self.moments.done = Some(now);
        }
        self.listen_for_sound(now);
        let fun = if mood == Mood::Idle {
            self.moments.pick(now)
        } else {
            None
        };
        // Music and sleep start by themselves, so they say why, once: not
        // again when work hid them for a while.
        if let Some(started @ (Fun::Music | Fun::Sleepy)) = fun
            && self.noted != Some(started)
        {
            // With a song's name, the bar shows it instead.
            if !busy_bar && (started != Fun::Music || self.sound.song().is_none()) {
                self.say(started.note());
            }
            self.noted = Some(started);
        }
        if mood == Mood::Idle && fun.is_none() {
            self.noted = None;
        }
        self.fun = fun;
        self.panel.lock().fun_shown = fun;
        fun
    }

    /// Every few seconds, look beside this thread whether other apps play
    /// sound. Only how loud, never what.
    fn listen_for_sound(&mut self, now: Duration) {
        if now.saturating_sub(self.sound_looked) < SOUND_LOOK {
            return;
        }
        self.sound_looked = now;
        self.moments
            .heard(self.sound.playing.load(Ordering::Relaxed), now);
        if self.sound.looking.swap(true, Ordering::Relaxed) {
            return;
        }
        let (system, sound) = (self.system.clone(), self.sound.clone());
        let looked = std::thread::Builder::new()
            .name("sound".into())
            .spawn(move || {
                sound.look(&*system);
                sound.looking.store(false, Ordering::Relaxed);
            });
        if looked.is_err() {
            self.sound.looking.store(false, Ordering::Relaxed);
        }
    }

    fn face(&mut self, mood: Mood, fun: Option<Fun>, now: Duration, elapsed: f32) -> Face {
        let mut face = Face {
            fun,
            head: self.head,
            headphones: self.moments.headphones(now),
            // Still notes and Z's, without animations.
            beat: if fun.is_some() { 130 } else { 0 },
            ..Face::default()
        };
        if mood == Mood::Thinking {
            face.beat = (now.as_millis() % 1100 * 1000 / 1100) as u16;
        }
        if matches!(mood, Mood::Idle | Mood::Listening) {
            let (x, y) = self.system.pointer();
            let (mx, my) = self.home().middle();
            let step = |d: i32| (d / (120.0 * self.scale) as i32).clamp(-3, 3) as i8;
            face.look = (step(x - mx), step(y - my));
        }
        if !self.system.animations() {
            return face;
        }
        let millis = now.saturating_sub(self.start).as_millis() as u64;
        let since = now.saturating_sub(self.mood_since).as_millis() as u64;
        (face.grow, face.bob, face.appear) = motion(mood, millis, since, self.hover, self.voice);
        self.angle = turned(self.angle, mood, elapsed);
        face.turn = (self.angle * 10.0) as u16;
        face.blink = mood == Mood::Idle && millis % 4200 < 130;
        if let Some(fun) = fun {
            (face.bob, face.sway, face.beat) = fun_motion(fun, millis);
            face.blink = false;
        }
        face
    }
}

/// What will be clicked. A thing as big as a window says nothing about what
/// is meant, so then it is the place itself.
fn aimed_at((_, places, area): &Aim, s: f32) -> Option<Rect> {
    let (x, y) = *places.first()?;
    let small = |a: &Rect| a.width as f32 <= 600.0 * s && a.height as f32 <= 200.0 * s;
    Some(area.filter(small).unwrap_or_else(|| Rect {
        x: x - (40.0 * s) as i32,
        y: y - (20.0 * s) as i32,
        width: (80.0 * s) as i32,
        height: (40.0 * s) as i32,
    }))
}

/// The room our cursor takes, with its tip here.
fn arrow_room(tip: (i32, i32), s: f32) -> Rect {
    Rect {
        x: tip.0 - (2.0 * s) as i32,
        y: tip.1 - (2.0 * s) as i32,
        width: (22.0 * s) as i32,
        height: (22.0 * s) as i32,
    }
}

const TAU_3: f32 = std::f32::consts::TAU * 3.0;

/// One timer under the notch.
#[derive(Clone, Debug, PartialEq)]
struct LiveLine {
    label: String,
    left: String,
    due: u64,
    message: String,
    area: Rect,
    close: Rect,
}

/// Only what rings within this many seconds is counted down.
const COUNTS_DOWN: u64 = 86_400;

/// What a timer is for, short: "call mom" for a reminder, else "Timer".
pub fn timer_label(message: &str) -> String {
    message
        .strip_prefix("Reminder: ")
        .map(|about| about.trim_end_matches('.').to_owned())
        .unwrap_or_else(|| "Timer".into())
}

/// How often to look whether other apps play sound.
const SOUND_LOOK: Duration = Duration::from_secs(2);

/// Whether another app fills this screen: a film or a game.
fn fills(system: &dyn System, monitor: &Monitor) -> bool {
    system.front().is_some_and(|front| {
        !front.app.eq_ignore_ascii_case("explorer")
            && !front.app.eq_ignore_ascii_case("mikuda")
            && covers(front.area, monitor.area)
    })
}

/// The setting that hides the notch and the faces while an app, such as a
/// film or a game, fills the screen.
pub const HIDE_FULL: &str = "hide_full";

/// Whether a window covers the whole of a screen.
fn covers(window: Rect, screen: Rect) -> bool {
    window.x <= screen.x
        && window.y <= screen.y
        && window.x + window.width >= screen.x + screen.width
        && window.y + window.height >= screen.y + screen.height
}

/// Nothing to say or show but the song: the notch may hide.
fn quiet(view: &View) -> bool {
    view.pill.is_none()
        && view.cursor.is_none()
        && view.mood == Mood::Idle
        && view
            .words
            .as_ref()
            .is_none_or(|words| matches!(words.kind, Kind::Music | Kind::Player))
}

/// Whether other apps play sound, found beside the window thread.
#[derive(Default)]
struct Sound {
    playing: AtomicBool,
    /// How many looks in a row found sound: a click or a muted video that
    /// opens the sound for a moment is not music.
    loud_looks: std::sync::atomic::AtomicU8,
    looking: AtomicBool,
    /// The song another app plays, as the system says.
    song: Mutex<Option<Song>>,
}

impl Sound {
    fn song(&self) -> Option<Song> {
        self.song.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Look whether other apps play sound, and which song. The cover is read
    /// only for a new song.
    fn look(&self, system: &dyn System) {
        /// Looks in a row, 2 s apart, before it is music.
        const STEADY: u8 = 3;
        let loud = system.others_playing();
        let looks = if loud {
            self.loud_looks.load(Ordering::Relaxed).saturating_add(1)
        } else {
            0
        };
        self.loud_looks.store(looks, Ordering::Relaxed);
        let loud = looks >= STEADY;
        let before = self.song();
        let song = (loud || before.is_some())
            .then(|| system.now_playing(false))
            .flatten()
            .map(|playing| {
                let same = before
                    .as_ref()
                    .is_some_and(|b| b.same(&playing.title, &playing.artist));
                let playing = if same {
                    playing
                } else {
                    system.now_playing(true).unwrap_or(playing)
                };
                Song::new(playing, before.as_ref(), system.now())
            });
        // Music only from a player or YouTube that plays: other sound, such as
        // a call, a game or a page's own sounds, is not music.
        let music = loud && song.as_ref().is_some_and(|song| !song.paused);
        self.playing.store(music, Ordering::Relaxed);
        *self.song.lock().unwrap_or_else(|e| e.into_inner()) = song;
    }
}
