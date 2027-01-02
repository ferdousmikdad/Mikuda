//! Files between the user's own devices (`safety.md` 12zj): off until the
//! user switches it on at the computer whose files they are. One device asks
//! and that computer gives; the cloud only passes locked pieces on and keeps
//! none. Only the user asks: nothing in a page, a mail or a file can.

use std::{
    collections::{HashSet, VecDeque},
    path::PathBuf,
    sync::{
        Arc, Mutex, MutexGuard, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use serde_json::{Value, json};

use super::{Cloud, bridge::Computer, random, ring, screen};
use crate::{
    finder::{Finder, Searched},
    guard::Guard,
    life::Store,
    settings,
    system::System,
    tongue::{self, own},
    window::story::{Story, Who},
};
use giver::{Did, Giver};
use inbox::Coming;
use inside::Inside;
use pipe::{BROKE, PIECE, Pipe, Said, Side};

mod giver;
mod inbox;
pub mod inside;
mod pipe;

/// "folders" or "all"; nothing is off.
pub const SHARE: &str = "files_share";
/// Which folders.
pub const FOLDERS: &str = "files_folders";
/// Whether the other devices may also change things here.
pub const FULL: &str = "files_full";

const HISTORY: &str = "bridge-files.json";
const HISTORY_MOST: usize = 300;
/// So many devices or errands at once.
const GIVES_MOST: usize = 4;
/// The computer looks every five seconds whether somebody asks.
const ANSWERS: Duration = Duration::from_secs(20);
/// For one answer. A search without the list takes a while.
const ANSWER: Duration = Duration::from_secs(60);
/// A line for looking is kept open so long.
const KEPT: Duration = Duration::from_secs(80);
/// The bar says so long after the last look that files are looked at.
const SHOWN: Duration = Duration::from_secs(15);
/// One device is told about in the chat again after so long.
const TOLD: Duration = Duration::from_secs(15 * 60);
const TRIES: u32 = 6;
const STOPPED: &str = "Stopped.";

/// Whether any other device may get files of this computer.
pub fn allowed(system: &dyn System) -> bool {
    Inside::now(system).is_some()
}

/// A device that wants something.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    session: String,
    name: String,
    phone: bool,
    /// The name of a phone's key.
    key: String,
}

impl Asked {
    pub fn all(said: &Value) -> Vec<Self> {
        let all = said.as_array().into_iter().flatten();
        all.filter_map(|one| {
            let text = |name: &str| one[name].as_str();
            let hex = |text: &str, long| {
                text.len() == long && text.bytes().all(|b| b.is_ascii_hexdigit())
            };
            let phone = text("kind")? == "phone";
            let key = text("key").unwrap_or_default();
            let fine = hex(text("session")?, 32) && (!phone || hex(key, 16));
            fine.then(|| Self {
                session: text("session").unwrap_or_default().into(),
                name: text("name")
                    .unwrap_or("A device")
                    .chars()
                    .take(40)
                    .collect(),
                phone,
                key: key.into(),
            })
        })
        .collect()
    }
}

/// One file on its way.
#[derive(Clone, Debug)]
struct Going {
    id: u32,
    /// Whether it comes to this computer.
    comes: bool,
    name: String,
    with: String,
    done: u64,
    size: u64,
    state: &'static str,
    why: String,
    near: bool,
    stop: Arc<AtomicBool>,
}

#[derive(Default)]
struct State {
    going: VecDeque<Going>,
    last: u32,
    /// Who looks at the files here, and when it last did.
    looks: Vec<(u32, String, Duration)>,
    answered: HashSet<String>,
    told: Vec<(String, Duration)>,
}

/// What of it this Mikuda keeps while it runs.
#[derive(Default)]
pub struct Desk {
    state: Mutex<State>,
    finder: OnceLock<Arc<Finder>>,
    /// The line for looking around, and to whom.
    line: Mutex<Option<(String, Pipe, Duration, Value)>>,
    /// Several files fit what the user said.
    which: Mutex<Option<Which>>,
    /// The history is changed by one at a time.
    book: Mutex<()>,
}

impl Desk {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn with_finder(&self, finder: Arc<Finder>) {
        let _ = self.finder.set(finder);
    }

    /// The name of the device that looks at the files here now.
    pub fn looks(&self, now: Duration) -> Option<String> {
        let state = self.lock();
        let mut all = state.looks.iter();
        all.find(|(_, _, at)| now.saturating_sub(*at) < SHOWN)
            .map(|(_, name, _)| name.clone())
    }

    #[cfg(test)]
    pub fn pretend_looks(&self, now: Duration) {
        self.lock().looks.push((0, "PC".into(), now));
    }

    fn change(&self, id: u32, with: impl FnOnce(&mut Going)) {
        let mut state = self.lock();
        if let Some(one) = state.going.iter_mut().find(|one| one.id == id) {
            with(one);
        }
    }

    fn begin(&self, comes: bool, name: &str, with: &str) -> (u32, Arc<AtomicBool>) {
        let mut state = self.lock();
        state.last += 1;
        let (id, stop) = (state.last, Arc::new(AtomicBool::new(false)));
        state.going.push_back(Going {
            id,
            comes,
            name: name.into(),
            with: with.into(),
            done: 0,
            size: 0,
            state: "goes",
            why: String::new(),
            near: false,
            stop: stop.clone(),
        });
        // Only the last ones that ended are kept to be seen.
        while state.going.len() > 20
            && let Some(at) = state.going.iter().position(|one| one.state != "goes")
        {
            state.going.remove(at);
        }
        (id, stop)
    }

    /// One file, or all that are on their way.
    pub fn stop(&self, id: Option<u32>) {
        for one in &self.lock().going {
            if id.is_none_or(|id| one.id == id) {
                one.stop.store(true, Ordering::Relaxed);
            }
        }
    }

    fn note(&self, system: &dyn System, what: &str, name: &str, with: &str) {
        let _one = self.book.lock().unwrap_or_else(|e| e.into_inner());
        let store = Store::new(system, HISTORY);
        let mut all = store.read();
        all.push(json!({"at": system.calendar(), "what": what, "name": name, "with": with}));
        let over = all.len().saturating_sub(HISTORY_MOST);
        all.drain(..over);
        let _ = store.write(all);
    }

    pub fn forget(&self, system: &dyn System) {
        self.stop(None);
        *self.line.lock().unwrap_or_else(|e| e.into_inner()) = None;
        if let Some(folder) = system.data_folder() {
            let _ = std::fs::remove_file(folder.join(HISTORY));
        }
    }
}

/// "Which one?" was asked, about these.
#[derive(Clone)]
pub struct Which {
    pub to: String,
    /// They come here; else one of them goes there.
    pub comes: bool,
    /// Name and path.
    pub all: Vec<(String, String)>,
    pub at: Duration,
}

impl Desk {
    pub fn asks_which(&self, which: Option<Which>) {
        *self.which.lock().unwrap_or_else(|e| e.into_inner()) = which;
    }

    /// Asked once, so it is answered by the very next words or not at all.
    pub fn which(&self) -> Option<Which> {
        let mut which = self.which.lock().unwrap_or_else(|e| e.into_inner());
        which.take()
    }
}

/// While it lives, somebody looks at the files here.
struct Looks<'a>(&'a Desk, u32, String);

