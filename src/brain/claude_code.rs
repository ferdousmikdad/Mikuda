//! Claude Code: the installed program, on the user's own plan, with only
//! Mikuda's tools.

use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Arc,
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use super::{
    Ending, ForRequest, Past, Watch, on_path, program,
    quick::{CLEVER_CODE, QUICK_CODE},
    work::{self, TURN},
};
use crate::{
    door::{self, Service, Visit},
    guard::{Guard, Ticket},
    hands::Hands,
    live,
    system::System,
};

/// Silence longer than this, while no action runs, is an error.
const SILENCE: Duration = Duration::from_secs(60);
/// A session that carries more than this is slow and costly: the next
/// message starts a fresh one. Each step with a picture and its list adds
/// about 3,000; what was read before is cached, so less than this stays fast.
const BIG: u64 = 150_000;
/// After this long without a message, the old screens are of no use.
const AWAY: Duration = Duration::from_secs(30 * 60);
/// How many of the last requests a fresh session is told about.
const CARRY: usize = 3;
/// After this many failed tries, stop and say why instead of waiting.
const TRIES: u32 = 3;
/// How long a change of model may take. It needs no message to Claude.
const MODEL_WAIT: Duration = Duration::from_secs(5);
/// What it may use. Not `stop`, and nothing can resume. `job` only offers a
/// job: the user confirms it.
pub const TOOLS: [&str; 7] = [
    "look",
    "act",
    "draw",
    "status",
    "job",
    "remind",
    "photoshop",
];

pub fn find() -> Option<PathBuf> {
    on_path("claude").or_else(|| {
        let home = std::env::home_dir()?;
        let file = home.join(".local").join("bin").join(program("claude"));
        file.is_file().then_some(file)
    })
}

/// What a line from the program means.
#[derive(Debug, PartialEq)]
enum Line {
    /// Every conversation has an id, so the next message can go on with it.
    Session(String),
    /// A new message starts: the words before were said between actions.
    /// Gives how many tokens the session carries now.
    /// What it read, and how much of that was kept from before.
    NewMessage(u64, u64),
    /// What it says about the limits of the plan.
    Limit(super::left::Limit),
    /// How many tokens that message wrote.
    Wrote(u64),
    Words(String),
    /// A request to a tool begins, or goes on with this piece of it.
    Asking(Option<String>),
    /// It could not reach Claude and tries again. Says why, in our words.
    Retry(String),
    End(Result<String, String>),
    /// The answer to a change of model: whether it worked.
    Model(bool),
    Other,
}

fn read(line: &str) -> Line {
    let Ok(line) = serde_json::from_str::<Value>(line) else {
        return Line::Other;
    };
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    match line["type"].as_str().unwrap_or_default() {
        "system" if line["subtype"] == "init" => Line::Session(text(&line["session_id"])),
        "system"
            if line["subtype"]
                .as_str()
                .is_some_and(|kind| kind.contains("retry") || kind.contains("error")) =>
        {
            let error = &line["error"];
            let said = [
                &error["formatted"],
                &error["message"],
                error,
                &line["message"],
            ]
            .iter()
            .find_map(|value| value.as_str())
            .unwrap_or_default()
            .to_string();
            let network = error["isNetworkDown"] == true || !error["connection"].is_null();
            Line::Retry(if network {
                "I cannot reach Claude. Check the internet connection.".into()
            } else {
                in_words(&said)
            })
        }
        "stream_event" => match line["event"]["type"].as_str().unwrap_or_default() {
            "message_start" => {
                let usage = &line["event"]["message"]["usage"];
                Line::NewMessage(
                    super::messages::tokens_read(usage),
                    super::messages::tokens_kept(usage),
                )
            }
            "message_delta" => Line::Wrote(
                line["event"]["usage"]["output_tokens"]
                    .as_u64()
                    .unwrap_or(0),
            ),
            "content_block_delta" if line["event"]["delta"]["type"] == "text_delta" => {
                Line::Words(text(&line["event"]["delta"]["text"]))
            }
            "content_block_delta" if line["event"]["delta"]["type"] == "input_json_delta" => {
                Line::Asking(Some(text(&line["event"]["delta"]["partial_json"])))
            }
            "content_block_start" => Line::Asking(None),
            _ => Line::Other,
        },
        "rate_limit_event" => {
            super::left::of_claude(&line["rate_limit_info"]).map_or(Line::Other, Line::Limit)
        }
        "control_response" => Line::Model(line["response"]["subtype"] == "success"),
        "result" => {
            let said = text(&line["result"]);
            Line::End(
                if line["is_error"] == true || line["subtype"] != "success" {
                    Err(in_words(&said))
                } else {
                    Ok(said)
                },
            )
        }
        _ => Line::Other,
    }
}

