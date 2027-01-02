use std::sync::{
    Mutex,
    mpsc::{Receiver, channel},
};

use super::*;
use crate::{
    guard::Hand,
    pretend::{Drawer, Pretend, ms, rig, user},
    voice::Controls,
};

const PORT: u16 = 4000;

fn parts() -> (Arc<Pretend>, Arc<Guard>, Parts, Receiver<String>) {
    let (desk, _, guard) = rig();
    let (ask, asked) = channel();
    let system: Arc<dyn System> = desk.clone();
    let parts = Parts {
        panel: Panel::new(system.clone()),
        system,
        guard: guard.clone(),
        ask: Mutex::new(Some(ask)),
        controls: Default::default(),
        jobs: None,
        web: crate::web::Web::new(guard.clone()),
        photoshop: crate::photoshop::Photoshop::new(guard.clone()),
        figma: Default::default(),
        news: Default::default(),
        small: Default::default(),
        brains: false,
        history: Arc::new(History::none()),
        trail: Arc::new(crate::trail::Trail::none()),
        routines: Arc::new(Routines::none()),
        skills: Arc::new(crate::skills::Skills::none()),
        memory: Arc::new(crate::memory::Memory::none()),
        life: crate::life::Life::for_test(),
        answer_only: Arc::default(),
        showing: Arc::default(),
        quit: Arc::default(),
    };
    (desk, guard, parts, asked)
}

fn window() -> (Arc<Pretend>, Arc<Guard>, Window, Receiver<String>) {
    let (desk, guard, parts, asked) = parts();
    (desk, guard, Window::new(parts, PORT), asked)
}

fn get(path: &str) -> Vec<u8> {
    format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{PORT}\r\nSec-Fetch-Site: same-origin\r\n\r\n")
        .into_bytes()
}

