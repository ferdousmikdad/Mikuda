//! The user's cloud and phone, from the look of the computer to the answer.
//! The cloud here is a small pretend one. The real program is tested in
//! `cloud/test.mjs`, and together with this side by
//! `with_the_real_program`, which is started by `cloud/together.mjs`.

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use super::super::tests::{Office, only_says as says};
use crate::{
    apps::{
        Apps,
        sign::Keys,
        wire::{
            Ask, Reply, Wire,
            pretend::{Pretended, json as answers},
        },
    },
    cloud::{Cloud, host::MARK},
    instant::timers::Timers,
    life::Life,
    settings,
};

/// The part of the cloud this side needs, in memory.
#[derive(Default)]
struct There {
    rev: u64,
    items: Vec<(u64, String, String, Value)>,
    beats: Vec<Value>,
    asked: Vec<String>,
}

impl There {
    fn put(&mut self, kind: &str, id: &str, data: Value) {
        self.rev += 1;
        self.items.retain(|one| one.1 != kind || one.2 != id);
        self.items.push((self.rev, kind.into(), id.into(), data));
    }

    fn one(&self, kind: &str, id: &str) -> Option<Value> {
        let mut all = self.items.iter();
        let one = all.find(|one| one.1 == kind && one.2 == id)?;
        (!one.3.is_null()).then(|| one.3.clone())
    }

    fn all(&self, kind: &str) -> Vec<Value> {
        let all = self
            .items
            .iter()
            .filter(|one| one.1 == kind && !one.3.is_null());
        all.map(|one| one.3.clone()).collect()
    }

    fn job(&mut self, id: &str, kind: &str, what: &str, data: Value) {
        let job = json!({"id": id, "kind": kind, "what": what, "state": "open", "lease": "",
                         "data": data, "step": 0});
        self.put("job", id, job);
    }

    fn answer(&mut self, ask: &Ask) -> Reply {
        let path = ask
            .url
            .trim_start_matches("https://home.example/")
            .to_owned();
        self.asked.push(path.clone());
        assert_eq!(ask.header("Authorization"), Some("Bearer owner-key"));
        let body: Value = serde_json::from_slice(&ask.body).unwrap_or_default();
        if let Some(since) = path.strip_prefix("sync?since=") {
            let since: u64 = since.parse().unwrap();
            let items: Vec<Value> = self
                .items
                .iter()
                .filter(|one| one.0 > since)
                .map(|(_, kind, id, data)| json!({"kind": kind, "id": id, "data": data, "gone": data.is_null()}))
                .collect();
            return answers(
                200,
                json!({"items": items, "rev": self.rev, "top": self.rev, "first": 0}),
            );
        }
        match path.as_str() {
            "sync" => {
                for item in body["items"].as_array().unwrap() {
                    let text = |name: &str| item[name].as_str().unwrap().to_owned();
                    self.put(&text("kind"), &text("id"), item["data"].clone());
                }
            }
            "beat" => self.beats.push(body),
            "jobs/claim" => {
                let fits = |job: &Value| {
                    let can = body["can"]
                        .as_array()
                        .is_some_and(|can| can.contains(&job["kind"]));
                    job["state"] == "open" && (body["id"] == job["id"] || can)
                };
                let Some(mut job) = self.all("job").into_iter().find(fits) else {
                    return answers(200, json!({ "job": null }));
                };
                (job["state"], job["lease"]) = ("going".into(), "lease-1".into());
                let id = job["id"].as_str().unwrap().to_owned();
                self.put("job", &id, job.clone());
                return answers(200, json!({ "job": job }));
            }
            "jobs/save" => {
                let id = body["id"].as_str().unwrap();
                let mut job = self.one("job", id).unwrap();
                if job["state"] != "going" || job["lease"] != body["lease"] {
                    return answers(409, json!({"why": "That job is no longer yours."}));
                }
                for name in ["state", "result", "why", "data", "step", "sources"] {
                    if !body[name].is_null() {
                        job[name] = body[name].clone();
                    }
                }
                self.put("job", id, job);
            }
            "stop" => {
                let id = body["id"].as_str().unwrap();
                let mut job = self.one("job", id).unwrap();
                job["state"] = "stopped".into();
                self.put("job", id, job);
            }
            other => panic!("{other}"),
        }
        answers(200, json!({}))
    }
}

struct Rig {
    office: Office,
    there: Arc<Mutex<There>>,
    mails: Arc<Pretended>,
}

const CAN: [&str; 4] = ["write", "plan", "marketing", "ask"];