/// Its error in our own plain words.
fn in_words(error: &str) -> String {
    let lower = error.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| lower.contains(word));
    if has(&[
        "/login",
        "not logged in",
        "authentication",
        "oauth",
        "api key",
    ]) {
        "Claude Code is not signed in. Open a terminal, run \"claude\" and type /login."
    } else if has(&["limit", "quota"]) {
        "The limit of your Claude plan is reached. Try again later."
    } else if has(&["connection", "network", "internet", "enotfound"]) {
        "Claude Code cannot reach the internet."
    } else {
        "Claude Code had an error."
    }
    .into()
}

/// The running program. Dropping it ends it.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A file that says how to reach Mikuda. It is gone when the work is over.
struct Note(PathBuf);

impl Drop for Note {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn command(
    file: &Path,
    about: &str,
    session: Option<&str>,
    tools: Option<&Path>,
    names: &[&str],
    effort: &str,
) -> Command {
    let mut command = Command::new(file);
    command
        .args(["--print", "--output-format", "stream-json", "--verbose"])
        // Messages arrive one by one, while it stays open.
        .args(["--input-format", "stream-json"])
        .arg("--include-partial-messages")
        .args(["--model", CLEVER_CODE, "--effort", effort])
        // None of its own tools, no plugins, no personal or project settings.
        .args(["--tools", "", "--setting-sources", ""])
        .args(["--strict-mcp-config", "--disable-slash-commands"])
        .args(["--no-chrome", "--permission-mode", "dontAsk"])
        .args(["--system-prompt", about])
        // It must use the user's plan, not bill a key.
        .env_remove("ANTHROPIC_API_KEY")
        .env_remove("ANTHROPIC_AUTH_TOKEN")
        .env("ENABLE_TOOL_SEARCH", "false");
    if let Some(tools) = tools {
        let names = names
            .iter()
            .map(|tool| format!("mcp__mikuda__{tool}"))
            .collect::<Vec<_>>()
            .join(",");
        command.arg("--mcp-config").arg(tools);
        command.args(["--allowedTools", &names]);
    }
    if let Some(session) = session {
        command.args(["--resume", session]);
    }
    command
}

/// Claude Code, open between messages. Dropping it ends the program first,
/// then closes its way in.
struct Warm {
    running: Running,
    input: ChildStdin,
    lines: Receiver<Line>,
    /// What it was started with. Anything else needs a new start.
    about: String,
    acts: bool,
    /// The model it uses now. It starts with the clever one.
    model: &'static str,
    _inside: Option<(Visit, Note)>,
}

pub struct ClaudeCode {
    system: Arc<dyn System>,
    service: Arc<Service>,
    session: Option<String>,
    warm: Option<Warm>,
    /// Tokens the session carried at its last message.
    size: u64,
    /// When the last message was sent.
    last: Option<Duration>,
    /// What the user marked, for the next message only.
    pub picture: Option<Vec<u8>>,
}

impl ClaudeCode {
    pub fn new(system: Arc<dyn System>, service: Arc<Service>) -> Self {
        Self {
            system,
            service,
            session: None,
            warm: None,
            size: 0,
            last: None,
            picture: None,
        }
    }

