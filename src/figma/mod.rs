//! Mikuda's own Figma plugin (`safety.md` 12t): its files, and the line to it.
//! A plugin can only call a web address, so Mikuda listens on one fixed port
//! of this computer, and only once the user asked for the plugin. Who comes in
//! must know the code that was written into the plugin's files.

use std::{
    fs,
    io::{self, BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, MutexGuard},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::{
    guard::{Guard, Ticket, Trouble},
    settings,
    system::System,
};

const PORT: u16 = 47133;
const MANIFEST: &str = include_str!("../../figma/manifest.json");
const MAIN: &str = include_str!("../../figma/code.js");
const PANEL: &str = include_str!("../../figma/ui.html");
/// The code in the plugin's files. Kept once the user asked for the plugin.
const CODE: &str = "figma_code";
/// How long the plugin's question stays open, and how long it may be silent.
const POLL: Duration = Duration::from_secs(15);
const SILENT: Duration = Duration::from_secs(25);
const ACTION: Duration = Duration::from_secs(40);
/// The longest answer: a big frame in words.
const BODY_AT_MOST: usize = 2 * 1024 * 1024;
const VISITORS_AT_MOST: usize = 8;

#[derive(Default)]
struct Inner {
    seen: Option<Instant>,
    /// Polls that are open now.
    open: usize,
    visitors: usize,
    number: u64,
    /// Waits until the plugin takes it.
    next: Option<Value>,
    /// The number that is waited for, and its answer.
    waiting: Option<u64>,
    answer: Option<Value>,
    listens: bool,
    /// The frame Mikuda last worked in.
    last: Option<String>,
}

#[derive(Default)]
pub struct Figma {
    inner: Mutex<Inner>,
    turn: Condvar,
}

/// What the plugin answered.
#[derive(Debug)]
pub enum Reply {
    Ok(Value),
    No(String),
    /// Nobody can tell whether it was done.
    Unknown,
}

pub fn folder(system: &dyn System) -> Option<PathBuf> {
    Some(system.data_folder()?.join("Mikuda for Figma"))
}

pub fn asked(system: &dyn System) -> bool {
    settings::get(system, CODE).is_some()
}

/// Write the plugin's files, with the code in them. Only the user can add the
/// plugin to Figma.
pub fn put(system: &dyn System) -> Result<PathBuf, String> {
    const WHY: &str = "I could not write the plugin's files.";
    let folder = folder(system).ok_or(WHY)?;
    let code = match settings::get(system, CODE) {
        Some(code) => code,
        None => {
            let mut bytes = [0_u8; 16];
            getrandom::fill(&mut bytes).map_err(|_| "The system gave me no random numbers.")?;
            let code: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
            settings::set(system, &[(CODE, Some(code.clone()))])?;
            code
        }
    };
    fs::create_dir_all(&folder).map_err(|_| WHY)?;
    for (name, text) in [
        ("manifest.json", MANIFEST.to_owned()),
        ("ui.html", PANEL.to_owned()),
        ("code.js", MAIN.replace("MIKUDA_CODE", &code)),
    ] {
        fs::write(folder.join(name), text).map_err(|_| WHY)?;
    }
    Ok(folder)
}

impl Figma {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Listen, once, if the user asked for the plugin.
    pub fn listen(self: &Arc<Self>, system: &Arc<dyn System>) -> Result<(), String> {
        if !asked(&**system) || self.lock().listens {
            return Ok(());
        }
        let _ = put(&**system);
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, PORT))
            .map_err(|_| "Another program uses the port of my Figma plugin.")?;
        self.serve(listener, system.clone());
        Ok(())
    }

    fn serve(self: &Arc<Self>, listener: TcpListener, system: Arc<dyn System>) {
        self.lock().listens = true;
        let line = self.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                {
                    let mut inner = line.lock();
                    if inner.visitors >= VISITORS_AT_MOST {
                        continue;
                    }
                    inner.visitors += 1;
                }
                let (line, system) = (line.clone(), system.clone());
                thread::spawn(move || {
                    let _ = line.visit(stream, &*system);
                    line.lock().visitors -= 1;
                });
            }
        });
    }

    /// Whether the plugin is open in Figma.
    pub fn ready(&self) -> bool {
        let inner = self.lock();
        inner.open > 0 || inner.seen.is_some_and(|at| at.elapsed() < SILENT)
    }

    fn visit(&self, mut stream: TcpStream, system: &dyn System) -> io::Result<()> {
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        stream.set_write_timeout(Some(Duration::from_secs(5)))?;
        let port = stream.local_addr()?.port();
        let Some((first, body)) = request(&stream, port)? else {
            return respond(&mut stream, "400 Bad Request", "{}");
        };
        // A browser first asks whether it may ask.
        if first == "OPTIONS /figma" {
            return respond(&mut stream, "204 No Content", "");
        }
        let said: Value = serde_json::from_slice(&body).unwrap_or_default();
        let code = settings::get(system, CODE);
        if first != "POST /figma" || code.is_none() || said["code"].as_str() != code.as_deref() {
            return respond(&mut stream, "403 Forbidden", "{}");
        }
        let mut inner = self.lock();
        inner.seen = Some(Instant::now());
        let answer = &said["answer"];
        if answer.is_object()
            && inner.waiting.is_some()
            && answer["number"].as_u64() == inner.waiting
        {
            inner.answer = Some(answer.clone());
        }
        inner.open += 1;
        let until = Instant::now() + POLL;
        while inner.next.is_none() {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            inner = self
                .turn
                .wait_timeout(inner, left)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
        inner.open -= 1;
        inner.seen = Some(Instant::now());
        let next = inner.next.take().unwrap_or_else(|| json!({}));
        drop(inner);
        respond(&mut stream, "200 OK", &next.to_string())
    }

    /// Ask for one thing and wait. Nothing is sent once the work is over, and
    /// what was not yet taken is taken back.
    fn ask(&self, guard: &Guard, ticket: Ticket, mut asked: Value) -> Result<Reply, Trouble> {
        let number = {
            let mut inner = self.lock();
            inner.number += 1;
            inner.waiting = Some(inner.number);
            inner.answer = None;
            inner.number
        };
        asked["number"] = number.into();
        asked["work"] = ticket.into();
        let result = (|| {
            guard.send_behind(ticket, || {
                self.lock().next = Some(asked);
                self.turn.notify_all();
            })?;
            let system = guard.system();
            let until = system.now() + ACTION;
            loop {
                guard.check(ticket)?;
                if let Some(mut answer) = self.lock().answer.take() {
                    return Ok(match answer["no"].as_str() {
                        Some(why) => Reply::No(why.chars().take(200).collect()),
                        None => Reply::Ok(answer["ok"].take()),
                    });
                }
                if system.now() >= until {
                    return Ok(Reply::Unknown);
                }
                system.sleep(Duration::from_millis(5));
                // The tests' clock runs ahead of the pretend plugin's thread.
                #[cfg(test)]
                thread::sleep(Duration::from_micros(100));
            }
        })();
        let mut inner = self.lock();
        inner.waiting = None;
        inner.next = None;
        result
    }

    /// The frame to work in, and what is in it.
    pub fn begin(&self, guard: &Guard, ticket: Ticket) -> Result<Reply, Trouble> {
        let last = self.lock().last.clone();
        self.ask(guard, ticket, json!({"do": "begin", "last": last}))
    }

    /// Steps that were checked.
    pub fn plan(&self, guard: &Guard, ticket: Ticket, steps: &[Value]) -> Result<Reply, Trouble> {
        self.ask(guard, ticket, json!({"do": "plan", "steps": steps}))
    }

    /// What is there now. The frame is remembered for the next request.
    pub fn end(&self, guard: &Guard, ticket: Ticket) -> Result<Reply, Trouble> {
        let reply = self.ask(guard, ticket, json!({"do": "end"}))?;
        if let Reply::Ok(now) = &reply {
            self.lock().last = now["root"].as_str().map(String::from);
        }
        Ok(reply)
    }
}