impl Drop for Looks<'_> {
    fn drop(&mut self) {
        let mut state = self.0.lock();
        state.looks.retain(|(id, ..)| *id != self.1);
        state.answered.remove(&self.2);
    }
}

// ---- The asking side ----

/// The answer to one question.
fn answer(system: &dyn System, pipe: &mut Pipe, stop: &dyn Fn() -> bool) -> Result<Value, String> {
    let start = system.now();
    while system.now().saturating_sub(start) < ANSWER {
        if stop() {
            return Err(STOPPED.into());
        }
        if let Some(Said::Word(word)) = pipe.next()? {
            if let Some(why) = word["over"].as_str().or(word["no"].as_str()) {
                return Err(why.chars().filter(|c| !c.is_control()).take(200).collect());
            }
            if word["still"] != true {
                return Ok(word);
            }
        }
    }
    Err(BROKE.into())
}

/// The line broke: perhaps the other side said why just before.
fn why_over(pipe: &mut Pipe, broke: String) -> String {
    for _ in 0..50 {
        match pipe.next() {
            Ok(Some(Said::Word(word))) => {
                if let Some(why) = word["over"].as_str().or(word["no"].as_str()) {
                    return why.chars().take(200).collect();
                }
            }
            Ok(_) => {}
            Err(_) => break,
        }
    }
    broke
}

