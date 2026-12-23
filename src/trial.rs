//! Small commands to try Mikuda's hands on the real computer, before there is a
//! brain to give them work.

use std::{sync::mpsc::Receiver, time::Duration};

use serde_json::json;

use crate::{
    act::{Action, Request, Seen, look, run as act},
    door::Service,
    guard::{Display, Event, Guard, Hand, Inbox, Source, State, Ticket, Trouble},
    hands::{self, Hands},
    input::Button,
    jpeg,
    screen::COVER,
    sight::{self, Eyes},
    system::{self, Launch},
    web,
};

/// Show what the watchers notice, and do nothing else. Never which key.
pub fn watch() -> Result<(), String> {
    let system = system::current();
    let inbox = Inbox::default();
    system.watch(inbox.clone())?;
    println!("Watching for 20 seconds. Move, click, scroll and type.");
    let until = system.now() + Duration::from_secs(20);
    let (mut moves, mut last) = (0_u32, None);
    while system.now() < until {
        for event in inbox.take() {
            let text = match &event {
                Event::Hand {
                    from,
                    what: Hand::Move { .. },
                    ..
                } => {
                    moves += 1;
                    format!("{from:?} moved the mouse")
                }
                Event::Hand { from, what, .. } => format!("{from:?}: {what:?}"),
                other => format!("{other:?}"),
            };
            if last.as_ref() != Some(&text) {
                println!("{text}");
                last = Some(text);
            }
        }
        system.sleep(Duration::from_millis(10));
    }
    println!("Done. {moves} mouse moves.");
    Ok(())
}

pub fn windows() -> Result<(), String> {
    for window in system::current().windows() {
        let mark = match (window.front, window.minimized) {
            (true, _) => "in front",
            (_, true) => "minimized",
            _ => "",
        };
        println!("{mark:<10} {:<20} {}", window.app, window.title);
    }
    Ok(())
}

/// What Windows can name in the front window, after 3 seconds to switch to it.
/// Only reads: nothing is clicked, typed or sent anywhere.
pub fn screen_text() -> Result<(), String> {
    let system = system::current();
    for left in (1..=3).rev() {
        println!("Click the window to read. Reading in {left}...");
        system.sleep(Duration::from_secs(1));
    }
    let front = system.front().ok_or("No window is in front.")?;
    let start = system.now();
    let things = system.things(&front);
    let took = system.now().saturating_sub(start).as_millis();
    println!("{}, title {:?}", front.app, front.title);
    let Some(things) = things else {
        println!("Windows did not answer within the time limit ({took} ms).");
        return Ok(());
    };
    let mut named = 0;
    for thing in &things {
        let name: String = thing.name.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.is_empty() && thing.kind != "field" {
            continue;
        }
        named += 1;
        let (x, y) = thing.area.middle();
        let name: String = name.chars().take(80).collect();
        println!("{:<10} {x:>5},{y:<5} {name}", thing.kind);
    }
    println!(
        "{named} named of {} things, read in {took} ms.",
        things.len()
    );
    Ok(())
}