/// Gmail connected and allowed to send, and a cloud that is on.
fn rig(answers_: &[&str], wire: impl FnOnce(Arc<Mutex<There>>) -> (Arc<dyn Wire>, String)) -> Rig {
    let mut plays = Vec::new();
    if !answers_.is_empty() {
        plays.push(says("Red, blue."));
        plays.extend(answers_.iter().map(|one| says(one)));
    }
    let mut office = Office::new(plays);
    let desk = office.desk.clone();
    let keys = Keys {
        access: "good".into(),
        ..Keys::default()
    };
    keys.keep(&*desk, "gmail").unwrap();
    let there = Arc::new(Mutex::new(There::default()));
    let (wire, address) = wire(there.clone());
    let on = |text: &str| Some(text.to_owned());
    let all = [
        ("apps", on("gmail")),
        ("apps_change", on("gmail")),
        ("cloud", on(&address)),
    ];
    settings::set(&*desk, &all).unwrap();
    desk.world().secrets.push((
        "own-cloud".into(),
        r#"{"owner": "owner-key", "token": "t"}"#.into(),
    ));
    let mails = Arc::new(Pretended::new(|_| {
        answers(200, json!({"id": "m1", "threadId": "t1"}))
    }));
    let apps = Arc::new(Apps::with(desk.clone(), mails.clone()));
    let timers = Arc::new(Timers::new(desk.clone()));
    let cloud = Arc::new(Cloud::with(desk.clone(), wire));
    office.worker.life = Arc::new(Life::with(&*desk, timers, apps, cloud));
    Rig {
        office,
        there,
        mails,
    }
}

fn pretend(answers: &[&str]) -> Rig {
    rig(answers, |there| {
        let wire = Pretended::new(move |ask| there.lock().unwrap().answer(ask));
        (Arc::new(wire), "https://home.example".into())
    })
}

impl Rig {
    fn life(&self) -> &Life {
        &self.office.worker.life
    }

    /// One look, and the work it gave.
    fn look(&self, can: &[&'static str]) -> Vec<String> {
        let work = Mutex::new(Vec::new());
        let life = self.life();
        let guard = &self.office.worker.guard;
        let ask = |one: String| work.lock().unwrap().push(one);
        life.cloud.tick(life, &self.office.story, guard, can, &ask);
        work.into_inner().unwrap()
    }

    fn there(&self) -> std::sync::MutexGuard<'_, There> {
        self.there.lock().unwrap()
    }
}

#[test]
fn tasks_and_chats_go_over_and_come_back_once() {
    let rig = pretend(&[]);
    let now = crate::life::when::Moment::now(&*rig.office.desk).unwrap();
    let task = rig.life().tasks.add("Call Rafi", None, None, now).unwrap();
    rig.office
        .story
        .add(crate::window::story::Who::You, "hello there", None);
    rig.office.story.add(
        crate::window::story::Who::You,
        "my card number is 4111 1111 1111 1111",
        None,
    );
    rig.look(&[]);
    assert_eq!(
        rig.there().one("task", &task.id).unwrap()["what"],
        "Call Rafi"
    );
    let chats = rig.there().all("chat");
    assert_eq!(chats.len(), 1, "{chats:?}");
    // Nothing new: nothing is sent.
    let rev = rig.there().rev;
    rig.look(&[]);
    rig.look(&[]);
    assert_eq!(rig.there().rev, rev);
    // The phone ticks it off, adds one, and one nobody may add.
    let mut done = rig.there().one("task", &task.id).unwrap();
    done["done"] = now.day.into();
    rig.there().put("task", &task.id, done);
    rig.there().put(
        "task",
        "ph-1",
        json!({"id": "ph-1", "what": "Feed the goats", "at": 540}),
    );
    rig.there().put(
        "task",
        "ph-2",
        json!({"id": "ph-2", "what": "my password is blue"}),
    );
    rig.look(&[]);
    let all = rig.life().tasks.all();
    assert_eq!(all.len(), 2, "{all:?}");
    assert_eq!(all[0].done, Some(now.day));
    assert_eq!(all[1].at, Some(540));
    // Deleted here, gone there.
    rig.life().tasks.drop_one("ph-1").unwrap();
    rig.look(&[]);
    assert!(rig.there().one("task", "ph-1").is_none());
    assert_eq!(rig.life().tasks.all().len(), 1);
    // A restart knows what is there already.
    let again = crate::cloud::host::Host::new(&*rig.office.desk);
    drop(again);
}

#[test]
fn nothing_of_private_mode_goes_there() {
    let rig = pretend(&[]);
    rig.look(&[]);
    settings::set(&*rig.office.desk, &[("private", Some("true".into()))]).unwrap();
    rig.office
        .story
        .add(crate::window::story::Who::You, "a secret plan", None);
    rig.there().asked.clear();
    rig.look(&CAN);
    rig.look(&CAN);
    // Only once: this computer is off.
    assert_eq!(rig.there().asked, ["beat"]);
    assert_eq!(rig.there().beats.last().unwrap()["off"], true);
    settings::set(&*rig.office.desk, &[("private", None)]).unwrap();
    rig.look(&[]);
    assert!(rig.there().all("chat").is_empty(), "also not later");
}

#[test]
fn a_question_from_the_phone_is_answered_here_while_this_is_on() {
    let rig = pretend(&["Your goats are fine."]);
    rig.there().job("j1", "ask", "How are my goats?", json!({}));
    let work = rig.look(&CAN);
    assert_eq!(work, [format!("{MARK}j1")]);
    assert!(rig.look(&CAN).is_empty(), "one at a time");
    rig.office.ask(&[&work[0]]);
    let job = rig.there().one("job", "j1").unwrap();
    assert_eq!(job["state"], "done");
    assert_eq!(job["result"], "Your goats are fine.");
    rig.look(&CAN);
    assert!(
        !rig.office
            .told()
            .iter()
            .any(|line| line.contains("in your cloud"))
    );
}