/// The first words: who is there, and the straight way if there is one.
fn hello(system: &dyn System, pipe: &mut Pipe, stop: &dyn Fn() -> bool) -> Result<Value, String> {
    let door = pipe.door();
    pipe.say(&json!({"op": "hello", "door": door}))?;
    let said = answer(system, pipe, stop)?;
    if said["hi"] != 1 {
        return Err(BROKE.into());
    }
    pipe.shut();
    if let Some(door) = said["door"].as_str().filter(|_| !pipe.is_near()) {
        pipe.go(door);
    }
    Ok(said)
}

/// One file comes here. `told` hears its name and how far it is.
fn take(
    system: &dyn System,
    pipe: &mut Pipe,
    (from, path): (&str, &str),
    told: &dyn Fn(&str, u64, u64),
    stop: &dyn Fn() -> bool,
) -> Result<String, String> {
    pipe.say(&json!({"op": "about", "path": path}))?;
    let about = answer(system, pipe, stop)?;
    let (name, size) = (about["name"].as_str(), about["size"].as_u64());
    let (name, size) = name.zip(size).ok_or(BROKE)?;
    let tag = format!("{from} {path} {}", about["time"]);
    let mut coming = Coming::new(system, name, size, &tag)?;
    let begins = coming.at;
    pipe.say(
        &json!({"op": "read", "path": path, "from": begins, "size": size,
                     "time": about["time"]}),
    )?;
    let said = answer(system, pipe, stop)?;
    if said["from"] != begins || said["size"] != size {
        coming.drop_it();
        return Err("The file changed meanwhile.".into());
    }
    let mut heard = system.now();
    loop {
        if stop() {
            let _ = pipe.say(&json!({"enough": true}));
            coming.drop_it();
            return Err(STOPPED.into());
        }
        let now = system.now();
        match pipe.next()? {
            Some(Said::Piece(at, piece)) => {
                heard = now;
                coming.piece(at, &piece)?;
                told(name, coming.at, size);
                if let Err(broke) = pipe.say(&json!({"got": coming.at})) {
                    return Err(why_over(pipe, broke));
                }
            }
            Some(Said::Word(word)) => {
                heard = now;
                if let Some(why) = word["over"].as_str().or(word["no"].as_str()) {
                    return Err(why.chars().take(200).collect());
                }
                if word["end"] == size {
                    let sum = word["sum"].as_str().unwrap_or_default();
                    let file = coming.done(system, sum)?;
                    let name = file.file_name().unwrap_or_default();
                    return Ok(name.to_string_lossy().into_owned());
                }
            }
            None if now.saturating_sub(heard) > ANSWER => return Err(BROKE.into()),
            None => {}
        }
    }
}

