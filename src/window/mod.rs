//! The app window: a page in its own Edge window, served only to that page.
//! See `docs/describe/program.md` and `look.md`.
//!
//! The server listens on 127.0.0.1 only. The first address works once; after
//! that every address starts with a secret the page keeps. A program on this
//! PC can still talk to the server if it learns the secret, so nothing it can
//! send here acts without a real key press or click just before: only Stop
//! works without one.

mod about;
pub mod apps;
mod cloud;
mod dash;
pub mod guide;
mod look;
pub mod plan;
mod planner;
pub mod story;
mod work;

use std::{
    io::{Read, Write},
    net::{Shutdown, TcpListener, TcpStream},
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::Sender,
    },
    thread,
    time::Duration,
};

use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Value, json};
use tiny_skia::{Color, Pixmap};

use crate::{
    brain::{
        self, Choice, Showing,
        get::{self, Ai},
        link, local_files,
    },
    character::{
        face::{Face, Mood, character},
        fun::{self, Fun},
        own,
    },
    control_check,
    guard::{Display, Guard, State},
    history::History,
    jpeg,
    keys::{self, Found, Key},
    life::manner,
    life::{
        duties, talk,
        when::{Moment, say_day},
    },
    memory::Memory,
    routines::Routines,
    settings,
    skills::Skills,
    system::System,
    tongue,
    ui::Panel,
    voice::{
        self,
        models::{self, Kind},
        pack,
        settings::TalkKey,
    },
    web::{self, Web},
};
use story::{Story, Who};

/// A request bigger than this is refused.
const BIGGEST: usize = 16 * 1024;
/// Only for a picture the user adds for Photoshop, with the right secret.
const BIGGEST_PICTURE: usize = crate::photoshop::FILE_AT_MOST / 3 * 4 + BIGGEST;
/// The same for a skill's file: its text as JSON text can be twice as long.
const BIGGEST_SKILL: usize = crate::skills::share::FILE_AT_MOST * 2 + BIGGEST;
/// The same for a backup the user opens.
const BIGGEST_BACKUP: usize = crate::backup::FILE_AT_MOST + BIGGEST;
/// How long one connection may take to send its request.
const SLOW: Duration = Duration::from_secs(5);
/// Connections handled at the same time, at most.
const AT_ONCE: usize = 16;
/// Without the page asking for this long, the window was closed.
const QUIET: Duration = Duration::from_secs(120);
/// The longest side of the screen picture.
const SCREEN: u32 = 960;
/// Told in the chat when the first setup ends without the voice.
const NO_VOICE_YET: &str = "I cannot hear or speak yet. Get my voice in Settings, Voice.";
const PAGE: &str = include_str!("page.html");
/// The first setup, in files of its own: put into the page.
const GUIDE: &str = include_str!("guide.js");
const GUIDE_LOOK: &str = include_str!("guide.css");
/// Apps, People and what waits to be sent.
const APPS: &str = include_str!("apps.js");
/// The looks the page may have.
/// The most Watch mode lines the window shows.
const WATCH_SHOWN: usize = 200;
const THEMES: [&str; 3] = ["system", "light", "dark"];
/// Black and grey, until the user chooses another look.
pub const THEME: &str = "dark";
/// The longest a card of the Planner is carried.
const CARRIED: Duration = Duration::from_secs(20);
/// How Mikuda sits on the screen.
const STYLES: [&str; 2] = ["floating", "notch"];
const NOTCH_SCREENS: [&str; 2] = ["main", "mouse"];
/// Spoken when the user tries the voice in the setup.
const VOICE_TEST: &str = "Hi, I am Mikuda. This is how I sound.";
/// Told once, when Background is chosen for the first time.
const FIRST_BACKGROUND: &str = "Background: I work in my own Chrome window. Your mouse stays \
                                yours. Stop is always on the bar.";

pub struct Answer {
    pub status: u16,
    pub kind: &'static str,
    pub body: Vec<u8>,
    /// Only for the page: what its scripts must carry.
    pub nonce: Option<String>,
}

impl Answer {
    fn text(status: u16, text: &str) -> Self {
        Self {
            status,
            kind: "text/plain; charset=utf-8",
            body: text.as_bytes().to_vec(),
            nonce: None,
        }
    }

    fn json(value: &Value) -> Self {
        Self {
            status: 200,
            kind: "application/json",
            body: value.to_string().into_bytes(),
            nonce: None,
        }
    }
}

/// One request, read from the connection.
#[derive(Debug, Default)]
pub struct Asked {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Asked {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

/// Read one request. None when it is broken or too big.
pub fn read(raw: &[u8], most: usize) -> Option<Asked> {
    let end = raw.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&raw[..end]).ok()?;
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let (method, path, version) = (first.next()?, first.next()?, first.next()?);
    if first.next().is_some() || !version.starts_with("HTTP/1.") || !path.starts_with('/') {
        return None;
    }
    let mut headers = Vec::new();
    for line in lines {
        let (key, value) = line.split_once(':')?;
        headers.push((key.trim().to_owned(), value.trim().to_owned()));
    }
    let mut asked = Asked {
        method: method.into(),
        path: path.into(),
        headers,
        body: String::new(),
    };
    let length: usize = match asked.header("content-length") {
        Some(length) => length.parse().ok()?,
        None => 0,
    };
    if asked.header("transfer-encoding").is_some() || end + 4 + length > most {
        return None;
    }
    let body = raw.get(end + 4..end + 4 + length)?;
    asked.body = String::from_utf8(body.to_vec()).ok()?;
    Some(asked)
}

/// How long a whole request is, once its head is in.
fn wanted(raw: &[u8]) -> Option<usize> {
    let end = raw.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&raw[..end]).to_ascii_lowercase();
    let length = head
        .split("\r\n")
        .find_map(|line| line.strip_prefix("content-length:"))
        .and_then(|value| value.trim().parse::<usize>().ok())
        .unwrap_or(0);
    Some(end + 4 + length)
}

/// Random letters for the secret and for each page's nonce.
fn random() -> String {
    let mut bytes = [0u8; 16];
    // Without randomness there is no safe secret, so nothing would match.
    if getrandom::fill(&mut bytes).is_err() {
        return String::new();
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The same, taking the same time whatever the difference.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0, |all, (x, y)| all | (x ^ y))
            == 0
}

fn mood(state: State, problem: bool) -> Mood {
    match state {
        _ if problem => Mood::Error,
        State::Ready => Mood::Idle,
        State::Listening => Mood::Listening,
        State::Running => Mood::Working,
        State::Asking => Mood::Asking,
        State::Paused => Mood::Paused,
        State::Typing => Mood::Editing,
        State::Stopped => Mood::Stopped,
    }
}

fn mood_name(mood: Mood) -> &'static str {
    match mood {
        Mood::Idle => "idle",
        Mood::Listening => "listening",
        Mood::Editing => "editing",
        Mood::Thinking => "thinking",
        Mood::Working => "working",
        Mood::Asking => "asking",
        Mood::Paused => "paused",
        Mood::Error => "error",
        Mood::Done => "done",
        Mood::Stopped => "stopped",
    }
}

const MOODS: [Mood; 10] = [
    Mood::Idle,
    Mood::Listening,
    Mood::Editing,
    Mood::Thinking,
    Mood::Working,
    Mood::Asking,
    Mood::Paused,
    Mood::Error,
    Mood::Done,
    Mood::Stopped,
];

/// The character alone, as a picture with a clear background.
/// With `bare` only the head, as big as its cloud would be.
fn face(mood: Mood, fun: Option<Fun>, bare: bool, s: f32) -> Option<Vec<u8>> {
    let size = (120.0 * s) as u32;
    let mut pixels = Pixmap::new(size, size)?;
    pixels.fill(Color::TRANSPARENT);
    let middle = size as f32 / 2.0;
    let face = Face {
        beat: 130,
        fun,
        bare,
        ..Face::default()
    };
    let width = if bare { 160.0 } else { 90.0 };
    character(&mut pixels, (middle, middle), width * s, mood, face, s);
    pixels.encode_png().ok()
}

/// What the page needs from the rest of Mikuda.
pub struct Parts {
    pub system: Arc<dyn System>,
    pub guard: Arc<Guard>,
    pub panel: Panel,
    /// Where typed requests go. Let go when Mikuda closes.
    pub ask: Mutex<Option<Sender<String>>>,
    pub controls: voice::Late,
    pub news: Arc<crate::news::News>,
    /// What the small brain would have done.
    pub small: Arc<crate::small::watch::Watch>,
    /// Whether requests can go to a brain, or only instant commands work.
    pub brains: bool,
    /// Longer jobs, shown with a Stop button.
    pub jobs: Option<Arc<crate::job::Jobs>>,
    /// The line to the Chrome add-on.
    pub web: Arc<Web>,
    /// Work in Photoshop, through Mikuda's script.
    pub photoshop: Arc<crate::photoshop::Photoshop>,
    pub figma: Arc<crate::figma::Figma>,
    /// The last tasks, kept on this PC.
    pub history: Arc<History>,
    /// What Watch mode noted, kept on this PC.
    pub trail: Arc<crate::trail::Trail>,
    pub routines: Arc<Routines>,
    /// What Mikuda knows about apps.
    pub skills: Arc<Skills>,
    /// What the user asked Mikuda to remember.
    pub memory: Arc<Memory>,
    /// The user's tasks and the jobs that come back.
    pub life: Arc<crate::life::Life>,
    /// Answer in words only, never act.
    pub answer_only: Arc<AtomicBool>,
    /// Say what it would do, and do nothing.
    pub showing: Arc<Showing>,
    /// Set when the user quits from the window.
    pub quit: Arc<AtomicBool>,
}

/// The screens of the first setup, for going on after a restart.
const SETUP_STEPS: [&str; 14] = [
    "hello", "name", "help", "job", "ears", "access", "brain", "sent", "test", "talk", "ask",
    "hands", "phone", "ready",
];

struct Quiet {
    /// Quiet time, counted in steps of at most a second, so a PC that slept
    /// does not count as a quiet page.
    quiet: Duration,
    last: Duration,
    /// The page asked at least once.
    seen: bool,
}

pub struct Window {
    parts: Parts,
    story: Arc<Story>,
    secret: String,
    /// The first address, until it was used.
    once: Mutex<Option<String>>,
    port: u16,
    quiet: Mutex<Quiet>,
    closing: AtomicBool,
    working: AtomicUsize,
    guide: Arc<guide::Guide>,
}