#[test]
fn research_goes_on_from_the_pages_another_host_read() {
    let rig = pretend(&["ANSWER: Three litres.\n- Three litres | 1 | about three litres of milk"]);
    let pages = json!({"pages": [{"url": "https://goats.example/", "title": "Goats",
                                  "words": "A goat gives about three litres of milk a day."}]});
    rig.there().job("j1", "research", "How much milk?", pages);
    let work = rig.look(&["research"]);
    rig.office.ask(&[&work[0]]);
    let job = rig.there().one("job", "j1").unwrap();
    let result = job["result"].as_str().unwrap();
    assert!(result.contains("✓ Three litres [1]"), "{job}");
    assert_eq!(job["sources"][0]["url"], "https://goats.example/");
}

#[test]
fn stopped_on_the_phone_or_closed_here_ends_it_here() {
    let rig = pretend(&[]);
    rig.there().job("j1", "ask", "One", json!({}));
    rig.look(&CAN);
    rig.life().cloud.begins("j1").unwrap();
    let stopped = |rig: &Rig, state: &str| {
        let mut job = rig.there().one("job", "j1").unwrap();
        job["state"] = state.into();
        rig.there().put("job", "j1", job);
    };
    stopped(&rig, "stopped");
    crate::system::System::sleep(&*rig.office.desk, std::time::Duration::from_secs(40));
    rig.look(&CAN);
    assert!(rig.life().cloud.begins("j1").is_none());
    // The computer closes in the middle: the job is open for the cloud.
    stopped(&rig, "open");
    let guard = &rig.office.worker.guard;
    let ticket = guard.begin_talking().unwrap();
    guard.finish(ticket);
    rig.look(&CAN);
    rig.life().cloud.bye();
    assert_eq!(rig.there().one("job", "j1").unwrap()["state"], "open");
    assert_eq!(rig.there().beats.last().unwrap()["off"], true);
}

#[test]
fn stopped_on_the_phone_ends_the_work_here_at_the_next_look() {
    let rig = pretend(&[]);
    rig.there().job("j1", "ask", "One", json!({}));
    rig.look(&CAN);
    rig.life().cloud.begins("j1").unwrap();
    let guard = &rig.office.worker.guard;
    let ticket = guard.begin_talking().unwrap();
    // Another job that is stopped is not this one.
    rig.there().job("j2", "write", "Two", json!({}));
    for (id, ends) in [("j2", false), ("j1", true)] {
        let mut job = rig.there().one("job", id).unwrap();
        job["state"] = "stopped".into();
        rig.there().put("job", id, job);
        rig.look(&CAN);
        assert_eq!(guard.is_over(ticket), ends, "{id}");
    }
}

#[test]
fn a_yes_on_the_phone_sends_exactly_that_and_once() {
    let rig = pretend(&[]);
    let outbox = &rig.life().apps.outbox;
    let put = |body: &str| {
        let data = json!({"to": "rafi@x.example", "subject": "Prices", "body": body});
        outbox
            .put("gmail", ("Rafi <rafi@x.example>", ""), body, data, 9)
            .unwrap()
    };
    let sent = || {
        rig.mails
            .urls()
            .iter()
            .filter(|url| url.contains("/send"))
            .count()
    };
    let yes = |rig: &Rig, id: &str, ago: u64| {
        let mut wait = rig.there().one("wait", id).unwrap();
        let now = crate::system::System::calendar(&*rig.office.desk) * 1000;
        (wait["state"], wait["decided"]) = ("yes".into(), (now - ago).into());
        rig.there().put("wait", id, wait);
    };
    let one = put("Hello Rafi");
    rig.look(&[]);
    // The words changed here after the phone showed them.
    let shown = rig.there().one("wait", &one.id).unwrap();
    assert_eq!(shown["words"], "Hello Rafi");
    yes(&rig, &one.id, 0);
    outbox.change(&one.id, "Another price").unwrap();
    rig.look(&[]);
    assert_eq!(sent(), 0, "not what the user saw");
    assert_eq!(
        rig.there().one("wait", &one.id).unwrap()["words"],
        "Another price"
    );
    // An old yes is asked again.
    yes(&rig, &one.id, 100_000_000);
    rig.look(&[]);
    assert_eq!(sent(), 0);
    assert_eq!(rig.there().one("wait", &one.id).unwrap()["state"], "waits");
    yes(&rig, &one.id, 0);
    rig.look(&[]);
    assert_eq!(sent(), 1);
    assert_eq!(rig.there().one("wait", &one.id).unwrap()["state"], "sent");
    yes(&rig, &one.id, 0);
    rig.look(&[]);
    assert_eq!(sent(), 1, "twice");
    // A no takes it away in both places.
    let two = put("Never mind");
    rig.look(&[]);
    let mut wait = rig.there().one("wait", &two.id).unwrap();
    wait["state"] = "no".into();
    rig.there().put("wait", &two.id, wait);
    rig.look(&[]);
    assert!(rig.there().one("wait", &two.id).is_none());
    assert_eq!(sent(), 1);
    // WhatsApp needs this computer.
    let three = outbox
        .put(
            "whatsapp",
            ("Rafi", ""),
            "Hi",
            json!({"phone": "+8801", "body": "Hi"}),
            9,
        )
        .unwrap();
    rig.look(&[]);
    assert_eq!(rig.there().one("wait", &three.id).unwrap()["here"], true);
    yes(&rig, &three.id, 0);
    rig.look(&[]);
    assert_eq!(
        rig.there().one("wait", &three.id).unwrap()["state"],
        "waits"
    );
}