/// One file goes there.
fn put(
    system: &dyn System,
    pipe: &mut Pipe,
    (me, path): (&str, &PathBuf),
    told: &dyn Fn(&str, u64, u64),
    stop: &dyn Fn() -> bool,
) -> Result<String, String> {
    const WHY: &str = "That file cannot be read.";
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let mut file = std::fs::File::open(path).map_err(|_| WHY)?;
    let data = file.metadata().map_err(|_| WHY)?;
    let (size, time) = (data.len(), data.modified().ok());
    let tag = super::mark(&format!("{me} {} {time:?}", path.display()));
    pipe.say(&json!({"op": "put", "name": name, "size": size, "tag": tag}))?;
    let from = answer(system, pipe, stop)?["from"].as_u64();
    let from = from.filter(|from| *from <= size).ok_or(BROKE)?;
    let mut last = system.now();
    let mut sum = giver::count(&mut file, from, &mut || {
        if system.now().saturating_sub(last) > Duration::from_secs(5) {
            last = system.now();
            pipe.say(&json!({"still": true}))?;
        }
        Ok(())
    })?;
    let (mut at, mut got, mut ended) = (from, from, false);
    let mut piece = vec![0; PIECE];
    let mut heard = system.now();
    loop {
        if stop() {
            let _ = pipe.say(&json!({"enough": true}));
            return Err(STOPPED.into());
        }
        let now = system.now();
        if at < size && at < got + 4 * PIECE as u64 {
            use std::io::Read;
            let want = usize::try_from(size - at).map_or(PIECE, |left| left.min(PIECE));
            file.read_exact(&mut piece[..want])
                .map_err(|_| "The file changed meanwhile.")?;
            sha2::Digest::update(&mut sum, &piece[..want]);
            if let Err(broke) = pipe.piece(at, &piece[..want]) {
                return Err(why_over(pipe, broke));
            }
            at += want as u64;
        } else if at == size && !ended {
            ended = true;
            pipe.say(&json!({"end": size, "sum": giver::told(sum.clone())}))?;
        }
        if let Some(Said::Word(word)) = pipe.next()? {
            heard = now;
            if let Some(why) = word["over"].as_str().or(word["no"].as_str()) {
                return Err(why.chars().take(200).collect());
            }
            if let Some(name) = word["done"].as_str() {
                return Ok(name.into());
            }
            got = got.max(word["got"].as_u64().unwrap_or(0));
            told(&name, got.min(size), size);
        } else if now.saturating_sub(heard) > ANSWER {
            return Err(BROKE.into());
        }
    }
}

/// What is brought or sent.
#[derive(Clone)]
enum Errand {
    Bring(String),
    Send(PathBuf),
}

impl Cloud {
    /// The other computer with this name in the cloud, if it gives files.
    fn gives(&self, to: &str) -> Result<Computer, String> {
        if settings::private(&*self.system) {
            return Err(settings::PRIVATE.into());
        }
        let find = || {
            let state = self.lock();
            let mut all = state.computers.iter();
            all.find(|one| one.id == to).cloned()
        };
        let mut found = find();
        if found.as_ref().is_none_or(|one| !one.on || !one.files) {
            // It may have been switched on just now.
            let now = self.call("now", None)?;
            self.lock().hears(&now);
            found = find();
        }
        let found = found.ok_or("That computer is not in your bridge.")?;
        let name = own(&found.name);
        if !found.on {
            return Err(format!("{name} is off."));
        }
        if !found.files {
            return Err(format!(
                "{name} does not share files. Switch it on there: Settings, Phone and cloud, \
                 \"Files for my other devices\"."
            ));
        }
        Ok(found)
    }

    /// A new line to that computer, with the first words said.
    fn reach(&self, to: &str, stop: &dyn Fn() -> bool) -> Result<(Pipe, Value), String> {
        self.gives(to)?;
        let ring = self.ring()?;
        let session = random(16);
        let key = ring::errand(&ring.key, &session).ok_or(BROKE)?;
        let (owner, _) = self.keys().ok_or(BROKE)?;
        let address = self.socket_address().ok_or(BROKE)?;
        let url = format!("{address}/files?session={session}&to={to}");
        let line = screen::connect(&url, &owner)
            .map_err(|_| "That computer could not be reached just now. Try again.")?;
        let named = pipe::named(&session)?;
        let system = self.system.clone();
        let mut pipe = Pipe::open(system, Box::new(line), Side::Ask, key, named, ANSWERS, stop)?;
        let said = hello(&*self.system, &mut pipe, stop)?;
        Ok((pipe, said))
    }