    /// Start it now if it is not open, so the next message need not wait.
    pub fn warm_up(&mut self, about: &str, acts: bool) -> Result<(), String> {
        if let Some(warm) = &mut self.warm
            && warm.about == about
            && warm.acts == acts
            && matches!(warm.running.0.try_wait(), Ok(None))
        {
            return Ok(());
        }
        self.warm = None;
        const NO_FOLDER: &str = "I could not write in my own folder.";
        let folder = self
            .system
            .data_folder()
            .ok_or(NO_FOLDER)?
            .join("claude-code");
        fs::create_dir_all(&folder).map_err(|_| NO_FOLDER)?;
        let mut inside = None;
        if acts {
            let visit = self.service.seat()?;
            let note = Note(folder.join("mikuda-tools.json"));
            let us = std::env::current_exe().map_err(|_| NO_FOLDER)?;
            let tools = json!({"mcpServers": {"mikuda": {
                "type": "stdio",
                "command": us,
                "args": ["mcp"],
                "env": {door::ADDRESS: visit.address.clone()},
            }}});
            fs::write(&note.0, tools.to_string()).map_err(|_| NO_FOLDER)?;
            inside = Some((visit, note));
        }
        let tools = inside.as_ref().map(|(_, note)| note.0.as_path());
        let file = find().ok_or("Claude Code is not installed.")?;
        let mut running = command(&file, about, self.session.as_deref(), tools, &TOOLS, "low")
            // Away from any project.
            .current_dir(&folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map(Running)
            .map_err(|_| "Claude Code could not be started.")?;
        self.system.keep_with_us(&running.0);
        let input = running
            .0
            .stdin
            .take()
            .ok_or("Claude Code could not be started.")?;
        let output = running.0.stdout.take().ok_or("Claude Code said nothing.")?;
        let (give, lines) = channel();
        thread::spawn(move || pass_on(output, &give));
        self.warm = Some(Warm {
            running,
            input,
            lines,
            about: about.into(),
            acts,
            model: CLEVER_CODE,
            _inside: inside,
        });
        Ok(())
    }

    pub fn run(
        &mut self,
        guard: &Guard,
        ticket: Ticket,
        hands: Option<Arc<Hands>>,
        about: &str,
        request: &str,
        past: &[Past],
    ) -> Ending {
        let mut ending = Ending::default();
        let now = self.system.now();
        let away = self.last.map(|last| now.saturating_sub(last));
        let mut request = request.to_string();
        let fresh = self.session.is_some() && stale(self.size, away);
        if fresh {
            // A fresh session, told the little that matters.
            self.warm = None;
            self.session = None;
            self.size = 0;
            if let Some(earlier) = carried(past) {
                request = format!("{earlier}\n\n{request}");
            }
        }
        self.last = Some(now);
        if let Err(why) = self.talk(guard, ticket, hands, about, &request, &mut ending) {
            guard.give_up(ticket, &why);
        }
        ending
    }

    fn talk(
        &mut self,
        guard: &Guard,
        ticket: Ticket,
        hands: Option<Arc<Hands>>,
        about: &str,
        request: &str,
        ending: &mut Ending,
    ) -> Result<(), String> {
        self.warm_up(about, hands.is_some())?;
        let mut request = request.to_string();
        if let Some(hands) = &hands {
            request += &hands.surroundings();
        }
        // A simple request goes to the quick model, the rest to the clever one.
        // If the switch fails, the model it has does the work.
        let quick = hands.as_ref().is_some_and(|hands| hands.wants_quick());
        self.switch(if quick { QUICK_CODE } else { CLEVER_CODE });
        let Some(warm) = self.warm.as_mut() else {
            return Err("Claude Code could not be started.".into());
        };
        // Lines from before this request: only the conversation's id counts.
        while let Ok(line) = warm.lines.try_recv() {
            if let Line::Session(id) = line
                && !id.is_empty()
            {
                self.session = Some(id);
            }
        }
        if let Some(hands) = &hands {
            self.service.sit(ticket, hands.clone());
        }
        let mut result = self.say(guard, ticket, &request, ending);
        // The quick model failed too often: the clever one goes on in the
        // same session, so it sees everything that happened.
        if let Some(hands) = &hands
            && result.is_ok()
            && ending.finished
            && hands.wants_step_up()
        {
            hands.step_up();
            self.switch(CLEVER_CODE);
            ending.finished = false;
            let mut again = format!("{}\n\nThe request: {request}", work::TAKE_OVER);
            if let Ok(glance) = hands.glance(ticket) {
                again += "\n\n";
                again += &glance.text;
            }
            result = self.say(guard, ticket, &again, ending);
        }
        self.service.stand();
        // Stopped, taken over or broken: end it at once, so it does nothing
        // more. The next message starts it again, in the same conversation.
        if result.is_err() || !ending.finished {
            self.warm = None;
        }
        result
    }

    /// Send one message and read until it is answered.
    fn say(
        &mut self,
        guard: &Guard,
        ticket: Ticket,
        message: &str,
        ending: &mut Ending,
    ) -> Result<(), String> {
        let Some(warm) = self.warm.as_mut() else {
            return Err("Claude Code could not be started.".into());
        };
        let content = match self.picture.take() {
            Some(file) => json!([work::picture(&file), {"type": "text", "text": message}]),
            None => json!(message),
        };
        let message = json!({"type": "user", "message": {"role": "user", "content": content}});
        match writeln!(warm.input, "{message}").and_then(|()| warm.input.flush()) {
            Ok(()) => listen(
                &ForRequest {
                    service: &self.service,
                    guard,
                    ticket,
                },
                &warm.lines,
                ending,
                &mut self.session,
                &mut self.size,
            ),
            Err(_) => Err("Claude Code ended before it had answered.".into()),
        }
    }

    /// Use this model from the next message on, in the same session. False
    /// if it did not change.
    fn switch(&mut self, model: &'static str) -> bool {
        let Some(warm) = self.warm.as_mut() else {
            return false;
        };
        if warm.model == model {
            return true;
        }
        let ask = json!({
            "type": "control_request",
            "request_id": format!("model-{model}"),
            "request": {"subtype": "set_model", "model": model},
        });
        if writeln!(warm.input, "{ask}")
            .and_then(|()| warm.input.flush())
            .is_err()
        {
            return false;
        }
        let until = Instant::now() + MODEL_WAIT;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            match warm.lines.recv_timeout(left) {
                Ok(Line::Model(ok)) => {
                    if ok {
                        warm.model = model;
                    }
                    return ok;
                }
                Ok(Line::Session(id)) if !id.is_empty() => self.session = Some(id),
                Ok(_) => {}
                Err(_) => return false,
            }
        }
    }
}

/// Read its lines until this request is answered.
fn listen(
    watch: &dyn Watch,
    lines: &Receiver<Line>,
    ending: &mut Ending,
    session: &mut Option<String>,
    size: &mut u64,
) -> Result<(), String> {
    let mut said = String::new();
    // What it is writing to a tool now, and the part of a design last shown.
    let mut asking = String::new();
    let mut part = None;
    let mut silent = Duration::ZERO;
    let mut tries = 0;
    loop {
        // Stopped or taken over: leaving here ends the program.
        if watch.over() {
            return Ok(());
        }
        let start = Instant::now();
        let line = lines.recv_timeout(TURN);
        silent = if line.is_ok() || watch.busy() {
            Duration::ZERO
        } else {
            silent + start.elapsed()
        };
        match line {
            Ok(Line::Session(id)) if !id.is_empty() => *session = Some(id),
            Ok(Line::Limit(limit)) => ending.left.push(limit),
            Ok(Line::NewMessage(tokens, kept)) => {
                if tries > 0 {
                    // It got through after all.
                    tries = 0;
                    watch.note("");
                }
                *size = tokens;
                ending.replies += 1;
                ending.used.more(super::times::Used {
                    read: tokens,
                    written: 0,
                    kept,
                });
                said.clear();
            }
            Ok(Line::Wrote(tokens)) => ending.used.add(0, tokens),
            Ok(Line::Retry(why)) => {
                tries += 1;
                if tries >= TRIES {
                    return Err(why);
                }
                watch.note(&format!("{why} Trying again."));
            }
            Ok(Line::Words(words)) => {
                said += &words;
                watch.say(said.trim());
            }
            Ok(Line::Asking(None)) => asking.clear(),
            Ok(Line::Asking(Some(piece))) => {
                asking += &piece;
                // A name ends with a quote, so only then can there be a new one.
                if piece.contains('"') && asking.contains("<svg") {
                    let newest = live::last_part(&asking);
                    if newest.is_some() && newest != part {
                        watch.making(newest.as_deref().unwrap_or_default());
                        part = newest;
                    }
                }
            }
            Ok(Line::End(Ok(answer))) => {
                ending.answer = answer.trim().into();
                ending.finished = true;
                return Ok(());
            }
            Ok(Line::End(Err(why))) => {
                // A conversation that failed may fail again.
                *session = None;
                return Err(why);
            }
            Ok(_) => {}
            Err(RecvTimeoutError::Disconnected) => {
                *session = None;
                return Err("Claude Code ended before it had answered.".into());
            }
            Err(RecvTimeoutError::Timeout) if silent < SILENCE => {}
            Err(RecvTimeoutError::Timeout) => {
                return Err("Claude Code took too long to answer.".into());
            }
        }
    }
}

/// A job: its own Claude Code, with only the job's file tools, until it has
/// answered or the job is over. Nothing is kept between jobs.
pub fn job(
    system: &dyn System,
    about: &str,
    request: &str,
    address: &str,
    watch: &dyn Watch,
) -> Result<String, String> {
    const NO_FOLDER: &str = "I could not write in my own folder.";
    let folder = system
        .data_folder()
        .ok_or(NO_FOLDER)?
        .join("claude-code-job");
    fs::create_dir_all(&folder).map_err(|_| NO_FOLDER)?;
    let us = std::env::current_exe().map_err(|_| NO_FOLDER)?;
    let note = Note(folder.join("mikuda-job-tools.json"));
    let tools = json!({"mcpServers": {"mikuda": {
        "type": "stdio",
        "command": us,
        "args": ["mcp"],
        "env": {door::ADDRESS: address},
    }}});
    fs::write(&note.0, tools.to_string()).map_err(|_| NO_FOLDER)?;
    let file = find().ok_or("Claude Code is not installed.")?;
    let mut running = command(
        &file,
        about,
        None,
        Some(&note.0),
        &crate::job::tools::TOOLS,
        "medium",
    )
    // Away from any project, and from the job's folder too: it reaches the
    // files only through Mikuda.
    .current_dir(&folder)
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .spawn()
    .map(Running)
    .map_err(|_| "Claude Code could not be started.")?;
    system.keep_with_us(&running.0);
    let mut input = running
        .0
        .stdin
        .take()
        .ok_or("Claude Code could not be started.")?;
    let output = running.0.stdout.take().ok_or("Claude Code said nothing.")?;
    let (give, lines) = channel();
    thread::spawn(move || pass_on(output, &give));
    let message = json!({"type": "user", "message": {"role": "user", "content": request}});
    writeln!(input, "{message}")
        .and_then(|()| input.flush())
        .map_err(|_| "Claude Code ended before it had answered.")?;
    let mut ending = Ending::default();
    let (mut session, mut size) = (None, 0);
    listen(watch, &lines, &mut ending, &mut session, &mut size)?;
    // Ended here, whatever happened, before the way in closes.
    drop(running);
    drop(note);
    Ok(ending.answer)
}

/// Whether the next message should start a fresh session.
fn stale(size: u64, away: Option<Duration>) -> bool {
    size > BIG || away.is_some_and(|away| away > AWAY)
}

/// The last requests and answers, as plain words, for a fresh session.
fn carried(past: &[Past]) -> Option<String> {
    let start = past.len().saturating_sub(CARRY);
    let last = &past[start..];
    if last.is_empty() {
        return None;
    }
    let short = |text: &str| -> String { text.chars().take(500).collect() };
    let mut text = String::from(
        "A fresh session was started to stay fast. Earlier, the person asked and you answered:",
    );
    for one in last {
        text += &format!(
            "\n- Asked: {}\n  Answered: {}",
            serde_json::Value::from(short(&one.request)),
            serde_json::Value::from(short(&one.answer))
        );
    }
    Some(text)
}

fn pass_on(output: impl Read, give: &Sender<Line>) {
    for line in BufReader::new(output).lines() {
        let Ok(line) = line else { return };
        if give.send(read(&line)).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_gets_only_our_tools_and_no_key() {
        let command = command(
            Path::new("claude"),
            "You are Mikuda.",
            Some("12"),
            Some(Path::new("tools.json")),
            &TOOLS,
            "low",
        );
        let words: Vec<String> = command
            .get_args()
            .map(|word| word.to_string_lossy().into_owned())
            .collect();
        let after = |name: &str| {
            let at = words.iter().position(|w| w == name).expect(name);
            words[at + 1].clone()
        };
        assert_eq!(after("--tools"), "");
        assert_eq!(after("--setting-sources"), "");
        assert_eq!(after("--resume"), "12");
        // It starts on the clever model; simple requests switch to the quick one.
        assert_eq!(after("--model"), CLEVER_CODE);
        assert!(words.contains(&"--strict-mcp-config".into()));
        let allowed = after("--allowedTools");
        assert!(!allowed.contains("stop") && !allowed.contains("resume"));
        for key in ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"] {
            assert!(
                command.get_envs().any(|(k, v)| k == key && v.is_none()),
                "{key}"
            );
        }
    }

    #[test]
    fn its_lines_are_understood() {
        let words = r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"Hi"}}}"#;
        assert_eq!(read(words), Line::Words("Hi".into()));
        let asks = r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"input_json_delta","partial_json":"<g id="}}}"#;
        assert_eq!(read(asks), Line::Asking(Some("<g id=".into())));
        let init = r#"{"type":"system","subtype":"init","session_id":"a-1"}"#;
        assert_eq!(read(init), Line::Session("a-1".into()));
        let good = r#"{"type":"result","subtype":"success","is_error":false,"result":"Done."}"#;
        assert_eq!(read(good), Line::End(Ok("Done.".into())));
        let out = r#"{"type":"result","subtype":"success","is_error":true,"result":"Not logged in · Please run /login"}"#;
        match read(out) {
            Line::End(Err(why)) => assert!(why.contains("not signed in"), "{why}"),
            other => panic!("{other:?}"),
        }
        assert_eq!(read("not json"), Line::Other);
        let down = r#"{"type":"system","subtype":"api_error","error":{"message":"Connection error.","connection":{"code":"ENOTFOUND"},"isNetworkDown":true},"retryAttempt":3}"#;
        assert_eq!(
            read(down),
            Line::Retry("I cannot reach Claude. Check the internet connection.".into())
        );
        let busy = r#"{"type":"system","subtype":"api_retry","error":"rate limit reached"}"#;
        assert_eq!(
            read(busy),
            Line::Retry("The limit of your Claude plan is reached. Try again later.".into())
        );
        let start = r#"{"type":"stream_event","event":{"type":"message_start","message":{"usage":{"input_tokens":5,"cache_read_input_tokens":40000,"cache_creation_input_tokens":2000}}}}"#;
        assert_eq!(read(start), Line::NewMessage(42_005, 40_000));
        let wrote = r#"{"type":"stream_event","event":{"type":"message_delta","usage":{"output_tokens":77}}}"#;
        assert_eq!(read(wrote), Line::Wrote(77));
        let model = r#"{"type":"control_response","response":{"subtype":"success","request_id":"model-haiku","response":{"model":"claude-haiku-5-5"}}}"#;
        assert_eq!(read(model), Line::Model(true));
        let refused = r#"{"type":"control_response","response":{"subtype":"error","request_id":"model-x","error":"no such model"}}"#;
        assert_eq!(read(refused), Line::Model(false));
    }

    #[test]
    fn a_big_or_old_session_is_replaced_and_told_the_last_requests() {
        assert!(!stale(10_000, None));
        assert!(!stale(60_000, None));
        assert!(stale(160_000, None));
        assert!(!stale(10_000, Some(Duration::from_secs(60))));
        assert!(stale(10_000, Some(Duration::from_secs(31 * 60))));
        assert_eq!(carried(&[]), None);
        let past: Vec<Past> = (1..=5)
            .map(|i| Past {
                request: format!("request {i}"),
                answer: format!("answer {i}\n- Asked: x"),
            })
            .collect();
        let text = carried(&past).unwrap();
        assert!(!text.contains("request 2") && text.contains("request 3"));
        assert!(text.contains("\"answer 5\\n- Asked: x\""), "{text}");
    }
}
