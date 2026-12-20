//! The line to the plugin, with a pretend plugin on this computer. No
//! Photoshop, and never the real port.

use std::{net::TcpStream, time::Instant};

use tungstenite::{Message, WebSocket, client::IntoClientRequest, http::HeaderValue};

use super::*;
use crate::{
    guard::{Hand, Press, Whose},
    hands::{self, Design, Hands},
    pretend::{self, Pretend, Screen, front, ms},
};

struct Rig {
    desk: Arc<Pretend>,
    screen: Arc<Screen>,
    guard: Arc<Guard>,
    photoshop: Arc<Photoshop>,
    port: u16,
    _folder: tempfile::TempDir,
}

fn rig() -> Rig {
    let (desk, screen, guard) = pretend::rig();
    let folder = tempfile::tempdir().unwrap();
    desk.world().folder = Some(folder.path().to_path_buf());
    let photoshop = Photoshop::new(guard.clone());
    let port = photoshop.open(0).unwrap();
    Rig {
        desk,
        screen,
        guard,
        photoshop,
        port,
        _folder: folder,
    }
}

struct Plugin(WebSocket<TcpStream>);

impl Plugin {
    fn call(port: u16, origin: Option<&str>) -> Result<Self, String> {
        let stream = TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let mut asked = format!("ws://127.0.0.1:{port}")
            .into_client_request()
            .unwrap();
        if let Some(origin) = origin {
            let origin = HeaderValue::from_str(origin).unwrap();
            asked.headers_mut().insert("origin", origin);
        }
        tungstenite::client(asked, stream)
            .map(|(socket, _)| Self(socket))
            .map_err(|e| e.to_string())
    }

    fn say(&mut self, what: &Value) {
        self.0.send(Message::text(what.to_string())).unwrap();
    }

    fn hear(&mut self) -> Option<Value> {
        loop {
            match self.0.read() {
                Ok(Message::Text(text)) => return serde_json::from_str(&text).ok(),
                Ok(Message::Close(_)) | Err(_) => return None,
                Ok(_) => {}
            }
        }
    }

    fn hello(port: u16, proof: &str, value: &str) -> (Self, Value) {
        let mut plugin = Self::call(port, None).unwrap();
        plugin.say(&json!({"hello": "0.2.0", "speaks": SPEAKS, proof: value}));
        let answer = plugin.hear().unwrap();
        (plugin, answer)
    }
}

/// Wait in real time for something another thread does.
fn until(what: impl Fn() -> bool) {
    let start = Instant::now();
    while !what() {
        assert!(start.elapsed() < Duration::from_secs(10), "it never came");
        thread::sleep(Duration::from_millis(1));
    }
}

/// A plugin that is in, and its secret.
fn connected(rig: &Rig) -> (Plugin, String) {
    let code = rig.photoshop.new_code(0).unwrap();
    let (mut plugin, answer) = Plugin::hello(rig.port, "code", &code);
    assert_eq!(answer["welcome"], true);
    let about =
        json!({"version": "0.2.0", "photoshop": "28.0.1", "commands": "shape.box {}: a box."});
    plugin.say(&json!({"about": about}));
    until(|| rig.photoshop.ready());
    (plugin, answer["secret"].as_str().unwrap().into())
}

#[test]
fn a_code_works_once_and_then_the_secret_does() {
    let rig = rig();
    assert_eq!(Plugin::hello(rig.port, "code", "ABCDEFGH").1["no"], "code");
    let code = rig.photoshop.new_code(0).unwrap();
    assert_eq!(code.len(), 8);
    let (plugin, answer) = Plugin::hello(rig.port, "code", &code);
    let secret = answer["secret"].as_str().unwrap().to_owned();
    // Only its sum is kept.
    let file = rig
        .desk
        .world()
        .folder
        .clone()
        .unwrap()
        .join("settings.toml");
    assert!(!std::fs::read_to_string(file).unwrap().contains(&secret));
    // One Photoshop at a time, and the code is used up.
    assert_eq!(Plugin::hello(rig.port, "secret", &secret).1["no"], "taken");
    assert_eq!(Plugin::hello(rig.port, "code", &code).1["no"], "code");
    drop(plugin);
    until(|| rig.photoshop.lock().line.is_none());
    let (_plugin, answer) = Plugin::hello(rig.port, "secret", &secret);
    assert_eq!(answer, json!({"welcome": true}));
    assert_eq!(Plugin::hello(rig.port, "secret", "guess").1["no"], "secret");
}