    /// One question to another computer. The line stays open for the next.
    pub fn ask_files(&self, to: &str, word: &Value) -> Result<Value, String> {
        let system = &*self.system;
        self.gives(to)?;
        let never = || false;
        let mut line = self.files.line.lock().unwrap_or_else(|e| e.into_inner());
        let fresh = line
            .as_ref()
            .is_none_or(|(who, _, used, _)| who != to || system.now().saturating_sub(*used) > KEPT);
        // What changes something is never said twice.
        let looks = matches!(word["op"].as_str(), Some("list" | "find" | "hello"));
        for again in [false, true] {
            if fresh || again {
                *line = None;
                let (pipe, said) = self.reach(to, &never)?;
                *line = Some((to.to_owned(), pipe, system.now(), said));
            }
            let Some((_, pipe, used, hi)) = line.as_mut() else {
                break;
            };
            if word["op"] == "hello" && (fresh || again) {
                let mut hi = hi.clone();
                hi["near"] = pipe.is_near().into();
                return Ok(hi);
            }
            let said = pipe.say(word).and_then(|()| answer(system, pipe, &never));
            *used = system.now();
            match said {
                Err(why) if why == BROKE => {
                    if !looks || fresh || again {
                        *line = None;
                        return Err(why);
                    }
                }
                said => return said,
            }
        }
        Err(BROKE.into())
    }

    pub fn bring(
        self: &Arc<Self>,
        to: &str,
        path: &str,
        guard: &Arc<Guard>,
        story: &Arc<Story>,
    ) -> Result<(), String> {
        let name = path.rsplit(['/', '\\']).next().unwrap_or_default();
        self.errand(to, Errand::Bring(path.into()), name, guard, story)
    }

    /// A file of this computer, by its full path.
    pub fn send_file(
        self: &Arc<Self>,
        to: &str,
        path: &str,
        guard: &Arc<Guard>,
        story: &Arc<Story>,
    ) -> Result<(), String> {
        let path = PathBuf::from(path.trim().trim_matches('"'));
        let path = std::fs::canonicalize(&path)
            .ok()
            .filter(|path| path.is_file());
        let path = path.ok_or("There is no such file here.")?;
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        // What stays here whatever is shared, stays here now too.
        if inside::never(&name) {
            return Err("Passwords and keys never leave this computer.".into());
        }
        self.errand(to, Errand::Send(path), &name, guard, story)
    }

    fn errand(
        self: &Arc<Self>,
        to: &str,
        what: Errand,
        name: &str,
        guard: &Arc<Guard>,
        story: &Arc<Story>,
    ) -> Result<(), String> {
        let other = self.gives(to)?;
        if self
            .files
            .lock()
            .going
            .iter()
            .filter(|one| one.state == "goes")
            .count()
            >= GIVES_MOST
        {
            return Err("Some files are on their way already. Wait a moment.".into());
        }
        let comes = matches!(what, Errand::Bring(_));
        let (id, stop) = self.files.begin(comes, name, &other.name);
        let (cloud, guard, story) = (self.clone(), guard.clone(), story.clone());
        thread::spawn(move || {
            let done = cloud.run_errand(&other, &what, id, &stop, &guard);
            let with = own(&other.name);
            let state = match &done {
                Ok(name) => {
                    let (how, said) = match comes {
                        true => (
                            "brought",
                            format!(
                                "{} is here, from {with}. It is in Downloads, {}.",
                                own(name),
                                inbox::FOLDER
                            ),
                        ),
                        false => (
                            "sent",
                            format!(
                                "{} is on {with} now, in Downloads, {}.",
                                own(name),
                                inbox::FOLDER
                            ),
                        ),
                    };
                    cloud.files.note(&*cloud.system, how, name, &other.name);
                    story.file(&cloud.in_words(&said), name, &other.name);
                    "done"
                }
                Err(why) if why == STOPPED => "stopped",
                Err(why) => {
                    let said = format!("A file did not come over. {why}");
                    story.add(Who::Note, &cloud.in_words(&said), None);
                    "failed"
                }
            };
            cloud.files.change(id, |one| {
                one.state = state;
                match done {
                    Ok(name) => one.name = name,
                    Err(why) => one.why = cloud.in_words(&why),
                }
            });
        });
        Ok(())
    }