/// What a brain would get of the screen, after 3 seconds to switch windows.
/// Nothing is sent. With a folder, the picture is kept there to look at.
pub fn sight(folder: Option<&std::path::Path>) -> Result<(), String> {
    let system = system::current();
    for left in (1..=3).rev() {
        println!("Click the window to look at. Looking in {left}...");
        system.sleep(Duration::from_secs(1));
    }
    let eyes = Eyes::default();
    let front = system.front();
    if let Some(front) = &front {
        println!("In front: {}, id {}, {:?}", front.app, front.id, front.area);
        println!("Private: {:?}", eyes.private(system, front));
    }
    for layer in system.layers().unwrap_or_default() {
        println!(
            "  id {:<7} program {:<6} {:<24} part {:<5} titled {:<5} {:?}",
            layer.id,
            layer.program,
            layer.app,
            layer.part,
            !layer.title.is_empty(),
            layer.area
        );
    }
    for everything in [false, true] {
        for (at, monitor) in system.monitors()?.iter().enumerate() {
            let start = system.now();
            let view = sight::see(system, &eyes, monitor, front.as_ref(), everything)?;
            let took = system.now().saturating_sub(start).as_millis();
            let pixels = view.picture.pixels.as_chunks::<4>().0;
            let grey = pixels.iter().filter(|pixel| **pixel == COVER).count();
            println!(
                "Monitor {}, {}: {}% grey, {took} ms. {}",
                at + 1,
                if everything {
                    "everything"
                } else {
                    "the window"
                },
                grey * 100 / pixels.len().max(1),
                view.hidden.unwrap_or_default()
            );
            if let Some(folder) = folder
                && let Some(file) = jpeg::shrink(&view.picture, 1400)
            {
                let name = format!(
                    "{}-{}.jpg",
                    if everything { "everything" } else { "window" },
                    at + 1
                );
                std::fs::write(folder.join(name), file).map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

fn in_words(trouble: Trouble, guard: &Guard) -> String {
    match trouble {
        Trouble::Refused(why) => why,
        Trouble::Ended => match guard.state() {
            State::Paused => "Paused: you took over. I let go of everything.".into(),
            State::Stopped => "Stopped. I let go of everything.".into(),
            _ => "That task ended.".into(),
        },
    }
}

/// One action on the newest screenshot, only while Notepad is in front.
struct Steps<'a> {
    guard: &'a Guard,
    ticket: Ticket,
    seen: Seen,
}

impl Steps<'_> {
    fn in_notepad(&self) -> bool {
        self.seen.shot.front.as_ref().is_some_and(|front| {
            front
                .app
                .eq_ignore_ascii_case(self.guard.system().text_app())
        })
    }

    fn do_one(&mut self, action: Action) -> Result<(), Trouble> {
        if !self.in_notepad() && !matches!(action, Action::Open(_)) {
            return Err(Trouble::Refused(
                "The text editor is not in front, so I did nothing.".into(),
            ));
        }
        let request = Request {
            action,
            shot: self.seen.shot.id,
            reason: String::new(),
        };
        self.seen = match act(self.guard, self.ticket, &request)? {
            Some(seen) => seen,
            None => look(self.guard, self.ticket)?,
        };
        Ok(())
    }

    /// A place in the Notepad window, as parts of the picture.
    fn inside(&self, x: f32, y: f32) -> (f32, f32) {
        let monitor = &self.seen.shot.monitor;
        let area = self
            .seen
            .shot
            .front
            .as_ref()
            .map_or(monitor.area, |f| f.area);
        let (px, py) = monitor.part(
            area.x + (area.width as f32 * x) as i32,
            area.y + (area.height as f32 * y) as i32,
        );
        (px.clamp(0.0, 1.0), py.clamp(0.0, 1.0))
    }
}

pub const TASKS: [&str; 5] = ["notepad", "long", "drag", "ask", BACKGROUND];
/// Background in Mikuda's own Chrome window, with no brain.
pub const BACKGROUND: &str = "background";

fn notepad(guard: &Guard, ticket: Ticket, what: &str) -> Result<(), Trouble> {
    guard.wait_for_hands_off(ticket)?;
    let seen = look(guard, ticket)?;
    let mut steps = Steps {
        guard,
        ticket,
        seen,
    };
    steps.do_one(Action::Open(Launch::App(guard.system().text_app().into())))?;
    for _ in 0..50 {
        if steps.in_notepad() {
            break;
        }
        guard.wait(ticket, Duration::from_millis(100))?;
        steps.seen = look(guard, ticket)?;
    }
    // A new empty tab: Notepad may have opened the user's old text.
    steps.do_one(Action::Keys(format!("{}+n", guard.system().main_key())))?;
    steps.do_one(Action::Click {
        at: steps.inside(0.5, 0.5),
        button: Button::Left,
        times: 1,
        name: "Text editor".into(),
        held: Vec::new(),
    })?;
    let line = "Hello from Mikuda. বাংলা 😀 ";
    match what {
        // "del" is a dangerous word, so this must wait for Confirm. It is
        // only typed into the new empty tab.
        "ask" => steps.do_one(Action::Type("del is only a word here ".into())),
        "long" => steps.do_one(Action::Type(line.repeat(20))),
        "drag" => {
            steps.do_one(Action::Type(line.repeat(5)))?;
            for turn in 0..20 {
                let (a, b) = (steps.inside(0.2, 0.4), steps.inside(0.8, 0.6));
                let (from, to) = if turn % 2 == 0 { (a, b) } else { (b, a) };
                steps.do_one(Action::Drag {
                    from,
                    to,
                    name: "Text editor".into(),
                })?;
            }
            Ok(())
        }
        _ => steps.do_one(Action::Type(line.into())),
    }
}

/// Do one of the tasks. The bar shows what happens, and so does the terminal.
pub fn work(guard: &Guard, display: &dyn Display, what: &str) {
    let ticket = match guard.begin(Source::User) {
        Ok(ticket) => ticket,
        Err(why) => {
            eprintln!("{why}");
            display.problem(&why);
            return;
        }
    };
    let said = notepad(guard, ticket, what).map_err(|trouble| {
        let refused = matches!(trouble, Trouble::Refused(_));
        // Read the state before finishing changes it.
        (in_words(trouble, guard), refused)
    });
    guard.finish(ticket);
    match said {
        Ok(()) => println!("Done."),
        Err((why, refused)) => {
            println!("{why}");
            if refused {
                display.problem(&why);
            }
        }
    }
    println!("Click the X on Mikuda to close.");
}

/// Try Background on a page made for examples: open it, read it, press its
/// link and go back. The user's mouse and keyboard are not used.
pub fn background(service: &Service) {
    let (guard, display) = (service.guard(), service.display());
    if let Err(why) = web::setup::put(guard.system()) {
        println!("{why}");
        return;
    }
    let done = || -> Result<(), Trouble> {
        let ticket = guard.begin_talking().map_err(Trouble::Refused)?;
        guard.only_behind(ticket)?;
        let hands =
            Hands::new(guard.clone(), display.clone(), Some(1024)).behind(service.web().clone());
        let steps = json!({"action": "steps", "steps": [
            {"action": "website", "target": "https://example.com/", "expect": "Example Domain"},
            {"action": "click", "name": "Learn more"},
            {"action": "keys", "keys": "Alt+Left", "expect": "Example Domain"},
        ]});
        let answer = hands.run(ticket, hands::read("act", &steps));
        hands.let_go();
        let answer = answer?;
        println!("{}", answer.text);
        guard.finish(ticket);
        if answer.failed {
            return Err(Trouble::Refused("That did not work.".into()));
        }
        Ok(())
    };
    match done() {
        Ok(()) => println!("Done. Your mouse and keyboard were not used."),
        Err(trouble) => println!("{}", in_words(trouble, guard)),
    }
    println!("Click the X on Mikuda to close.");
}

/// Say each request again, to try hearing and speaking without a brain.
pub fn repeat(guard: &Guard, display: &dyn Display, requests: &Receiver<String>) {
    for request in requests {
        println!("I heard: {request}");
        let Ok(ticket) = guard.begin_words() else {
            display.problem("I cannot see your mouse and keyboard, so I stopped.");
            continue;
        };
        display.say(&format!("You said: {request}"));
        guard.finish(ticket);
    }
}
