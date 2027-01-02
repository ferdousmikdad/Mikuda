//! This computer and the cloud, side by side: what is shared goes over and
//! comes back, and each job has one host at a time (`safety.md` 12z, 5).

use std::{
    collections::{BTreeMap, HashSet},
    sync::Arc,
    time::Duration,
};

use serde_json::{Value, json};

use super::{CHATS, Cloud, PC_CONTROL, PHONE_JOBS, bridge, files, mark, random, screen};
use crate::{
    apps::outbox,
    guard::{Guard, State as Now},
    life::{Life, Store},
    memory, settings,
    system::System,
    window::story::{Story, Who},
};

/// A request with this before a job's id comes from the cloud.
pub const MARK: &str = "\u{1}cloud ";
const FILE: &str = "cloud.json";
/// Between two looks.
pub const LOOKS: Duration = Duration::from_secs(5);
const BEAT: Duration = Duration::from_secs(60);
/// A job this computer took is said to go on, well before its time is over.
const KEEPS: Duration = Duration::from_secs(30);
/// Taken, and the work never began: given back.
const NOT_BEGUN: Duration = Duration::from_secs(90);
/// Nobody was at the computer for so long.
const RESTED: Duration = Duration::from_secs(60);
/// The longest text of one shared thing.
const LONG: usize = 50_000;
/// A yes on the phone older than this is asked again, in milliseconds.
const YES_LIVES: u64 = 86_400_000;
/// A job for this computer that waited longer needs a click, in milliseconds.
const BY_ITSELF: u64 = 86_400_000;
const NOT_OURS: &str = "That job is no longer yours.";

/// A job this computer took.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Job {
    pub id: String,
    pub kind: String,
    pub what: String,
    /// The helper it is for, or empty.
    pub helper: String,
    /// Who asked: "your phone", or the name of another computer.
    pub from: String,
    /// What was done of it before.
    pub data: Value,
    /// The user clicked "Do it now" here.
    pub clicked: bool,
    lease: String,
    begun: bool,
}

/// A job that needs this computer and waits for the user.
#[derive(Clone, Debug, PartialEq)]
pub struct Waiting {
    pub id: String,
    pub what: String,
    pub from: String,
    /// Waits for so short a time that it may begin by itself.
    fresh: bool,
}

/// Who asked for it. A cloud from before the bridge knows only phones.
fn asker(job: &Value) -> String {
    match job["by"].as_str() {
        Some(name) if job["by_kind"].as_str().is_some_and(|kind| kind != "phone") => name.into(),
        _ => "your phone".into(),
    }
}

pub enum How {
    Done(String, Vec<(String, String)>),
    Failed(String),
    /// Not for this computer now: another may do it.
    Back,
    /// The user stopped it.
    Stopped,
}

#[derive(Default)]
pub struct Host {
    rev: u64,
    /// What the cloud has from here: "task 12" and the mark of its words.
    known: BTreeMap<String, String>,
    /// Jobs from the phone that need this computer.
    phone: Vec<Value>,
    job: Option<Job>,
    taken: Duration,
    kept: Duration,
    /// Done here, so they are not told again.
    ours: HashSet<String>,
    beat: Option<(Duration, Vec<&'static str>, [bool; 4])>,
    /// A phone asks to see this screen.
    pub(super) view: Option<screen::Asked>,
    /// Devices that want files of this one.
    pub(super) files: Vec<files::Asked>,
    /// The cloud heard that this computer is off.
    off: bool,
    /// The last line of the chat that was looked at, and this start's name.
    line: u64,
    start: String,
}

impl Host {
    pub fn new(system: &dyn System) -> Self {
        let mut host = Self::default();
        for one in Store::new(system, FILE).read() {
            if let Some(rev) = one["rev"].as_u64() {
                host.rev = rev;
            } else if let Some((key, mark)) = one["k"].as_str().zip(one["m"].as_str()) {
                host.known.insert(key.into(), mark.into());
            } else if one["job"].is_object() {
                host.phone.push(one["job"].clone());
            }
        }
        host
    }