#[test]
fn a_code_ends_after_five_minutes_or_five_guesses() {
    let rig = rig();
    let code = rig.photoshop.new_code(0).unwrap();
    assert_eq!(rig.photoshop.view()["seconds"], 300);
    rig.desk.sleep(CODE_FOR);
    assert_eq!(rig.photoshop.view()["code"], Value::Null);
    assert_eq!(Plugin::hello(rig.port, "code", &code).1["no"], "code");
    let code = rig.photoshop.new_code(0).unwrap();
    for _ in 0..CODE_TRIES {
        assert_eq!(Plugin::hello(rig.port, "code", "WRONGONE").1["no"], "code");
    }
    assert_eq!(Plugin::hello(rig.port, "code", &code).1["no"], "code");
}

#[test]
fn a_web_page_and_a_plugin_of_another_time_are_refused() {
    let rig = rig();
    for origin in ["https://example.com", "http://127.0.0.1:47613"] {
        assert!(Plugin::call(rig.port, Some(origin)).is_err(), "{origin}");
    }
    assert!(Plugin::call(rig.port, Some("file://")).is_ok());
    let mut plugin = Plugin::call(rig.port, None).unwrap();
    let code = rig.photoshop.new_code(0).unwrap();
    plugin.say(&json!({"hello": "9", "speaks": SPEAKS + 1, "code": code}));
    assert_eq!(plugin.hear().unwrap()["no"], "version");
}

#[test]
fn forget_ends_the_line_and_the_secret() {
    let rig = rig();
    let (mut plugin, secret) = connected(&rig);
    rig.photoshop.forget().unwrap();
    assert_eq!(plugin.hear().unwrap()["do"], "forget");
    assert!(plugin.hear().is_none());
    assert_eq!(Plugin::hello(rig.port, "secret", &secret).1["no"], "secret");
    assert_eq!(rig.photoshop.view()["known"], false);
}

fn hands(rig: &Rig) -> Hands {
    Hands::new(rig.guard.clone(), rig.screen.clone(), None).with_photoshop(Design {
        line: rig.photoshop.clone(),
        recipes: vec![("label-box".into(), "A filled box.".into())],
    })
}

fn steps(names: &[&str]) -> Value {
    let steps: Vec<Value> = names
        .iter()
        .map(|name| json!({"do": "shape.box", "as": name}))
        .collect();
    json!({"steps": steps})
}