/// The method and path, and the body. None when it is not for this port of
/// this computer, or is too big.
fn request(stream: &TcpStream, port: u16) -> io::Result<Option<(String, Vec<u8>)>> {
    let mut from = BufReader::new(stream.take(BODY_AT_MOST as u64 + 16 * 1024));
    let mut line = String::new();
    from.read_line(&mut line)?;
    let first: Vec<&str> = line.split_whitespace().take(2).collect();
    let first = first.join(" ");
    let (mut size, mut ours) = (0_usize, false);
    for _ in 0..60 {
        let mut line = String::new();
        if from.read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        match name.to_ascii_lowercase().as_str() {
            "content-length" => size = value.trim().parse().unwrap_or(usize::MAX),
            // A name made to lead here from the web is not ours.
            "host" => ours = value.trim() == format!("localhost:{port}"),
            _ => {}
        }
    }
    if !ours || size > BODY_AT_MOST {
        return Ok(None);
    }
    let mut body = vec![0; size];
    from.read_exact(&mut body)?;
    Ok(Some((first, body)))
}

/// A plugin has no address of its own, so every origin may ask. The code is
/// what counts.
fn respond(stream: &mut TcpStream, how: &str, body: &str) -> io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {how}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
         Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: content-type\r\n\
         Access-Control-Allow-Private-Network: true\r\nCache-Control: no-store\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    )?;
    stream.flush()
}