    fn run_errand(
        &self,
        other: &Computer,
        what: &Errand,
        id: u32,
        stop: &AtomicBool,
        guard: &Guard,
    ) -> Result<String, String> {
        let system = &*self.system;
        let stops = guard.stops();
        let over =
            || stop.load(Ordering::Relaxed) || guard.stops() != stops || settings::private(system);
        let told = |name: &str, done: u64, size: u64| {
            self.files.change(id, |one| {
                (one.name, one.done, one.size) = (name.into(), done, size);
            });
        };
        let mut why = String::new();
        for tried in 0..TRIES {
            if tried > 0 {
                // It goes on where it stopped.
                for _ in 0..10 * tried {
                    if over() {
                        return Err(STOPPED.into());
                    }
                    system.sleep(Duration::from_millis(500));
                }
            }
            let mut pipe = match self.reach(&other.id, &over) {
                Ok((pipe, _)) => pipe,
                // It was there a moment ago: the internet may come back.
                Err(said) if tried > 0 && said != STOPPED => {
                    why = said;
                    continue;
                }
                Err(said) => return Err(said),
            };
            self.files.change(id, |one| one.near = pipe.is_near());
            let done = match what {
                Errand::Bring(path) => take(system, &mut pipe, (&other.id, path), &told, &over),
                Errand::Send(path) => put(system, &mut pipe, (&self.me(), path), &told, &over),
            };
            pipe.close();
            match done {
                Err(said) if said == BROKE => why = said,
                done => return done,
            }
        }
        Err(why)
    }

    // ---- The giving side ----

    /// Answer the devices that the last look at the cloud brought.
    pub fn give_if_asked(
        self: &Arc<Self>,
        story: &Arc<Story>,
        guard: &Arc<Guard>,
        over: &Arc<AtomicBool>,
    ) {
        let asked = std::mem::take(&mut self.lock().host.files);
        for one in asked {
            {
                let mut state = self.files.lock();
                if state.looks.len() >= GIVES_MOST || !state.answered.insert(one.session.clone()) {
                    continue;
                }
                state.last += 1;
                let id = state.last;
                state.looks.push((id, one.name.clone(), Duration::ZERO));
                drop(state);
                let (cloud, story) = (self.clone(), story.clone());
                let (guard, over) = (guard.clone(), over.clone());
                thread::spawn(move || {
                    let _looks = Looks(&cloud.files, id, one.session.clone());
                    // Nothing was given, and the other side hears that itself.
                    let _ = cloud.one_errand(&one, id, &guard, &story, &over);
                });
            }
        }
    }