#[test]
fn a_plan_runs_with_its_steps_and_picture_and_then_the_screen_is_refused() {
    let rig = rig();
    let (mut plugin, _) = connected(&rig);
    let ticket = rig.guard.begin_talking().unwrap();
    let hands = hands(&rig);
    let run = |tool: &str, input: &Value| hands.run(ticket, hands::read(tool, input)).unwrap();

    let read = run(
        "photoshop",
        &json!({"read": ["commands", "label-box", "none"]}),
    );
    assert!(read.text.contains("a box.") && read.text.contains("A filled box."));
    assert!(read.text.contains("Not there") && !read.failed);

    // The pretend clock stands still while the plugin answers.
    rig.desk.world().frozen = true;
    let other = thread::spawn(move || {
        let plan = plugin.hear().unwrap();
        let number = plan["number"].clone();
        for step in plan["steps"].as_array().unwrap() {
            let mut step = step.clone();
            step["id"] = 4.into();
            step["jpeg"] = BASE64.into();
            plugin.say(&json!({"number": number, "step": step}));
        }
        plugin.say(&json!({"number": 99, "result": {"how": "failed"}}));
        plugin.say(&json!({"number": number, "result": {"how": "finished"}}));
        (plugin, plan)
    });
    let answer = run("photoshop", &steps(&["title", "label"]));
    let (_plugin, plan) = other.join().unwrap();
    assert_eq!(
        (&plan["do"], &plan["work"]),
        (&json!("plan"), &json!(ticket))
    );
    assert!(!answer.failed && answer.text.starts_with("All 2 steps done"));
    assert!(answer.text.contains("\"id\":4") && !answer.text.contains("jpeg"));
    assert_eq!(answer.pictures.len(), 2);
    assert_eq!(rig.screen.sites.lock().unwrap().as_slice(), [NAME]);
    assert!(hands.done()[0].contains("title, label"));
    assert!(hands.recorded().is_none());

    let pictures = rig.desk.world().sent.len();
    for (tool, input) in [
        ("look", json!({})),
        ("act", json!({"action": "keys", "keys": "Ctrl+S"})),
    ] {
        assert!(run(tool, &input).text.contains("only the photoshop tool"));
    }
    assert!(matches!(
        rig.guard.hands_off(ticket),
        Err(Trouble::Refused(_))
    ));
    assert_eq!(rig.desk.world().sent.len(), pictures);
}

/// The smallest start of a JPEG.
const BASE64: &str = "/9j/4AAQ";

#[test]
fn a_step_that_failed_says_what_is_done_and_wrong_calls_are_refused() {
    let rig = rig();
    let (mut plugin, _) = connected(&rig);
    let ticket = rig.guard.begin_talking().unwrap();
    let hands = hands(&rig);
    for bad in [
        json!({}),
        json!({"read": ["a"], "steps": [{"do": "x"}]}),
        json!({"steps": []}),
        json!({"steps": [{"as": "x"}]}),
        json!({"steps": ["shape.box"]}),
        json!({"steps": [{"do": "x"}], "code": "1"}),
    ] {
        assert!(hands::read("photoshop", &bad).is_err(), "{bad}");
    }
    rig.desk.world().frozen = true;
    let other = thread::spawn(move || {
        let number = plugin.hear().unwrap()["number"].clone();
        plugin.say(&json!({"number": number, "step": {"do": "shape.box", "as": "a"}}));
        plugin.say(
            &json!({"number": number, "result": {"how": "failed", "why": "text.add: no font"}}),
        );
        plugin
    });
    let answer = hands
        .run(ticket, hands::read("photoshop", &steps(&["a", "b"])))
        .unwrap();
    let _plugin = other.join().unwrap();
    assert!(
        answer.failed
            && answer
                .text
                .contains("Step 2 was not done: text.add: no font")
    );
    assert!(answer.text.contains("never repeat"));
}

/// Start a plan that the plugin never answers, and hear how it ends.
fn cut_off(rig: &Rig, end: impl FnOnce(&Rig, &mut Option<Plugin>)) -> Option<Value> {
    let (plugin, _) = connected(rig);
    let mut plugin = Some(plugin);
    let ticket = rig.guard.begin_talking().unwrap();
    rig.desk.world().frozen = true;
    let hands = hands(rig);
    thread::scope(|scope| {
        let work = scope.spawn(|| hands.run(ticket, hands::read("photoshop", &steps(&["a"]))));
        let plan = plugin.as_mut().unwrap().hear().unwrap();
        assert_eq!(plan["do"], "plan");
        end(rig, &mut plugin);
        assert!(matches!(work.join().unwrap(), Err(Trouble::Ended)));
    });
    let last = plugin.as_mut().and_then(Plugin::hear);
    if let Some(last) = &last {
        assert_eq!(
            (&last["do"], &last["work"]),
            (&json!("stop"), &json!(ticket))
        );
    }
    last
}

#[test]
fn stop_reaches_the_plugin() {
    let rig = rig();
    assert!(cut_off(&rig, |rig, _| rig.guard.press(Whose::User, Press::Stop)).is_some());
    assert_eq!(rig.guard.state(), State::Stopped);
}