impl Window {
    /// Listen, and return the first address for the page.
    pub fn open(parts: Parts) -> Result<(Arc<Self>, String), String> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .map_err(|_| "The app window could not start its local server.".to_string())?;
        let port = listener
            .local_addr()
            .map_err(|_| "The app window has no address.".to_string())?
            .port();
        let window = Arc::new(Self::new(parts, port));
        let first = window.first_address();
        let ours = window.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                if ours.working.load(Ordering::Relaxed) >= AT_ONCE {
                    continue;
                }
                ours.working.fetch_add(1, Ordering::Relaxed);
                let ours = ours.clone();
                thread::spawn(move || {
                    ours.serve(stream);
                    ours.working.fetch_sub(1, Ordering::Relaxed);
                });
            }
        });
        Ok((window, first))
    }

    fn new(parts: Parts, port: u16) -> Self {
        let now = parts.system.now();
        Self {
            story: parts.panel.story().clone(),
            parts,
            secret: random(),
            once: Mutex::new(Some(random())),
            port,
            quiet: Mutex::new(Quiet {
                quiet: Duration::ZERO,
                last: now,
                seen: false,
            }),
            closing: AtomicBool::new(false),
            working: AtomicUsize::new(0),
            guide: Arc::default(),
        }
    }

    fn first_address(&self) -> String {
        let once = self.once.lock().unwrap_or_else(|e| e.into_inner());
        format!(
            "http://127.0.0.1:{}/{}",
            self.port,
            once.as_deref().unwrap_or("")
        )
    }

    /// The quick panel's address. Only for Mikuda's own window.
    pub fn quick_address(&self) -> String {
        format!("http://127.0.0.1:{}/{}/quick", self.port, self.secret)
    }

    fn quiet(&self) -> MutexGuard<'_, Quiet> {
        self.quiet.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Called often by the main loop. True once the page was closed.
    pub fn gone(&self) -> bool {
        let now = self.parts.system.now();
        let mut quiet = self.quiet();
        let step = now.saturating_sub(quiet.last).min(Duration::from_secs(1));
        quiet.last = now;
        quiet.quiet += step;
        quiet.quiet >= QUIET
    }

    /// Tell the page Mikuda closes, and give it a moment to show that.
    pub fn close(&self) {
        self.closing.store(true, Ordering::Relaxed);
        self.parts
            .ask
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if self.quiet().seen {
            self.parts.system.sleep(Duration::from_millis(800));
        }
    }

    /// How big this request may be.
    fn most(&self, raw: &[u8]) -> usize {
        let is = |what: &str| {
            let start = format!("POST /{}/{what} HTTP/", self.secret);
            !self.secret.is_empty() && raw.starts_with(start.as_bytes())
        };
        if is("photoshop-file") {
            BIGGEST_PICTURE
        } else if is("skill-file") {
            BIGGEST_SKILL
        } else if is("backup-open") {
            BIGGEST_BACKUP
        } else {
            BIGGEST
        }
    }

    fn serve(&self, mut stream: TcpStream) {
        let _ = stream.set_read_timeout(Some(SLOW));
        let _ = stream.set_write_timeout(Some(SLOW));
        let mut raw = Vec::new();
        let mut piece = [0u8; 4096];
        loop {
            if wanted(&raw).is_some_and(|whole| raw.len() >= whole) {
                break;
            }
            match stream.read(&mut piece) {
                Ok(0) | Err(_) => break,
                Ok(n) => raw.extend_from_slice(&piece[..n]),
            }
            if raw.len() > self.most(&raw) {
                break;
            }
        }
        let answer = self.answer(&raw);
        let _ = stream.write_all(&self.written(&answer));
        let _ = stream.shutdown(Shutdown::Both);
    }

    fn written(&self, answer: &Answer) -> Vec<u8> {
        let reason = match answer.status {
            200 => "OK",
            400 => "Bad Request",
            403 => "Forbidden",
            404 => "Not Found",
            409 => "Conflict",
            413 => "Too Big",
            _ => "Error",
        };
        let mut head = format!(
            "HTTP/1.1 {} {reason}\r\nContent-Type: {}\r\nContent-Length: {}\r\n\
             Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\
             X-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\n\
             Cross-Origin-Resource-Policy: same-origin\r\nConnection: close\r\n",
            answer.status,
            answer.kind,
            answer.body.len()
        );
        if let Some(nonce) = &answer.nonce {
            head.push_str(&format!(
                "Content-Security-Policy: default-src 'none'; script-src 'nonce-{nonce}'; \
                 style-src 'nonce-{nonce}'; img-src 'self'; media-src 'self'; \
                 connect-src 'self'; \
                 base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\n"
            ));
        }
        head.push_str("\r\n");
        let mut all = head.into_bytes();
        all.extend_from_slice(&answer.body);
        all
    }

    /// The answer to one raw request. Everything that is not exactly what
    /// our page sends is refused.
    pub fn answer(&self, raw: &[u8]) -> Answer {
        let most = self.most(raw);
        if raw.len() > most {
            return Answer::text(413, "Too big.");
        }
        let Some(asked) = read(raw, most) else {
            return Answer::text(400, "Broken request.");
        };
        let ours = format!("127.0.0.1:{}", self.port);
        if asked.header("host") != Some(ours.as_str()) {
            return Answer::text(403, "Wrong host.");
        }
        let origin = format!("http://{ours}");
        match asked.header("origin") {
            Some(given) if given != origin => return Answer::text(403, "Wrong origin."),
            None if asked.method != "GET" => return Answer::text(403, "No origin."),
            _ => {}
        }
        if let Some(site) = asked.header("sec-fetch-site")
            && site != "same-origin"
            && site != "none"
        {
            return Answer::text(403, "Not from our page.");
        }
        if self.secret.is_empty() {
            return Answer::text(403, "No secret.");
        }
        let path = asked.path.split('?').next().unwrap_or("");
        let query = asked.path.split_once('?').map_or("", |(_, q)| q);
        let path = path.trim_start_matches('/');
        if asked.method == "GET" && self.first(path) {
            return self.page();
        }
        let (secret, rest) = path.split_once('/').unwrap_or((path, ""));
        if !same(secret, &self.secret) {
            return Answer::text(404, "Not here.");
        }
        match (asked.method.as_str(), rest) {
            ("GET", "") => self.page(),
            ("GET", "quick") => self.quick_page(),
            ("GET", "state") => self.state(query),
            ("GET", "history") => self.history(),
            ("GET", "history-check") => {
                Answer::json(&json!({"said": self.parts.history.check().in_words()}))
            }
            ("GET", "routines") => self.routines(),
            ("GET", "skills") => self.skills(),
            ("GET", "photoshop") => {
                let mut view = self.parts.photoshop.view();
                view["on"] = self.parts.skills.designer().is_some().into();
                view["skill"] = crate::skills::get::view(&self.parts.skills);
                Answer::json(&view)
            }
            ("GET", "agents") => {
                let experts: Vec<Value> = self
                    .parts
                    .skills
                    .agents()
                    .into_iter()
                    .map(|(skill, name)| {
                        json!({
                            "id": skill.id,
                            "name": name,
                            "skill": skill.name,
                            "app": skill.apps.first().map(|app| crate::skills::plain_app(app)),
                            "kind": crate::skills::expert_kind(&skill),
                        })
                    })
                    .collect();
                let day = Moment::now(&*self.parts.system).map_or(0, |now| now.day);
                let team = &self.parts.life.team;
                let helpers: Vec<Value> = team
                    .helpers()
                    .iter()
                    .map(|one| {
                        let mut view = one.to_json();
                        view["chat"] = one.chat().into();
                        view
                    })
                    .collect();
                let branches: Vec<Value> = team
                    .branches()
                    .iter()
                    .map(|one| {
                        let mut view = one.to_json();
                        view["chat"] = one.chat().into();
                        view["book"] = team.book(&one.id).into();
                        (view["asks"], view["tokens"]) = {
                            let (asks, tokens) = one.used(day);
                            (asks.into(), tokens.into())
                        };
                        view
                    })
                    .collect();
                Answer::json(&json!({
                    "lead": crate::skills::LEAD, "experts": experts,
                    "helpers": helpers, "branches": branches,
                }))
            }
            ("GET", "about") => Answer::json(&json!({"stars": about::stars()})),
            ("GET", "memory") => self.memory(),
            ("GET", "day") => self.day(),
            ("GET", "planner") => self.planner(),
            ("GET", "flows") => self.flows(),
            ("GET", "dash") => self.dash(),
            ("GET", "work") => self.work(),
            ("GET", "usage") => self.usage(),
            ("GET", "calendar") => self.calendar(),
            ("GET", "library") => self.library(),
            ("GET", "you") => self.you(),
            ("GET", "apps") => self.apps_view(),
            ("GET", "cloud") => {
                self.parts.life.cloud.look();
                Answer::json(&self.parts.life.cloud.view())
            }
            ("GET", "visit") => self.visit(query),
            ("GET", "words") => self.words(query == "bn=1"),
            ("GET", "guide") => {
                let now = self.parts.system.now();
                guide::teach(guide::read(query), now);
                guide::opened((query != "closed=1").then_some(now));
                let mut view = self.guide.view(now);
                // Asked only while it is shown: it starts a program.
                if query.split('&').any(|pair| pair == "ais=1") {
                    view["ais"] = get::view(&self.parts.system);
                }
                Answer::json(&view)
            }
            ("GET", clip) if clip.starts_with("clip/") => {
                let bangla = match query {
                    "bn=1" => true,
                    "bn=0" => false,
                    _ => tongue::chosen(&*self.parts.system),
                };
                match guide::sound(&*self.parts.system, &clip[5..], bangla) {
                    Some((kind, body)) => Answer {
                        status: 200,
                        kind,
                        body,
                        nonce: None,
                    },
                    None => Answer::text(404, "Not here."),
                }
            }
            ("GET", "watch") => self.watch(),
            ("GET", "sight") => self.sight(),
            ("GET", "sight-picture") => match self.parts.guard.eyes.sent().picture {
                Some((body, _)) => Answer {
                    status: 200,
                    kind: "image/jpeg",
                    body,
                    nonce: None,
                },
                None => Answer::text(404, "No picture was sent."),
            },
            ("GET", "video") => self.video_tool(),
            ("GET", "setup") => self.setup(),
            ("GET", "screen") => self.screen(),
            ("GET", face) if face.starts_with("face/") => self.face(&face[5..]),
            ("POST", what) => self.post(what, asked.body.trim()),
            _ => Answer::text(404, "Not here."),
        }
    }

    /// Whether this is the first address, used now for the only time.
    fn first(&self, path: &str) -> bool {
        let mut once = self.once.lock().unwrap_or_else(|e| e.into_inner());
        if once.as_deref().is_some_and(|once| same(once, path)) {
            *once = None;
            return true;
        }
        false
    }

    fn page(&self) -> Answer {
        self.page_as("full")
    }

    fn quick_page(&self) -> Answer {
        self.page_as("quick")
    }

    fn page_as(&self, mode: &str) -> Answer {
        let nonce = random();
        let theme = settings::get(&*self.parts.system, "theme")
            .filter(|theme| THEMES.contains(&theme.as_str()))
            .unwrap_or_else(|| THEME.into());
        let page = PAGE
            .replace("/*GUIDE-LOOK*/", GUIDE_LOOK)
            .replace("/*GUIDE*/", GUIDE)
            .replace("/*APP-SIGNS*/", include_str!("logos.js"))
            .replace("/*APPS-PAGE*/", APPS)
            .replace("/*LOOK-PAGE*/", include_str!("look.js"))
            .replace(
                "/*CLOUD-PAGE*/",
                concat!(include_str!("files.js"), include_str!("cloud.js")),
            )
            .replace(
                "/*LIST-PAGE*/",
                concat!(include_str!("visit.js"), include_str!("list.js")),
            )
            .replace("/*LIST-LOOK*/", include_str!("list.css"))
            .replace("/*PLANNER-LOOK*/", include_str!("planner.css"))
            .replace("/*PLANNER-PAGE*/", include_str!("planner.js"))
            .replace("/*FLOWS-PAGE*/", include_str!("flows.js"))
            .replace("/*DASH-PAGE*/", include_str!("dash.js"))
            .replace("/*WORK-PAGE*/", include_str!("work.js"))
            .replace("/*GUIDE-WORDS*/{}", &guide::words())
            .replace("{{NONCE}}", &nonce)
            .replace("{{SECRET}}", &self.secret)
            .replace("{{MODE}}", mode)
            .replace("{{THEME}}", &theme);
        Answer {
            status: 200,
            kind: "text/html; charset=utf-8",
            body: page.into_bytes(),
            nonce: Some(nonce),
        }
    }

    fn state(&self, query: &str) -> Answer {
        {
            let mut quiet = self.quiet();
            quiet.quiet = Duration::ZERO;
            quiet.seen = true;
        }
        let after = query
            .split('&')
            .find_map(|pair| pair.strip_prefix("after="))
            .and_then(|n| n.parse().ok())
            .unwrap_or(0);
        let Parts {
            system,
            guard,
            panel,
            controls,
            ..
        } = &self.parts;
        let controls = &controls.get();
        let state = guard.state();
        let (question, problem, words) = panel.now();
        let lines: Vec<Value> = self
            .story
            .since(after)
            .iter()
            .map(|line| {
                json!({
                    "number": line.number,
                    "who": match line.who {
                        Who::You => "you",
                        Who::Mikuda => "mikuda",
                        Who::Note => "note",
                        Who::Keep => "keep",
                        Who::Shown => "shown",
                        Who::Card => "card",
                    },
                    "text": line.text,
                    "by": line.by,
                    "chat": line.chat,
                    "link": line.link,
                    "file": line.file.as_ref().map(|(name, other)| json!({"name": name, "with": other})),
                    "took": line.took.map(|took| took.as_millis() as u64),
                    "used": line.used,
                })
            })
            .collect();
        let chosen = Choice::saved(&**system);
        let brains: Vec<Value> = if self.parts.brains {
            brain::choices(&**system)
                .into_iter()
                .map(|(choice, problem)| {
                    json!({
                        "name": choice.written(),
                        "title": choice.title(),
                        "about": choice.about(),
                        "problem": problem,
                        "chosen": chosen.as_ref() == Some(&choice),
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        let voice = match controls {
            Some(controls) => json!({
                "ready": true,
                "why": null,
                "wake": controls.wake.load(Ordering::Relaxed),
                "speak": controls.speak.load(Ordering::Relaxed),
                "canSpeak": controls.can_speak && voice::can_say(&**system),
                "id": controls.id.view(),
            }),
            None => json!({
                "ready": false,
                "why": voice::cannot_hear(&**system)
                    .unwrap_or_else(|| "Voice is off in this mode.".into()),
            }),
        };
        let name = match state {
            State::Ready => "ready",
            State::Listening => "listening",
            State::Running => "running",
            State::Asking => "asking",
            State::Paused => "paused",
            State::Typing => "typing",
            State::Stopped => "stopped",
        };
        Answer::json(&json!({
            "state": name,
            "mood": match (mood(state, problem.is_some()), self.parts.panel.fun()) {
                (Mood::Idle, Some(fun)) => fun.name(),
                (mood, _) => mood_name(mood),
            },
            "agent": panel.working_agent(),
            "atWork": self.parts.life.crew.all().into_iter().map(|one| one.id).collect::<Vec<_>>(),
            "words": words,
            "question": question,
            "problem": problem,
            "lines": lines,
            "acts": guard.may_act(),
            "brains": self.parts.brains,
            "brainTitle": chosen.as_ref().map(Choice::title),
            "brain": chosen.map(|choice| choice.about()),
            "choices": brains,
            "voice": voice,
            "closing": self.closing.load(Ordering::Relaxed),
            "answerOnly": self.parts.answer_only.load(Ordering::Relaxed),
            "way": self.way(),
            "addOn": self.add_on(),
            "private": settings::private(&**system),
            "setupDone": settings::get(&**system, "setup").as_deref() == Some("done"),
            "history": self.parts.history.count(),
            "job": self.parts.jobs.as_ref().map_or(Value::Null, |jobs| jobs.view()),
            "routines": self.parts.routines.count(),
            "theme": settings::get(&**system, "theme")
                .filter(|theme| THEMES.contains(&theme.as_str()))
                .unwrap_or_else(|| THEME.into()),
            "style": settings::get(&**system, "style")
                .filter(|style| STYLES.contains(&style.as_str()))
                .unwrap_or_else(|| "floating".into()),
            "hideFull": settings::on(&**system, crate::ui::HIDE_FULL) == Some(true),
            // None where no key can point yet.
            "pointKey": system.can_point().then(|| {
                match settings::get(&**system, crate::life::marks::SETTING).as_deref() {
                    Some("off") => "off",
                    Some("control") => "control",
                    _ => "option",
                }
            }),
            "sideBar": settings::get(&**system, crate::ui::side::SETTING).as_deref() != Some("off"),
            "notchScreen": settings::get(&**system, "notch_screen")
                .filter(|screen| NOTCH_SCREENS.contains(&screen.as_str()))
                .unwrap_or_else(|| "main".into()),
            "open": {"number": self.story.opened().0, "place": self.story.opened().1},
        }))
    }

    fn way(&self) -> &'static str {
        self.parts.showing.way(&self.parts.answer_only)
    }

    /// How the Chrome add-on stands, for Background.
    fn add_on(&self) -> Value {
        let system = &*self.parts.system;
        json!({
            "here": system.abilities().browse,
            "asked": web::setup::asked(system),
            "ready": self.parts.web.ready(),
            "figma": self.parts.figma.ready(),
            "folder": web::setup::folder(system).map(|folder| folder.display().to_string()),
        })
    }

    /// Everything the first setup shows. Keys are only "there" or not.
    fn setup(&self) -> Answer {
        let system = &*self.parts.system;
        let chosen = Choice::saved(system);
        let brains: Vec<Value> = if self.parts.brains {
            brain::choices(system)
                .into_iter()
                .map(|(choice, problem)| {
                    json!({
                        "name": choice.written(),
                        "title": choice.title(),
                        "cost": choice.cost(),
                        "data": choice.data(),
                        "cloud": choice.cloud(),
                        "linked": matches!(choice, Choice::Linked(_)),
                        "blind": matches!(&choice, Choice::Linked(link) if !link.sees),
                        "problem": problem,
                        "chosen": chosen.as_ref() == Some(&choice),
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        let found = |key| match keys::found(system, key) {
            Some(Found::Environment) => json!("environment"),
            Some(Found::Kept) => json!("kept"),
            None => Value::Null,
        };
        let voice = voice::settings::Settings::saved(system);
        Answer::json(&json!({
            "done": settings::get(system, "setup").as_deref() == Some("done"),
            "step": settings::get(system, "setup_step"),
            "plan": plan::view(system),
            "wantsVoice": settings::on(system, "setup_voice") == Some(true),
            "bangla": tongue::chosen(system),
            "name": manner::name(system),
            "system": system.name(),
            "brains": brains,
            "codex": brain::codex::preferences(system),
            "chosen": chosen.as_ref().map(Choice::written),
            "keys": {
                "claude": found(Key::Claude),
                "gemini": found(Key::Gemini),
                "openai": found(Key::OpenAi),
                "openrouter": found(Key::OpenRouter),
                "commandcode": found(Key::CommandCode),
                "deepseek": found(Key::DeepSeek),
                "sarvam": found(Key::Sarvam),
            },
            "hearing": hearing(system),
            "voiceFiles": voice_files(system),
            "local": local_files::view(system),
            "services": link::view(),
            "shared": settings::get(system, "shared").as_deref() == Some("screen"),
            "microphone": system.microphone_allowed(),
            "input": system.input_allowed(),
            // Allowed, and it works: without this a restart is needed.
            "hands": self.parts.guard.heard_any(),
            "screen": system.screen_allowed(),
            "control": system.control_allowed(),
            "controlTest": system.control_checked(),
            "acts": self.parts.guard.may_act(),
            "voice": {
                "ready": self.parts.controls.get().is_some(),
                "speaks": system.speaks(),
                "here": voice::can_say(system),
                "key": voice.key,
                "speak": voice.speak,
                "boy": voice.boy,
                "microphones": system
                    .microphones()
                    .into_iter()
                    .map(|(id, name)| json!({ "id": id, "name": name }))
                    .collect::<Vec<_>>(),
                "microphone": voice::settings::Settings::microphone(system).unwrap_or_default(),
            },
            "way": self.way(),
            "private": settings::private(system),
            "startup": system.starts_with_system(),
            "news": self.parts.news.view(system),
            "small": self.parts.small.view(system),
            "backup_waits": crate::backup::waits(system),
        }))
    }

    /// A local model became the brain, or why not.
    fn chosen(&self, done: Result<Choice, String>) -> Answer {
        answered(done.map(|choice| {
            let note = format!("Brain: {}", choice.about());
            self.story.add(Who::Note, &note, None);
        }))
    }

    /// The kept tasks, newest first.
    fn history(&self) -> Answer {
        let all: Vec<Value> = self
            .parts
            .history
            .all()
            .iter()
            .map(|entry| {
                let mut shown = entry.to_json();
                // Where the files are stays out of the page.
                shown["undo"] = Value::Null;
                shown["canUndo"] = entry.can_undo().into();
                shown
            })
            .collect();
        Answer::json(&json!({"tasks": all}))
    }

    /// The saved steps, newest first.
    fn routines(&self) -> Answer {
        let all: Vec<Value> = self
            .parts
            .routines
            .all()
            .iter()
            .rev()
            .map(|routine| {
                json!({
                    "app": routine.app,
                    "request": routine.request,
                    "steps": routine.steps.len(),
                    "skill": routine.skill,
                })
            })
            .collect();
        Answer::json(&json!({"routines": all}))
    }

    /// The user's tasks, and the jobs that come back.
    fn day(&self) -> Answer {
        let system = &*self.parts.system;
        let Some(now) = Moment::now(system) else {
            return Answer::text(409, "I cannot read the clock of this computer yet.");
        };
        let life = &self.parts.life;
        let mut tasks = life.tasks.open();
        tasks.extend(life.tasks.done_on(now.day));
        let tasks: Vec<Value> = tasks
            .iter()
            .map(|task| {
                json!({
                    "id": task.id,
                    "what": task.what,
                    "when": task.when(now.day),
                    "late": task.done.is_none() && task.day.is_some_and(|day| day < now.day),
                    "done": task.done.is_some(),
                })
            })
            .collect();
        let jobs: Vec<Value> = life
            .daily
            .all()
            .iter()
            .map(|job| {
                json!({
                    "id": job.id,
                    "what": job.what,
                    "when": job.when(),
                    "place": job.place_said(),
                    "on": job.on,
                    "next": job.next_said(now),
                    "last": job.last.as_ref().map(|last| json!({
                        "day": say_day(last.day, now.day),
                        "how": last.how,
                        "report": last.report,
                    })),
                    "waits": job.waits,
                })
            })
            .collect();
        let brain = crate::brain::Choice::saved(system).map(|choice| choice.title());
        let waiting: Vec<Value> = life
            .waiting(now, self.parts.jobs.as_deref())
            .iter()
            .map(|one| {
                let what = tongue::finish(&one.what, tongue::chosen(system));
                json!({"kind": one.kind, "id": one.id, "what": what})
            })
            .collect();
        let on = |name| settings::on(system, name) == Some(true);
        Answer::json(&json!({
            "duties": life.duties.all().iter().map(duties::Duty::view).collect::<Vec<_>>(),
            "tasks": tasks, "jobs": jobs, "brain": brain, "waiting": waiting,
            "morning": on(talk::MORNING_ON), "evening": on(talk::EVENING_ON),
            "recall": on(talk::RECALL_ON),
        }))
    }

    /// Mikuda's own words in Bangla, when chosen, and the user's name.
    /// With `bangla` the words come although it is not chosen: for "Try as a
    /// new user", which changes nothing.
    fn words(&self, bangla: bool) -> Answer {
        let system = &*self.parts.system;
        let bangla = bangla || tongue::chosen(system);
        let words: Value = if bangla {
            tongue::pairs()
                .map(|(english, bangla)| (english.to_owned(), Value::from(bangla)))
                .collect::<serde_json::Map<_, _>>()
                .into()
        } else {
            json!({})
        };
        Answer::json(&json!({
            "bangla": bangla, "words": words, "name": manner::name(system),
        }))
    }

    /// The Book of You: all that Mikuda believes about the user.
    fn you(&self) -> Answer {
        let you = &self.parts.life.you;
        let book = you.book();
        let test = you.test();
        Answer::json(&json!({
            "lines": book.lines.iter().map(|line| json!({
                "id": line.id, "kind": line.kind, "text": line.text, "from": line.from,
                "waits": line.waits,
            })).collect::<Vec<_>>(),
            "stories": book.stories.iter().rev().map(|story| json!({
                "id": story.id, "said": story.said, "about": story.about, "why": story.why,
            })).collect::<Vec<_>>(),
            "known": book.known.iter().map(|known| json!({
                "kind": known.kind, "step": known.step, "ready": known.ready(),
                "right": known.guesses.iter().filter(|right| **right).count(),
                "guesses": known.guesses.len(),
            })).collect::<Vec<_>>(),
            "memory": self.parts.memory.all(),
            "taste": self.parts.skills.taste(),
            "test": {"number": test.number, "first": test.first, "second": test.second,
                     "made": test.made},
        }))
    }

    /// A click in the Book of You.
    fn change_you(&self, what: &str, body: &str) -> Answer {
        let you = &self.parts.life.you;
        let (first, rest) = body.split_once('\n').unwrap_or((body, ""));
        if what == "you-pick" {
            let Ok(number) = first.parse() else {
                return Answer::text(400, "Broken request.");
            };
            return match you.picked(number, rest == "first") {
                Ok(guess) => Answer::text(
                    200,
                    match guess {
                        None => "",
                        Some(guess) if guess == (rest == "first") => "I guessed that.",
                        Some(_) => "I guessed the other one.",
                    },
                ),
                Err(why) => Answer::text(409, &why),
            };
        }
        answered(match what {
            "you-keep" => you.keep(first, rest),
            "you-drop" => you.drop_line(first),
            "you-story" => you.drop_story(first),
            "you-up" => you.up(first),
            "you-down" => you.down(first),
            _ => you.clear(),
        })
    }

    /// A request typed or clicked in the window goes the way of every request.
    fn ask_now(&self, text: &str) -> Answer {
        self.ask_so("", text)
    }

    /// The same for words that are not the user's own of now.
    fn ask_made(&self, text: &str) -> Answer {
        self.ask_so(crate::brain::MADE_MARK, text)
    }

    fn ask_so(&self, mark: &str, text: &str) -> Answer {
        let text: String = text.chars().filter(|c| !c.is_control()).collect();
        let text = text.trim();
        if text.is_empty() || text.chars().count() > 2000 {
            return Answer::text(400, "Say it in fewer words.");
        }
        if !matches!(self.parts.guard.state(), State::Ready | State::Stopped) {
            return Answer::text(409, "I am busy. Stop me first, or wait.");
        }
        self.send_on(&format!("{mark}{text}"));
        Answer::text(200, "")
    }

    fn send_on(&self, request: &str) {
        if let Some(ask) = &*self.parts.ask.lock().unwrap_or_else(|e| e.into_inner()) {
            let _ = ask.send(request.into());
        }
    }

    /// A click in the Planner.
    fn change_day(&self, what: &str, body: &str) -> Answer {
        let system = &*self.parts.system;
        let Some(now) = Moment::now(system) else {
            return Answer::text(409, "I cannot read the clock of this computer yet.");
        };
        let life = &self.parts.life;
        answered(match what {
            "duty-add" => life.duties.add(body, now),
            "duty-later" => life.duties.not_today(body),
            "duty-right" => life.duties.mark(body, true),
            "duty-wrong" => life.duties.mark(body, false),
            "duty-forget" => life.duties.drop_one(body),
            "task-add" => life.tasks.add_line(body, now).map(|_| ()),
            "task-done" => life.tasks.change(body, |task| task.done = Some(now.day)),
            "task-back" => life.tasks.change(body, |task| task.done = None),
            "task-forget" => life.tasks.drop_one(body),
            "unfinished-forget" => {
                life.talks.forget(Some(body));
                Ok(())
            }
            "daily-seen" => life.daily.change(body, |job| job.waits.clear()),
            "daily-off" => life.daily.turn(body, false, now),
            // A click here agrees to the AI that is chosen now, which the
            // button names.
            "daily-on" => life.agree(system, body, now),
            _ => life.daily.drop_one(body),
        })
    }

    /// The skills, each with the saved steps of its apps; the saved steps of
    /// other apps; the shared taste; and the steps waiting for Keep.
    fn skills(&self) -> Answer {
        let shown = |routine: &crate::routines::Routine| {
            json!({
                "app": routine.app,
                "request": routine.request,
                "steps": routine.steps.len(),
                "words": routine.steps.iter().map(crate::learn::in_words).collect::<Vec<_>>(),
                "worked": routine.worked,
                "skill": routine.skill,
            })
        };
        let mut routines = self.parts.routines.all();
        routines.reverse();
        let skills = self.parts.skills.all();
        let list: Vec<Value> = skills
            .iter()
            .map(|skill| {
                let recipes: Vec<Value> = routines
                    .iter()
                    .filter(|routine| match &routine.skill {
                        Some(id) => *id == skill.id,
                        None => skill.has_app(&routine.app),
                    })
                    .map(shown)
                    .collect();
                json!({
                    "id": skill.id,
                    "name": skill.name,
                    "on": skill.on,
                    "design": skill.design,
                    "apps": skill.apps,
                    "titles": skill.titles,
                    "guide": skill.guide,
                    "taste": skill.taste,
                    "recipes": recipes,
                })
            })
            .collect();
        let others: Vec<Value> = routines
            .iter()
            .filter(|routine| {
                routine.skill.is_none() && !skills.iter().any(|skill| skill.has_app(&routine.app))
            })
            .map(shown)
            .collect();
        Answer::json(&json!({
            "here": self.parts.skills.folder().is_some(),
            "taste": self.parts.skills.taste(),
            "skills": list,
            "others": others,
            "waiting": self.parts.routines.waiting().as_ref().map(shown),
            "incoming": self.parts.skills.incoming().map(|file| json!({
                "name": file.skill.name,
                "apps": file.skill.apps,
                "titles": file.skill.titles,
                "guide": file.skill.guide,
                "recipes": file.routines.iter().map(shown).collect::<Vec<_>>(),
                "left": file.left_out,
            })),
            "learned": self.parts.skills.waiting().map(|learned| json!({
                "name": learned.name,
                "guide": learned.guide,
                "count": learned.count,
            })),
            "watching": self.parts.guard.learning(),
        }))
    }

    /// The kept facts, oldest first, and where the file is.
    fn memory(&self) -> Answer {
        let memory = &self.parts.memory;
        Answer::json(&json!({
            "facts": memory.all(),
            "file": memory.file().map(|file| file.display().to_string()),
        }))
    }

    /// yt-dlp: whether it is here, and how its download goes.
    fn video_tool(&self) -> Answer {
        use crate::video::tool;
        let system = &*self.parts.system;
        let download = tool::progress()
            .map(|going| json!({"got": going.got, "total": going.total, "problem": going.problem}));
        Answer::json(&json!({
            "here": system.video_tool().is_some(),
            "own": tool::own(system),
            "found": tool::program(system).is_some(),
            "download": download,
        }))
    }

    /// Watch mode: whether it is on, and what it noted, newest first.
    fn watch(&self) -> Answer {
        let system = &*self.parts.system;
        let visits: Vec<Value> = self
            .parts
            .trail
            .all()
            .iter()
            .take(WATCH_SHOWN)
            .map(crate::trail::Visit::view)
            .collect();
        Answer::json(&json!({
            "on": settings::on(system, crate::trail::SETTING) == Some(true),
            "private": settings::private(system),
            "count": self.parts.trail.count(),
            "visits": visits,
        }))
    }

    /// What the AI last got of the screen, and the user's own private names.
    fn sight(&self) -> Answer {
        let sent = self.parts.guard.eyes.sent();
        Answer::json(&json!({
            "picture": sent.picture.map(|(_, at)| at),
            "words": sent.words,
            "names": crate::private::names(&*self.parts.system).join(", "),
        }))
    }

    /// A picture of the monitor the front window is on, taken now. Only for
    /// this window, on this computer: it goes to no brain.
    fn screen(&self) -> Answer {
        let system = &self.parts.system;
        let Ok(monitors) = system.monitors() else {
            return Answer::text(409, "I cannot see the monitors.");
        };
        let front = system.front().map(|front| front.area.middle());
        let monitor = monitors
            .iter()
            .find(|monitor| front.is_some_and(|(x, y)| monitor.area.contains(x, y)))
            .or(monitors.first());
        let picture = monitor.and_then(|monitor| system.capture(monitor).ok());
        match picture.and_then(|picture| jpeg::shrink(&picture, SCREEN)) {
            Some(body) => Answer {
                status: 200,
                kind: "image/jpeg",
                body,
                nonce: None,
            },
            None => Answer::text(409, "I cannot see the screen now."),
        }
    }

    /// "idle", "own-3-idle" for a helper's own face, "expert-0-idle" or
    /// "designer-idle" for the design team; "bare-" first gives only the head.
    fn face(&self, name: &str) -> Answer {
        let (scale, name) = match name.strip_prefix("big-") {
            Some(rest) => (5.0, rest),
            None => (2.0, name),
        };
        let (bare, name) = match name.strip_prefix("bare-") {
            Some(rest) => (true, rest),
            None => (false, name),
        };
        let numbered = |before: &str| {
            let (number, mood) = name.strip_prefix(before)?.split_once('-')?;
            Some((number.parse::<u8>().ok()?, mood))
        };
        let helper = numbered("own-")
            .or_else(|| numbered("expert-").map(|(kind, mood)| (own::expert(kind.into()), mood)))
            .or_else(|| Some((own::DESIGNER, name.strip_prefix("designer-")?)));
        if let Some((number, mood)) = helper {
            let fun = fun::ALL.into_iter().any(|fun| fun.name() == mood);
            let mood = MOODS.into_iter().find(|one| mood_name(*one) == mood);
            return match mood.or(fun.then_some(Mood::Idle)) {
                Some(mood) => Answer {
                    status: 200,
                    kind: "image/svg+xml",
                    body: own::svg(number, mood).into_bytes(),
                    nonce: None,
                },
                None => Answer::text(404, "Not here."),
            };
        }
        let fun = fun::ALL.into_iter().find(|fun| fun.name() == name);
        let Some(mood) = MOODS
            .into_iter()
            .find(|mood| mood_name(*mood) == name)
            .or(fun.map(|_| Mood::Idle))
        else {
            return Answer::text(404, "Not here.");
        };
        match face(mood, fun, bare, scale) {
            Some(body) => Answer {
                status: 200,
                kind: "image/png",
                body,
                nonce: None,
            },
            None => Answer::text(409, "It could not be drawn."),
        }
    }

    /// In the first setup, before the system lets Mikuda see the user's hands,
    /// a press cannot be noticed. Until then only these work without one: they
    /// cannot act, send anything of the user, or change what Mikuda may do.
    fn before_access(&self, what: &str, body: &str) -> bool {
        let system = &*self.parts.system;
        let harmless = match what {
            "language" | "setup-step" | "restart" => true,
            // Mikuda's own checked files, from fixed addresses.
            "voice-files" => matches!(body, "start" | "stop"),
            // Only how loud it is.
            "mic-test" => true,
            // Only a note, shown again before it counts: see `plan`.
            "setup-plan" => true,
            _ => false,
        };
        harmless
            && (system.input_allowed() == Some(false)
                // Allowed a moment ago, but the watcher begins at a restart.
                || system.input_allowed().is_some() && !self.parts.guard.heard_any())
            && settings::get(system, "setup").as_deref() != Some("done")
    }

    fn show_where(&self, done: fn(&dyn System) -> Option<bool>) {
        guide::show_where(self.parts.system.clone(), self.parts.panel.clone(), done);
    }

    /// The user starts the practice list of the first setup.
    fn practice(&self, body: &str) -> Answer {
        let guard = &self.parts.guard;
        let system = &self.parts.system;
        let asked: Value = serde_json::from_str(body).unwrap_or_default();
        let places: Vec<(f32, f32)> = asked["places"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|at| Some((at[0].as_f64()? as f32, at[1].as_f64()? as f32)))
            .collect();
        if let Some(why) = self.no_test_now() {
            return why;
        }
        if !self.guide.begin() {
            return Answer::text(409, "It is running already.");
        }
        let keep = asked["try"] != true && system.control_checked().is_some();
        let (guard, panel, guide) = (guard.clone(), self.parts.panel.clone(), self.guide.clone());
        thread::spawn(move || {
            let tell = |at| guide.at(at);
            let done = control_check::practice(&guard, &panel, &places, keep, &tell);
            // Not paused: the guide goes on at once.
            guard.stop();
            guide.end(done.map(|_| ()));
        });
        Answer::text(200, "")
    }

    /// Why the pointer may not be moved for a test now.
    fn no_test_now(&self) -> Option<Answer> {
        let system = &self.parts.system;
        if [
            system.screen_allowed(),
            system.control_allowed(),
            system.input_allowed(),
        ]
        .contains(&Some(false))
        {
            return Some(Answer::text(409, "Allow the rows above first."));
        }
        let free = matches!(
            self.parts.guard.state(),
            State::Ready | State::Paused | State::Stopped
        );
        (!free).then(|| Answer::text(409, "I am busy. Stop me first, or wait."))
    }

    fn post(&self, what: &str, body: &str) -> Answer {
        let Parts {
            system,
            guard,
            controls,
            ..
        } = &self.parts;
        let controls = &controls.get();
        // Stop always works, and letting go of the talk button too.
        match (what, body) {
            ("stop", _) => {
                guard.stop();
                return Answer::text(200, "Stopped.");
            }
            // Stopping a job always works too.
            ("job-stop", _) => {
                let stopped = self.parts.jobs.as_ref().is_some_and(|jobs| jobs.stop());
                return if stopped {
                    Answer::text(200, "Stopping the job.")
                } else {
                    Answer::text(404, "No job is running.")
                };
            }
            ("talk", "up") => {
                if let Some(controls) = controls {
                    controls.talk(false);
                }
                return Answer::text(200, "");
            }
            ("visit-say", body) => return self.visit_says(body),
            // To end something always works.
            ("visit-end", id) => {
                if let Ok(id) = id.parse() {
                    self.parts.life.cloud.visit_end(id);
                }
                return Answer::text(200, "");
            }
            // Opening a fixed settings page is harmless, and it is the way out
            // when Mikuda cannot see the user's hands yet.
            ("microphone-settings", _) => {
                return answered(system.open_microphone_settings());
            }
            ("input-settings", _) => {
                self.show_where(|system| system.input_allowed());
                return answered(system.open_input_settings());
            }
            ("screen-settings", _) => {
                self.show_where(|system| system.screen_allowed());
                return answered(system.open_screen_settings());
            }
            ("control-settings", _) => {
                self.show_where(|system| system.control_allowed());
                return answered(system.open_control_settings());
            }
            _ => {}
        }
        // A card of the board is carried for a while before it is put down.
        // It only changes a column.
        let carried =
            what == "plan-step" && guard.pressed_since(system.now().saturating_sub(CARRIED));
        if !guard.pressed_lately() && !carried && !self.before_access(what, body) {
            return Answer::text(
                403,
                if guard.heard_any() {
                    "Press a key or click in the window first."
                } else {
                    "Mikuda cannot see your mouse and keyboard. Allow it in System \
                     Settings, Privacy & Security, Input Monitoring, then start it again."
                },
            );
        }
        match (what, body) {
            ("ask", text) => self.ask_now(text),
            ("library-show", which) => self.library_show(which),
            ("resume", _) => {
                guard.resume();
                Answer::text(200, "")
            }
            ("codex-preferences", body) if self.parts.brains => {
                let Ok(value) = serde_json::from_str::<Value>(body) else {
                    return Answer::text(400, "Broken request.");
                };
                let (Some(model), Some(effort)) =
                    (value["model"].as_str(), value["effort"].as_str())
                else {
                    return Answer::text(400, "Enter a model and choose a reasoning level.");
                };
                answered(brain::codex::save_preferences(&**system, model, effort))
            }
            ("brain", name) if self.parts.brains => {
                let found = brain::choices(&**system)
                    .into_iter()
                    .find(|(choice, _)| choice.written() == name);
                match found {
                    Some((choice, None)) => match choice.save(&**system) {
                        Ok(()) => {
                            self.story
                                .add(Who::Note, &format!("Brain: {}", choice.about()), None);
                            Answer::text(200, "")
                        }
                        Err(why) => Answer::text(409, &why),
                    },
                    Some((_, Some(problem))) => Answer::text(409, &problem),
                    None => Answer::text(404, "I do not know that brain."),
                }
            }
            ("local-download", id) => answered(local_files::download(system.clone(), id)),
            ("local-stop", id) => {
                local_files::stop(id);
                Answer::text(200, "")
            }
            ("local-remove", id) => answered(local_files::remove(&**system, id)),
            ("local-use", id) if self.parts.brains => {
                self.chosen(local_files::choose(&**system, id))
            }
            ("local-own", path) if self.parts.brains => {
                self.chosen(local_files::choose_own(&**system, path))
            }
            ("link-models" | "link-use", line) if self.parts.brains => {
                let Ok(asked) = serde_json::from_str::<Value>(line) else {
                    return Answer::text(400, "Broken request.");
                };
                let text = |name: &str| asked[name].as_str().unwrap_or_default();
                let Some(service) = link::Service::read(text("service")) else {
                    return Answer::text(404, "I do not know that service.");
                };
                let address = text("address");
                if what == "link-use" {
                    return self.chosen(link::choose(&**system, service, address, text("model")));
                }
                match link::models(&**system, service, address, text("key")) {
                    Ok(list) => Answer::json(&list),
                    Err(why) => Answer::text(409, &why),
                }
            }
            ("link-forget", written) => answered(link::forget(&**system, written)),
            ("switch", line) => {
                let Some(controls) = controls else {
                    return Answer::text(409, "Voice is not ready.");
                };
                let (name, on) = match line {
                    "wake on" => ("wake_word", true),
                    "wake off" => ("wake_word", false),
                    "speak on" => ("speak", true),
                    "speak off" => ("speak", false),
                    _ => return Answer::text(404, "I do not know that switch."),
                };
                let switch = if name == "speak" {
                    &controls.speak
                } else {
                    &controls.wake
                };
                switch.store(on, Ordering::Relaxed);
                let word = if on { "on" } else { "off" };
                match settings::set(&**system, &[(name, Some(word.into()))]) {
                    Ok(()) => Answer::text(200, ""),
                    Err(why) => Answer::text(409, &why),
                }
            }
            ("voice-id", what) => {
                let Some(controls) = controls else {
                    return Answer::text(409, "Voice is not ready.");
                };
                let id = &controls.id;
                if matches!(what, "learn" | "add")
                    && !matches!(
                        guard.state(),
                        State::Ready | State::Listening | State::Stopped
                    )
                {
                    return Answer::text(409, "I am busy. Stop me first, or wait.");
                }
                match what {
                    "on" => answered(id.turn(true)),
                    "off" => answered(id.turn(false)),
                    "learn" => answered(id.learn(false)),
                    "add" => answered(id.learn(true)),
                    "delete" => answered(id.delete()),
                    "cancel" => {
                        id.cancel("Learning stopped. Nothing was changed.");
                        Answer::text(200, "")
                    }
                    _ => Answer::text(404, "Not here."),
                }
            }
            ("history-undo", id) => {
                if !matches!(guard.state(), State::Ready | State::Stopped) {
                    return Answer::text(409, "I am busy. Stop me first, or wait.");
                }
                if !self
                    .parts
                    .history
                    .find(id)
                    .is_some_and(|entry| entry.can_undo())
                {
                    return Answer::text(404, "That task has nothing left to undo.");
                }
                let ask = self.parts.ask.lock().unwrap_or_else(|e| e.into_inner());
                let Some(ask) = &*ask else {
                    return Answer::text(409, "Mikuda is closing.");
                };
                self.parts.history.want_undo(id);
                let _ = ask.send(crate::history::UNDO_MARK.into());
                Answer::text(200, "")
            }
            ("card-keep", _) => match self.parts.life.cards.keep(&**system) {
                Ok(file) => {
                    let note = format!("Kept in {}.", file.display());
                    self.story.add(Who::Note, &note, None);
                    Answer::text(200, "")
                }
                Err(why) => Answer::text(409, &why),
            },
            // A real click on "Now do it": for what was shown just before.
            ("now-do-it", _) => {
                if !matches!(guard.state(), State::Ready | State::Stopped) {
                    return Answer::text(409, "I am busy. Stop me first, or wait.");
                }
                let ask = self.parts.ask.lock().unwrap_or_else(|e| e.into_inner());
                let Some(ask) = &*ask else {
                    return Answer::text(409, "Mikuda is closing.");
                };
                let _ = ask.send(crate::brain::teach::DO_MARK.into());
                Answer::text(200, "")
            }
            (
                "unfinished-forget" | "daily-seen" | "task-add" | "task-done" | "task-back"
                | "duty-add" | "duty-later" | "duty-right" | "duty-wrong" | "duty-forget"
                | "task-forget" | "daily-off" | "daily-on" | "daily-forget",
                body,
            ) => self.change_day(what, body),
            (
                "you-pick" | "you-keep" | "you-drop" | "you-story" | "you-up" | "you-down"
                | "you-clear",
                body,
            ) => self.change_you(what, body),
            (what, body) if apps::ours(what) => self.change_apps(what, body),
            ("usage-left", _) => self.ask_left(),
            ("crew-stop", number) => match number.parse() {
                Ok(number) if self.parts.life.crew.stop(number) => Answer::text(200, ""),
                _ => Answer::text(409, "It is over already."),
            },
            (what, body) if dash::ours(what) => self.change_dash(what, body),
            (what, body) if planner::ours(what) => self.change_planner(what, body),
            (what, body) if cloud::ours(what) => self.change_cloud(what, body),
            ("team-save", form) => match serde_json::from_str::<Value>(form) {
                Ok(form) => answered(self.parts.life.team.set(&**system, &form)),
                Err(_) => Answer::text(400, "Broken request."),
            },
            ("team-seen", id) => answered(self.parts.life.team.seen(id)),
            ("team-drop", id) => answered(self.parts.life.team.drop_one(id)),
            // The user's own words, asked as if they typed them.
            ("duty-go", id) => match self.parts.life.duties.find(id) {
                Some(duty) => self.ask_made(&duty.what),
                None => Answer::text(409, "That is gone."),
            },
            // The user's own words, asked again.
            ("unfinished-go", id) => {
                let Some(one) = self.parts.life.talks.find(id) else {
                    return Answer::text(409, "That is gone.");
                };
                if !matches!(guard.state(), State::Ready | State::Paused | State::Stopped) {
                    return Answer::text(409, "I am busy. Stop me first, or wait.");
                }
                let ask = self.parts.ask.lock().unwrap_or_else(|e| e.into_inner());
                let Some(ask) = &*ask else {
                    return Answer::text(409, "Mikuda is closing.");
                };
                let _ = ask.send(format!("{}{}", crate::brain::MADE_MARK, one.request));
                Answer::text(200, "")
            }
            ("language", word @ ("bangla" | "english")) => {
                let value = (word == "bangla").then(|| word.to_string());
                let changed = settings::set(&**system, &[(tongue::SETTING, value)]);
                tongue::load(&**system);
                answered(changed)
            }
            ("my-name", name) => answered(manner::set_name(&**system, name)),
            ("way-show", _) => match (manner::way_file(&**system), system.files()) {
                (Err(why), _) => Answer::text(409, &why),
                // Shown in its folder: nothing is opened or run.
                (Ok(file), Some(files)) => answered(files.show(&file)),
                (_, None) => Answer::text(409, "Showing files is not built on this system yet."),
            },
            ("own-switch", line) => {
                let (name, on) = line.split_once(' ').unwrap_or((line, ""));
                if ![talk::MORNING_ON, talk::EVENING_ON, talk::RECALL_ON].contains(&name) {
                    return Answer::text(400, "Broken request.");
                }
                let value = (on == "on").then(|| "true".to_string());
                answered(settings::set(&**system, &[(name, value)]))
            }
            ("job-recycle", _) => {
                if !matches!(guard.state(), State::Ready | State::Stopped) {
                    return Answer::text(409, "I am busy. Stop me first, or wait.");
                }
                if !self
                    .parts
                    .jobs
                    .as_ref()
                    .is_some_and(|jobs| jobs.has_wishes())
                {
                    return Answer::text(404, "Nothing the job suggested is left to recycle.");
                }
                let ask = self.parts.ask.lock().unwrap_or_else(|e| e.into_inner());
                let Some(ask) = &*ask else {
                    return Answer::text(409, "Mikuda is closing.");
                };
                // Confirm is still asked on the bar, with a real click.
                let _ = ask.send(crate::job::RECYCLE_MARK.into());
                Answer::text(200, "")
            }
            ("history-clear", _) => {
                let count = self.parts.history.clear();
                if let Some(jobs) = &self.parts.jobs {
                    jobs.forget_kept();
                }
                self.story
                    .add(Who::Note, &format!("History cleared: {count} tasks."), None);
                Answer::text(200, "")
            }
            ("memory-forget", line) => match self.parts.memory.forget_line(line) {
                Ok(true) => Answer::text(200, ""),
                Ok(false) => Answer::text(404, "That is not in the memory any more."),
                Err(why) => Answer::text(409, &why),
            },
            ("watch", word @ ("on" | "off")) => {
                let value = (word == "on").then(|| "true".to_string());
                let changed = settings::set(&**system, &[(crate::trail::SETTING, value)]);
                if changed.is_ok() {
                    let note = if word == "on" {
                        "Watch mode is on: I note the apps, files and pages you work on, on this PC only."
                    } else {
                        "Watch mode is off."
                    };
                    self.story.add(Who::Note, note, None);
                }
                answered(changed)
            }
            ("private-names", names) if names.chars().count() <= 1000 => {
                let names = crate::private::split(names).join(", ");
                let value = (!names.is_empty()).then_some(names);
                let changed = settings::set(&**system, &[(crate::private::SETTING, value)]);
                self.parts.guard.eyes.forget_names();
                answered(changed)
            }
            ("watch-forget", from) => match from.parse::<u64>() {
                Ok(from) if self.parts.trail.forget(from, system.calendar()) => {
                    Answer::text(200, "")
                }
                _ => Answer::text(404, "That is not in the list any more."),
            },
            ("video-tool", "get") => answered(crate::video::tool::download(system.clone())),
            ("video-tool", "stop") => {
                crate::voice::models::stop(crate::video::tool::ID);
                Answer::text(200, "")
            }
            ("video-tool", "remove") => answered(crate::video::tool::remove(&**system)),
            ("watch-clear", _) => {
                let count = self.parts.trail.clear();
                self.story.add(
                    Who::Note,
                    &format!("Watch mode list cleared: {count} lines."),
                    None,
                );
                Answer::text(200, "")
            }
            ("memory-clear", _) => {
                let count = self.parts.memory.clear();
                self.story
                    .add(Who::Note, &format!("Memory cleared: {count} facts."), None);
                Answer::text(200, "")
            }
            ("memory-show", _) => {
                let Some(file) = self.parts.memory.file() else {
                    return Answer::text(409, "There is no memory file here.");
                };
                if !file.exists() {
                    return Answer::text(409, "There is no memory file yet.");
                }
                match system.files() {
                    // Shown in its folder: nothing is opened or run.
                    Some(files) => answered(files.show(file)),
                    None => Answer::text(409, "Showing files is not built on this system yet."),
                }
            }
            ("routine-forget", line) => {
                let Ok(asked) = serde_json::from_str::<Value>(line) else {
                    return Answer::text(400, "Broken request.");
                };
                let text = |name: &str| asked.get(name).and_then(Value::as_str).unwrap_or("");
                let skill = asked.get("skill").and_then(Value::as_str);
                self.parts
                    .routines
                    .drop_one(text("app"), text("request"), skill);
                Answer::text(200, "")
            }
            // Only a click on Keep keeps the steps that worked (12f).
            ("routine-keep", _) => match self.parts.routines.keep_waiting() {
                Some(_) => Answer::text(200, ""),
                None => Answer::text(404, "Those steps are gone. Only the last ones can be kept."),
            },
            ("routine-drop", _) => {
                self.parts.routines.drop_waiting();
                Answer::text(200, "")
            }
            // The same for what was read from an app's menus.
            ("guide-keep", _) => match self.parts.skills.keep_waiting() {
                Ok(id) => Answer::text(200, &id),
                Err(why) => Answer::text(409, &why),
            },
            ("guide-drop", _) => {
                self.parts.skills.drop_waiting();
                Answer::text(200, "")
            }
            ("skill-on" | "skill-save" | "skill-new", line) => {
                let Ok(asked) = serde_json::from_str::<Value>(line) else {
                    return Answer::text(400, "Broken request.");
                };
                let text = |name: &str| asked.get(name).and_then(Value::as_str);
                let skills = &self.parts.skills;
                let id = text("id").unwrap_or("");
                match what {
                    "skill-on" => answered(skills.turn(
                        id,
                        asked.get("on").and_then(Value::as_bool).unwrap_or(false),
                    )),
                    "skill-save" => answered(skills.write(id, text("guide"), text("taste"))),
                    _ => match skills.add(text("name").unwrap_or(""), text("apps").unwrap_or("")) {
                        Ok(id) => Answer::text(200, &id),
                        Err(why) => Answer::text(409, &why),
                    },
                }
            }
            ("photoshop-get", "stop") => {
                crate::skills::get::stop();
                Answer::text(200, "")
            }
            ("photoshop-get", _) => answered(crate::skills::get::get(
                system.clone(),
                self.parts.skills.clone(),
            )),
            ("photoshop-test", _) => match self.parts.skills.designer() {
                Some((_, script)) => answered(
                    self.parts
                        .photoshop
                        .test(Arc::new(self.parts.panel.clone()), script),
                ),
                None => Answer::text(409, "Turn on the Photoshop Expert skill first."),
            },
            ("photoshop-file", asked) => {
                let asked: Value = serde_json::from_str(asked).unwrap_or_default();
                let name = asked["name"].as_str().unwrap_or_default();
                let bytes = asked["data"]
                    .as_str()
                    .and_then(|data| BASE64_STANDARD.decode(data).ok());
                match bytes {
                    Some(bytes) => match self.parts.photoshop.add_file(name, &bytes) {
                        Ok(name) => Answer::text(200, &name),
                        Err(why) => Answer::text(409, &why),
                    },
                    None => Answer::text(400, "Broken request."),
                }
            }
            ("photoshop-file-remove", name) => answered(self.parts.photoshop.remove_file(name)),
            ("open-site", which) => match about::site(which) {
                Some(site) => answered(system.open(&crate::system::Launch::Website(site.into()))),
                None => Answer::text(404, "Not here."),
            },
            ("photoshop-yes", on) => answered(self.parts.photoshop.set_yes(on == "on")),
            ("photoshop-folder", _) => {
                let shown = self.parts.photoshop.files_folder().and_then(|folder| {
                    let files = system
                        .files()
                        .ok_or("Showing files is not built here yet.")?;
                    files.show(&folder)
                });
                answered(shown)
            }
            ("taste-save", text) => answered(self.parts.skills.write_taste(text)),
            ("skill-delete", id) => {
                let gone = self.parts.skills.delete(id);
                if gone.is_ok() {
                    self.parts.routines.drop_skill(id);
                }
                answered(gone)
            }
            // A skill as one file: made and shown in its folder.
            ("skill-file-make", id) => {
                match self.parts.skills.make_file(id, &self.parts.routines) {
                    Ok((file, left)) => {
                        // Not shown only means the user opens the folder.
                        let _ = system.files().map(|files| files.show(&file));
                        let left = match left {
                            0 => String::new(),
                            n => format!(" {n} saved steps look private, so they are not in it."),
                        };
                        Answer::text(
                            200,
                            &format!(
                                "Made {}.{left} Your taste is not in it. Read it before you give \
                                 it to someone: saved steps can name your windows.",
                                file.display()
                            ),
                        )
                    }
                    Err(why) => Answer::text(409, &why),
                }
            }
            // One from someone else: read and shown, added only on Add, off.
            ("skill-file", text) => answered(self.parts.skills.bring(text)),
            ("skill-file-add", _) => match self.parts.skills.add_incoming(&self.parts.routines) {
                Ok(id) => Answer::text(200, &id),
                Err(why) => Answer::text(409, &why),
            },
            ("skill-file-drop", _) => {
                self.parts.skills.drop_incoming();
                Answer::text(200, "")
            }
            ("skill-show", id) => {
                let Some(file) = self.parts.skills.guide_file(id) else {
                    return Answer::text(404, "That skill is not there any more.");
                };
                match system.files() {
                    // Shown in its folder: nothing is opened or run.
                    Some(files) => answered(files.show(&file)),
                    None => Answer::text(409, "Showing files is not built on this system yet."),
                }
            }
            ("quit", _) => {
                guard.stop();
                self.parts.quit.store(true, Ordering::Relaxed);
                Answer::text(200, "")
            }
            ("news-on", word @ ("on" | "off")) => answered(settings::set(
                &**system,
                &[(crate::news::ON, Some(word.into()))],
            )),
            ("small-on", word @ ("on" | "off")) => {
                answered(self.parts.small.switch(&**system, word == "on"))
            }
            ("backup-make", body) => match crate::backup::make(
                &**system,
                // In JSON, so a space at its end stays.
                serde_json::from_str::<Value>(body).unwrap_or_default()["password"]
                    .as_str()
                    .unwrap_or_default(),
            ) {
                Ok((file, count, left_out)) => {
                    if let Some(files) = system.files() {
                        let _ = files.show(&file);
                    }
                    Answer::text(200, &json!({"count": count, "left": left_out}).to_string())
                }
                Err(why) => Answer::text(409, &why),
            },
            ("backup-open", body) => {
                let asked: Value = serde_json::from_str(body).unwrap_or_default();
                let file = asked["file"]
                    .as_str()
                    .and_then(|file| BASE64_STANDARD.decode(file).ok());
                match (asked["password"].as_str(), file) {
                    (Some(password), Some(file)) => {
                        match crate::backup::open(&**system, password, &file) {
                            Ok(count) => Answer::text(200, &count.to_string()),
                            Err(why) => Answer::text(409, &why),
                        }
                    }
                    _ => Answer::text(400, "That is not a backup of Mikuda."),
                }
            }
            ("backup-drop", _) => {
                crate::backup::drop_waiting(&**system);
                Answer::text(200, "")
            }
            ("small-act", word @ ("on" | "off")) => {
                answered(self.parts.small.let_act(&**system, word == "on"))
            }
            ("small-right", id) => answered(self.parts.small.mark(&**system, id, true)),
            ("small-wrong", id) => answered(self.parts.small.mark(&**system, id, false)),
            ("small-clear", _) => {
                self.parts.small.clear(&**system);
                Answer::text(200, "")
            }
            ("small-save", _) => match self.parts.small.save_for_training(&**system) {
                Ok(file) => match system.files() {
                    Some(files) => answered(files.show(&file)),
                    None => Answer::text(200, ""),
                },
                Err(why) => Answer::text(409, &why),
            },
            ("news-get", _) => answered(self.parts.news.get(system)),
            ("news-stop", _) => {
                self.parts.news.stop();
                Answer::text(200, "")
            }
            // Never during work; Mikuda closes so that it can be replaced.
            ("news-install", _) => {
                if !matches!(guard.state(), State::Ready | State::Stopped) || guard.beside() {
                    return Answer::text(409, "I am busy. Stop me first, or wait.");
                }
                if let Err(why) = self.parts.news.install(&**system) {
                    return Answer::text(409, &why);
                }
                self.parts.quit.store(true, Ordering::Relaxed);
                Answer::text(200, "")
            }
            ("restart", _) => {
                guard.stop();
                crate::app::RESTART.store(true, Ordering::Relaxed);
                self.parts.quit.store(true, Ordering::Relaxed);
                Answer::text(200, "")
            }
            ("answer-only", word @ ("on" | "off")) => {
                self.parts
                    .answer_only
                    .store(word == "on", Ordering::Relaxed);
                self.parts.showing.always.store(false, Ordering::Relaxed);
                self.parts.showing.guide.store(false, Ordering::Relaxed);
                self.parts
                    .showing
                    .background
                    .store(false, Ordering::Relaxed);
                Answer::text(200, "")
            }
            ("way", "background") => {
                // The user's click is what puts the add-on's files down.
                let first = !web::setup::asked(&**system);
                if let Err(why) = web::setup::put(&**system) {
                    return Answer::text(409, &why);
                }
                if first {
                    self.story.add(Who::Note, FIRST_BACKGROUND, None);
                }
                self.parts
                    .showing
                    .choose(&self.parts.answer_only, "background");
                answered(settings::set(
                    &**system,
                    &[("way", Some("background".into()))],
                ))
            }
            // The user's click writes the plugin's files and opens its line.
            ("figma-show", _) => {
                let folder = match crate::figma::put(&**system) {
                    Ok(folder) => folder,
                    Err(why) => return Answer::text(409, &why),
                };
                if let Err(why) = self.parts.figma.listen(system) {
                    return Answer::text(409, &why);
                }
                match system.files() {
                    Some(files) => answered(files.show(&folder)),
                    None => Answer::text(409, "Showing files is not built on this system yet."),
                }
            }
            ("addon-show", _) => {
                let folder = match web::setup::put(&**system) {
                    Ok(folder) => folder,
                    Err(why) => return Answer::text(409, &why),
                };
                match system.files() {
                    Some(files) => answered(files.show(&folder)),
                    None => Answer::text(409, "Showing files is not built on this system yet."),
                }
            }
            ("way", way @ ("do" | "show" | "guide" | "answer")) => {
                self.parts.showing.choose(&self.parts.answer_only, way);
                answered(settings::set(&**system, &[("way", Some(way.into()))]))
            }
            ("key", line) => {
                let Ok(asked) = serde_json::from_str::<Value>(line) else {
                    return Answer::text(400, "Broken request.");
                };
                let Some(key) = asked["which"].as_str().and_then(Key::read) else {
                    return Answer::text(404, "I do not know that key.");
                };
                // Never written anywhere but the safe store, never answered back.
                let value = asked["key"]
                    .as_str()
                    .filter(|value| !value.trim().is_empty());
                match keys::keep(&**system, key, value) {
                    Ok(()) => {
                        let what = if value.is_some() { "kept" } else { "removed" };
                        let note = format!("{} {what}.", key.in_words());
                        self.story.add(Who::Note, &note, None);
                        Answer::text(200, "")
                    }
                    Err(why) => Answer::text(409, &why),
                }
            }
            ("shared", word @ ("screen" | "none")) => {
                let value = (word == "screen").then(|| word.to_string());
                answered(settings::set(&**system, &[("shared", value)]))
            }
            ("private", word @ ("on" | "off")) => {
                let changed = settings::set(&**system, &[("private", Some(word.into()))]);
                if changed.is_ok() {
                    let note = if word == "on" {
                        "Private mode is on: the screen and voice stay on this PC."
                    } else {
                        "Private mode is off."
                    };
                    self.story.add(Who::Note, note, None);
                }
                answered(changed)
            }
            ("startup", word @ ("on" | "off")) => answered(system.start_with_system(word == "on")),
            ("voice", "girl" | "boy") => {
                answered(settings::set(&**system, &[("voice", Some(body.into()))]))
            }
            ("microphone", id) => {
                let chosen = voice::settings::Settings::choose_microphone(&**system, id);
                if chosen.is_ok()
                    && let Some(controls) = self.parts.controls.get()
                {
                    controls.reopen.store(true, Ordering::Relaxed);
                }
                answered(chosen)
            }
            ("talk-key", key) => {
                if TalkKey::read(key).is_none() {
                    return Answer::text(
                        400,
                        "Use Ctrl, Alt, Shift or Win with a letter, a digit, Space or F1 to F12.",
                    );
                }
                let key = key.to_ascii_lowercase();
                answered(settings::set(&**system, &[("talk_key", Some(key))]))
            }
            ("hearing", id) => match models::choose(&**system, id) {
                Ok(model) => {
                    let note = format!("Speech to text: {}.", model.title);
                    self.story.add(Who::Note, &note, None);
                    Answer::text(200, "")
                }
                Err(why) => Answer::text(409, &why),
            },
            ("hearing-language", word) => answered(models::set_one_language(&**system, word)),
            ("hearing-download", id) => answered(models::download(system.clone(), id)),
            ("voice-files", "stop") => {
                pack::stop(&**system, pack::PACK);
                answered(settings::set(&**system, &[("setup_voice", None)]))
            }
            ("voice-files", _) => {
                let begun = pack::download(system.clone());
                if begun.is_ok() {
                    // After a restart it goes on by itself.
                    let _ = settings::set(&**system, &[("setup_voice", Some("true".into()))]);
                }
                answered(begun)
            }
            ("hearing-stop", id) => {
                pack::stop(&**system, id);
                Answer::text(200, "")
            }
            ("hearing-add", line) => {
                let Ok(asked) = serde_json::from_str::<Value>(line) else {
                    return Answer::text(400, "Broken request.");
                };
                let text = |name: &str| asked[name].as_str().unwrap_or_default().to_owned();
                match models::add(&**system, &text("name"), &text("language"), &text("path")) {
                    Ok(id) => Answer::text(200, &id),
                    Err(why) => Answer::text(409, &why),
                }
            }
            ("hearing-remove", id) => answered(models::remove(&**system, id)),
            ("voice-test", _) => {
                if controls.as_ref().is_none_or(|controls| !controls.can_speak) {
                    return Answer::text(409, "I cannot speak here yet.");
                }
                if !voice::can_say(&**system) {
                    return Answer::text(409, "Get the voice first: press Download.");
                }
                self.parts.panel.announce(VOICE_TEST);
                Answer::text(200, "")
            }
            ("control-test", _) => {
                if system.control_checked().is_none() {
                    return Answer::text(409, "No control test is needed here.");
                }
                if let Some(why) = self.no_test_now() {
                    return why;
                }
                let (guard, panel) = (guard.clone(), self.parts.panel.clone());
                thread::spawn(move || match control_check::run(&guard, &panel) {
                    Ok(words) => {
                        panel.story().add(Who::Note, words, None);
                        panel.announce(words);
                    }
                    Err(why) => {
                        panel.story().add(Who::Note, &why, None);
                        panel.problem(&why);
                    }
                });
                Answer::text(200, "")
            }
            // A voice that is still on its way stays wanted.
            ("setup-done", _) => {
                let first = settings::get(&**system, "setup").as_deref() != Some("done");
                let ended = settings::set(
                    &**system,
                    &[("setup", Some("done".into())), ("setup_step", None)],
                );
                if ended.is_ok() {
                    for why in plan::keep(&**system, &self.parts.memory, &self.parts.life.duties) {
                        self.story.add(Who::Note, &why, None);
                    }
                }
                let coming = pack::progress(&**system, pack::PACK)
                    .is_some_and(|going| going.problem.is_none());
                if first && ended.is_ok() && pack::size(&**system) > 0 && !coming {
                    self.story.add(Who::Note, NO_VOICE_YET, None);
                }
                answered(ended)
            }
            ("setup-step", step) if SETUP_STEPS.contains(&step) => answered(settings::set(
                &**system,
                &[("setup_step", Some(step.into()))],
            )),
            ("setup-plan", asked) => answered(plan::note(&**system, asked)),
            ("mic-test", "start") => answered(self.guide.listen(system)),
            ("mic-test", _) => {
                self.guide.stop_listening();
                Answer::text(200, "")
            }
            ("practice", body) => self.practice(body),
            ("ai-get", name) => match Ai::read(name) {
                Some(ai) => answered(get::download(system, ai)),
                None => Answer::text(404, "I do not know that one."),
            },
            ("ai-connect", name) => match Ai::read(name) {
                Some(ai) => answered(get::connect(system, ai)),
                None => Answer::text(404, "I do not know that one."),
            },
            ("ai-stop", name) => {
                if let Some(ai) = Ai::read(name) {
                    get::stop(ai);
                }
                Answer::text(200, "")
            }
            ("style", style) if STYLES.contains(&style) => {
                answered(settings::set(&**system, &[("style", Some(style.into()))]))
            }
            ("side-bar", on @ ("on" | "off")) => {
                let value = (on == "off").then(|| "off".to_string());
                answered(settings::set(
                    &**system,
                    &[(crate::ui::side::SETTING, value)],
                ))
            }
            ("point-key", key @ ("option" | "control" | "off")) => {
                let value = (key != "option").then(|| key.to_string());
                answered(settings::set(
                    &**system,
                    &[(crate::life::marks::SETTING, value)],
                ))
            }
            ("hide-full", on @ ("on" | "off")) => {
                let value = (on == "on").then(|| "true".to_string());
                answered(settings::set(&**system, &[(crate::ui::HIDE_FULL, value)]))
            }
            ("notch-screen", screen) if NOTCH_SCREENS.contains(&screen) => answered(settings::set(
                &**system,
                &[("notch_screen", Some(screen.into()))],
            )),
            ("theme", theme) if THEMES.contains(&theme) => {
                match settings::set(&**system, &[("theme", Some(theme.into()))]) {
                    Ok(()) => Answer::text(200, ""),
                    Err(why) => Answer::text(409, &why),
                }
            }
            ("talk", "down") => match controls {
                Some(controls) => {
                    controls.talk(true);
                    Answer::text(200, "")
                }
                None => Answer::text(409, "Voice is not ready."),
            },
            _ => Answer::text(404, "Not here."),
        }
    }
}

/// What hearing and speaking still need. Null when all of it is there.
fn voice_files(system: &dyn System) -> Value {
    let size = pack::size(system);
    if size == 0 {
        return Value::Null;
    }
    let download = pack::progress(system, pack::PACK)
        .map(|going| json!({"got": going.got, "total": going.total, "problem": going.problem}));
    json!({
        "size": models::size_in_words(size),
        "bytes": size,
        "pieces": pack::pieces(system),
        "download": download,
    })
}

/// The speech models, for the settings and the first setup.
fn hearing(system: &dyn System) -> Value {
    let chosen = models::chosen_id(system);
    let list: Vec<Value> = models::all(system)
        .into_iter()
        .map(|model| {
            let (kind, path) = match &model.kind {
                Kind::Download { .. } | Kind::Small | Kind::Tiny => ("download", None),
                Kind::Own(path) => ("own", Some(path.display().to_string())),
                Kind::Cloud => ("cloud", None),
            };
            let download = pack::progress(system, &model.id).map(
                |going| json!({"got": going.got, "total": going.total, "problem": going.problem}),
            );
            json!({
                "id": model.id,
                "title": model.title,
                "about": model.about,
                "size": models::size_in_words(model.size),
                "language": model.language.in_words(),
                "only": (model.kind == Kind::Tiny).then(|| model.language.code()),
                "kind": kind,
                "path": path,
                "problem": models::problem(system, &model),
                "chosen": model.id == chosen,
                "download": download,
            })
        })
        .collect();
    json!({"chosen": chosen, "models": list})
}

fn answered(done: Result<(), String>) -> Answer {
    match done {
        Ok(()) => Answer::text(200, ""),
        Err(why) => Answer::text(409, &why),
    }
}

#[cfg(test)]
mod tests;