    fn one_errand(
        &self,
        asked: &Asked,
        id: u32,
        guard: &Guard,
        story: &Story,
        over: &AtomicBool,
    ) -> Result<(), String> {
        let system = &*self.system;
        if !allowed(system) {
            return Err(BROKE.into());
        }
        let ring = self.ring()?;
        let key = match asked.phone {
            true => ring.phone(&asked.key),
            false => Some(ring.key.as_str()),
        };
        let key = key.and_then(|key| ring::errand(key, &asked.session));
        let key = key.ok_or(BROKE)?;
        let (owner, _) = self.keys().ok_or(BROKE)?;
        let address = self.socket_address().ok_or(BROKE)?;
        let url = format!("{address}/files?session={}", asked.session);
        let line = screen::connect(&url, &owner)?;
        let (named, never) = (pipe::named(&asked.session)?, || false);
        let whole = self.system.clone();
        let mut pipe = Pipe::open(
            whole,
            Box::new(line),
            Side::Give,
            key,
            named,
            ANSWERS,
            &never,
        )?;
        let stops = guard.stops();
        Giver {
            system,
            finder: self.files.finder.get().map(|finder| &**finder),
            over: &|| {
                if guard.stops() != stops || self.stopped_here(id) {
                    Some("Stopped on that computer.")
                } else if over.load(Ordering::Relaxed) {
                    Some("Mikuda closes there.")
                } else if !allowed(system) {
                    Some("It was switched off there.")
                } else {
                    None
                }
            },
            did: &|did| self.did(asked, id, story, did),
        }
        .serve(&mut pipe);
        Ok(())
    }

    /// What another device did here: in the bar, the chat and the history.
    fn did(&self, asked: &Asked, id: u32, story: &Story, did: Did) {
        let system = &*self.system;
        let (now, who) = (system.now(), own(&asked.name));
        let mut state = self.files.lock();
        if let Some(one) = state.looks.iter_mut().find(|one| one.0 == id) {
            one.2 = now;
        }
        let first = matches!(did, Did::Looks)
            && state
                .told
                .iter()
                .all(|(name, at)| *name != asked.name || now.saturating_sub(*at) > TOLD);
        if first {
            state.told.retain(|(name, _)| *name != asked.name);
            state.told.push((asked.name.clone(), now));
        }
        drop(state);
        let say = |words: String| story.add(Who::Note, &self.in_words(&words), None);
        let note = |what: &str, name: &str| {
            self.files.note(system, what, name, &asked.name);
        };
        match did {
            Did::Looks if first => say(format!("{who} looks at files on this computer.")),
            Did::Looks => {}
            Did::Gives { name, done, size } => self.passes(id, asked, false, name, done, size),
            Did::Gets { name, done, size } => self.passes(id, asked, true, name, done, size),
            Did::Gave(name) => {
                self.ends(id, "done");
                note("gave", name);
                say(format!("{who} took a copy of {}.", own(name)));
            }
            Did::Got(name) => {
                self.ends(id, "done");
                note("got", name);
                say(format!(
                    "{} came from {who}. It is in Downloads, {}.",
                    own(name),
                    inbox::FOLDER
                ));
            }
            Did::Broke => self.ends(id, "stopped"),
            Did::Moved(name) => {
                note("moved", name);
                say(format!("{who} moved {}.", own(name)));
            }
            Did::Renamed(name, new) => {
                note("renamed", &format!("{name} → {new}"));
                say(format!("{who} renamed {} to {}.", own(name), own(new)));
            }
            Did::Binned(name) => {
                note("binned", name);
                say(format!("{who} put {} into the bin.", own(name)));
            }
            Did::Opened(name) => {
                note("opened", name);
                say(format!("{who} opened {}.", own(name)));
            }
        }
    }

    /// A file of an errand from another device: seen here too. Its number is
    /// the errand's.
    fn passes(&self, id: u32, asked: &Asked, comes: bool, name: &str, done: u64, size: u64) {
        let mut state = self.files.lock();
        let found = state
            .going
            .iter_mut()
            .find(|one| one.id == id && one.state == "goes");
        if let Some(one) = found {
            (one.done, one.size) = (done, size);
            return;
        }
        state.going.retain(|one| one.id != id);
        state.going.push_back(Going {
            id,
            comes,
            name: name.into(),
            with: asked.name.clone(),
            done,
            size,
            state: "goes",
            why: String::new(),
            near: false,
            stop: Arc::default(),
        });
    }