/// The step 9 of the plan: the phone asks for something that needs the
/// computer, and the computer wakes.
#[test]
fn a_job_for_the_computer_waits_for_it_and_for_the_users_word() {
    let rig = pretend(&["The banner is ready."]);
    rig.there().job("j1", "pc", "Make a banner", json!({}));
    assert!(rig.look(&CAN).is_empty(), "never by itself unless allowed");
    let now = crate::life::when::Moment::now(&*rig.office.desk).unwrap();
    let waits = rig.life().waiting(now, None);
    assert!(
        waits
            .iter()
            .any(|one| one.kind == "phone" && one.id == "j1")
    );
    // It is still known after a restart.
    let again = Cloud::new(rig.office.desk.clone());
    let known = again.phone_jobs();
    assert_eq!(
        (&*known[0].id, &*known[0].what, &*known[0].from),
        ("j1", "Make a banner", "your phone")
    );
    let work = rig.life().cloud.phone_go("j1").unwrap();
    rig.office.ask(&[&work]);
    let job = rig.there().one("job", "j1").unwrap();
    assert_eq!(job["state"], "done", "{job} {:?}", rig.office.told());
    assert_eq!(job["result"], "The banner is ready.");
    assert!(rig.life().cloud.phone_jobs().is_empty());
}

#[test]
fn with_the_users_switch_a_phone_job_begins_when_nobody_is_there() {
    let rig = pretend(&[]);
    settings::set(
        &*rig.office.desk,
        &[("cloud_phone_jobs", Some("true".into()))],
    )
    .unwrap();
    rig.there().job("j1", "pc", "Check my page", json!({}));
    assert_eq!(rig.look(&[]), [format!("{MARK}j1")]);
    // The user is there now, so the next one waits.
    let rig = pretend(&[]);
    settings::set(
        &*rig.office.desk,
        &[("cloud_phone_jobs", Some("true".into()))],
    )
    .unwrap();
    rig.there().job("j2", "pc", "Check my page", json!({}));
    rig.office
        .desk
        .now_happens(crate::pretend::user(crate::guard::Hand::Key));
    assert!(rig.look(&[]).is_empty());
}

/// The way to the real program on this computer.
struct Near;
impl Wire for Near {
    fn send(&self, ask: &Ask) -> Result<Reply, String> {
        let near = std::env::var("MIKUDA_NEAR").unwrap();
        let url = ask.url.replace("https://home.example", &near);
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .build()
            .new_agent();
        let mut request = ureq::http::Request::builder().method(ask.method).uri(url);
        for (name, value) in &ask.headers {
            request = request.header(*name, value);
        }
        let mut got = agent
            .run(request.body(&ask.body[..]).unwrap())
            .map_err(|e| e.to_string())?;
        Ok(Reply {
            status: got.status().as_u16(),
            headers: Vec::new(),
            body: got.body_mut().read_to_vec().unwrap(),
        })
    }
}