/// A step, checked and with only the parts it may have.
pub fn step(asked: &Value) -> Result<Value, String> {
    let what = asked["do"].as_str().unwrap_or_default();
    let (needs, may): (&[&str], &[&str]) = match what {
        "frame" => (
            &["w", "h"],
            &["as", "in", "x", "y", "fill", "round", "name"],
        ),
        "box" | "oval" => (
            &["in", "x", "y", "w", "h"],
            &["as", "fill", "round", "opacity", "name"],
        ),
        "text" => (
            &["in", "x", "y", "words"],
            &[
                "as", "w", "size", "bold", "fill", "align", "opacity", "name",
            ],
        ),
        "set" => (
            &["id"],
            &[
                "x", "y", "w", "h", "fill", "round", "opacity", "name", "words", "size", "bold",
                "align",
            ],
        ),
        "copy" => (&["id"], &["as", "x", "y", "words", "name"]),
        "order" => (&["id", "to"], &[]),
        "remove" => (&["id"], &[]),
        _ => return Err(format!("\"{}\" is no command", short(what))),
    };
    let mut clean = json!({"do": what});
    for (name, value) in asked.as_object().into_iter().flatten() {
        if name == "do" || value.is_null() {
            continue;
        }
        if !needs.contains(&name.as_str()) && !may.contains(&name.as_str()) {
            return Err(format!("\"{}\" does not belong to {what}", short(name)));
        }
        let number = |from: f64, to: f64| {
            value
                .as_f64()
                .is_some_and(|number| (from..=to).contains(&number))
        };
        let text = |most: usize| {
            value
                .as_str()
                .is_some_and(|text| !text.is_empty() && text.chars().count() <= most)
        };
        let good = match name.as_str() {
            "x" | "y" => number(-20_000.0, 20_000.0),
            "w" | "h" => number(1.0, 20_000.0),
            "size" => number(1.0, 1_000.0),
            "round" => number(0.0, 10_000.0),
            "opacity" => number(0.0, 1.0),
            "bold" => value.is_boolean(),
            "fill" => value.as_str().is_some_and(|fill| {
                fill.len() == 7
                    && fill.starts_with('#')
                    && fill[1..].chars().all(|c| c.is_ascii_hexdigit())
            }),
            "align" => matches!(value.as_str(), Some("left" | "center" | "right")),
            "to" => matches!(value.as_str(), Some("front" | "back")),
            "words" => text(4000),
            _ => text(100),
        };
        if !good {
            return Err(format!("\"{name}\" of {what} is not right"));
        }
        clean[name] = value.clone();
    }
    match needs.iter().find(|need| clean.get(**need).is_none()) {
        Some(need) => Err(format!("{what} needs \"{need}\"")),
        None => Ok(clean),
    }
}

fn short(text: &str) -> String {
    text.chars().take(30).collect()
}

#[cfg(test)]
pub mod pretend {
    use super::*;