    fn ends(&self, id: u32, state: &'static str) {
        self.files.change(id, |one| one.state = state);
    }

    fn stopped_here(&self, id: u32) -> bool {
        let state = self.files.lock();
        state
            .going
            .iter()
            .any(|one| one.id == id && one.stop.load(Ordering::Relaxed))
    }

    /// In the language the user chose.
    fn in_words(&self, said: &str) -> String {
        tongue::finish(said, tongue::chosen(&*self.system))
    }

    // ---- For the page ----

    pub(super) fn files_view(&self, state: &super::State) -> Value {
        let system = &*self.system;
        let me = if state.me.is_empty() {
            super::bridge::FIRST
        } else {
            &state.me
        };
        let computers: Vec<Value> = state
            .computers
            .iter()
            .filter(|one| one.id != me)
            .map(|one| {
                json!({"id": one.id, "name": one.name, "kind": one.kind, "on": one.on,
                       "files": one.files, "seen": one.seen, "steered": one.steered})
            })
            .collect();
        let going: Vec<Value> = self
            .files
            .lock()
            .going
            .iter()
            .rev()
            .map(|one| {
                json!({"id": one.id, "comes": one.comes, "name": one.name, "with": one.with,
                       "done": one.done, "size": one.size, "state": one.state, "why": one.why,
                       "near": one.near})
            })
            .collect();
        json!({
            "share": settings::get(system, SHARE).unwrap_or_default(),
            "folders": inside::folders(system), "full": settings::on(system, FULL) == Some(true),
            "computers": computers, "going": going, "places": places(system),
        })
    }

    pub fn files_history(&self) -> Value {
        let mut all = Store::new(&*self.system, HISTORY).read();
        all.reverse();
        Value::Array(all)
    }

    /// Share nothing, chosen folders, or all.
    pub fn share(&self, what: &str) -> Result<(), String> {
        let system = &*self.system;
        match what {
            "off" => settings::set(system, &[(SHARE, None), (FULL, None)]),
            "folders" | "all" => settings::set(system, &[(SHARE, Some(what.into()))]),
            _ => Err("Not here.".into()),
        }
    }

    pub fn share_folder(&self, path: &str, on: bool) -> Result<(), String> {
        let system = &*self.system;
        let mut all = inside::folders(system);
        let folder = match on {
            true => inside::folder(system, path)?,
            false => path.to_owned(),
        };
        all.retain(|one| *one != folder);
        if on {
            all.push(folder);
        }
        if all.len() > 20 {
            return Err("20 folders are the most.".into());
        }
        let text = (!all.is_empty()).then(|| json!(all).to_string());
        settings::set(system, &[(FOLDERS, text)])
    }

    // ---- By voice ----

    /// Files of this computer with such a name, to send one.
    pub fn own_files(&self, query: &crate::finder::Query) -> Vec<PathBuf> {
        let Some(Searched::Found(found)) = self.files.finder.get().map(|one| one.search(query))
        else {
            return Vec::new();
        };
        let files = found
            .into_iter()
            .filter(|one| !one.folder)
            .map(|one| one.path);
        files
            .filter(|path| !inside::never(&path.file_name().unwrap_or_default().to_string_lossy()))
            .collect()
    }
}

/// The user's usual folders, for one click.
fn places(system: &dyn System) -> Vec<Value> {
    use crate::system::Place;
    let Some(files) = system.files() else {
        return Vec::new();
    };
    [
        Place::Documents,
        Place::Desktop,
        Place::Downloads,
        Place::Pictures,
    ]
    .into_iter()
    .filter_map(|place| {
        let path = files.place(place).ok()?;
        Some(json!({"name": format!("{place:?}"), "path": path.to_string_lossy()}))
    })
    .collect()
}

#[cfg(test)]
mod tests;