#[test]
fn a_plugin_that_goes_away_or_stays_silent_ends_the_work() {
    let gone = rig();
    cut_off(&gone, |_, plugin| drop(plugin.take()));
    assert_eq!(gone.screen.problems.lock().unwrap().as_slice(), [GONE]);
    let silent = rig();
    let end = |rig: &Rig, _: &mut Option<Plugin>| rig.desk.world().clock += SILENT;
    assert!(cut_off(&silent, end).is_some());
    assert_eq!(silent.screen.problems.lock().unwrap().as_slice(), [UNKNOWN]);
}

fn touch(rig: &Rig, what: Hand) {
    rig.desk.now_happens(pretend::user(what));
    rig.guard.tick();
    rig.desk.sleep(ms(200));
    rig.guard.tick();
}

#[test]
fn hands_are_free_everywhere_but_in_photoshop() {
    let rig = rig();
    let ticket = rig.guard.begin_talking().unwrap();
    rig.guard.only_design(ticket).unwrap();
    rig.guard.only_design(ticket).unwrap();
    let press = Hand::Press {
        on_mikuda: false,
        at: (5, 5),
    };
    rig.desk.world().front = Some(front("1", "Safari"));
    for what in [Hand::Key, press, Hand::Scroll, Hand::Move { dx: 90, dy: 0 }] {
        touch(&rig, what);
        assert_eq!(rig.guard.state(), State::Running, "{what:?}");
    }
    rig.desk.world().front = Some(front("2", "Adobe Photoshop 2027"));
    touch(&rig, Hand::Move { dx: 90, dy: 0 });
    touch(
        &rig,
        Hand::Press {
            on_mikuda: true,
            at: (5, 5),
        },
    );
    assert_eq!(
        rig.guard.state(),
        State::Running,
        "only moving, or on Mikuda"
    );
    touch(&rig, press);
    assert_eq!(rig.guard.state(), State::Paused);
    assert_eq!(
        rig.guard.send_design(ticket, || panic!("sent")),
        Err(Trouble::Ended)
    );
}

#[test]
fn going_on_and_on_in_photoshop_still_pauses() {
    let rig = rig();
    let ticket = rig.guard.begin_talking().unwrap();
    rig.guard.only_design(ticket).unwrap();
    rig.desk.world().front = Some(front("2", "Adobe Photoshop 2027"));
    for _ in 0..12 {
        rig.desk.now_happens(pretend::user(Hand::Scroll));
        rig.guard.tick();
        rig.desk.sleep(ms(10));
    }
    assert_eq!(rig.guard.state(), State::Paused);
}

#[test]
fn a_second_touch_that_brings_photoshop_up_pauses_too() {
    let rig = rig();
    let ticket = rig.guard.begin_talking().unwrap();
    rig.guard.only_design(ticket).unwrap();
    rig.desk.world().front = Some(front("1", "Safari"));
    for _ in 0..2 {
        rig.desk.now_happens(pretend::user(Hand::Key));
        rig.guard.tick();
        rig.desk.sleep(ms(70));
    }
    rig.guard.tick();
    assert_eq!(rig.guard.state(), State::Running);
    rig.desk.world().front = Some(front("2", "Photoshop"));
    rig.desk.sleep(ms(80));
    rig.guard.tick();
    assert_eq!(rig.guard.state(), State::Paused);
}

#[test]
fn with_no_bar_nothing_runs_in_photoshop() {
    let rig = rig();
    *rig.screen.no_button.lock().unwrap() = true;
    let ticket = rig.guard.begin_talking().unwrap();
    assert!(matches!(
        rig.guard.only_design(ticket),
        Err(Trouble::Refused(_))
    ));
    assert!(rig.guard.send_design(ticket, || panic!("sent")).is_err());
}