    /// At work on a job from the cloud now.
    pub(super) fn works(&self) -> bool {
        self.job.as_ref().is_some_and(|job| job.begun)
    }

    fn save(&self, system: &dyn System) {
        let mut all = vec![json!({"rev": self.rev})];
        all.extend(self.known.iter().map(|(k, m)| json!({"k": k, "m": m})));
        all.extend(self.phone.iter().map(|job| json!({ "job": job })));
        let _ = Store::new(system, FILE).write(all);
    }

    pub fn forget(system: &dyn System) {
        if let Some(folder) = system.data_folder() {
            let _ = std::fs::remove_file(folder.join(FILE));
        }
    }
}

fn cut(text: &str) -> String {
    let mut end = text.len().min(LONG);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].into()
}

/// How one that waits is shown on the phone: whole. Its mark is of all of
/// it, so a yes is only for exactly these words.
fn shown(item: &outbox::Item) -> Value {
    let text = |name: &str| item.data[name].as_str().unwrap_or_default();
    // A file cannot be shown whole there, and WhatsApp needs this computer.
    let here = item.app == "whatsapp" || !text("file").is_empty();
    let all = json!([item.id, item.app, item.to, item.words, item.data]);
    json!({
        "id": item.id, "state": item.state.word(), "app": item.app, "to": item.to,
        "words": item.words, "subject": text("subject"), "file": text("file_name"),
        "why": item.why, "here": here, "mark": mark(&all.to_string()),
    })
}

/// What this computer shares, as it is now.
fn mine(life: &Life, now: u64) -> BTreeMap<String, Value> {
    let mut all = BTreeMap::new();
    for task in life.tasks.all() {
        all.insert(format!("task {}", task.id), task.short());
    }
    for one in life.team.helpers() {
        let words = cut(&life.team.in_words(&one));
        let data = json!({"id": one.id, "name": one.name, "job": one.job, "words": words, "face": one.face});
        all.insert(format!("helper {}", one.id), data);
    }
    for one in life.projects.all() {
        let data = json!({"id": one.id, "name": one.name, "text": cut(&one.whole()),
                          "open": one.next().is_some()});
        all.insert(format!("result {}", one.id), data);
    }
    for item in life.apps.outbox.all() {
        if item.state != outbox::State::Going && item.words.len() < LONG {
            all.insert(format!("wait {}", item.id), shown(&item));
        }
    }
    for (due, message) in life.timers.waiting() {
        if due > now {
            let what = message
                .trim_start_matches("Reminder: ")
                .trim_end_matches('.');
            let id = &mark(&format!("{due} {what}"))[..12];
            all.insert(format!("note r{id}"), json!({"due": due, "what": what}));
        }
    }
    all.retain(|_, data| !memory::tells_secret(&data.to_string()));
    all
}