    /// A plugin that answers with these, in order, and keeps what it was asked.
    pub fn plugin(line: &Arc<Figma>, answers: Vec<Value>) -> Arc<Mutex<Vec<Value>>> {
        let heard = Arc::new(Mutex::new(Vec::new()));
        line.lock().open += 1;
        let (line, keep) = (line.clone(), heard.clone());
        thread::spawn(move || {
            for mut answer in answers {
                let mut inner = line.lock();
                while inner.next.is_none() {
                    let waited = line.turn.wait_timeout(inner, Duration::from_secs(5));
                    let (now, late) = waited.unwrap_or_else(|e| e.into_inner());
                    if late.timed_out() {
                        return;
                    }
                    inner = now;
                }
                let asked = inner.next.take().unwrap();
                answer["number"] = asked["number"].clone();
                keep.lock().unwrap().push(asked);
                inner.answer = Some(answer);
            }
        });
        heard
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;

    #[test]
    fn only_known_steps_with_good_parts_pass() {
        let good = json!({"do": "text", "in": "a", "x": 1, "y": 2, "words": "Hi", "w": null});
        assert_eq!(
            step(&good).unwrap(),
            json!({"do": "text", "in": "a", "x": 1, "y": 2, "words": "Hi"})
        );
        for bad in [
            json!({"do": "eval", "words": "x"}),
            json!({"do": "box", "in": "a", "x": 1, "y": 2, "w": 3}),
            json!({"do": "box", "x": 1, "y": 2, "w": 3, "h": 4}),
            json!({"do": "set", "id": "1:2", "code": "x"}),
            json!({"do": "set", "id": "1:2", "fill": "red"}),
            json!({"do": "set", "id": "1:2", "fill": "#ééé"}),
            json!({"do": "set", "id": "1:2", "w": 0}),
            json!({"do": "order", "id": "1:2", "to": "away"}),
            json!("remove"),
        ] {
            assert!(step(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_plugin_knows_the_same_steps_and_only_this_computer() {
        for name in [
            "frame", "box", "oval", "text", "set", "copy", "order", "remove",
        ] {
            assert!(
                MAIN.contains(&format!("  {name}: (work"))
                    || MAIN.contains(&format!("  async {name}(work")),
                "{name}"
            );
        }
        let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
        let network = &manifest["networkAccess"];
        assert_eq!(network["allowedDomains"], json!(["none"]));
        assert_eq!(
            network["devAllowedDomains"],
            json!([format!("http://localhost:{PORT}")])
        );
        assert!(MAIN.contains(&format!("const PORT = {PORT};")));
    }

    fn call(port: u16, host: &str, body: &str) -> String {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        write!(
            stream,
            "POST /figma HTTP/1.1\r\nHost: {host}\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut answer = String::new();
        let _ = stream.read_to_string(&mut answer);
        answer
    }

    #[test]
    fn only_the_plugin_with_the_code_comes_in() {
        let home = tempfile::tempdir().unwrap();
        let desk = Arc::new(Pretend::new());
        desk.world().folder = Some(home.path().into());
        assert!(!asked(&*desk));
        let folder = put(&*desk).unwrap();
        let code = settings::get(&*desk, CODE).unwrap();
        let main = fs::read_to_string(folder.join("code.js")).unwrap();
        assert!(main.contains(&code) && !main.contains("MIKUDA_CODE"));
        put(&*desk).unwrap();
        assert_eq!(settings::get(&*desk, CODE).unwrap(), code, "it stays");

        let line = Arc::new(Figma::default());
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        line.serve(listener, desk);
        let host = format!("localhost:{port}");
        let good = json!({"code": code, "answer": null}).to_string();
        assert!(call(port, &host, "{\"code\":\"guess\"}").contains("403"));
        assert!(call(port, &host, "nonsense").contains("403"));
        assert!(call(port, "evil.example", &good).contains("400"));
        assert!(!line.ready(), "none of these counts");
        line.lock().next = Some(json!({"do": "begin", "number": 1}));
        assert!(call(port, &host, &good).contains("\"begin\""));
        assert!(line.ready());
    }
}