fn post(path: &str, body: &str) -> Vec<u8> {
    format!(
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{PORT}\r\nOrigin: http://127.0.0.1:{PORT}\r\n\
         Content-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

fn once(window: &Window) -> String {
    window.once.lock().unwrap().clone().unwrap()
}

#[test]
fn the_first_address_works_once_and_then_only_the_secret() {
    let (_, _, window, _) = window();
    let first = format!("/{}", once(&window));
    let page = window.answer(&get(&first));
    assert_eq!(page.status, 200);
    let text = String::from_utf8(page.body).unwrap();
    assert!(text.contains(&window.secret));
    assert!(!text.contains("{{"), "every blank is filled");
    let nonce = page.nonce.expect("the page has a nonce");
    assert!(text.contains(&format!("nonce=\"{nonce}\"")));
    let head = String::from_utf8(window.written(&Answer {
        status: 200,
        kind: "text/html; charset=utf-8",
        body: Vec::new(),
        nonce: Some(nonce.clone()),
    }))
    .unwrap();
    for must in [
        "Content-Security-Policy: default-src 'none'",
        &format!("script-src 'nonce-{nonce}'"),
        "frame-ancestors 'none'",
        "X-Frame-Options: DENY",
        "Cache-Control: no-store",
        "Referrer-Policy: no-referrer",
    ] {
        assert!(head.contains(must), "{must}");
    }
    // A second time, the first address is unknown.
    assert_eq!(window.answer(&get(&first)).status, 404);
    let secret = format!("/{}", window.secret);
    assert_eq!(window.answer(&get(&format!("{secret}/state"))).status, 200);
    for wrong in ["/", "/state", "/x/state", &format!("{secret}x/state")] {
        assert_eq!(window.answer(&get(wrong)).status, 404, "{wrong}");
    }
}

#[test]
fn other_hosts_origins_and_sites_are_refused() {
    let (_, _, window, _) = window();
    let path = format!("/{}/state", window.secret);
    let ask = |host: &str, extra: &str| {
        let raw = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\n{extra}\r\n");
        window.answer(raw.as_bytes()).status
    };
    assert_eq!(ask(&format!("127.0.0.1:{PORT}"), ""), 200);
    // A website that points its own name at this PC.
    assert_eq!(ask(&format!("evil.example:{PORT}"), ""), 403);
    assert_eq!(ask(&format!("localhost:{PORT}"), ""), 403);
    assert_eq!(ask("127.0.0.1:1", ""), 403);
    let here = format!("127.0.0.1:{PORT}");
    assert_eq!(ask(&here, "Origin: http://evil.example\r\n"), 403);
    assert_eq!(ask(&here, "Sec-Fetch-Site: cross-site\r\n"), 403);
    assert_eq!(ask(&here, "Sec-Fetch-Site: same-site\r\n"), 403);
    // A post must say where it comes from.
    let raw = format!(
        "POST /{}/stop HTTP/1.1\r\nHost: {here}\r\n\r\n",
        window.secret
    );
    assert_eq!(window.answer(raw.as_bytes()).status, 403);
}

#[test]
fn broken_and_big_requests_are_refused() {
    let (_, _, window, _) = window();
    let path = format!("/{}/ask", window.secret);
    let big = "a".repeat(BIGGEST);
    assert_eq!(window.answer(&post(&path, &big)).status, 413);
    for broken in [
        "GET\r\n\r\n",
        "GET state HTTP/1.1\r\n\r\n",
        "GET / HTTP/1.1\r\nno colon\r\n\r\n",
        "GET / HTTP/1.1",
    ] {
        assert_eq!(window.answer(broken.as_bytes()).status, 400, "{broken}");
    }
    // A body longer than it says it is, or sent in pieces, is not read.
    let raw = format!(
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{PORT}\r\nTransfer-Encoding: chunked\r\n\r\n"
    );
    assert_eq!(window.answer(raw.as_bytes()).status, 400);
}

#[test]
fn nothing_but_stop_works_without_a_real_press() {
    let (desk, guard, window, asked) = window();
    let at = |what: &str| format!("/{}/{what}", window.secret);
    for (what, body) in [
        ("ask", "delete everything"),
        ("resume", ""),
        ("brain", "claude"),
        ("switch", "wake on"),
        ("talk", "down"),
    ] {
        assert_eq!(window.answer(&post(&at(what), body)).status, 403, "{what}");
    }
    assert!(asked.try_recv().is_err());

    // A real key press just before, as when the user types in the window.
    desk.now_happens(user(Hand::Key));
    assert_eq!(window.answer(&post(&at("ask"), "open notepad")).status, 200);
    assert_eq!(asked.try_recv().unwrap(), "open notepad");
    // Not long after.
    desk.sleep(ms(2000));
    assert_eq!(window.answer(&post(&at("ask"), "again")).status, 403);

    // Stop needs nothing.
    let ticket = guard.begin(crate::guard::Source::User).unwrap();
    assert_eq!(window.answer(&post(&at("stop"), "")).status, 200);
    assert!(guard.is_over(ticket));
    assert_eq!(guard.state(), State::Stopped);
}

#[test]
fn the_state_tells_the_page_what_happened() {
    let (_, _, window, _) = window();
    window.story.add(Who::You, "hello", None);
    window.story.add(Who::Mikuda, "hi", Some(ms(1500)));
    let state = |after: u64| {
        let path = format!("/{}/state?after={after}", window.secret);
        let answer = window.answer(&get(&path));
        serde_json::from_slice::<Value>(&answer.body).unwrap()
    };
    let now = state(0);
    assert_eq!(now["state"], "ready");
    assert_eq!(now["lines"].as_array().unwrap().len(), 2);
    assert_eq!(now["lines"][1]["took"], 1500);
    assert_eq!(now["lines"][0]["who"], "you");
    assert_eq!(state(1)["lines"].as_array().unwrap().len(), 1);
    assert_eq!(now["acts"], true, "the pretend desktop may act");
    assert_eq!(now["voice"]["ready"], false);
    assert_eq!(now["theme"], "dark");
    assert_eq!(now["open"]["number"], 0);
    // A setting asked for by words that needs a click.
    window.story.open("privacy");
    assert_eq!(state(2)["open"]["number"], 1);
    assert_eq!(state(2)["open"]["place"], "privacy");
    // A file that came is a note with its name and the other device.
    window.story.file(
        "invoice.pdf is here, from Shop PC.",
        "invoice.pdf",
        "Shop PC",
    );
    let state = window.answer(&get(&format!("/{}/state?after=0", window.secret)));
    let state: Value = serde_json::from_slice(&state.body).unwrap();
    let last = state["lines"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(last["who"], "note");
    assert_eq!(
        last["file"],
        json!({"name": "invoice.pdf", "with": "Shop PC"})
    );
}

#[test]
fn the_window_counts_as_closed_after_long_quiet_but_not_after_sleep() {
    let (desk, _, window, _) = window();
    let path = format!("/{}/state", window.secret);
    window.answer(&get(&path));
    // The PC slept for an hour.
    desk.sleep(Duration::from_secs(3600));
    assert!(!window.gone(), "the sleep counts as one second");
    for _ in 0..118 {
        desk.sleep(Duration::from_secs(1));
        assert!(!window.gone());
    }
    window.answer(&get(&path));
    for _ in 0..119 {
        desk.sleep(Duration::from_secs(1));
        assert!(!window.gone());
    }
    desk.sleep(Duration::from_secs(1));
    assert!(window.gone());
}

/// Disabling an open list closes it, so the brain picker could never be used.
#[test]
fn the_brain_picker_stays_open_while_chosen_from() {
    let lines: Vec<&str> = PAGE
        .lines()
        .filter(|line| line.contains("pick.disabled"))
        .collect();
    assert!(!lines.is_empty());
    for line in lines {
        assert!(!line.contains(":focus"), "{line}");
    }
}

#[test]
fn every_face_is_drawn() {
    for mood in MOODS {
        let png = face(mood, None, false, 2.0).unwrap();
        assert!(png.starts_with(b"\x89PNG"), "{}", mood_name(mood));
    }
    for fun in crate::character::fun::ALL {
        let png = face(Mood::Idle, Some(fun), false, 2.0).unwrap();
        assert!(png.starts_with(b"\x89PNG"), "{}", fun.name());
        // A fun face looks different from the plain one.
        assert_ne!(
            png,
            face(Mood::Idle, None, false, 2.0).unwrap(),
            "{}",
            fun.name()
        );
    }
}

#[test]
fn the_page_has_the_colours_of_the_faces() {
    use crate::character::own;
    let look = include_str!("list.css");
    let file = include_str!("../../phone/lib/shapes.dart");
    let colours = file.lines().filter_map(|line| line.strip_prefix("colour "));
    for (at, line) in colours.enumerate() {
        let deep = line.split(' ').nth(1).unwrap();
        assert!(
            look.contains(&format!(".t-{at} {{ --own: {deep}; }}")),
            "{at}"
        );
    }
    let team: Vec<String> = (own::DESIGNER..own::DESIGNER + 6)
        .map(|face| own::colour(face).to_string())
        .collect();
    let said = format!("const TEAM = [{}];", team.join(", "));
    assert!(include_str!("list.js").contains(&said), "{said}");
}

#[test]
fn a_real_server_answers_only_on_this_pc() {
    let (desk, _, guard) = rig();
    let (ask, _asked) = channel();
    let system: Arc<dyn System> = desk.clone();
    let parts = Parts {
        panel: Panel::new(system.clone()),
        system,
        guard: guard.clone(),
        ask: Mutex::new(Some(ask)),
        controls: Default::default(),
        jobs: None,
        web: crate::web::Web::new(guard.clone()),
        photoshop: crate::photoshop::Photoshop::new(guard.clone()),
        figma: Default::default(),
        news: Default::default(),
        small: Default::default(),
        brains: false,
        history: Arc::new(History::none()),
        trail: Arc::new(crate::trail::Trail::none()),
        routines: Arc::new(Routines::none()),
        skills: Arc::new(crate::skills::Skills::none()),
        memory: Arc::new(crate::memory::Memory::none()),
        life: crate::life::Life::for_test(),
        answer_only: Arc::default(),
        showing: Arc::default(),
        quit: Arc::default(),
    };
    let (window, first) = Window::open(parts).unwrap();
    assert!(first.starts_with("http://127.0.0.1:"));
    let mut stream = TcpStream::connect(
        first
            .trim_start_matches("http://")
            .split('/')
            .next()
            .unwrap(),
    )
    .unwrap();
    let path = format!("/{}/state", window.secret);
    let raw = format!(
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
        window.port
    );
    stream.write_all(raw.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    assert!(answer.contains("\"state\":\"ready\""));
}

/// Pictures of the page for looking at, made by a browser with no window.
/// Run with MIKUDA_EDGE set to the browser and MIKUDA_PICTURES to a folder.
#[test]
#[ignore = "starts a browser with no window"]
fn pictures_of_the_page() {
    let (Some(edge), Some(folder)) = (
        std::env::var_os("MIKUDA_EDGE"),
        std::env::var_os("MIKUDA_PICTURES"),
    ) else {
        return;
    };
    for dark in [false, true] {
        let (desk, _, guard) = rig();
        // The first setup would cover the window.
        let own = tempfile::tempdir().unwrap();
        desk.world().folder = Some(own.path().to_owned());
        settings::set(&*desk, &[("setup", Some("done".into()))]).unwrap();
        let (ask, _asked) = channel();
        let system: Arc<dyn System> = desk.clone();
        let panel = Panel::new(system.clone());
        let story = panel.story().clone();
        story.add(Who::You, "open notepad", None);
        story.add(Who::Mikuda, "Opened Notepad.", Some(ms(420)));
        story.add(Who::You, "set a timer for 5 minutes", None);
        story.add(Who::Mikuda, "I will ring in 5 minutes.", Some(ms(30)));
        story.add(Who::You, "delete these", None);
        story.add(
            Who::Note,
            "Look at Mikuda to confirm: Move 2 things to the Recycle Bin: a.txt, b.txt",
            None,
        );
        // A job beside the chat, as it looks while it runs.
        let service = crate::door::Service::new(guard.clone(), Arc::new(panel.clone()));
        let _door = crate::door::open(&service, None).unwrap();
        let history = Arc::new(History::none());
        let jobs = Arc::new(crate::job::Jobs::new(
            system.clone(),
            guard.clone(),
            history.clone(),
            Arc::new(|_: &str| {}),
        ));
        let job = crate::job::Job::new(
            &*system,
            "sort my downloads into folders by type",
            "C:/Users/me/Downloads".into(),
            crate::job::Doer::ClaudeCode,
        );
        jobs.start_with(job, &service, |_, _, watch| {
            watch.note("Sorting the pictures");
            while !watch.over() {
                std::thread::sleep(ms(20));
            }
            Ok(String::new())
        })
        .unwrap();
        let parts = Parts {
            panel,
            system,
            guard: guard.clone(),
            ask: Mutex::new(Some(ask)),
            controls: Default::default(),
            jobs: Some(jobs.clone()),
            web: crate::web::Web::new(guard.clone()),
            photoshop: crate::photoshop::Photoshop::new(guard.clone()),
            figma: Default::default(),
            news: Default::default(),
            small: Default::default(),
            brains: true,
            history,
            trail: Arc::new(crate::trail::Trail::none()),
            routines: Arc::new(Routines::none()),
            skills: Arc::new(crate::skills::Skills::none()),
            memory: Arc::new(crate::memory::Memory::none()),
            life: crate::life::Life::for_test(),
            answer_only: Arc::default(),
            showing: Arc::default(),
            quit: Arc::default(),
        };
        let (window, first) = Window::open(parts).unwrap();
        let quick = window.quick_address();
        let look = if dark { "dark" } else { "light" };
        // A browser with no window is never narrower than about 500.
        for (name, address, size) in [("window", &first, "1080,760"), ("quick", &quick, "520,580")]
        {
            let profile = tempfile::tempdir().unwrap();
            let picture = std::path::Path::new(&folder).join(format!("{name}-{look}.png"));
            let mut command = std::process::Command::new(&edge);
            command.args([
                "--headless",
                "--disable-gpu",
                "--no-first-run",
                "--disable-extensions",
                "--hide-scrollbars",
                "--virtual-time-budget=3000",
            ]);
            command.arg(format!("--window-size={size}"));
            command.arg(format!("--user-data-dir={}", profile.path().display()));
            command.arg(format!("--screenshot={}", picture.display()));
            // 0 is dark and 1 is light, whatever Windows is set to.
            command.arg(format!(
                "--blink-settings=preferredColorScheme={}",
                if dark { 0 } else { 1 }
            ));
            command.arg(address);
            let done = command.status().unwrap();
            assert!(done.success());
            assert!(picture.exists());
        }
        jobs.close();
    }
}

/// The same for the first setup: each screen, one picture.
#[test]
#[ignore = "starts a browser with no window"]
fn pictures_of_the_setup() {
    let (Some(edge), Some(folder)) = (
        std::env::var_os("MIKUDA_EDGE"),
        std::env::var_os("MIKUDA_PICTURES"),
    ) else {
        return;
    };
    let size = std::env::var("MIKUDA_SIZE").unwrap_or_else(|_| "1180,800".into());
    let only = std::env::var("MIKUDA_STEPS").unwrap_or_default();
    std::thread::scope(|scope| {
        for (number, step) in SETUP_STEPS.into_iter().enumerate() {
            if !only.is_empty() && !only.split(',').any(|one| one == step) {
                continue;
            }
            let (edge, folder, size) = (&edge, &folder, &size);
            scope.spawn(move || {
                let (desk, _, mut parts, _asked) = parts();
                parts.brains = true;
                let (_window, first) = Window::open(parts).unwrap();
                let own = tempfile::tempdir().unwrap();
                desk.world().folder = Some(own.path().to_owned());
                desk.world().input_allowed = Some(step != "access");
                desk.world().microphone_allowed = Some(true);
                let plan = json!({"name": "Rina", "helps": ["mail", "shop", "day"],
                    "other": "", "job": "check my new orders every day at 10 am"});
                let set = |name, value: &str| {
                    settings::set(&*desk, &[(name, Some(value.to_owned()))]).unwrap();
                };
                set("setup_step", step);
                set(
                    "language",
                    &std::env::var("MIKUDA_LANGUAGE").unwrap_or_default(),
                );
                set(
                    "theme",
                    &std::env::var("MIKUDA_THEME").unwrap_or("dark".into()),
                );
                if step != "hello" && step != "name" {
                    set("setup_plan", &plan.to_string());
                }
                let profile = tempfile::tempdir().unwrap();
                let picture =
                    std::path::Path::new(folder).join(format!("setup-{number:02}-{step}.png"));
                let done = std::process::Command::new(edge)
                    .args(["--headless", "--disable-gpu", "--no-first-run"])
                    .args(["--hide-scrollbars", "--mute-audio"])
                    .arg("--virtual-time-budget=6000")
                    .arg(format!("--window-size={size}"))
                    .arg(format!("--user-data-dir={}", profile.path().display()))
                    .arg(format!("--screenshot={}", picture.display()))
                    .arg(first)
                    .status();
                assert!(done.unwrap().success() && picture.exists());
            });
        }
    });
}

/// Servers of apps that are not there. Figma does not let Mikuda in.
fn pretend_apps() -> crate::apps::wire::pretend::Pretended {
    use crate::apps::wire::pretend::{Pretended, json as says};
    Pretended::new(|ask| {
        let url = ask.url.as_str();
        if url.contains("/.well-known/oauth-protected-resource") {
            says(404, json!({}))
        } else if url.contains("/.well-known/") {
            let base = url.split("/.well-known").next().unwrap();
            says(
                200,
                json!({"authorization_endpoint": format!("{base}/yes"),
                       "token_endpoint": format!("{base}/keys"),
                       "registration_endpoint": format!("{base}/new")}),
            )
        } else if url.ends_with("/new") {
            let status = if url.contains("figma") { 403 } else { 201 };
            says(status, json!({"client_id": "us"}))
        } else if url.ends_with("/keys") {
            says(200, json!({"access_token": "good"}))
        } else {
            crate::apps::mcp::pretend::server(ask, "Ideas")
        }
    })
}

/// The yes of the user on an app's page, two seconds after it opened. Miro's
/// page stays open: it can only be cancelled.
fn say_yes_in_the_browser(desk: &Pretend) {
    let mut world = desk.world();
    let page = world.opened.iter().find_map(|one| match one {
        crate::system::Launch::Website(page) if page.contains("redirect_uri=") => {
            Some(page.clone())
        }
        _ => None,
    });
    let Some(page) = page.filter(|page| !page.contains("miro")) else {
        return;
    };
    world.opened.clear();
    drop(world);
    let fields = crate::apps::wire::read_query(page.split_once('?').unwrap().1);
    let get = |name: &str| fields.iter().find(|one| one.0 == name).unwrap().1.clone();
    let (back, state) = (get("redirect_uri"), get("state"));
    std::thread::spawn(move || {
        std::thread::sleep(ms(2000));
        let port = back.split(':').nth(2).unwrap().split('/').next().unwrap();
        let mut stream = TcpStream::connect(format!("127.0.0.1:{port}")).unwrap();
        write!(
            stream,
            "GET /connected?code=x&state={state} HTTP/1.1\r\n\r\n"
        )
        .unwrap();
        let _ = stream.read_to_string(&mut String::new());
    });
}

/// The page with a pretend computer behind it, for clicking through it in a
/// browser. Its address goes to the file MIKUDA_SERVE; it ends when that file
/// is gone, or after three minutes.
#[test]
#[ignore = "waits for a browser"]
fn a_page_to_click() {
    let Some(file) = std::env::var_os("MIKUDA_SERVE") else {
        return;
    };
    let (desk, _, mut parts, _asked) = parts();
    parts.brains = true;
    let own = tempfile::tempdir().unwrap();
    desk.world().folder = Some(own.path().to_owned());
    desk.world().microphone_allowed = Some(true);
    let apps = crate::apps::Apps::with(desk.clone(), Arc::new(pretend_apps()));
    let timers = Arc::new(crate::instant::timers::Timers::new(desk.clone()));
    let cloud = Arc::new(crate::cloud::Cloud::new(desk.clone()));
    parts.life = Arc::new(crate::life::Life::with(
        &*desk,
        timers,
        Arc::new(apps),
        cloud,
    ));
    some_days(&desk, &parts, own.path());
    let (_window, first) = Window::open(parts).unwrap();
    std::fs::write(&file, first).unwrap();
    for _ in 0..1800 {
        if !std::path::Path::new(&file).exists() {
            break;
        }
        // Each click of the browser is a real press here.
        desk.now_happens(user(Hand::Key));
        std::thread::sleep(ms(100));
        say_yes_in_the_browser(&desk);
    }
    let kept = std::fs::read_to_string(own.path().join("settings.toml"));
    println!("{}", kept.unwrap_or_default());
}

#[test]
fn history_saved_steps_and_switches_need_a_real_press() {
    let (desk, guard, window, _) = window();
    let at = |what: &str| format!("/{}/{what}", window.secret);
    window.parts.history.add(crate::history::Entry::new(
        "open notepad",
        "Opened.",
        "instant",
        "finished",
        300,
    ));
    let tasks = window.answer(&get(&at("history")));
    let tasks: Value = serde_json::from_slice(&tasks.body).unwrap();
    assert_eq!(tasks["tasks"][0]["request"], "open notepad");
    let saved: Value = serde_json::from_slice(&window.answer(&get(&at("routines"))).body).unwrap();
    assert_eq!(saved["routines"].as_array().unwrap().len(), 0);
    for (what, body) in [
        ("history-clear", ""),
        ("routine-forget", "{}"),
        ("quit", ""),
        ("restart", ""),
        ("answer-only", "on"),
        ("theme", "dark"),
        ("style", "notch"),
        ("notch-screen", "mouse"),
    ] {
        assert_eq!(window.answer(&post(&at(what), body)).status, 403, "{what}");
    }
    assert_eq!(window.parts.history.count(), 1);
    assert!(!window.parts.quit.load(Ordering::Relaxed));

    desk.now_happens(user(Hand::Key));
    assert_eq!(window.answer(&post(&at("answer-only"), "on")).status, 200);
    assert!(window.parts.answer_only.load(Ordering::Relaxed));
    let state: Value = serde_json::from_slice(&window.answer(&get(&at("state"))).body).unwrap();
    assert_eq!(state["answerOnly"], true);
    assert_eq!(state["history"], 1);
    assert_eq!(
        window.answer(&post(&at("answer-only"), "maybe")).status,
        404
    );
    assert_eq!(window.answer(&post(&at("theme"), "pink")).status, 404);
    assert_eq!(window.answer(&post(&at("style"), "wobbly")).status, 404);
    let dir = tempfile::tempdir().unwrap();
    desk.world().folder = Some(dir.path().to_owned());
    assert_eq!(window.answer(&post(&at("style"), "notch")).status, 200);
    let state: Value = serde_json::from_slice(&window.answer(&get(&at("state"))).body).unwrap();
    assert_eq!(state["style"], "notch");
    assert_eq!(state["notchScreen"], "main");
    assert_eq!(
        window.answer(&post(&at("notch-screen"), "left")).status,
        404
    );
    assert_eq!(
        window.answer(&post(&at("notch-screen"), "mouse")).status,
        200
    );
    let state: Value = serde_json::from_slice(&window.answer(&get(&at("state"))).body).unwrap();
    assert_eq!(state["notchScreen"], "mouse");
    assert_eq!(window.answer(&post(&at("history-clear"), "")).status, 200);
    assert_eq!(window.parts.history.count(), 0);
    assert_eq!(
        window
            .answer(&post(&at("routine-forget"), "nonsense"))
            .status,
        400
    );
    let ticket = guard.begin(crate::guard::Source::User).unwrap();
    assert_eq!(window.answer(&post(&at("quit"), "")).status, 200);
    assert!(window.parts.quit.load(Ordering::Relaxed));
    assert!(guard.is_over(ticket), "quitting stops the work");
    window.parts.quit.store(false, Ordering::Relaxed);
    assert_eq!(window.answer(&post(&at("restart"), "")).status, 200);
    assert!(window.parts.quit.load(Ordering::Relaxed), "it closes first");
    assert!(
        crate::app::RESTART.load(Ordering::Relaxed),
        "then starts again"
    );
}

#[test]
fn the_first_setup_keeps_its_answers_and_never_shows_a_key() {
    let (desk, _, window, _) = window();
    let dir = tempfile::tempdir().unwrap();
    desk.world().folder = Some(dir.path().to_owned());
    let at = |what: &str| format!("/{}/{what}", window.secret);
    let setup = |window: &Window| -> Value {
        serde_json::from_slice(&window.answer(&get(&at("setup"))).body).unwrap()
    };
    let first = setup(&window);
    assert_eq!(first["done"], false);
    assert_eq!(first["microphone"], true);
    assert_eq!(first["startup"], false);
    assert_eq!(first["way"], "do");
    let key = r#"{"which":"gemini","key":"AIzaSyTestKey123"}"#;
    for (what, body) in [
        ("key", key),
        ("private", "on"),
        ("startup", "on"),
        ("way", "show"),
        ("shared", "screen"),
        ("setup-done", ""),
    ] {
        assert_eq!(window.answer(&post(&at(what), body)).status, 403, "{what}");
    }
    desk.world().microphones = vec![("usb".into(), "USB microphone".into())];
    desk.now_happens(user(Hand::Key));
    assert_eq!(window.answer(&post(&at("key"), key)).status, 200);
    let short = r#"{"which":"gemini","key":"short"}"#;
    assert_eq!(window.answer(&post(&at("key"), short)).status, 409);
    let nobody = r#"{"which":"nobody","key":"AIzaSyTestKey123"}"#;
    assert_eq!(window.answer(&post(&at("key"), nobody)).status, 404);
    for (what, body) in [
        ("private", "on"),
        ("startup", "on"),
        ("way", "show"),
        ("shared", "screen"),
        ("talk-key", "Ctrl+Shift+M"),
        ("voice", "boy"),
        ("microphone", "usb"),
        ("microphone-settings", ""),
    ] {
        assert_eq!(window.answer(&post(&at(what), body)).status, 200, "{what}");
    }
    assert_eq!(window.answer(&post(&at("talk-key"), "m")).status, 400);
    assert_eq!(window.answer(&post(&at("microphone"), "gone")).status, 409);
    assert_eq!(window.answer(&post(&at("way"), "fly")).status, 404);
    assert_eq!(window.answer(&post(&at("voice-test"), "")).status, 409);
    let now = setup(&window);
    let text = now.to_string();
    assert!(!text.contains("AIzaSyTestKey123"), "the key is never shown");
    if std::env::var_os("GEMINI_API_KEY").is_none() {
        assert_eq!(now["keys"]["gemini"], "kept");
    }
    assert_eq!(now["private"], true);
    assert_eq!(now["startup"], true);
    assert_eq!(now["shared"], true);
    assert_eq!(now["way"], "show");
    assert_eq!(now["voice"]["key"], "ctrl+shift+m");
    assert_eq!(now["voice"]["boy"], true);
    assert_eq!(now["voice"]["microphone"], "usb");
    assert_eq!(now["voice"]["microphones"][0]["name"], "USB microphone");
    assert!(window.parts.showing.always.load(Ordering::Relaxed));
    assert_eq!(desk.world().opened_microphone_settings, 1);
    let story: Vec<String> = window
        .story
        .since(0)
        .iter()
        .map(|line| line.text.clone())
        .collect();
    assert!(
        story.iter().all(|line| !line.contains("AIzaSy")),
        "{story:?}"
    );

    // It ends without the voice: the chat says so, once.
    desk.world().knows_voices = true;
    assert!(!setup(&window)["voiceFiles"].is_null());
    for _ in 0..2 {
        assert_eq!(window.answer(&post(&at("setup-done"), "")).status, 200);
    }
    let told = window.story.since(0);
    let told = told.iter().filter(|line| line.text == NO_VOICE_YET);
    assert_eq!(told.count(), 1);
    assert!(crate::tongue::bangla(NO_VOICE_YET).is_some());
    assert_eq!(setup(&window)["done"], true);
    let state: Value = serde_json::from_slice(&window.answer(&get(&at("state"))).body).unwrap();
    assert_eq!(state["setupDone"], true);
    assert_eq!(state["private"], true);
    assert_eq!(state["way"], "show");

    // Guide is one of the ways, and choosing it ends show only.
    desk.now_happens(user(Hand::Key));
    assert_eq!(window.answer(&post(&at("way"), "guide")).status, 200);
    assert!(window.parts.showing.guide.load(Ordering::Relaxed));
    assert!(!window.parts.showing.always.load(Ordering::Relaxed));
    let state: Value = serde_json::from_slice(&window.answer(&get(&at("state"))).body).unwrap();
    assert_eq!(state["way"], "guide");
    assert_eq!(settings::get(&*desk, "way").as_deref(), Some("guide"));
}

#[test]
fn the_quick_panel_is_the_same_page_made_small() {
    let (_, _, window, _) = window();
    let quick = window.answer(&get(&format!("/{}/quick", window.secret)));
    assert_eq!(quick.status, 200);
    let text = String::from_utf8(quick.body).unwrap();
    assert!(text.contains("<body class=\"quick\">"));
    assert!(text.contains("data-theme=\"dark\""));
    assert!(!text.contains("{{"));
    assert!(
        window
            .quick_address()
            .ends_with(&format!("{}/quick", window.secret))
    );
    // No inline styles: the page's rules allow only its own.
    assert!(!PAGE.contains(" style=\""));
}

/// Before macOS lets Mikuda see the user's hands a press cannot be noticed.
/// Then only what is harmless works, and only in the first setup.
#[test]
fn before_a_press_can_be_seen_only_harmless_things_work_in_the_setup() {
    let (desk, _, window, _) = window();
    let dir = tempfile::tempdir().unwrap();
    desk.world().folder = Some(dir.path().to_owned());
    desk.world().input_allowed = Some(false);
    let at = |what: &str| format!("/{}/{what}", window.secret);
    let status = |what: &str, body: &str| window.answer(&post(&at(what), body)).status;
    assert_eq!(status("setup-step", "access"), 200);
    assert_eq!(status("mic-test", "stop"), 200);
    // What the user says is only a note until a real press ends the setup.
    assert_eq!(status("setup-plan", r#"{"name":"Rina"}"#), 200);
    assert_eq!(status("theme", "light"), 403);
    assert!(crate::life::manner::name(&*desk).is_none());
    for (what, body) in [
        ("ai-get", "codex"),
        ("ai-connect", "claude-code"),
        ("practice", "{}"),
        ("shared", "screen"),
        ("brain", "claude-code"),
        ("setup-done", ""),
        ("ask", "open notepad"),
        ("private", "off"),
    ] {
        assert_eq!(status(what, body), 403, "{what}");
    }
    let view = window.answer(&get(&at("setup"))).body;
    let view: Value = serde_json::from_slice(&view).unwrap();
    assert_eq!(view["step"], "access");
    settings::set(&*desk, &[("setup", Some("done".into()))]).unwrap();
    assert_eq!(status("setup-step", "brain"), 403, "only in the setup");
    assert_eq!(status("setup-plan", r#"{"name":"Tom"}"#), 403);

    desk.now_happens(user(Hand::Key));
    assert_eq!(status("setup-done", ""), 200);
    assert_eq!(crate::life::manner::name(&*desk).as_deref(), Some("Rina"));
}

#[test]
fn the_guide_speaks_and_its_page_is_whole() {
    let (_, _, window, _) = window();
    let at = |what: &str| format!("/{}/{what}", window.secret);
    let clip = window.answer(&get(&at("clip/hello?bn=0")));
    assert_eq!((clip.status, clip.kind), (200, "audio/ogg"));
    assert_eq!(window.answer(&get(&at("clip/../page"))).status, 404);
    let page = String::from_utf8(window.page().body).unwrap();
    assert!(!page.contains("/*GUIDE"), "a part is missing");
    assert!(page.contains("Which language do you speak?"));
    // Each thing the guide looks up is in the page.
    for id in GUIDE
        .split("$(\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
    {
        assert!(PAGE.contains(&format!("id=\"{id}\"")), "{id}");
    }
    for step in SETUP_STEPS {
        assert!(GUIDE.contains(&format!("\n    {step}(box)")), "{step}");
    }
}

/// Each place of "Settings and more" has its own page, and each settings
/// section its own part, or a click would show nothing.
#[test]
fn every_place_and_settings_section_has_its_own_part() {
    let named = |mark: &str| -> Vec<String> {
        PAGE.split(mark)
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .map(str::to_owned)
            .collect()
    };
    let places = named("data-place=\"");
    assert_eq!(
        places,
        [
            "work", "dash", "day", "flows", "calendar", "past", "saved", "library", "usage",
            "screen"
        ]
    );
    for place in places {
        assert!(PAGE.contains(&format!("id=\"{place}view\"")), "{place}");
    }
    let parts = named("data-part=\"");
    assert_eq!(parts.len(), 13);
    for part in parts {
        assert!(PAGE.contains(&format!("id=\"part-{part}\"")), "{part}");
    }
    // The places that settings said in words may open.
    for place in ["privacy", "voice", "dependencies"] {
        assert!(PAGE.contains(&format!("id=\"part-{place}\"")), "{place}");
    }
    for id in ["brain", "doit"] {
        assert!(PAGE.contains(&format!("id=\"{id}\"")), "{id}");
    }
}

#[test]
fn memory_and_undo_in_the_window_need_a_real_press() {
    let (desk, _, window, asked) = window();
    let at = |what: &str| format!("/{}/{what}", window.secret);
    window.parts.memory.remember("I use Firefox").unwrap();
    let got: Value = serde_json::from_slice(&window.answer(&get(&at("memory"))).body).unwrap();
    assert_eq!(got["facts"], json!(["I use Firefox"]));
    // A task that moved a file: the page learns it can be undone, not where
    // the files are.
    let undo = crate::instant::actions::Undone::new(crate::instant::actions::Undo::Back(vec![(
        "C:\\b\\x.txt".into(),
        "C:\\a\\x.txt".into(),
    )]));
    let entry = crate::history::Entry::new("move this", "Moved.", "instant", "finished", 1)
        .with_undo(Some(undo));
    let id = entry.id.clone();
    window.parts.history.add(entry);
    let tasks: Value = serde_json::from_slice(&window.answer(&get(&at("history"))).body).unwrap();
    assert_eq!(tasks["tasks"][0]["canUndo"], true);
    assert!(!tasks.to_string().contains("x.txt"), "{tasks}");
    for (what, body) in [
        ("memory-forget", "I use Firefox"),
        ("memory-clear", ""),
        ("history-undo", id.as_str()),
    ] {
        assert_eq!(window.answer(&post(&at(what), body)).status, 403, "{what}");
    }
    assert_eq!(window.parts.memory.all().len(), 1);
    assert!(asked.try_recv().is_err());

    desk.now_happens(user(Hand::Key));
    assert_eq!(
        window.answer(&post(&at("history-undo"), "nothing")).status,
        404
    );
    assert_eq!(window.answer(&post(&at("history-undo"), &id)).status, 200);
    assert_eq!(asked.try_recv().unwrap(), crate::history::UNDO_MARK);
    assert_eq!(window.parts.history.take_wanted(), Some(id.clone()));
    // Typed text never carries the mark.
    window.answer(&post(&at("ask"), crate::history::UNDO_MARK));
    assert_ne!(
        asked.try_recv().ok().as_deref(),
        Some(crate::history::UNDO_MARK)
    );
    assert_eq!(
        window
            .answer(&post(&at("memory-forget"), "I use Firefox"))
            .status,
        200
    );
    assert!(window.parts.memory.all().is_empty());
}

#[test]
fn a_backup_is_made_and_opened_in_the_window_after_a_real_press() {
    let (desk, _, window, _) = window();
    let dir = tempfile::tempdir().unwrap();
    desk.world().folder = Some(dir.path().to_path_buf());
    std::fs::write(dir.path().join("memory.md"), "- Mine.\n").unwrap();
    let at = |what: &str| format!("/{}/{what}", window.secret);
    // A space at the end is part of the password.
    let make = json!({"password": "green cows 42 "}).to_string();
    assert_eq!(window.answer(&post(&at("backup-make"), &make)).status, 403);
    desk.now_happens(user(Hand::Key));
    assert_eq!(window.answer(&post(&at("backup-make"), &make)).status, 200);
    let made = std::fs::read_dir(dir.path().join("backups")).unwrap();
    let made = made.flatten().next().unwrap().path();
    let file = BASE64_STANDARD.encode(std::fs::read(made).unwrap());
    let open = |password: &str| {
        let body = json!({"password": password, "file": file}).to_string();
        window.answer(&post(&at("backup-open"), &body)).status
    };
    assert_eq!(open("green cows 42"), 409);
    assert!(!crate::backup::waits(&*desk));
    assert_eq!(open("green cows 42 "), 200);
    assert!(crate::backup::waits(&*desk));
    window.answer(&post(&at("backup-drop"), ""));
    assert!(!crate::backup::waits(&*desk));
    // A backup is bigger than other requests may be.
    let start = |what: &str| post(&at(what), "");
    assert!(window.most(&start("backup-open")) > crate::backup::FILE_AT_MOST);
    assert_eq!(window.most(&start("backup-make")), BIGGEST);
}

#[test]
fn skills_and_keep_in_the_window_need_a_real_press() {
    let (desk, _, mut window, _) = window();
    let dir = tempfile::tempdir().unwrap();
    desk.world().folder = Some(dir.path().to_path_buf());
    window.parts.skills = Arc::new(crate::skills::Skills::new(&*desk));
    let at = |what: &str| format!("/{}/{what}", window.secret);
    let shown = |window: &Window| -> Value {
        serde_json::from_slice(&window.answer(&get(&at("skills"))).body).unwrap()
    };
    let got = shown(&window);
    assert_eq!(got["here"], true);
    assert_eq!(got["skills"].as_array().unwrap().len(), 3);
    assert_eq!(got["waiting"], Value::Null);
    let steps = vec![
        json!({"action": "keys", "keys": "Ctrl+Shift+E"}),
        json!({"action": "click", "name": "Export"}),
    ];
    assert!(window.parts.routines.offer("Figma", "export it", steps));
    let got = shown(&window);
    assert_eq!(got["waiting"]["request"], "export it");
    assert_eq!(got["waiting"]["words"][1], "Click \"Export\"");
    assert_eq!(got["learned"], Value::Null);
    window.parts.skills.offer(crate::skills::Learned {
        name: "Blender".into(),
        app: "blender".into(),
        guide: "## Menu: File\n- Save".into(),
        count: 1,
    });
    assert_eq!(shown(&window)["learned"]["name"], "Blender");
    let on = r#"{"id":"figma","on":true}"#;
    for (what, body) in [
        ("routine-keep", ""),
        ("skill-on", on),
        ("taste-save", "Poppins"),
        ("skill-delete", "figma"),
        ("guide-keep", ""),
        ("skill-file", "{}"),
        ("skill-file-add", ""),
        ("skill-file-make", "figma"),
    ] {
        assert_eq!(window.answer(&post(&at(what), body)).status, 403, "{what}");
    }
    assert!(window.parts.routines.find("figma", "export it").is_none());

    assert!(window.parts.skills.waiting().is_some());

    desk.now_happens(user(Hand::Key));
    assert_eq!(window.answer(&post(&at("guide-keep"), "")).status, 200);
    assert_eq!(window.answer(&post(&at("guide-keep"), "")).status, 409);
    window.parts.skills.delete("blender").unwrap();
    assert_eq!(window.answer(&post(&at("routine-keep"), "")).status, 200);
    assert_eq!(window.answer(&post(&at("routine-keep"), "")).status, 404);
    assert!(window.parts.routines.find("figma", "export it").is_some());
    assert_eq!(window.answer(&post(&at("skill-on"), on)).status, 200);
    // A skill from a file: shown first, added only on Add, and off.
    let file = r#"{"mikuda_skill":1,"name":"Zed","apps":["zed"],"guide":"Zed.",
        "steps":[{"app":"zed","request":"save","steps":[{"action":"keys","keys":"Ctrl+S"}]}]}"#;
    assert_eq!(window.answer(&post(&at("skill-file"), "{}")).status, 409);
    assert_eq!(window.answer(&post(&at("skill-file"), file)).status, 200);
    let got = shown(&window);
    assert_eq!(got["incoming"]["recipes"][0]["words"][0], "Press Ctrl+S");
    assert!(!got["skills"].to_string().contains("Zed"));
    assert_eq!(window.answer(&post(&at("skill-file-add"), "")).status, 200);
    assert_eq!(window.answer(&post(&at("skill-file-add"), "")).status, 409);
    let got = shown(&window);
    let zed = got["skills"].as_array().unwrap().last().unwrap();
    assert_eq!(
        (&zed["on"], &zed["recipes"][0]["skill"]),
        (&json!(false), &json!("zed"))
    );
    // Deleted: its steps go too.
    assert_eq!(window.answer(&post(&at("skill-delete"), "zed")).status, 200);
    assert_eq!(window.parts.routines.count(), 1);
    let got = shown(&window);
    let figma = &got["skills"][0];
    assert_eq!(figma["on"], true);
    assert_eq!(figma["recipes"][0]["request"], "export it");
    assert_eq!(
        window
            .answer(&post(&at("taste-save"), "my password is x"))
            .status,
        409
    );
    assert_eq!(
        window.answer(&post(&at("taste-save"), "Poppins")).status,
        200
    );
    assert_eq!(shown(&window)["taste"], "Poppins");
    assert_eq!(
        window.answer(&post(&at("skill-delete"), "../figma")).status,
        409
    );
    assert_eq!(
        window.answer(&post(&at("skill-delete"), "figma")).status,
        200
    );
    let got = shown(&window);
    assert_eq!(got["skills"].as_array().unwrap().len(), 2);
    // Its steps stay, under other apps.
    assert_eq!(got["others"][0]["request"], "export it");
}

#[test]
fn voice_id_is_changed_only_after_a_real_press() {
    let (desk, _, guard) = rig();
    let _dir = crate::voice::who::tests::install(&desk);
    let system: Arc<dyn System> = desk.clone();
    let controls = Arc::new(Controls::for_tests(system.clone(), true, true));
    let late = crate::voice::Late::default();
    late.put(&controls);
    let parts = Parts {
        panel: Panel::new(system.clone()),
        system,
        guard: guard.clone(),
        ask: Mutex::new(None),
        controls: late,
        jobs: None,
        web: crate::web::Web::new(guard.clone()),
        photoshop: crate::photoshop::Photoshop::new(guard.clone()),
        figma: Default::default(),
        news: Default::default(),
        small: Default::default(),
        brains: false,
        history: Arc::new(History::none()),
        trail: Arc::new(crate::trail::Trail::none()),
        routines: Arc::new(Routines::none()),
        skills: Arc::new(crate::skills::Skills::none()),
        memory: Arc::new(crate::memory::Memory::none()),
        life: crate::life::Life::for_test(),
        answer_only: Arc::default(),
        showing: Arc::default(),
        quit: Arc::default(),
    };
    let window = Window::new(parts, PORT);
    let at = format!("/{}/voice-id", window.secret);
    let send = |what: &str| window.answer(&post(&at, what)).status;
    crate::voice::who::tests::learn(&controls.id);
    controls.id.turn(true).unwrap();
    for what in ["off", "delete", "learn", "add"] {
        assert_eq!(send(what), 403, "{what}");
    }
    assert!(controls.id.on() && controls.id.learned() && !controls.id.learning());

    desk.now_happens(user(Hand::Key));
    assert_eq!(send("off"), 200);
    assert!(!controls.id.on());
    assert_eq!(send("on"), 200);
    assert_eq!(send("add"), 200);
    let state = window.answer(&get(&format!("/{}/state", window.secret)));
    let state: Value = serde_json::from_slice(&state.body).unwrap();
    assert_eq!(state["voice"]["id"]["learning"]["of"], 3);
    assert_eq!(send("cancel"), 200);
    assert!(!controls.id.learning());
    assert_eq!(send("nonsense"), 404);
    assert_eq!(send("delete"), 200);
    assert!(!controls.id.on() && !controls.id.learned());
    assert_eq!(send("on"), 409);
    // Not while Mikuda works.
    guard.begin(crate::guard::Source::User).unwrap();
    assert_eq!(send("learn"), 409);
}

#[test]
fn background_is_chosen_with_a_real_press_and_puts_the_add_on_down() {
    let (desk, _, window, _) = window();
    let dir = tempfile::tempdir().unwrap();
    desk.world().folder = Some(dir.path().to_owned());
    let at = |what: &str| format!("/{}/{what}", window.secret);
    let state =
        || -> Value { serde_json::from_slice(&window.answer(&get(&at("state"))).body).unwrap() };
    for (what, body) in [("way", "background"), ("addon-show", "")] {
        assert_eq!(window.answer(&post(&at(what), body)).status, 403, "{what}");
    }
    assert!(desk.world().helpers.is_empty());
    assert_eq!(state()["addOn"]["asked"], false);

    for _ in 0..2 {
        desk.now_happens(user(Hand::Key));
        assert_eq!(window.answer(&post(&at("way"), "background")).status, 200);
    }
    let now = state();
    assert_eq!(now["way"], "background");
    assert_eq!(now["addOn"]["asked"], true);
    assert_eq!(now["addOn"]["ready"], false);
    let notes = window.story.since(0);
    let told = notes.iter().filter(|line| line.text == FIRST_BACKGROUND);
    assert_eq!(told.count(), 1, "told once");

    // Where it is not built, it cannot be chosen.
    assert_eq!(window.answer(&post(&at("way"), "do")).status, 200);
    desk.world().abilities.browse = false;
    assert_eq!(window.answer(&post(&at("way"), "background")).status, 409);
    assert_eq!(state()["way"], "do");
}

#[test]
fn the_settings_pages_open_even_before_any_real_press_was_seen() {
    let (desk, _, window, _) = window();
    let at = |what: &str| format!("/{}/{what}", window.secret);
    // No real hand pressed anything: this is the way out of that.
    assert_eq!(
        window.answer(&post(&at("microphone-settings"), "")).status,
        200
    );
    assert_eq!(desk.world().opened_microphone_settings, 1);
    // Other buttons still wait for a real press.
    assert_eq!(window.answer(&post(&at("ask"), "hello")).status, 403);
}

#[test]
fn local_models_need_a_real_press_and_say_what_is_wrong() {
    let (desk, _, window, _) = window();
    let dir = tempfile::tempdir().unwrap();
    desk.world().folder = Some(dir.path().to_owned());
    let at = |what: &str| format!("/{}/{what}", window.secret);
    let all = [
        ("local-download", "local-small"),
        ("local-remove", "local-small"),
        ("local-use", "local-small"),
        ("local-own", "/not/there.gguf"),
    ];
    for (what, body) in all {
        assert_eq!(window.answer(&post(&at(what), body)).status, 403, "{what}");
    }
    let setup: Value = serde_json::from_slice(&window.answer(&get(&at("setup"))).body).unwrap();
    assert_eq!(setup["local"]["models"].as_array().unwrap().len(), 3);
    assert_eq!(setup["local"]["engine"]["offered"], false);
    desk.now_happens(user(Hand::Key));
    // This window has no brains, so nothing can be made the brain.
    assert_eq!(
        window.answer(&post(&at("local-use"), "local-small")).status,
        404
    );
    let answer = window.answer(&post(&at("local-download"), "unknown"));
    assert_eq!(answer.status, 409);
    assert_eq!(
        window.answer(&post(&at("local-stop"), "unknown")).status,
        200
    );
}

#[test]
fn the_designer_joins_when_a_design_skill_is_on_and_signs_its_answers() {
    let (desk, _, mut window, _) = window();
    let dir = tempfile::tempdir().unwrap();
    desk.world().folder = Some(dir.path().to_path_buf());
    window.parts.skills = Arc::new(crate::skills::Skills::new(&*desk));
    let at = |what: &str| format!("/{}/{what}", window.secret);
    let got = |what: &str| -> Value {
        serde_json::from_slice(&window.answer(&get(&at(what))).body).unwrap()
    };
    let experts = |got: Value| got["experts"].clone();
    assert_eq!(experts(got("agents")), json!([]), "only Mikuda at first");
    window.parts.skills.turn("google-sheets", true).unwrap();
    assert_eq!(experts(got("agents")), json!([]), "not a design skill");
    window.parts.skills.turn("figma", true).unwrap();
    assert_eq!(got("agents")["lead"], "Head of Design");
    assert_eq!(experts(got("agents"))[0]["name"], "Figgy");
    assert_eq!(experts(got("agents"))[0]["kind"], 1);

    window.story.add(Who::You, "make one like this", None);
    window.parts.panel.agent("Figgy");
    window
        .story
        .answered(Some("Figgy"), "Ready.", Duration::ZERO, String::new());
    let state = got("state?after=0");
    assert_eq!(state["agent"], "Figgy");
    let lines: Vec<(Value, Value, Value)> = state["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| {
            (
                line["chat"].clone(),
                line["by"].clone(),
                line["link"].clone(),
            )
        })
        .collect();
    let (mikuda, design) = (json!("mikuda"), json!("design"));
    assert_eq!(
        lines,
        [
            (mikuda.clone(), Value::Null, Value::Null),
            (mikuda, Value::Null, design.clone()),
            (design.clone(), Value::Null, Value::Null),
            (design.clone(), Value::Null, Value::Null),
            (design, json!("Figgy"), Value::Null),
        ]
    );
    assert_eq!(state["lines"][1]["text"], "Gave this to @Head of Design.");
    window.parts.panel.agent("Figgy");
    assert_eq!(got("state?after=5")["lines"], json!([]), "said once");

    let face = |name: &str| window.answer(&get(&at(&format!("face/{name}"))));
    let all = [
        "idle",
        "bare-idle",
        "designer-idle",
        "bare-expert-0-idle",
        "bare-expert-1-idle",
        "own-0-idle",
        "own-0-working",
        "own-1-idle",
    ]
    .map(|name| {
        let picture = face(name);
        assert_eq!(picture.status, 200, "{name}");
        picture.body
    });
    let different: std::collections::BTreeSet<_> = all.iter().collect();
    assert_eq!(different.len(), all.len());
    assert_eq!(face("designer-").status, 404);
    assert_eq!(face("own-x-idle").status, 404);
    assert_eq!(face("own-3-idle").kind, "image/svg+xml");
}

#[test]
fn photoshop_is_tested_and_gets_pictures_only_after_a_real_press() {
    let (desk, _, window, _) = window();
    let dir = tempfile::tempdir().unwrap();
    desk.world().folder = Some(dir.path().to_path_buf());
    let at = |what: &str| format!("/{}/{what}", window.secret);
    let mut picture = vec![0xff, 0xd8, 0xff];
    // Bigger than any other request may be.
    picture.resize(60 * 1024, 7);
    let body = json!({"name": "../My logo!.JPG", "data": BASE64_STANDARD.encode(&picture)});
    let body = body.to_string();
    for (what, body) in [
        ("photoshop-get", ""),
        ("photoshop-test", ""),
        ("photoshop-file", body.as_str()),
        ("photoshop-file-remove", "My-logo.jpg"),
        ("photoshop-folder", ""),
        ("photoshop-yes", "on"),
    ] {
        assert_eq!(window.answer(&post(&at(what), body)).status, 403, "{what}");
    }
    desk.now_happens(user(Hand::Key));
    // No skill, so no test.
    assert_eq!(window.answer(&post(&at("photoshop-test"), "")).status, 409);
    let added = window.answer(&post(&at("photoshop-file"), &body));
    assert_eq!((added.status, added.body), (200, b"My-logo.jpg".to_vec()));
    let again = window.answer(&post(&at("photoshop-file"), &body));
    assert_eq!(again.body, b"My-logo-2.jpg".to_vec());
    let wrong = json!({"name": "a.png", "data": BASE64_STANDARD.encode(b"#!/bin/sh")});
    let wrong = window.answer(&post(&at("photoshop-file"), &wrong.to_string()));
    assert_eq!(wrong.status, 409);
    for (path, status) in [
        (at("taste-save"), 413),
        ("/wrong/photoshop-file".into(), 413),
    ] {
        assert_eq!(window.answer(&post(&path, &body)).status, status, "{path}");
    }
    let got: Value = serde_json::from_slice(&window.answer(&get(&at("photoshop"))).body).unwrap();
    assert_eq!(got["files"], json!(["My-logo-2.jpg", "My-logo.jpg"]));
    assert_eq!(got["on"], false);
    assert_eq!(got["skill"]["here"], false, "so Get is shown");
    assert_eq!(got["yes"], false, "Yes is never pressed at first");
    for (said, on) in [("on", true), ("off", false)] {
        assert_eq!(window.answer(&post(&at("photoshop-yes"), said)).status, 200);
        assert_eq!(window.parts.photoshop.view()["yes"], on);
    }
    for (name, status) in [("../../settings.toml", 409), ("My-logo.jpg", 200)] {
        let gone = window.answer(&post(&at("photoshop-file-remove"), name));
        assert_eq!(gone.status, status, "{name}");
    }
}

#[test]
fn the_window_shows_what_the_ai_saw_and_keeps_the_users_private_names() {
    let (desk, _, window, _) = window();
    let folder = tempfile::tempdir().unwrap();
    desk.world().folder = Some(folder.path().into());
    let at = |what: &str| format!("/{}/{what}", window.secret);
    let sight =
        || -> Value { serde_json::from_slice(&window.answer(&get(&at("sight"))).body).unwrap() };
    assert!(sight()["picture"].is_null());
    assert_eq!(window.answer(&get(&at("sight-picture"))).status, 404);
    window.parts.guard.eyes.sent_picture(&*desk, &[1, 2, 3]);
    assert!(sight()["picture"].is_u64());
    let picture = window.answer(&get(&at("sight-picture?1")));
    assert_eq!((picture.status, picture.body), (200, vec![1, 2, 3]));

    // Only by the user's own press.
    let names = post(&at("private-names"), "My Diary, x, acme.example");
    assert_eq!(window.answer(&names).status, 403);
    desk.now_happens(user(Hand::Key));
    assert_eq!(window.answer(&names).status, 200);
    assert_eq!(sight()["names"], "my diary, acme.example");
}

#[test]
fn my_day_and_the_book_of_you_change_only_by_a_real_press() {
    let (desk, _, window, _) = window();
    let at = |what: &str| format!("/{}/{what}", window.secret);
    let posts = [
        ("task-add", "finish the banner by Friday"),
        ("daily-on", "x"),
        ("daily-forget", "x"),
        ("you-pick", "0\nfirst"),
        ("you-keep", "x\nI like green"),
        ("you-up", "colours"),
        ("you-clear", ""),
    ];
    for (what, body) in posts {
        assert_eq!(window.answer(&post(&at(what), body)).status, 403, "{what}");
    }
    assert!(window.parts.life.you.book().known.is_empty());
    desk.now_happens(user(Hand::Key));
    // The clock and the step up have their own rules after the press.
    assert_eq!(window.answer(&post(&at("daily-on"), "x")).status, 409);
    assert_eq!(window.answer(&post(&at("you-up"), "colours")).status, 409);
    let day = window.answer(&get(&at("day")));
    assert_eq!(day.status, 200);
    let you = window.answer(&get(&at("you")));
    assert!(
        String::from_utf8(you.body)
            .unwrap()
            .contains("dark backgrounds")
    );
}

#[test]
fn the_language_and_the_name_change_only_by_a_real_press() {
    let (desk, _, window, _) = window();
    let dir = tempfile::tempdir().unwrap();
    desk.world().folder = Some(dir.path().to_owned());
    let at = |what: &str| format!("/{}/{what}", window.secret);
    let words = || {
        let answer = window.answer(&get(&at("words")));
        serde_json::from_slice::<Value>(&answer.body).unwrap()
    };
    for (what, body) in [("my-name", "Boss"), ("way-show", "")] {
        assert_eq!(window.answer(&post(&at(what), body)).status, 403, "{what}");
    }
    assert_eq!(window.answer(&post(&at("language"), "bangla")).status, 403);
    assert_eq!(words()["name"], Value::Null);
    assert_eq!(words()["bangla"], false);
    desk.now_happens(user(Hand::Key));
    assert_eq!(window.answer(&post(&at("my-name"), "Boss")).status, 200);
    assert_eq!(words()["name"], "Boss");
}

#[test]
fn the_phone_may_control_only_after_a_real_press_and_only_with_the_screen() {
    let (desk, _, window, _) = window();
    let dir = tempfile::tempdir().unwrap();
    desk.world().folder = Some(dir.path().to_owned());
    let say = |what: &str, body: &str| {
        let answer = window.answer(&post(&format!("/{}/{what}", window.secret), body));
        answer.status
    };
    let on = |name: &str| settings::on(&*desk, name) == Some(true);
    assert_ne!(say("cloud-screen", "on"), 200);
    assert_ne!(say("cloud-control", "on"), 200);
    desk.now_happens(user(Hand::Press {
        on_mikuda: true,
        at: (1, 1),
    }));
    assert_eq!(
        say("cloud-control", "on"),
        409,
        "who cannot see cannot steer"
    );
    assert_eq!(say("cloud-screen", "on"), 200);
    assert_eq!(say("cloud-control", "on"), 200);
    assert!(on("cloud_screen") && on("cloud_control"));
    // Without the one there is not the other.
    assert_eq!(say("cloud-screen", "off"), 200);
    assert!(!on("cloud_screen") && !on("cloud_control"));
}

#[test]
fn another_computer_is_opened_and_steered_only_by_a_real_hand() {
    let (desk, _, window, _) = window();
    let dir = tempfile::tempdir().unwrap();
    desk.world().folder = Some(dir.path().to_owned());
    let say = |what: &str, body: &str| {
        let answer = window.answer(&post(&format!("/{}/{what}", window.secret), body));
        answer.status
    };
    let on = |name: &str| settings::on(&*desk, name) == Some(true);
    let tap = json!({"id": 1, "words": [{"tap": [0, 0], "on": 1}]}).to_string();
    let moves = json!({"id": 1, "words": [{"move": [0, 0], "on": 1}]}).to_string();
    for (what, body) in [
        ("cloud-pc-screen", "on"),
        ("cloud-pc-control", "on"),
        ("cloud-visit", "shop"),
        ("visit-say", tap.as_str()),
    ] {
        assert_eq!(say(what, body), 403, "{what}");
    }
    // A program, such as the phone's own touch here, is no hand.
    desk.now_happens(crate::pretend::Happens::Hand(
        crate::guard::Whose::Program,
        Hand::Key,
    ));
    assert_eq!(say("visit-say", &tap), 403);
    assert_eq!(say("visit-say", &moves), 409, "nothing is open");
    desk.now_happens(user(Hand::Key));
    assert_eq!(say("visit-say", &tap), 409, "nothing is open");
    assert_eq!(say("visit-say", "x"), 400);
    assert_eq!(say("cloud-visit", "shop"), 409, "there is no cloud");
    assert_eq!(desk.world().asked_you, 0);
    assert_eq!(say("cloud-pc-control", "on"), 409, "first to see");
    assert_eq!(say("cloud-pc-screen", "on"), 200);
    assert_eq!(say("cloud-pc-control", "on"), 200);
    assert!(on("cloud_pc_screen") && on("cloud_pc_control"));
    assert!(!on("cloud_screen") && !on("cloud_control"), "not the phone");
    assert_eq!(say("cloud-pc-screen", "off"), 200);
    assert!(!on("cloud_pc_screen") && !on("cloud_pc_control"));
}

#[test]
fn files_are_shared_only_by_a_real_press_and_full_control_goes_with_it() {
    let (desk, _, mut window, _) = window();
    let dir = tempfile::Builder::new().prefix("bridge").tempdir();
    let dir = dir.unwrap();
    let room = std::fs::canonicalize(dir.path()).unwrap();
    desk.world().folder = Some(room.join("data"));
    std::fs::create_dir_all(room.join("data")).unwrap();
    std::fs::create_dir_all(room.join("Bills")).unwrap();
    let timers = Arc::new(crate::instant::timers::Timers::new(desk.clone()));
    window.parts.life = Arc::new(crate::life::Life::new(desk.clone(), timers));
    let say = |what: &str, body: &str| {
        let answer = window.answer(&post(&format!("/{}/{what}", window.secret), body));
        answer.status
    };
    let kept = |name: &str| settings::get(&*desk, name);
    for (what, body) in [
        ("cloud-share", "all"),
        ("cloud-share-full", "on"),
        ("cloud-share-folder", "{}"),
        ("cloud-files", "{}"),
        ("cloud-files-bring", "{}"),
        ("cloud-files-send", "{}"),
    ] {
        assert_eq!(say(what, body), 403, "{what}");
    }
    desk.now_happens(user(Hand::Press {
        on_mikuda: true,
        at: (1, 1),
    }));
    assert_eq!(say("cloud-share-full", "on"), 409, "nothing is shared");
    let folder = |name: &str| json!({"path": room.join(name), "on": true}).to_string();
    let answer = window.answer(&post(
        &format!("/{}/cloud-share-folder", window.secret),
        &folder("Bills"),
    ));
    assert_eq!(
        answer.status,
        200,
        "{}",
        String::from_utf8_lossy(&answer.body)
    );
    assert_eq!(say("cloud-share-folder", &folder("data")), 409, "its own");
    assert_eq!(say("cloud-share-folder", &folder("none")), 409);
    assert_eq!(say("cloud-share", "folders"), 200);
    assert_eq!(say("cloud-share-full", "on"), 200);
    assert!(kept("files_folders").unwrap().contains("Bills"));
    assert_eq!(
        say("cloud-files", r#"{"op": "put"}"#),
        404,
        "not by the page"
    );
    assert_eq!(say("cloud-share", "off"), 200);
    assert_eq!((kept("files_share"), kept("files_full")), (None, None));
    // In private mode only the way back works.
    settings::set(&*desk, &[("private", Some("true".into()))]).unwrap();
    assert_eq!(say("cloud-share", "all"), 409);
    assert_eq!(say("cloud-share", "off"), 200);
}

#[test]
fn a_helpers_list_changes_only_by_a_real_press() {
    let (desk, _, window, _) = window();
    let at = |what: &str| format!("/{}/{what}", window.secret);
    let form = r#"{"id": "x", "job": "a", "sites": "a.example"}"#;
    for (what, body) in [("team-save", form), ("team-drop", "x"), ("team-seen", "x")] {
        assert_eq!(window.answer(&post(&at(what), body)).status, 403, "{what}");
    }
    desk.now_happens(user(Hand::Key));
    assert_eq!(window.answer(&post(&at("team-save"), form)).status, 409);
    let agents = window.answer(&get(&at("agents")));
    let agents: Value = serde_json::from_slice(&agents.body).unwrap();
    assert_eq!(
        (&agents["helpers"], &agents["branches"]),
        (&json!([]), &json!([]))
    );
}

#[test]
fn what_waits_to_be_sent_goes_out_once_and_only_after_a_real_press() {
    let (desk, _, mut window, _) = window();
    let dir = tempfile::tempdir().unwrap();
    desk.world().folder = Some(dir.path().to_owned());
    let timers = Arc::new(crate::instant::timers::Timers::new(desk.clone()));
    let life = Arc::new(crate::life::Life::new(desk.clone(), timers));
    window.parts.life = life.clone();
    let at = |what: &str| format!("/{}/{what}", window.secret);
    let send = |what: &str, body: &str| window.answer(&post(&at(what), body)).status;
    let data = json!({"phone": "+8801711000000", "body": "On my way"});
    let to = ("Mina +8801711000000", "");
    let item = life.apps.outbox.put("whatsapp", to, "On my way", data, 5);
    let id = item.unwrap().id;
    let mina = r#"{"name": "Mina", "phone": "+8801711000000"}"#;
    let all = [
        ("send-go", id.as_str()),
        ("send-no", &id),
        ("person-save", mina),
        ("power-ask", r#"{"app": "gmail"}"#),
        ("power-give", ""),
        ("app-off", "gmail"),
    ];
    for (what, body) in all {
        assert_eq!(send(what, body), 403, "{what}");
    }
    let view =
        || -> Value { serde_json::from_slice(&window.answer(&get(&at("apps"))).body).unwrap() };
    assert_eq!(view()["out"][0]["words"], "On my way");
    assert_eq!(view()["people"], json!([]));

    desk.now_happens(user(Hand::Key));
    assert_eq!(send("person-save", mina), 200);
    let person = view()["people"][0]["id"].as_str().unwrap().to_owned();
    // The user changed the words, then pressed Send. The second press does
    // nothing more.
    assert_eq!(send("send-go", &format!("{id}\nI am here")), 200);
    assert_eq!(send("send-go", &id), 409);
    let opened = format!("{:?}", desk.world().opened);
    assert_eq!(opened.matches("wa.me").count(), 1);
    assert!(
        opened.contains("I%20am%20here") || opened.contains("I+am+here"),
        "{opened}"
    );
    // A power needs the sentence first, and time to read it.
    assert_eq!(send("power-give", ""), 409);
    let ask = json!({"app": "whatsapp", "people": [person], "a_day": 3}).to_string();
    let said = window.answer(&post(&at("power-ask"), &ask));
    assert!(String::from_utf8_lossy(&said.body).contains("only to Mina, and at most 3 a day"));
    assert_eq!(send("power-give", ""), 409, "a double click");
    assert!(life.apps.powers.all().is_empty());
    assert_eq!(send("app-nonsense", ""), 404);
    // No key and no secret is in what the page gets.
    assert!(!view().to_string().contains("secret"));
}

/// The real page of a pretend Mikuda with things in every list, for looking
/// at. `/tmp/mikuda-look` gets its address; it ends when that file is gone.
#[test]
#[ignore = "for looking at the page"]
fn a_page_to_look_at() {
    use crate::{life::team::Helper, reach::Keys};
    let dir = tempfile::tempdir().unwrap();
    let (desk, _, mut window, _) = window();
    desk.world().folder = Some(dir.path().to_owned());
    // Without the voice files, as after a setup that skipped them.
    if std::env::var_os("LOOK_NO_VOICE").is_some() {
        desk.world().knows_voices = true;
        desk.world().input_allowed = Some(false);
    }
    if std::env::var_os("LOOK_SETUP").is_none() {
        settings::set(&*desk, &[("setup", Some("done".into()))]).unwrap();
    }
    if let Ok(language) = std::env::var("LOOK_LANGUAGE") {
        settings::set(&*desk, &[("language", Some(language))]).unwrap();
    }
    let timers = Arc::new(crate::instant::timers::Timers::new(desk.clone()));
    let mut life = crate::life::Life::new(desk.clone(), timers);
    if std::env::var_os("LOOK_CLOUD").is_some() {
        use crate::apps::wire::pretend::{Pretended, json as says};
        let wire = Pretended::new(|ask| {
            let what = ask.url.rsplit('/').next().unwrap();
            says(
                200,
                match what {
                    "now" => {
                        json!({"pc": true, "asks": 12, "limit": 100, "version": 6, "me": "owner", "ring": 0,
                        "computers": [
                            {"id": "owner", "name": "Mac", "kind": "mac", "on": true},
                            {"id": "b", "name": "Shop PC", "kind": "windows", "on": true, "files": true, "seen": true, "steered": true},
                            {"id": "c", "name": "Old laptop", "kind": "linux", "on": false}]})
                    }
                    "devices" => {
                        let seen = 1_790_000_000_000_u64;
                        json!({"devices": [
                            {"id": "owner", "name": "Mac", "kind": "mac", "seen": seen, "on": true, "me": true, "place": 1, "setter": true},
                            {"id": "b", "name": "Shop PC", "kind": "windows", "seen": seen, "on": true, "place": 2},
                            {"id": "a", "name": "Pixel", "kind": "phone", "seen": seen}]})
                    }
                    "new" => json!({"code": "a".repeat(32), "minutes": 10}),
                    _ => json!({}),
                },
            )
        });
        let on = Some("https://mikuda-home.me.workers.dev".into());
        settings::set(
            &*desk,
            &[
                ("cloud", on),
                ("cloud_ais", Some("DEEPSEEK".into())),
                ("cloud_screen", Some("true".into())),
                ("cloud_control", Some("true".into())),
                ("cloud_pc_screen", Some("true".into())),
                ("files_share", Some("folders".into())),
                (
                    "files_folders",
                    Some(r#"["/Users/me/Documents/Bills"]"#.into()),
                ),
                ("files_full", Some("true".into())),
            ],
        )
        .unwrap();
        let keys = r#"{"owner": "x", "token": "t"}"#;
        desk.world().secrets.push(("own-cloud".into(), keys.into()));
        life.cloud = Arc::new(crate::cloud::Cloud::with(desk.clone(), Arc::new(wire)));
        let link = life.cloud.link().unwrap().to_string();
        std::fs::write("/tmp/mikuda-link", link).unwrap();
    }
    let life = Arc::new(life);
    let day = Moment { day: 100, secs: 0 };
    life.duties
        .add("fill my sales sheet every day at 10 am", day)
        .unwrap();
    life.duties.add("check the shop orders", day).unwrap();
    life.duties.ran("check the shop orders", "finished");
    life.duties.look(Moment {
        day: 100,
        secs: 36_060,
    });
    let keys = Keys {
        sites: vec!["admin.shop.example".into(), "mail.example.com".into()],
        folders: vec!["/Users/me/Documents/Bills".into()],
    };
    let team = &life.team;
    for (name, job, group) in [
        ("Orla", "Check new orders and say what needs me.", "Shop"),
        ("Finn", "Write short posts for the shop.", "Shop"),
        ("Dot", "Look up prices.", ""),
    ] {
        let helper = Helper {
            name: name.into(),
            job: job.into(),
            keys: keys.clone(),
            group: group.into(),
            ..Default::default()
        };
        team.add_helper(helper).unwrap();
    }
    let workers = [("Orders", "Look at orders."), ("Writer", "Write posts.")];
    let (branch, _) = team
        .add_branch(
            "Acorn",
            keys,
            "# Acorn\n\n## What this is\nA small shop.",
            &workers,
        )
        .unwrap();
    team.asked(&branch.id, 20_000, 12, 48_000);
    let waits = ["Publish the post".to_string()];
    team.left(&team.named("Acorn").unwrap(), &waits);
    let now = Moment::now(&*desk).unwrap();
    let ask = crate::life::tasks::understand("add: finish the banner by Friday", now.day).unwrap();
    let _ = life.tasks.handle(ask, now, &Default::default());
    let rafi = json!({"name": "Rafi Khan", "mail": "rafi@x.example", "phone": "+8801711000000", "style": "short and friendly"});
    let rafi = life.people.set(&rafi).unwrap();
    life.people.line(&rafi, "Likes blue logos", false).unwrap();
    life.people
        .line(&rafi, "Usual file: Price list.pdf", true)
        .unwrap();
    life.people.suggest("Tuli", "tuli@x.example");
    settings::set(
        &*desk,
        &[
            ("apps", Some("gmail,notion".into())),
            ("apps_change", Some("gmail".into())),
        ],
    )
    .unwrap();
    life.apps
        .powers
        .give("whatsapp", vec![rafi.clone()], 5)
        .unwrap();
    let words = "Hi Rafi,\n\nthe logo is ready. When do you need it?";
    let data = json!({"to": "rafi@x.example", "subject": "The logo", "body": words, "file_name": "logo.png"});
    life.apps
        .outbox
        .put(
            "gmail",
            ("Rafi Khan <rafi@x.example>", &rafi),
            words,
            data,
            now.day,
        )
        .unwrap();
    let plan = "NAME: Goat milk\n1 | write | Two posts | -\n2 | design | A square banner with the best post | 1";
    let (name, parts) = crate::life::projects::plan(plan, |_| None).unwrap();
    let work = life
        .projects
        .begin("a campaign for goat milk", &name, parts, now.day)
        .unwrap();
    life.projects
        .part(&work.id, 1, |part| {
            part.state = crate::life::projects::State::Waits;
            part.result = "A square banner, warm colours, with the words: Fresh milk!".into();
            part.doubts = vec!["The size was not given".into()];
        })
        .unwrap();
    let card = life
        .dash
        .set("", "New orders", "how many new orders today?", "auto")
        .unwrap();
    for many in [4, 7, 6, 9, 12] {
        let text = format!("NUMBER: {many} | new orders\nITEM: Rina | 2 bags\nITEM: Tom | 1 bag");
        life.dash
            .ran(&card, Ok(crate::life::dash::read(&text, "12 9 6 7 4")), now);
    }
    let price = life
        .dash
        .set("", "Feed price", "price of goat feed each day", "chart")
        .unwrap();
    let text = "POINT: Mon | 38\nPOINT: Tue | 41\nPOINT: Wed | 40\nPOINT: Thu | 44";
    life.dash
        .ran(&price, Ok(crate::life::dash::read(text, "38 41 40")), now);
    life.dash
        .ran(&price, Err("The page asked to sign in.".into()), now);
    for name in ["open", "projects", "ai"] {
        life.dash.add_live(name).unwrap();
    }
    let clock = desk.world().calendar;
    life.left.heard(
        "Claude Code",
        &[crate::brain::left::Limit {
            minutes: Some(300),
            used: Some(62.0),
            resets: Some(clock.cast_signed() + 5000),
        }],
        clock,
    );
    let mut use_of_ai = crate::brain::times::HEAD.to_owned();
    for (day, brain, model) in [
        (12, "claude-code", "sonnet"),
        (13, "claude-code quick", "haiku"),
        (14, "openrouter", "openai/gpt-6-luna"),
        (14, "openrouter", "somebody/new"),
        (15, "claude-code", "sonnet"),
    ] {
        use_of_ai += &format!(
            "2027-01-{day} 06:00:00,{brain},\"x\",1.0,5.0,3,finished,,,52000,900,{model},40000,\n"
        );
    }
    std::fs::write(dir.path().join(crate::brain::times::FILE), use_of_ai).unwrap();
    window.parts.life = life;
    let story = window.story.clone();
    story.add(Who::You, "Orla, are there new orders?", None);
    story.lead_to(&team_chat(&window, "Orla"), "Gave this to @Orla.");
    let orla = team_chat(&window, "Orla");
    for (who, text) in [
        (Who::You, "are there new orders?"),
        (
            Who::Mikuda,
            "2 new orders came in the night. One has no phone number.",
        ),
    ] {
        story.say_in(&orla, (who == Who::Mikuda).then_some("Orla"), who, text);
    }
    story.add(Who::You, "Bring the invoice PDF from my Shop PC", None);
    story.add(Who::Mikuda, "I bring it.", Some(ms(300)));
    let here = "invoice May.pdf is here, from Shop PC. It is in Downloads, Mikuda.";
    story.file(here, "invoice May.pdf", "Shop PC");
    story.add(Who::Shown, "I showed you how. Shall I do it?", None);
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    window.port = port;
    std::fs::write("/tmp/mikuda-look", format!("{port} {}", window.secret)).unwrap();
    let until = std::time::Instant::now() + Duration::from_secs(90);
    listener.set_nonblocking(true).unwrap();
    while std::path::Path::new("/tmp/mikuda-look").exists() && std::time::Instant::now() < until {
        let Ok((mut stream, _)) = listener.accept() else {
            std::thread::sleep(Duration::from_millis(10));
            continue;
        };
        stream.set_nonblocking(false).unwrap();
        let mut asked = [0; 4096];
        let mut count = std::io::Read::read(&mut stream, &mut asked).unwrap_or(0);
        // A browser may send what it posts after the rest.
        let whole = |asked: &[u8]| {
            let text = String::from_utf8_lossy(asked).to_lowercase();
            let Some((head, body)) = text.split_once("\r\n\r\n") else {
                return false;
            };
            let length = head.split("content-length: ").nth(1);
            let length = length.and_then(|rest| rest.lines().next()?.trim().parse().ok());
            body.len() >= length.unwrap_or(0)
        };
        while !whole(&asked[..count]) {
            match std::io::Read::read(&mut stream, &mut asked[count..]) {
                Ok(more) if more > 0 => count += more,
                _ => break,
            }
        }
        // Each click of the browser is a real press here.
        if asked.starts_with(b"POST") {
            desk.now_happens(user(Hand::Key));
        }
        let answer = window.answer(&asked[..count]);
        let head = format!(
            "HTTP/1.1 {} OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            answer.status,
            answer.kind,
            answer.body.len()
        );
        let _ = std::io::Write::write_all(&mut stream, head.as_bytes());
        let _ = std::io::Write::write_all(&mut stream, &answer.body);
    }
}

fn team_chat(window: &Window, name: &str) -> String {
    match window.parts.life.team.named(name).unwrap() {
        crate::life::team::Named::Helper(one) => one.chat(),
        _ => String::new(),
    }
}

/// Some days of use: the task times, files that were made, and what is
/// planned. The pretend clock says 15 January 2027, 10:00, two hours ahead.
fn some_days(desk: &Pretend, parts: &Parts, folder: &std::path::Path) {
    use crate::instant::actions::{Undo, Undone};
    let mut text = crate::brain::times::HEAD.to_owned();
    for day in 1..=14 {
        for n in 0..day % 5 + 1 {
            text += &format!(
                "2027-01-{day:02} 09:0{n}:00,claude-code,\"job {n}, of the \"\"shop\"\"\",1.0,30.5,2,finished,,,{},{},\n",
                9000 + day * 700,
                300 + n
            );
        }
        text += &format!("2027-01-{day:02} 12:00:00,instant,scroll down,,0.4,0,finished,,,,,\n");
    }
    // Late in the evening in UTC is the next day here.
    text += "2027-01-14 23:30:00,codex,a late one,,12.0,1,finished,,,500,40,\n";
    std::fs::write(folder.join(crate::brain::times::FILE), text).unwrap();
    let made = folder.join("Shop reports");
    std::fs::create_dir_all(&made).unwrap();
    for (name, request) in [
        ("orders.csv", "put today's orders in a table"),
        ("poster.png", "make a poster for the sale"),
        ("letter.txt", "write a letter to the landlord"),
    ] {
        let file = made.join(name);
        std::fs::write(&file, "x").unwrap();
        let undo = Undone::new(Undo::Made(vec![file]));
        let entry = crate::history::Entry::new(request, "Made.", "claude-code", "finished", 900);
        parts.history.add(entry.with_undo(Some(undo)));
    }
    let now = Moment::now(desk).unwrap();
    let life = &parts.life;
    life.tasks
        .add("Pay the rent", Some(now.day + 1), Some(17 * 60), now)
        .unwrap();
    life.duties
        .add("Fill my sales sheet every day at 10:30 am", now)
        .unwrap();
    life.timers.remind(ms(2 * 3_600_000), "call Rina");
}

fn looks() -> (Arc<Pretend>, Window, tempfile::TempDir) {
    let (desk, _, mut parts, _) = parts();
    let own = tempfile::tempdir().unwrap();
    desk.world().folder = Some(own.path().to_owned());
    let timers = Arc::new(crate::instant::timers::Timers::new(desk.clone()));
    parts.life = Arc::new(crate::life::Life::new(desk.clone(), timers));
    some_days(&desk, &parts, own.path());
    (desk, Window::new(parts, PORT), own)
}

fn read_from(window: &Window, what: &str) -> Value {
    let answer = window.answer(&get(&format!("/{}/{what}", window.secret)));
    assert_eq!(answer.status, 200);
    serde_json::from_slice(&answer.body).unwrap()
}

#[test]
fn the_numbers_of_usage_are_those_of_the_file() {
    let (_, window, own) = looks();
    let got = read_from(&window, "usage");
    let rows = got["rows"].as_array().unwrap();
    let sum = |name: &str| {
        rows.iter()
            .map(|row| row[name].as_f64().unwrap())
            .sum::<f64>()
    };
    let text = std::fs::read_to_string(own.path().join(crate::brain::times::FILE)).unwrap();
    // Counted by hand from the ends of the lines.
    let (mut read, mut written, mut replies) = (0.0, 0.0, 0.0);
    for line in text.lines().skip(1) {
        let ends: Vec<&str> = line.rsplit(',').collect();
        let number = |at: usize| ends[at].parse::<f64>().unwrap_or(0.0);
        written += number(1);
        read += number(2);
        replies += number(6);
    }
    assert_eq!(sum("tasks") as usize, text.lines().count() - 1);
    assert_eq!(
        (sum("read"), sum("written"), sum("replies")),
        (read, written, replies)
    );
    assert!(read > 0.0 && replies > 0.0);
    // By the day it was here, and with no words of a request.
    assert_eq!(rows[0]["brain"], "codex");
    assert_eq!(rows[0]["day"], got["today"]);
    assert!(!got.to_string().contains("scroll down") && !got.to_string().contains("shop"));
}

#[test]
fn the_calendar_has_each_day_with_what_is_planned() {
    let (_, window, _own) = looks();
    let got = read_from(&window, "calendar");
    let today = got["today"].as_i64().unwrap();
    let on = |day: i64| -> Vec<(String, String, Value)> {
        let all = got["days"].as_array().unwrap().iter();
        all.filter(|one| one["day"] == day)
            .map(|one| {
                let text = |name: &str| one[name].as_str().unwrap().to_owned();
                (text("kind"), text("what"), one["at"].clone())
            })
            .collect()
    };
    let one = |kind: &str, what: &str, at: u32| (kind.to_owned(), what.to_owned(), json!(at));
    let sheet = one("mine", "Fill my sales sheet", 630);
    assert_eq!(
        on(today),
        [sheet.clone(), one("reminder", "call Rina", 720)]
    );
    assert_eq!(
        on(today + 1),
        [sheet.clone(), one("task", "Pay the rent", 1020)]
    );
    assert_eq!(on(today + 30), [sheet]);
    assert!(on(today - 1).is_empty());
}

#[test]
fn made_files_are_listed_and_only_shown_in_their_folder_after_a_real_press() {
    let (desk, window, own) = looks();
    desk.world().drawer = Some(Drawer::kept(own.path()));
    let got = read_from(&window, "library");
    let files = got["files"].as_array().unwrap();
    assert_eq!(files.len(), 3);
    assert_eq!(files[0]["folder"], "Shop reports");
    // The page never learns where they are.
    assert!(!got.to_string().contains(&*own.path().to_string_lossy()));
    let show = |which: &str| {
        let path = format!("/{}/library-show", window.secret);
        window.answer(&post(&path, which)).status
    };
    let id = files[0]["id"].as_str().unwrap();
    assert_ne!(show(id), 200, "no real press");
    desk.now_happens(user(Hand::Key));
    assert_eq!(show(id), 200);
    desk.now_happens(user(Hand::Key));
    assert_eq!(show("nothing 0"), 404);
    // One that was taken away is not listed.
    let name = files[0]["name"].as_str().unwrap();
    std::fs::remove_file(own.path().join("Shop reports").join(name)).unwrap();
    desk.now_happens(user(Hand::Key));
    assert_eq!(show(id), 404);
    let left = read_from(&window, "library");
    assert_eq!(left["files"].as_array().unwrap().len(), 2);
}

/// A name made twice stops the whole page, and no other test here runs it.
#[test]
fn no_name_of_the_page_is_made_twice() {
    let (_, _, window, _) = window();
    let page = window.answer(&get(&format!("/{}", once(&window))));
    let text = String::from_utf8(page.body).unwrap();
    let mut seen = std::collections::HashSet::new();
    for line in text.lines() {
        // The names of the page itself stand at the start of a line.
        let start = ["const ", "let ", "function ", "async function "]
            .iter()
            .find_map(|start| line.strip_prefix(start));
        let Some(rest) = start.filter(|rest| rest.starts_with(|c: char| c.is_alphabetic())) else {
            continue;
        };
        let name: String = rest
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        assert!(seen.insert(name.clone()), "{name} is made twice");
    }
    assert!(seen.len() > 100, "{}", seen.len());
}

#[test]
fn the_planner_and_workflows_change_only_with_a_real_press() {
    let (desk, _, mut parts, _asked) = parts();
    let dir = tempfile::tempdir().unwrap();
    desk.world().folder = Some(dir.path().to_owned());
    let timers = Arc::new(crate::instant::timers::Timers::new(desk.clone()));
    parts.life = Arc::new(crate::life::Life::new(desk.clone(), timers));
    let window = Window::new(parts, PORT);
    let at = |what: &str| format!("/{}/{what}", window.secret);
    let send = |what: &str, body: &str| window.answer(&post(&at(what), body)).status;
    let task = r#"{"what":"Draw the banner"}"#;
    let flow = r#"{"name":"Morning","steps":[{"kind":"think","who":"","what":"say hi"}]}"#;
    for (what, body) in [
        ("plan-save", task),
        ("plan-step", "1\ndone"),
        ("plan-start", "1"),
        ("plan-project", r#"{"name":"Shop"}"#),
        ("plan-project-forget", "1"),
        ("flow-save", flow),
        ("flow-run", "1"),
        ("flow-forget", "1"),
        ("dash-save", r#"{"ask":"new orders"}"#),
        ("dash-live", "ai"),
        ("dash-run", "all"),
        ("dash-forget", "1"),
        ("crew-stop", "1"),
        ("usage-left", ""),
    ] {
        assert_eq!(send(what, body), 403, "{what}");
    }
    desk.now_happens(user(Hand::Key));
    assert_eq!(send("plan-save", task), 200);
    assert_eq!(send("flow-save", flow), 200);
    let life = &window.parts.life;
    let id = life.tasks.all()[0].id.clone();
    assert_eq!(life.flows.all().len(), 1);
    // A card that is carried for ten seconds may still be put down, and
    // nothing else may use that old press.
    desk.sleep(Duration::from_secs(10));
    assert_eq!(send("plan-step", &format!("{id}\ndoing")), 200);
    assert_eq!(send("plan-start", &id), 403);
    assert_eq!(send("plan-save", task), 403);
    desk.sleep(Duration::from_secs(20));
    assert_eq!(send("plan-step", &format!("{id}\ndone")), 403);
}

#[test]
fn the_dashboard_and_the_work_page_show_what_is_there() {
    let (desk, _, mut parts, _asked) = parts();
    let dir = tempfile::tempdir().unwrap();
    desk.world().folder = Some(dir.path().to_owned());
    let timers = Arc::new(crate::instant::timers::Timers::new(desk.clone()));
    parts.life = Arc::new(crate::life::Life::new(desk.clone(), timers));
    let window = Window::new(parts, PORT);
    let life = &window.parts.life;
    let now = Moment::now(&*desk).unwrap();
    life.tasks
        .add("call the printer", Some(now.day), None, now)
        .unwrap();
    let done = life.tasks.add("draw a cow", None, None, now).unwrap();
    life.planner
        .step(&life.tasks, &done.id, "done", now)
        .unwrap();
    desk.now_happens(user(Hand::Key));
    let at = |what: &str| format!("/{}/{what}", window.secret);
    let send = |what: &str, body: &str| window.answer(&post(&at(what), body)).status;
    for name in ["open", "projects", "ai", "flows"] {
        assert_eq!(send("dash-live", name), 200, "{name}");
    }
    assert_eq!(send("dash-live", "ai"), 409, "only once");
    assert_eq!(send("dash-live", "secrets"), 409);
    // Turned on needs a time and an AI.
    let on = r#"{"ask":"new orders","days":[0],"on":true}"#;
    assert_eq!(send("dash-save", on), 409);
    assert_eq!(
        send("dash-save", r#"{"ask":"new orders","look":"<b>"}"#),
        200
    );
    let dash = read_from(&window, "dash");
    let card = |name: &str| {
        let all = dash["cards"].as_array().unwrap();
        all.iter().find(|one| one["live"] == name).unwrap()["shown"].clone()
    };
    assert_eq!(card("deadlines")["items"][0]["what"], "call the printer");
    assert_eq!(card("open")["number"]["value"], "1");
    assert_eq!(card("done")["points"][13]["value"], 1);
    assert_eq!(card("ai")["points"].as_array().unwrap().len(), 14);
    assert_eq!(
        dash["cards"].as_array().unwrap().last().unwrap()["look"],
        "auto"
    );
    let crew = life.crew.begins("x", "Nova", || {});
    life.crew.step(crew.number(), "Reading a page");
    let work = read_from(&window, "work");
    assert_eq!(work["crew"][0]["step"], "Reading a page");
    assert_eq!(work["ticked"], 1);
    assert!(work["main"].is_null());
    assert_eq!(send("crew-stop", &crew.number().to_string()), 200);
    assert_eq!(send("crew-stop", "99"), 409);
}