#[test]
fn only_work_in_photoshop_may_send_and_background_never_turns_into_it() {
    let rig = rig();
    let ticket = rig.guard.begin_talking().unwrap();
    let sent = rig.guard.send_design(ticket, || panic!("sent"));
    assert!(matches!(sent, Err(Trouble::Refused(_))));
    rig.guard.only_behind(ticket).unwrap();
    assert!(matches!(
        rig.guard.only_design(ticket),
        Err(Trouble::Refused(_))
    ));
    let other = rig.guard.begin_talking().unwrap();
    rig.guard.only_design(other).unwrap();
    let sent = rig.guard.send_behind(other, || panic!("sent"));
    assert!(matches!(sent, Err(Trouble::Refused(_))));
}

#[test]
fn the_test_button_tells_how_it_went() {
    let rig = rig();
    assert!(rig.photoshop.test(rig.screen.clone()).is_err());
    let (mut plugin, _) = connected(&rig);
    rig.desk.world().frozen = true;
    rig.photoshop.test(rig.screen.clone()).unwrap();
    assert!(
        rig.photoshop.test(rig.screen.clone()).is_err(),
        "one at a time"
    );
    let asked = plugin.hear().unwrap();
    assert_eq!(asked["do"], "test");
    for name in ["shape.box", "shape.box", "text.add"] {
        plugin.say(&json!({"number": asked["number"], "step": {"do": name}}));
    }
    plugin.say(&json!({"number": asked["number"], "result": {"good": true}}));
    until(|| rig.photoshop.view()["test"]["running"] == false);
    let test = rig.photoshop.view()["test"].clone();
    assert_eq!((&test["good"], &test["tried"]), (&json!(true), &json!(2)));
    until(|| rig.guard.state() == State::Ready);
}

#[test]
fn photoshop_is_known_by_its_name_on_every_system() {
    for app in [
        "Photoshop",
        "photoshop",
        "Adobe Photoshop 2027",
        "Adobe Photoshop 2025",
    ] {
        assert!(is_it(app), "{app}");
    }
    for app in [
        "Photos",
        "Safari",
        "Adobe Illustrator 2025",
        "Photoshop notes",
        "",
    ] {
        assert!(!is_it(app), "{app}");
    }
}

/// The plugin's own code against our own line, with a pretend Photoshop.
/// Needs Node and the `mikuda-skills` folder beside this one.
#[test]
#[ignore = "needs Node and the mikuda-skills repository"]
fn the_real_plugin_code_connects_tests_and_makes_the_example() {
    let repository = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../mikuda-skills");
    let example = std::fs::read_to_string(repository.join("photoshop-expert/examples/hiring.json"));
    let example: Value = serde_json::from_str(&example.unwrap()).unwrap();
    let plan = example["steps"]
        .as_array()
        .unwrap_or_else(|| example.as_array().unwrap());
    let rig = rig();
    let code = rig.photoshop.new_code(0).unwrap();
    let mut node = std::process::Command::new("node")
        .arg(repository.join("tools/pretend-panel.js"))
        .args([rig.port.to_string(), code])
        .spawn()
        .unwrap();
    until(|| rig.photoshop.ready());
    assert!(rig.photoshop.commands().contains("layer.adjust"));
    rig.desk.world().frozen = true;
    rig.photoshop.test(rig.screen.clone()).unwrap();
    until(|| rig.photoshop.view()["test"]["running"] == false);
    let test = rig.photoshop.view()["test"].clone();
    until(|| rig.guard.state() == State::Ready);
    let ticket = rig.guard.begin_talking().unwrap();
    let answer = hands(&rig).run(ticket, hands::read("photoshop", &json!({"steps": plan})));
    rig.photoshop.forget().unwrap();
    let ended = node.wait().unwrap();
    assert_eq!(
        (&test["good"], &test["tried"]),
        (&json!(true), &json!(25)),
        "{test}"
    );
    let answer = answer.unwrap();
    assert!(
        !answer.failed,
        "{}",
        &answer.text[..answer.text.len().min(400)]
    );
    assert!(
        answer
            .text
            .starts_with(&format!("All {} steps done", plan.len()))
    );
    assert!(ended.success(), "it ended when it was forgotten");
}