impl Cloud {
    /// One look: told and asked what is new, and a job taken when this
    /// computer is free. `can` is what it could do now.
    pub fn tick(
        &self,
        life: &Life,
        story: &Story,
        guard: &Guard,
        can: &[&'static str],
        ask: &dyn Fn(String),
    ) {
        let system = &*self.system;
        self.say_removed(story, guard);
        let due = self.lock().turn_due.take();
        if let Some(lock) = due.filter(|_| self.is_on() && !settings::private(system))
            && self.ring_without(&lock).is_err()
        {
            self.lock().turn_due = Some(lock);
        }
        let last = story.since(self.lock().host.line);
        if !self.is_on() || settings::private(system) {
            // What is said in private mode is never shared, also not later.
            let mut state = self.lock();
            if let Some(line) = last.last() {
                state.host.line = line.number;
            }
            let tell = self.is_on() && !state.host.off;
            state.host.off = true;
            state.host.beat = None;
            drop(state);
            if tell {
                self.bye();
            }
            return;
        }
        let done = self.exchange(life, story, guard, can, &last, ask);
        self.say_removed(story, guard);
        let mut state = self.lock();
        state.host.off = false;
        if !state.doing {
            state.problem = done.err().unwrap_or_default();
        }
    }

    fn exchange(
        &self,
        life: &Life,
        story: &Story,
        guard: &Guard,
        can: &[&'static str],
        last: &[crate::window::story::Line],
        ask: &dyn Fn(String),
    ) -> Result<(), String> {
        let system = &*self.system;
        let now = system.now();
        let shows = screen::allowed(system);
        let gives = files::allowed(system);
        let seen = screen::allowed_to_computers(system);
        let steered = seen && settings::on(system, PC_CONTROL) == Some(true);
        let open = [shows, gives, seen, steered];
        let due = self
            .lock()
            .host
            .beat
            .as_ref()
            .is_none_or(|(at, before, shown)| {
                now.saturating_sub(*at) >= BEAT || before != can || *shown != open
            });
        if due {
            let said = json!({"can": can, "screen": shows, "files": gives, "seen": seen,
                              "steered": steered, "kind": bridge::kind(system)});
            let heard = self.call("beat", Some(said))?;
            let mut state = self.lock();
            state.hears(&heard);
            state.host.beat = Some((now, can.to_vec(), open));
        }
        self.keep_job(guard, now);
        self.pull(life, story, guard)?;
        self.push(life, last)?;
        if guard.state() != Now::Ready || self.lock().host.job.is_some() {
            return Ok(());
        }
        let by_itself = settings::on(system, PHONE_JOBS) == Some(true) && guard.rested(RESTED);
        let mut phone = self.phone_jobs().into_iter();
        let phone = phone.find(|one| one.fresh).map(|one| one.id);
        let taken = match phone.filter(|_| by_itself) {
            Some(id) => self.claim(json!({ "id": id }), false)?,
            None if can.is_empty() => None,
            None => self.claim(json!({ "can": can }), false)?,
        };
        if let Some(id) = taken {
            ask(format!("{MARK}{id}"));
        }
        Ok(())
    }

    /// The job here goes on, or it was stopped somewhere else.
    fn keep_job(&self, guard: &Guard, now: Duration) {
        let state = self.lock();
        let Some(job) = state.host.job.clone() else {
            return;
        };
        let (taken, kept) = (state.host.taken, state.host.kept);
        drop(state);
        if !job.begun && now.saturating_sub(taken) > NOT_BEGUN {
            self.ended(&job, How::Back);
        } else if now.saturating_sub(kept) >= KEEPS {
            let said = self.call("jobs/save", Some(json!({"id": job.id, "lease": job.lease})));
            let mut state = self.lock();
            state.host.kept = now;
            if said.is_err_and(|why| why == NOT_OURS) {
                state.host.job = None;
                drop(state);
                if job.begun {
                    guard.stop();
                }
            }
        }
    }

    fn pull(&self, life: &Life, story: &Story, guard: &Guard) -> Result<(), String> {
        loop {
            let since = self.lock().host.rev;
            let got = self.call(&format!("sync?since={since}"), None)?;
            let number = |name: &str| got[name].as_u64().unwrap_or(0);
            if number("top") < since || (since > 0 && number("first") > since) {
                // A new cloud, or away for too long: all of it again.
                let mut state = self.lock();
                state.host.rev = 0;
                state.host.known.clear();
                state.host.phone.clear();
                continue;
            }
            let items = got["items"].as_array().cloned().unwrap_or_default();
            let mut state = self.lock();
            state.host.rev = number("rev").max(since);
            state.host.view = screen::Asked::read(&got["view"])
                .or_else(|| screen::Asked::computer(&got["looks"]));
            state.host.files = files::Asked::all(&got["files"]);
            // Written before anything is done with it.
            if !items.is_empty() {
                state.host.save(&*self.system);
            }
            drop(state);
            for item in &items {
                self.came(life, story, guard, item, since == 0);
            }
            if !items.is_empty() {
                self.lock().host.save(&*self.system);
            }
            if got["more"] != true || items.is_empty() {
                return Ok(());
            }
        }
    }

    /// One thing that is new there.
    fn came(&self, life: &Life, story: &Story, guard: &Guard, item: &Value, first: bool) {
        let (kind, id) = (item["kind"].as_str(), item["id"].as_str());
        let (Some(kind), Some(id)) = (kind, id) else {
            return;
        };
        let (key, data, gone) = (format!("{kind} {id}"), &item["data"], item["gone"] == true);
        let its = mark(&data.to_string());
        if kind != "job" && !gone && self.lock().host.known.get(&key) == Some(&its) {
            return; // Our own words, back again.
        }
        match kind {
            "task" => {
                let done = if gone {
                    life.tasks.drop_one(id)
                } else {
                    life.tasks.put(id, data)
                };
                let mut state = self.lock();
                if gone {
                    state.host.known.remove(&key);
                } else if done.is_ok() {
                    state.host.known.insert(key, its);
                }
            }
            "wait" if !gone => self.decided(life, story, id, data),
            "job" => {
                let me = self.me();
                let mut state = self.lock();
                state.host.phone.retain(|one| one["id"] != id);
                // One for another computer is none of this one's.
                let to = data["for"].as_str().unwrap_or_default();
                let for_this = to.is_empty() || to == me;
                if !gone && for_this && data["kind"] == "pc" && data["state"] == "open" {
                    let from = asker(data);
                    state.host.phone.push(
                        json!({"id": id, "what": data["what"], "from": from, "at": data["at"]}),
                    );
                }
                let ours = state.host.ours.contains(id);
                // Stopped on the phone: it ends here at once.
                let stopped = !gone && data["state"] == "stopped";
                let here = state.host.job.take_if(|job| stopped && job.id == id);
                drop(state);
                if here.is_some_and(|job| job.begun) {
                    guard.stop();
                }
                if !gone
                    && !first
                    && !ours
                    && let Some(said) = self.told(data, &me)
                {
                    story.add(Who::Note, &said, None);
                }
            }
            _ => {}
        }
    }

    /// What this computer says of a job that ended somewhere else: what the
    /// cloud did, and what was asked for here. The rest another one tells.
    fn told(&self, job: &Value, me: &str) -> Option<String> {
        let text = |name: &str| job[name].as_str().unwrap_or_default();
        let (did, asked_here) = (text("did"), text("from") == me);
        let by_cloud = did.is_empty() || did == "cloud";
        let place = match did {
            _ if by_cloud && text("for").is_empty() => "in your cloud".to_owned(),
            _ if !text("for_name").is_empty() => format!("on {}", text("for_name")),
            _ => {
                let state = self.lock();
                let one = state.computers.iter().find(|one| one.id == did);
                format!("on {}", one.map_or("another computer", |one| &one.name))
            }
        };
        match text("state") {
            "done" if asked_here || by_cloud => Some(format!(
                "Done {place}: {}\n{}",
                text("what"),
                text("result")
            )),
            "failed" | "stopped" if asked_here => {
                let why = match text("why") {
                    "" => "It was stopped.",
                    why => why,
                };
                Some(format!("Not done {place}: {}\n{why}", text("what")))
            }
            _ => None,
        }
    }

    /// The user's yes or no on the phone, for exactly the words that wait
    /// here now. What was sent is not sent again: `outbox` sees to it.
    fn decided(&self, life: &Life, story: &Story, id: &str, data: &Value) {
        let all = life.apps.outbox.all();
        let Some(item) = all.into_iter().find(|one| one.id == id) else {
            return;
        };
        let here = shown(&item);
        let key = format!("wait {id}");
        // In every case the cloud gets how it is now.
        self.lock().host.known.remove(&key);
        if here["state"] != "waits" || here["mark"] != data["mark"] {
            return;
        }
        if data["state"] == "no" {
            let _ = life.apps.outbox.drop_one(id);
            // So that it is taken away there too.
            self.lock().host.known.insert(key, String::new());
            return;
        }
        let at = data["decided"].as_u64().unwrap_or(0);
        let old = self.system.calendar() * 1000 > at + YES_LIVES;
        if data["state"] != "yes" || here["here"] == true || old {
            return;
        }
        let who = item
            .to
            .split(['<', '+'])
            .next()
            .unwrap_or_default()
            .trim()
            .to_owned();
        let said = match life.apps.send(id) {
            Ok(item) => {
                life.sent(&item);
                format!("Sent to {who}. You said yes on your phone.")
            }
            Err(why) => format!("Not sent to {who}: {why}"),
        };
        story.add(Who::Note, &said, None);
    }

    fn push(&self, life: &Life, last: &[crate::window::story::Line]) -> Result<(), String> {
        let system = &*self.system;
        let all = mine(life, system.calendar());
        let mut state = self.lock();
        let host = &mut state.host;
        if host.start.is_empty() {
            host.start = random(4);
        }
        let mut items = Vec::new();
        let mut then = Vec::new();
        for (key, data) in &all {
            let its = mark(&data.to_string());
            if host.known.get(key) != Some(&its) {
                let (kind, id) = key.split_once(' ').unwrap_or_default();
                items.push(json!({"kind": kind, "id": id, "data": data}));
                then.push((key.clone(), Some(its)));
            }
        }
        for key in host.known.keys().filter(|key| !all.contains_key(*key)) {
            let (kind, id) = key.split_once(' ').unwrap_or_default();
            items.push(json!({"kind": kind, "id": id, "gone": true}));
            then.push((key.clone(), None));
        }
        let line = last.last().map(|line| line.number);
        if settings::on(system, CHATS) != Some(false) {
            for line in last {
                let who = match line.who {
                    Who::You => "you",
                    Who::Mikuda | Who::Card => "mikuda",
                    _ => continue,
                };
                if line.text.starts_with('\u{1}') || memory::private(&line.text) {
                    continue;
                }
                let id = format!("{}-{}", host.start, line.number);
                let data = json!({"who": who, "by": line.by, "chat": line.chat,
                                  "text": cut(&line.text), "at": system.calendar()});
                items.push(json!({"kind": "chat", "id": id, "data": data}));
            }
        }
        drop(state);
        for some in items.chunks(40) {
            self.call("sync", Some(json!({ "items": some })))?;
        }
        let mut state = self.lock();
        for (key, its) in then {
            match its {
                Some(its) => state.host.known.insert(key, its),
                None => state.host.known.remove(&key),
            };
        }
        if let Some(line) = line {
            state.host.line = line;
        }
        if !items.is_empty() {
            state.host.save(system);
        }
        Ok(())
    }

    // ---- Jobs ----

    fn claim(&self, which: Value, clicked: bool) -> Result<Option<String>, String> {
        let got = self.call("jobs/claim", Some(which))?;
        let text = |name: &str| got["job"][name].as_str().unwrap_or_default().to_owned();
        let job = Job {
            id: text("id"),
            kind: text("kind"),
            what: text("what"),
            helper: text("helper"),
            from: asker(&got["job"]),
            lease: text("lease"),
            data: got["job"]["data"].clone(),
            clicked,
            begun: false,
        };
        if job.id.is_empty() || job.lease.is_empty() {
            return Ok(None);
        }
        let (id, now) = (job.id.clone(), self.system.now());
        let mut state = self.lock();
        state.host.phone.retain(|one| one["id"] != id.as_str());
        (state.host.job, state.host.taken, state.host.kept) = (Some(job), now, now);
        Ok(Some(id))
    }

    /// A real click on "Do it now" here. Gives the request for the worker.
    pub fn phone_go(&self, id: &str) -> Result<String, String> {
        if self.lock().host.job.is_some() {
            return Err("I am busy. Stop me first, or wait.".into());
        }
        match self.claim(json!({ "id": id }), true)? {
            Some(id) => Ok(format!("{MARK}{id}")),
            None => Err("That is gone.".into()),
        }
    }

    pub fn phone_no(&self, id: &str) -> Result<(), String> {
        self.call("stop", Some(json!({ "id": id })))?;
        self.lock().host.phone.retain(|one| one["id"] != id);
        Ok(())
    }

    /// What the phone or another computer asked for that needs this one.
    pub fn phone_jobs(&self) -> Vec<Waiting> {
        let text = |one: &Value, name: &str| one[name].as_str().unwrap_or_default().to_owned();
        let now = self.system.calendar() * 1000;
        let state = self.lock();
        let all = state.host.phone.iter();
        all.map(|one| Waiting {
            id: text(one, "id"),
            what: text(one, "what"),
            from: Some(text(one, "from"))
                .filter(|from| !from.is_empty())
                .unwrap_or_else(|| "your phone".into()),
            fresh: one["at"].as_u64().is_none_or(|at| now < at + BY_ITSELF),
        })
        .collect()
    }

    /// The worker begins with it.
    pub fn begins(&self, id: &str) -> Option<Job> {
        let mut state = self.lock();
        let job = state.host.job.as_mut().filter(|job| job.id == id)?;
        job.begun = true;
        Some(job.clone())
    }

    /// What is done so far, so another host goes on from here.
    pub fn step(&self, job: &Job, step: u32, data: &Value) {
        let said = json!({"id": job.id, "lease": job.lease, "step": step, "data": data});
        let _ = self.call("jobs/save", Some(said));
    }

    pub fn ended(&self, job: &Job, how: How) {
        let mut said = json!({"id": job.id, "lease": job.lease});
        match how {
            How::Done(result, sources) => {
                let sources: Vec<Value> = sources
                    .iter()
                    .map(|(url, title)| json!({"url": url, "title": title}))
                    .collect();
                said["state"] = "done".into();
                said["result"] = cut(&result).into();
                said["sources"] = sources.into();
            }
            How::Failed(why) => {
                said["state"] = "failed".into();
                said["why"] = why.into();
            }
            How::Back => said["state"] = "open".into(),
            How::Stopped => {}
        }
        let mut state = self.lock();
        state.host.ours.insert(job.id.clone());
        state.host.job = None;
        drop(state);
        if said["state"].is_null() {
            let _ = self.call("stop", Some(json!({"id": job.id})));
            return;
        }
        // An answer that is ready is worth a second try.
        for _ in 0..3 {
            match self.call("jobs/save", Some(said.clone())) {
                Err(why) if why != NOT_OURS => self.system.sleep(Duration::from_secs(2)),
                _ => break,
            }
        }
    }

    /// This computer closes: the cloud goes on at once.
    pub fn bye(&self) {
        if !self.is_on() {
            return;
        }
        let job = self.lock().host.job.take();
        if let Some(job) = job {
            let said = json!({"id": job.id, "lease": job.lease, "state": "open"});
            let _ = self.call("jobs/save", Some(said));
        }
        let _ = self.call("beat", Some(json!({"off": true})));
    }
}

/// Looks every few seconds until Mikuda closes.
pub fn follow(
    cloud: &Arc<Cloud>,
    life: &Life,
    story: &Arc<Story>,
    guard: &Arc<Guard>,
    can: &dyn Fn() -> Vec<&'static str>,
    ask: &dyn Fn(String),
    over: &Arc<std::sync::atomic::AtomicBool>,
) {
    use std::sync::atomic::Ordering;
    let mut looked = None::<Duration>;
    while !over.load(Ordering::Relaxed) {
        let now = cloud.system.now();
        if looked.is_none_or(|at| now.saturating_sub(at) >= LOOKS) {
            looked = Some(now);
            cloud.tick(life, story, guard, &can(), ask);
            cloud.show_if_asked(story, guard, over);
            cloud.give_if_asked(story, guard, over);
        }
        cloud.system.sleep(Duration::from_millis(250));
    }
}