/// The real program in Cloudflare's runner, and this side of it.
#[test]
#[ignore = "started by cloud/together.mjs"]
fn with_the_real_program() {
    let rig = rig(&["Fine, thank you."], |_| {
        (Arc::new(Near), "https://home.example".into())
    });
    let cloud = &rig.life().cloud;
    let ask = |what: &str, body: Option<Value>| {
        let mut ask = body.map_or(Ask::get(format!("https://home.example/{what}")), |body| {
            Ask::json(format!("https://home.example/{what}"), &body)
        });
        ask = ask.signed("owner-key");
        Near.send(&ask).unwrap().json().unwrap()
    };
    let now = crate::life::when::Moment::now(&*rig.office.desk).unwrap();
    let task = rig.life().tasks.add("Call Rafi", None, None, now).unwrap();
    rig.look(&CAN);
    let items = ask("sync?since=0", None);
    assert!(
        items["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|one| one["id"] == task.id.as_str()),
        "{items}"
    );
    // While this is on, it answers.
    let made = ask("jobs", Some(json!({"kind": "ask", "what": "How are you?"})));
    let id = made["job"]["id"].as_str().unwrap().to_owned();
    let work = rig.look(&CAN);
    assert_eq!(work, [format!("{MARK}{id}")], "{:?}", cloud.view());
    rig.office.ask(&[&work[0]]);
    let state = |id: &str| {
        let all = ask("sync?since=0", None);
        let one = all["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["id"] == id)
            .unwrap();
        one["data"].clone()
    };
    assert_eq!(state(&id)["result"], "Fine, thank you.");
    // It closes in the middle of the next: the cloud ends it.
    let made = ask("jobs", Some(json!({"kind": "write", "what": "A post"})));
    let id = made["job"]["id"].as_str().unwrap().to_owned();
    assert_eq!(rig.look(&CAN), [format!("{MARK}{id}")]);
    cloud.begins(&id).unwrap();
    cloud.bye();
    for _ in 0..50 {
        if state(&id)["state"] == "done" {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert_eq!(state(&id)["result"], "From the cloud");
    // Back again, it is told once.
    rig.look(&[]);
    rig.look(&[]);
    let told = rig.office.told();
    assert_eq!(
        told.iter()
            .filter(|line| line.contains("From the cloud"))
            .count(),
        1,
        "{told:?}"
    );
    cloud.look();
    assert_eq!(cloud.view()["now"]["asks"], 1);
    let link = cloud.link().unwrap();
    assert!(
        link["link"]
            .as_str()
            .unwrap()
            .starts_with("mikuda://link?u=https%3A")
    );
}

/// The real phone code looks at this screen through the real program.
#[test]
#[ignore = "started by cloud/look.mjs"]
fn a_phone_looks_through_the_real_program() {
    use crate::input::Input;
    use std::{fs, sync::atomic::AtomicBool, time::Duration};
    let rig = rig(&[], |_| (Arc::new(Near), "https://home.example".into()));
    let desk = &rig.office.desk;
    let cloud = &rig.life().cloud;
    let on = || Some("true".to_owned());
    settings::set(&**desk, &[("cloud_screen", on()), ("cloud_control", on())]).unwrap();
    {
        let mut world = desk.world();
        // Real time, as the phone and the cloud are real.
        world.frozen = true;
        world.near = Some(std::net::Ipv4Addr::LOCALHOST.into());
        world.sent.clear();
        // Files of this test only.
        let room = std::path::PathBuf::from(std::env::var("MIKUDA_ROOM").unwrap());
        let room = fs::canonicalize(room).unwrap();
        fs::create_dir_all(room.join("work/Deep")).unwrap();
        fs::create_dir_all(room.join("other")).unwrap();
        fs::create_dir_all(room.join("data")).unwrap();
        let film: Vec<u8> = (0..1_600_000_u32).map(|n| (n % 249) as u8).collect();
        fs::write(room.join("work/film.mp4"), film).unwrap();
        world.search_folders = vec![room.join("work")];
        world.drawer = Some(crate::pretend::Drawer::kept(&room.join("pc")));
    }
    cloud.share("all").unwrap();
    rig.look(&[]);
    let link = cloud.link().unwrap()["link"].as_str().unwrap().to_owned();
    let file = std::env::var("MIKUDA_LINK").unwrap();
    fs::write(format!("{file}.new"), link).unwrap();
    fs::rename(format!("{file}.new"), &file).unwrap();
    let (story, guard) = (&rig.office.story, &rig.office.worker.guard);
    let over = Arc::new(AtomicBool::new(false));
    let mut looks = 0;
    let mut before = false;
    for turn in 0..450 {
        if fs::exists(format!("{file}.done")).unwrap() {
            break;
        }
        rig.look(&[]);
        cloud.show_if_asked(story, guard, &over);
        cloud.give_if_asked(story, guard, &over);
        looks += usize::from(cloud.seen() && !before);
        before = cloud.seen();
        std::thread::sleep(Duration::from_millis(100));
        let mut world = desk.world();
        world.clock += Duration::from_millis(100);
        // Something moves far away from where the finger goes.
        let area = crate::screen::Rect {
            x: 1200,
            y: 20,
            width: 40,
            height: 40,
        };
        world.paint = vec![(area, [(turn / 3 * 40 % 240) as u8, 0, 0])];
        // All of it was typed: somebody sits down at the computer.
        let typed = world.inputs().last() == Some(&Input::Text('a'));
        drop(world);
        if typed && guard.phone_controls() {
            desk.now_happens(crate::pretend::user(crate::guard::Hand::Key));
        }
    }
    let inputs = desk.world().inputs();
    let words: String = inputs
        .iter()
        .filter_map(|input| match input {
            Input::Text(letter) => Some(*letter),
            _ => None,
        })
        .collect();
    assert_eq!(words, "হ্যালো Mikuda");
    let taps = inputs
        .iter()
        .filter(|input| matches!(input, Input::ButtonDown(_)))
        .count();
    assert_eq!(taps, 1, "none after the real hand: {inputs:?}");
    let told = rig.office.told();
    let count = |words: &str| told.iter().filter(|line| line.contains(words)).count();
    // Between two looks there may be less than one turn here.
    assert!(looks >= 1, "{looks} {told:?}");
    assert!(count("sees this screen now") >= 2, "{told:?}");
    assert_eq!(count("Test phone took a copy of film.mp4"), 1, "{told:?}");
    assert_eq!(count("photo.jpg came from Test phone"), 1, "{told:?}");
}

/// A cloud with this computer and a Windows PC that is on.
fn bridge(answers_: &[&str]) -> Rig {
    rig(answers_, |there| {
        let wire = Pretended::new(move |ask| {
            let mut there = there.lock().unwrap();
            if ask.url.ends_with("/beat") || ask.url.ends_with("/now") {
                let body: Value = serde_json::from_slice(&ask.body).unwrap_or_default();
                there.beats.push(body);
                let computers = json!([
                    {"id": "owner", "name": "Mac", "kind": "mac", "on": true},
                    {"id": "b2", "name": "Windows PC", "kind": "windows", "on": true}]);
                return answers(
                    200,
                    json!({"me": "owner", "setter": true, "computers": computers}),
                );
            }
            if ask.url.ends_with("/jobs") {
                let mut job: Value = serde_json::from_slice(&ask.body).unwrap();
                (job["state"], job["from"]) = ("open".into(), "owner".into());
                let id = job["id"].as_str().unwrap().to_owned();
                there.put("job", &id, job.clone());
                return answers(200, json!({ "job": job }));
            }
            there.answer(ask)
        });
        (Arc::new(wire), "https://home.example".into())
    })
}

#[test]
fn on_my_pc_goes_to_the_pc_and_its_answer_comes_back_once() {
    let rig = bridge(&[]);
    rig.look(&[]);
    rig.office.ask(&["On my PC, open YouTube"]);
    let job = rig.there().all("job").remove(0);
    assert_eq!(
        (&job["for"], &job["what"], &job["kind"]),
        (&"b2".into(), &"open YouTube".into(), &"pc".into())
    );
    let told = rig.office.told();
    assert!(
        told.iter()
            .any(|line| line.contains("Sent to Windows PC. It begins there after your click")),
        "{told:?}"
    );
    // It is none of this computer's.
    rig.look(&CAN);
    assert!(rig.life().cloud.phone_jobs().is_empty());
    let mut done = job.clone();
    (done["state"], done["result"], done["did"]) =
        ("done".into(), "YouTube is open.".into(), "b2".into());
    done["for_name"] = "Windows PC".into();
    let id = job["id"].as_str().unwrap();
    rig.there().put("job", id, done);
    rig.look(&[]);
    rig.look(&[]);
    let told = rig.office.told();
    let said = "Done on Windows PC: open YouTube\nYouTube is open.";
    assert_eq!(
        told.iter().filter(|line| line.contains(said)).count(),
        1,
        "{told:?}"
    );
    // What one computer did for the phone, the other need not tell.
    rig.there().put(
        "job",
        "j9",
        json!({"id": "j9", "kind": "ask", "what": "Quiet", "state": "done", "result": "x",
               "from": "phone1", "did": "b2"}),
    );
    rig.look(&[]);
    assert!(!rig.office.told().iter().any(|line| line.contains("Quiet")));
    // In private mode nothing goes.
    settings::set(&*rig.office.desk, &[("private", Some("true".into()))]).unwrap();
    rig.office.ask(&["On my PC, open my bank"]);
    assert_eq!(rig.there().all("job").len(), 2);
}

#[test]
fn a_job_from_another_computer_is_never_sent_on_and_an_old_one_needs_a_click() {
    let rig = bridge(&["I did it here."]);
    let now = crate::system::System::calendar(&*rig.office.desk) * 1000;
    settings::set(
        &*rig.office.desk,
        &[("cloud_phone_jobs", Some("true".into()))],
    )
    .unwrap();
    let job = |at: u64, to: &str| {
        json!({"id": "j1", "kind": "pc", "what": "on my pc, open YouTube", "state": "open",
               "for": to, "from": "b2", "by": "Windows PC", "by_kind": "windows", "at": at})
    };
    // For the other one.
    rig.there().put("job", "j1", job(now, "b2"));
    assert!(rig.look(&[]).is_empty());
    assert!(rig.life().cloud.phone_jobs().is_empty());
    // It waited for more than a day: only with a click.
    rig.there()
        .put("job", "j1", job(now.saturating_sub(90_000_000), "owner"));
    assert!(rig.look(&[]).is_empty(), "never by itself after a day");
    let moment = crate::life::when::Moment::now(&*rig.office.desk).unwrap();
    let waits = rig.life().waiting(moment, None);
    let one = waits.iter().find(|one| one.id == "j1").unwrap();
    assert!(
        crate::tongue::finish(&one.what, false).starts_with("Asked on Windows PC: "),
        "{}",
        one.what
    );
    let work = rig.life().cloud.phone_go("j1").unwrap();
    rig.office.ask(&[&work]);
    assert_eq!(rig.there().all("job").len(), 1, "not sent back");
    assert_eq!(rig.there().one("job", "j1").unwrap()["state"], "done");
}

#[test]
fn removed_from_afar_it_stops_forgets_the_keys_and_says_so_once() {
    let out = Arc::new(Mutex::new(false));
    let now = out.clone();
    let rig = rig(&[], move |there| {
        let wire = Pretended::new(move |ask| {
            if *now.lock().unwrap() {
                return answers(401, json!({"why": "x", "removed": true}));
            }
            there.lock().unwrap().answer(ask)
        });
        (Arc::new(wire), "https://home.example".into())
    });
    let desk = &rig.office.desk;
    let cloud = &rig.life().cloud;
    settings::set(&**desk, &[("cloud_screen", Some("true".into()))]).unwrap();
    rig.there().job("j1", "ask", "One", json!({}));
    rig.look(&CAN);
    cloud.begins("j1").unwrap();
    let guard = &rig.office.worker.guard;
    let ticket = guard.begin_talking().unwrap();
    *out.lock().unwrap() = true;
    crate::system::System::sleep(&**desk, std::time::Duration::from_secs(70));
    rig.look(&CAN);
    assert!(guard.is_over(ticket), "its work ends");
    assert!(!cloud.is_on());
    assert_eq!(crate::system::System::secret(&**desk, "own-cloud"), None);
    assert_eq!(settings::get(&**desk, "cloud_screen"), None);
    rig.look(&CAN);
    let told = rig.office.told();
    let said = told.iter().filter(|line| line.contains("was removed"));
    assert_eq!(said.count(), 1, "{told:?}");
    // A cloud that only does not know the key for a moment changes nothing.
    let other = self::rig(&[], |_| {
        let wire = Pretended::new(|_| answers(401, json!({"why": "This device is not linked."})));
        (Arc::new(wire), "https://home.example".into())
    });
    other.look(&CAN);
    assert!(other.life().cloud.is_on());
}

/// Two computers and the real program between them.
#[test]
#[ignore = "started by cloud/together.mjs"]
fn two_computers_in_the_real_program() {
    let near = |_| -> (Arc<dyn Wire>, String) { (Arc::new(Near), "https://home.example".into()) };
    let first = rig(&[], near);
    let second = rig(&["Done here."], near);
    let (a, b) = (&first.life().cloud, &second.life().cloud);
    let desk = &second.office.desk;
    settings::set(&**desk, &[("cloud", None)]).unwrap();
    crate::system::System::keep_secret(&**desk, "own-cloud", None).unwrap();
    first.look(&CAN);
    let number = |cloud: &Cloud| cloud.view()["joining"].as_str().map(str::to_owned);
    let home = "https://home.example";
    // A no.
    let (code, half, _) = a.offer().unwrap();
    let (turn, key, id) = b.knock(home, &code, &half).unwrap();
    a.look();
    assert_eq!(a.view()["asks"]["number"].as_str(), number(b).as_deref());
    a.let_in(&id, false).unwrap();
    assert!(
        b.wait_in(home, &key, &id, turn)
            .unwrap_err()
            .contains("did not let")
    );
    assert!(!b.is_on());
    // Cancelled there after the yes here: it does not stay in the list.
    let (code, half, _) = a.offer().unwrap();
    let (turn, key, id) = b.knock(home, &code, &half).unwrap();
    a.let_in(&id, true).unwrap();
    b.join_cancel();
    b.wait_in(home, &key, &id, turn).unwrap();
    assert!(!b.is_on());
    a.look();
    assert_eq!(a.view()["devices"].as_array().unwrap().len(), 1);
    // A yes.
    let (code, half, _) = a.offer().unwrap();
    let (turn, key, id) = b.knock(home, &code, &half).unwrap();
    a.let_in(&id, true).unwrap();
    b.wait_in(home, &key, &id, turn).unwrap();
    assert!(b.is_on());
    a.rename(&id, "Shop").unwrap();
    // The same tasks on both.
    let now = crate::life::when::Moment::now(&*first.office.desk).unwrap();
    let task = first
        .life()
        .tasks
        .add("Call Rafi", None, None, now)
        .unwrap();
    first.look(&CAN);
    second.look(&CAN);
    assert!(
        second
            .life()
            .tasks
            .all()
            .iter()
            .any(|one| one.id == task.id)
    );
    a.look();
    b.look();
    assert_eq!(b.view()["sets_up"], false);
    assert!(b.limit(5).is_err(), "only the one that set it up");
    // From the first to the second, and the answer back.
    first.office.ask(&["open my mail on shop"]);
    assert!(first.look(&[]).is_empty());
    assert!(second.look(&CAN).is_empty(), "it waits for a click");
    let waits = b.phone_jobs();
    assert_eq!(waits[0].what, "open my mail");
    assert!(a.phone_jobs().is_empty());
    let work = b.phone_go(&waits[0].id).unwrap();
    second.office.ask(&[&work]);
    first.look(&[]);
    let told = first.office.told();
    assert!(
        told.iter()
            .any(|line| line.contains("Done on Shop: open my mail\nDone here.")),
        "{told:?}"
    );
    files_go_both_ways(&first, &second, &id);
    one_looks_at_the_other(&first, &second, &id);
    // Removed: at the next look it is out, and knows it.
    a.unlink(&id).unwrap();
    second.look(&CAN);
    assert!(!b.is_on());
    assert!(
        second
            .office
            .told()
            .iter()
            .any(|line| line.contains("was removed"))
    );
}

/// From the second to the first and back, through the real program.
fn files_go_both_ways(first: &Rig, second: &Rig, id: &str) {
    use crate::pretend::Drawer;
    let room = tempfile::Builder::new().prefix("bridge").tempdir();
    let room = room.unwrap();
    let root = std::fs::canonicalize(room.path()).unwrap();
    for (rig, name) in [(first, "a"), (second, "b")] {
        let mut world = rig.office.desk.world();
        world.drawer = Some(Drawer::kept(&root.join(name)));
        world.search_folders = vec![root.join(name)];
        world.frozen = true;
    }
    let (a, b) = (&first.life().cloud, &second.life().cloud);
    let bytes: Vec<u8> = (0..1_500_000_u32).map(|n| (n % 253) as u8).collect();
    std::fs::create_dir_all(root.join("b/Work")).unwrap();
    let path = root.join("b/Work/invoice.pdf");
    std::fs::write(&path, &bytes).unwrap();
    let guard = |rig: &Rig| rig.office.worker.guard.clone();
    let story = |rig: &Rig| rig.office.worker.story.clone();
    let text = path.to_str().unwrap();
    let why = a.bring(id, text, &guard(first), &story(first)).unwrap_err();
    assert!(why.contains("does not share"), "{why}");
    b.share("all").unwrap();
    second.look(&CAN);
    let over = Arc::new(std::sync::atomic::AtomicBool::new(false));
    // It looks for who asks, as `follow` does.
    let gives = |test: &dyn Fn() -> bool| {
        for _ in 0..400 {
            if test() {
                return;
            }
            second.look(&CAN);
            b.give_if_asked(&story(second), &guard(second), &over);
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        panic!("it did not come: {:?}", a.view()["files"]["going"]);
    };
    let state = |cloud: &Cloud| cloud.view()["files"]["going"][0]["state"].clone();
    a.bring(id, text, &guard(first), &story(first)).unwrap();
    gives(&|| state(a) == "done");
    let here = root.join("a/Downloads/From my devices/invoice.pdf");
    assert!(std::fs::read(here).unwrap() == bytes);
    let mine = root.join("a/photo.jpg");
    std::fs::write(&mine, &bytes[..700_000]).unwrap();
    a.send_file(id, mine.to_str().unwrap(), &guard(first), &story(first))
        .unwrap();
    gives(&|| a.view()["files"]["going"][0]["state"] == "done");
    let there = root.join("b/Downloads/From my devices/photo.jpg");
    assert_eq!(std::fs::read(there).unwrap().len(), 700_000);
    // Looking around, on one line.
    std::thread::scope(|scope| {
        let list = scope.spawn(|| {
            let roots = a.ask_files(id, &json!({"op": "hello"})).unwrap();
            let root = roots["roots"][0]["path"].clone();
            a.ask_files(id, &json!({"op": "list", "path": root}))
                .unwrap()
        });
        gives(&|| list.is_finished());
        let list = list.join().unwrap();
        assert!(
            list["all"]
                .as_array()
                .unwrap()
                .iter()
                .any(|one| one["name"] == "Work")
        );
    });
    let what = |cloud: &Cloud| -> Vec<String> {
        let all = cloud.files_history();
        let all = all.as_array().unwrap().iter();
        all.map(|one| format!("{} {}", one["what"], one["name"]).replace('"', ""))
            .collect()
    };
    assert_eq!(what(a), ["sent photo.jpg", "brought invoice.pdf"]);
    assert_eq!(what(b), ["got photo.jpg", "gave invoice.pdf"]);
    for rig in [first, second] {
        rig.office.desk.world().frozen = false;
    }
}

/// The first opens the second's screen and types there, through the real
/// program.
fn one_looks_at_the_other(first: &Rig, second: &Rig, id: &str) {
    use crate::input::Input;
    let (a, b) = (&first.life().cloud, &second.life().cloud);
    let asked = || first.office.desk.world().asked_you;
    let on = || Some("true".to_owned());
    assert!(a.visit(id).unwrap_err().contains("does not show"));
    assert_eq!(asked(), 0);
    let there = &second.office.desk;
    let both = [("cloud_pc_screen", on()), ("cloud_pc_control", on())];
    settings::set(&**there, &both).unwrap();
    second.look(&CAN);
    first.office.desk.world().is_you = false;
    assert!(a.visit(id).is_err(), "the password was wrong");
    first.office.desk.world().is_you = true;
    let visit = a.visit(id).unwrap();
    assert_eq!(asked(), 2);
    for rig in [first, second] {
        rig.office.desk.world().frozen = true;
    }
    let over = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (story, guard) = (&second.office.story, &second.office.worker.guard);
    let (mut shown, mut steers, mut typed) = (0, false, false);
    for _ in 0..400 {
        if shown == 0 {
            second.look(&CAN);
            b.show_if_asked(story, guard, &over);
        }
        let came = a.visit_next(visit);
        let text = String::from_utf8_lossy(&came.body).into_owned();
        match came.kind {
            b'P' | b'R' if shown == 0 => {
                shown = came.number;
                a.visit_says(visit, &json!([{"control": true}])).unwrap();
            }
            b'P' | b'R' => shown = came.number,
            b'J' => steers |= text.contains("\"control\":true"),
            b'O' => panic!("{text}"),
            _ => {}
        }
        if steers && !typed {
            typed = true;
            let word = json!([{"text": "hi", "on": shown}]);
            a.visit_says(visit, &word).unwrap();
        }
        let clock = std::time::Duration::from_millis(100);
        for rig in [first, second] {
            rig.office.desk.world().clock += clock;
        }
        {
            let mut world = there.world();
            world.shade = world.shade.wrapping_add(9);
        }
        if there
            .world()
            .inputs()
            .ends_with(&[Input::Text('h'), Input::Text('i')])
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(
        there
            .world()
            .inputs()
            .ends_with(&[Input::Text('h'), Input::Text('i')])
    );
    assert!(b.seen_by().is_some());
    a.visit_end(visit);
    for rig in [first, second] {
        rig.office.desk.world().frozen = false;
    }
}

#[test]
fn which_one_is_answered_by_number_or_name() {
    let all = ["Invoice May.pdf", "Invoice June.pdf"]
        .map(|name| (name.to_owned(), format!("C:\\Work\\{name}")));
    for (said, at) in [
        ("2", Some(1)),
        ("The first one.", Some(0)),
        ("দ্বিতীয়টা", Some(1)),
        ("june", Some(1)),
        ("the may file", Some(0)),
        ("invoice", None),
        ("third", None),
        ("open youtube", None),
        ("", None),
    ] {
        assert_eq!(super::picked(said, &all), at, "{said}");
    }
}
