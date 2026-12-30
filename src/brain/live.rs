//! Gemini Live: a brain that watches the screen as video while a task runs.
//! One WebSocket per task. Frames go about once a second, only while the
//! task runs; the connection closes when it ends, is stopped or taken over.
//! Every action it asks for goes through the same hands and guard as the
//! other brains. See `docs/describe/brains.md`.

use std::{
    io::ErrorKind,
    net::{TcpStream, ToSocketAddrs},
    sync::mpsc::{RecvTimeoutError, channel},
    thread,
    time::{Duration, Instant},
};

use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Value, json};
use tungstenite::{
    Message, WebSocket,
    handshake::{HandshakeError, HandshakeRole},
    protocol::{CloseFrame, frame::coding::CloseCode},
    stream::MaybeTlsStream,
};

use super::{
    Ending, Past,
    messages::Secret,
    work::{REPLIES_AT_MOST, TOOLS, TURN},
};
use crate::{
    guard::{Display, Guard, Ticket, Trouble},
    hands::{self, Answer, Hands},
};

pub const URL: &str = "wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent";
pub const MODEL: &str = "models/gemini-live-1";
/// Google takes at most one picture a second.
const FRAME_EVERY: Duration = Duration::from_secs(1);
/// Longest side of each frame.
pub const FRAME_SIZE: u32 = 1024;
const CONNECT_TIME: Duration = Duration::from_secs(15);
/// An end of turn just after a result counts once nothing follows this long.
const QUIET_END: Duration = Duration::from_secs(5);

/// Added to who it is: how the video and the picture numbers work.
const VIDEO: &str = "\n- You see the screen as video, about one picture a second, while you work. \
                     In act and draw you may leave out picture: Mikuda then uses the newest \
                     picture it sent you. Tool results name pictures, but only the video shows \
                     them.\n- Use one tool at a time and wait for its result.";

/// It ended well: its last words are the answer.
fn finish(ending: &mut Ending, said: &str) {
    if !said.trim().is_empty() {
        ending.answer = said.trim().into();
    }
    ending.finished = true;
}

type Socket = WebSocket<MaybeTlsStream<TcpStream>>;

/// Why talking ended early. `None`: the guard ended it and has said why.
type Over = Option<String>;

struct Frame {
    id: u64,
    jpeg: Vec<u8>,
    captured_at: Instant,
}

pub struct Live<'a> {
    pub guard: &'a Guard,
    pub display: &'a dyn Display,
    /// `None` when Mikuda may only answer: then no screen is sent at all.
    pub hands: Option<&'a Hands>,
    pub url: &'a str,
    pub key: Option<&'a Secret>,
    pub model: &'a str,
    pub about: &'a str,
    pub past: &'a [Past],
    /// What the user marked, to look at with the request.
    pub picture: Option<Vec<u8>>,
    /// The longest it may stay silent while nothing runs.
    pub limit: Duration,
}

/// What one message from the server holds.
#[derive(Debug, PartialEq)]
enum Heard {
    Ready,
    Words(String),
    Calls(Vec<(String, String, Value)>),
    /// How many tokens were read and written for this answer.
    Used(u64, u64),
    TurnDone,
}

/// The parts of one server message that matter. Sound is ignored.
fn heard(bytes: &[u8]) -> Result<Vec<Heard>, String> {
    let message: Value = serde_json::from_slice(bytes)
        .map_err(|_| "Gemini Live sent something that is not understood.".to_string())?;
    let mut all = Vec::new();
    if message.get("setupComplete").is_some() {
        all.push(Heard::Ready);
    }
    let content = &message["serverContent"];
    if let Some(text) = content["outputTranscription"]["text"].as_str()
        && !text.is_empty()
    {
        all.push(Heard::Words(text.into()));
    }
    for part in content["modelTurn"]["parts"]
        .as_array()
        .into_iter()
        .flatten()
    {
        if part["thought"] != json!(true)
            && let Some(text) = part["text"].as_str()
            && !text.is_empty()
        {
            all.push(Heard::Words(text.into()));
        }
    }
    let calls: Vec<_> = message["toolCall"]["functionCalls"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|call| {
            (
                call["id"].as_str().unwrap_or_default().to_string(),
                call["name"].as_str().unwrap_or_default().to_string(),
                call["args"].clone(),
            )
        })
        .collect();
    if !calls.is_empty() {
        all.push(Heard::Calls(calls));
    }
    let usage = &message["usageMetadata"];
    if usage.is_object() {
        let count = |name: &str| usage[name].as_u64().unwrap_or(0);
        all.push(Heard::Used(
            count("promptTokenCount"),
            count("responseTokenCount"),
        ));
    }
    if content["turnComplete"] == json!(true) {
        all.push(Heard::TurnDone);
    }
    Ok(all)
}

/// Gemini takes a smaller kind of schema: no `additionalProperties`.
fn schema(value: &Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .filter(|(name, _)| *name != "additionalProperties")
                .map(|(name, inner)| (name.clone(), schema(inner)))
                .collect(),
        ),
        Value::Array(list) => Value::Array(list.iter().map(schema).collect()),
        other => other.clone(),
    }
}

/// A missing picture is the newest frame sent: what the brain saw last.
fn with_picture(name: &str, args: Value, newest: Option<u64>) -> Value {
    let (Some(newest), true) = (newest, matches!(name, "act" | "draw")) else {
        return args;
    };
    match args {
        Value::Object(mut map) => {
            if map.get("picture").is_none_or(Value::is_null) {
                map.insert("picture".into(), json!(newest));
            }
            Value::Object(map)
        }
        other => other,
    }
}

/// Where to connect. Only a safe connection, except to this PC for tests.
fn place(url: &str) -> Result<(String, u16), String> {
    let refused = || "That is not a safe address for Gemini Live.".to_string();
    let (rest, port, safe) = if let Some(rest) = url.strip_prefix("wss://") {
        (rest, 443, true)
    } else if let Some(rest) = url.strip_prefix("ws://") {
        (rest, 80, false)
    } else {
        return Err(refused());
    };
    let host_port = rest.split(['/', '?']).next().unwrap_or_default();
    let (host, port) = match host_port.rsplit_once(':') {
        Some((host, number)) => (host, number.parse().map_err(|_| refused())?),
        None => (host_port, port),
    };
    if host.is_empty() || (!safe && host != "127.0.0.1") {
        return Err(refused());
    }
    Ok((host.into(), port))
}

/// An error in words for the user. Never holds the key.
fn not_reached<S: HandshakeRole>(error: &HandshakeError<S>) -> String {
    use tungstenite::Error;
    match error {
        HandshakeError::Failure(Error::Http(response)) => match response.status().as_u16() {
            400 => "Gemini Live did not accept the request. Check GEMINI_API_KEY.",
            401 | 403 => "Google does not accept the key. Check GEMINI_API_KEY.",
            404 => "Gemini Live was not found at Google.",
            429 => "The Gemini limit is reached. Try again in a while.",
            500..=599 => "Gemini Live is busy or down. Try again in a while.",
            _ => "Gemini Live did not accept the connection.",
        },
        HandshakeError::Failure(Error::Tls(_)) => "I could not make a safe connection to Google.",
        _ => "I cannot reach Gemini Live. Check the internet.",
    }
    .into()
}

fn connect(url: &str, key: Option<&Secret>) -> Result<Socket, String> {
    let (host, port) = place(url)?;
    let lost = || "I cannot reach Gemini Live. Check the internet.".to_string();
    let addresses = (host.as_str(), port)
        .to_socket_addrs()
        .map_err(|_| lost())?;
    let stream = addresses
        .into_iter()
        .find_map(|address| TcpStream::connect_timeout(&address, CONNECT_TIME).ok())
        .ok_or_else(lost)?;
    stream
        .set_read_timeout(Some(CONNECT_TIME))
        .map_err(|_| lost())?;
    stream
        .set_write_timeout(Some(CONNECT_TIME))
        .map_err(|_| lost())?;
    let _ = stream.set_nodelay(true);
    let address = match key {
        Some(key) => format!("{url}?key={}", key.reveal()),
        None => url.into(),
    };
    let (socket, _) = tungstenite::client_tls_with_config(address, stream, None, None)
        .map_err(|error| not_reached(&error))?;
    // From here on nothing waits: reading and sending take turns.
    let raw = match socket.get_ref() {
        MaybeTlsStream::Plain(stream) => stream,
        MaybeTlsStream::NativeTls(stream) => stream.get_ref(),
        _ => return Err(lost()),
    };
    raw.set_nonblocking(true).map_err(|_| lost())?;
    Ok(socket)
}

/// One open session.
struct Line {
    socket: Socket,
    /// To keep the key out of what Google says back.
    key: Option<String>,
}

const LOST: &str = "The connection to Gemini Live broke.";

impl Line {
    fn put(&mut self, value: &Value) -> Result<(), String> {
        match self.socket.send(Message::text(value.to_string())) {
            Ok(()) => Ok(()),
            // Queued; it goes out with the next flush.
            Err(tungstenite::Error::Io(error)) if error.kind() == ErrorKind::WouldBlock => Ok(()),
            Err(_) => Err(LOST.into()),
        }
    }

    fn flush(&mut self) -> Result<(), String> {
        match self.socket.flush() {
            Ok(()) => Ok(()),
            Err(tungstenite::Error::Io(error)) if error.kind() == ErrorKind::WouldBlock => Ok(()),
            Err(_) => Err(LOST.into()),
        }
    }

    /// The next whole message, or `None` if there is none yet.
    fn next(&mut self) -> Result<Option<Vec<u8>>, String> {
        loop {
            match self.socket.read() {
                Ok(Message::Text(text)) => return Ok(Some(text.as_bytes().to_vec())),
                Ok(Message::Binary(bytes)) => return Ok(Some(bytes.to_vec())),
                Ok(Message::Close(frame)) => return Err(self.closed(frame.as_ref())),
                Ok(_) => {}
                Err(tungstenite::Error::Io(error)) if error.kind() == ErrorKind::WouldBlock => {
                    return Ok(None);
                }
                Err(_) => return Err(LOST.into()),
            }
        }
    }

    /// Why Google closed it, in its own short words.
    fn closed(&self, frame: Option<&CloseFrame>) -> String {
        let Some(frame) = frame else {
            return "Gemini Live closed the connection.".into();
        };
        let mut reason: String = frame.reason.chars().take(160).collect();
        if let Some(key) = &self.key {
            reason = reason.replace(key.as_str(), "(key)");
        }
        let code = u16::from(frame.code);
        match frame.code {
            CloseCode::Normal | CloseCode::Away if reason.is_empty() => {
                "Gemini Live closed the connection.".into()
            }
            _ => format!("Gemini Live closed the connection ({code}): {reason}"),
        }
    }

    fn close(mut self) {
        let _ = self.socket.close(None);
        let _ = self.socket.flush();
    }
}

impl Live<'_> {
    /// Do the request. The guard already counts it as running.
    pub fn run(&self, ticket: Ticket, request: &str) -> Ending {
        let mut ending = Ending::default();
        let over = match self.open(ticket) {
            Ok((mut line, first_frame)) => {
                let over = self.talk(ticket, &mut line, request, &mut ending, first_frame);
                line.close();
                over
            }
            Err(over) => Err(over),
        };
        if let Err(Some(why)) = over {
            self.guard.give_up(ticket, &why);
        }
        ending
    }

    /// Connect and say who it is, without blocking Stop.
    fn open(&self, ticket: Ticket) -> Result<(Line, Option<Frame>), Over> {
        let (give, take) = channel();
        let url = self.url.to_string();
        let key = self.key.cloned();
        thread::spawn(move || {
            let _ = give.send(connect(&url, key.as_ref()));
        });
        let start = Instant::now();
        let socket = loop {
            self.guard.check(ticket).map_err(|_| None)?;
            match take.recv_timeout(TURN) {
                Ok(socket) => break socket.map_err(Some)?,
                Err(RecvTimeoutError::Timeout) if start.elapsed() < CONNECT_TIME * 2 => {}
                Err(_) => return Err(Some("I cannot reach Gemini Live.".into())),
            }
        };
        let mut line = Line {
            socket,
            key: self.key.map(|key| key.reveal().to_string()),
        };
        line.put(&self.setup())?;
        let start = Instant::now();
        // Prepare the first screenshot while the server accepts the session.
        // Send it only after setup completes, and refresh it if setup took too long.
        line.flush()?;
        let first_frame = self
            .hands
            .map(|hands| Self::capture(ticket, hands))
            .transpose()?;
        loop {
            self.guard.check(ticket).map_err(|_| None)?;
            line.flush()?;
            while let Some(bytes) = line.next()? {
                if heard(&bytes)?.contains(&Heard::Ready) {
                    return Ok((line, first_frame));
                }
            }
            if start.elapsed() > CONNECT_TIME {
                return Err(Some("Gemini Live did not answer.".into()));
            }
            thread::sleep(TURN);
        }
    }

    fn setup(&self) -> Value {
        let mut about = self.about.to_string();
        let mut setup = json!({
            "model": self.model,
            // Live models answer only with sound. Its words come as text too.
            "generationConfig": {"responseModalities": ["AUDIO"]},
            "outputAudioTranscription": {},
            // Without this, video ends a session after 2 minutes.
            "contextWindowCompression": {"slidingWindow": {}},
        });
        if self.hands.is_some() {
            about += VIDEO;
            let declarations: Vec<Value> = hands::tools(&TOOLS)
                .into_iter()
                .map(|(name, about, parts)| {
                    json!({
                        "name": name,
                        "description": about,
                        "parameters": schema(&parts),
                        // Never act on a screen it has not seen change.
                        "behavior": "BLOCKING",
                    })
                })
                .collect();
            setup["tools"] = json!([{"functionDeclarations": declarations}]);
        }
        setup["systemInstruction"] = json!({"parts": [{"text": about}]});
        json!({"setup": setup})
    }

    fn capture(ticket: Ticket, hands: &Hands) -> Result<Frame, Over> {
        let captured_at = Instant::now();
        let (id, jpeg) = hands
            .frame(ticket, FRAME_SIZE)
            .map_err(|trouble| match trouble {
                Trouble::Refused(why) => Some(why),
                Trouble::Ended => None,
            })?;
        Ok(Frame {
            id,
            jpeg,
            captured_at,
        })
    }

    fn send_frame(&self, ticket: Ticket, line: &mut Line, frame: Frame) -> Result<u64, Over> {
        // Nothing goes out once the work is over.
        self.guard.check(ticket).map_err(|_| None)?;
        line.put(&json!({"realtimeInput": {"video": {
            "data": BASE64_STANDARD.encode(frame.jpeg),
            "mimeType": "image/jpeg",
        }}}))?;
        Ok(frame.id)
    }

    fn frame(&self, ticket: Ticket, line: &mut Line, hands: &Hands) -> Result<u64, Over> {
        self.send_frame(ticket, line, Self::capture(ticket, hands)?)
    }

    fn talk(
        &self,
        ticket: Ticket,
        line: &mut Line,
        request: &str,
        ending: &mut Ending,
        first_frame: Option<Frame>,
    ) -> Result<(), Over> {
        let mut newest = None;
        if let Some(hands) = self.hands {
            let frame = match first_frame {
                Some(frame) if frame.captured_at.elapsed() < FRAME_EVERY => frame,
                _ => Self::capture(ticket, hands)?,
            };
            newest = Some(self.send_frame(ticket, line, frame)?);
        }
        if let Some(file) = &self.picture {
            self.guard.check(ticket).map_err(|_| None)?;
            line.put(&json!({"realtimeInput": {"video": {
                "data": BASE64_STANDARD.encode(file),
                "mimeType": "image/jpeg",
            }}}))?;
        }
        let mut last_frame = Instant::now();
        let mut turns = Vec::new();
        for past in self.past {
            turns.push(json!({"role": "user", "parts": [{"text": past.request}]}));
            turns.push(json!({"role": "model", "parts": [{"text": past.answer}]}));
        }
        let request = match self.hands {
            Some(hands) => format!("{request}{}", hands.surroundings()),
            None => request.to_string(),
        };
        turns.push(json!({"role": "user", "parts": [{"text": request}]}));
        line.put(&json!({"clientContent": {"turns": turns, "turnComplete": true}}))?;

        ending.replies = 1;
        let mut said = String::new();
        let mut last_heard = Instant::now();
        // A result was sent and the brain has not gone on yet: an end of
        // turn now may belong to the time before it, so it counts only if
        // nothing follows for a while.
        let mut waiting = false;
        let mut quiet_end: Option<Instant> = None;
        loop {
            self.guard.check(ticket).map_err(|_| None)?;
            while let Some(bytes) = line.next()? {
                last_heard = Instant::now();
                for one in heard(&bytes)? {
                    match one {
                        Heard::Ready => {}
                        Heard::Used(read, written) => ending.used.add(read, written),
                        Heard::Words(words) => {
                            waiting = false;
                            quiet_end = None;
                            said += &words;
                            self.display.say(said.trim());
                        }
                        Heard::Calls(calls) => {
                            quiet_end = None;
                            ending.replies += 1;
                            if ending.replies > REPLIES_AT_MOST {
                                return Err(Some("That took too many steps, so I stopped.".into()));
                            }
                            if !said.trim().is_empty() {
                                ending.answer = said.trim().into();
                            }
                            said.clear();
                            let answers = self.run_calls(ticket, calls, newest)?;
                            // Queue the updated screen before the blocking tool
                            // result lets the model plan its next action.
                            if let Some(hands) = self.hands {
                                newest = Some(self.frame(ticket, line, hands)?);
                                last_frame = Instant::now();
                            }
                            line.put(&json!({"toolResponse": {"functionResponses": answers}}))?;
                            waiting = true;
                            // Only waiting counts, not the time actions take.
                            last_heard = Instant::now();
                        }
                        Heard::TurnDone if !waiting => {
                            finish(ending, &said);
                            return Ok(());
                        }
                        Heard::TurnDone => quiet_end = Some(Instant::now()),
                    }
                }
            }
            if quiet_end.is_some_and(|at| at.elapsed() >= QUIET_END) {
                finish(ending, &said);
                return Ok(());
            }
            if let Some(hands) = self.hands
                && last_frame.elapsed() >= FRAME_EVERY
            {
                newest = Some(self.frame(ticket, line, hands)?);
                last_frame = Instant::now();
            }
            line.flush()?;
            if last_heard.elapsed() > self.limit {
                return Err(Some("The brain took too long to answer.".into()));
            }
            thread::sleep(TURN);
        }
    }

    /// Each call through the hands, in order. One bad one stops the rest.
    fn run_calls(
        &self,
        ticket: Ticket,
        calls: Vec<(String, String, Value)>,
        newest: Option<u64>,
    ) -> Result<Vec<Value>, Over> {
        let mut answers: Vec<Value> = Vec::new();
        let mut failed = false;
        for (id, name, args) in calls {
            let answer = if failed {
                Answer::failed("Not done, because something before it failed.")
            } else if let Some(hands) = self.hands {
                let args = with_picture(&name, args, newest);
                hands
                    .run(ticket, hands::read(&name, &args))
                    .map_err(|_| None)?
            } else {
                Answer::failed("Not done. You can only answer.")
            };
            failed |= answer.failed;
            // Pictures are not sent back: the video shows the screen.
            let response = if answer.failed {
                json!({"error": answer.text})
            } else {
                json!({"output": answer.text})
            };
            answers.push(json!({"id": id, "name": name, "response": response}));
        }
        Ok(answers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_safe_addresses_or_this_pc() {
        assert_eq!(place(URL).unwrap().1, 443);
        assert_eq!(
            place("ws://127.0.0.1:5000/x").unwrap(),
            ("127.0.0.1".into(), 5000)
        );
        for wrong in [
            "ws://example.com/x",
            "http://127.0.0.1/x",
            "wss://",
            "wss://host:port/",
        ] {
            assert!(place(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn server_messages_are_read_and_sound_is_ignored() {
        let message = json!({"serverContent": {
            "modelTurn": {"parts": [{"inlineData": {"data": "AAAA"}}, {"text": "hm", "thought": true}]},
            "outputTranscription": {"text": "Hello"},
            "turnComplete": true,
        }});
        assert_eq!(
            heard(message.to_string().as_bytes()).unwrap(),
            [Heard::Words("Hello".into()), Heard::TurnDone]
        );
        let call = json!({"toolCall": {"functionCalls": [{"id": "1", "name": "act", "args": {"action": "keys"}}]}});
        assert_eq!(
            heard(call.to_string().as_bytes()).unwrap(),
            [Heard::Calls(vec![(
                "1".into(),
                "act".into(),
                json!({"action": "keys"})
            )])]
        );
        assert_eq!(heard(b"{\"setupComplete\": {}}").unwrap(), [Heard::Ready]);
        assert!(heard(b"not json").is_err());
    }

    #[test]
    fn a_missing_picture_is_the_newest_frame_and_a_given_one_stays() {
        let act = with_picture("act", json!({"action": "click"}), Some(7));
        assert_eq!(act["picture"], 7);
        let given = with_picture("act", json!({"action": "click", "picture": 3}), Some(7));
        assert_eq!(given["picture"], 3);
        let look = with_picture("look", json!({}), Some(7));
        assert!(look.get("picture").is_none());
        let none = with_picture("act", json!({"action": "click"}), None);
        assert!(none.get("picture").is_none());
    }

    #[test]
    fn the_schema_loses_what_gemini_does_not_take() {
        let tools = hands::tools(&TOOLS);
        for (_, _, parts) in &tools {
            assert!(!schema(parts).to_string().contains("additionalProperties"));
        }
        assert_eq!(tools.len(), TOOLS.len());
    }
}

/// Against a pretend Gemini Live on this PC and the pretend desktop. Nothing
/// leaves this PC and nothing real is touched.
#[cfg(test)]
mod pretend_tests {
    use std::{
        net::TcpListener,
        sync::{Arc, Mutex},
        thread::JoinHandle,
    };

    use tungstenite::handshake::server::{Request, Response};

    use super::*;
    use crate::{
        guard::State,
        input::Input,
        pretend::{self, Pretend, Screen},
    };

    type Pretended = WebSocket<TcpStream>;

    /// A server that runs `script` for one connection, and keeps the
    /// address it was asked at.
    fn server(
        script: impl FnOnce(&mut Pretended) + Send + 'static,
    ) -> (String, Arc<Mutex<String>>, JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("ws://{}/live", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(String::new()));
        let keep = asked.clone();
        let done = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            let mut socket = tungstenite::accept_hdr(stream, |request: &Request, response| {
                *keep.lock().unwrap() = request.uri().to_string();
                Ok::<Response, _>(response)
            })
            .unwrap();
            script(&mut socket);
        });
        (url, asked, done)
    }

    /// The next message, as JSON. Video frames are counted, not given.
    fn next(socket: &mut Pretended, frames: &mut usize) -> Option<Value> {
        loop {
            match socket.read().ok()? {
                Message::Text(text) => {
                    let value: Value = serde_json::from_str(&text).unwrap();
                    if value["realtimeInput"]["video"]["mimeType"] == "image/jpeg" {
                        *frames += 1;
                        continue;
                    }
                    return Some(value);
                }
                Message::Close(_) => return None,
                _ => {}
            }
        }
    }

    fn send(socket: &mut Pretended, value: Value) {
        socket.send(Message::text(value.to_string())).unwrap();
    }

    struct Rig {
        desk: Arc<Pretend>,
        screen: Arc<Screen>,
        guard: Arc<Guard>,
        ticket: Ticket,
        hands: Hands,
    }

    fn rig() -> Rig {
        let (desk, screen, guard) = pretend::rig();
        let ticket = guard.begin_talking().unwrap();
        let hands = Hands::new(guard.clone(), screen.clone(), Some(256));
        Rig {
            desk,
            screen,
            guard,
            ticket,
            hands,
        }
    }

    impl Rig {
        fn live<'a>(&'a self, url: &'a str, key: Option<&'a Secret>, acts: bool) -> Live<'a> {
            Live {
                guard: &self.guard,
                display: &*self.screen,
                hands: acts.then_some(&self.hands),
                url,
                key,
                model: MODEL,
                about: "You are Mikuda.",
                past: &[],
                picture: None,
                limit: Duration::from_secs(10),
            }
        }

        fn typed(&self) -> String {
            self.desk
                .world()
                .inputs()
                .iter()
                .filter_map(|input| match input {
                    Input::Text(letter) => Some(*letter),
                    _ => None,
                })
                .collect()
        }

        fn problem(&self) -> String {
            let problems = self.screen.problems.lock().unwrap();
            problems.last().cloned().unwrap_or_default()
        }
    }

    #[test]
    fn it_watches_acts_through_the_hands_and_answers() {
        let rig = rig();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let keep = seen.clone();
        let (url, asked, done) = server(move |socket| {
            let mut frames = 0;
            let setup = next(socket, &mut frames).unwrap();
            send(socket, json!({"setupComplete": {}}));
            let request = next(socket, &mut frames).unwrap();
            assert!(frames >= 1, "the screen comes before the request");
            send(
                socket,
                json!({"toolCall": {"functionCalls": [{"id": "a", "name": "act", "args": {"action": "type", "text": "hello"}}]}}),
            );
            let result = next(socket, &mut frames).unwrap();
            assert!(
                frames >= 2,
                "the updated screen comes before the tool result"
            );
            send(
                socket,
                json!({"serverContent": {"outputTranscription": {"text": "I typed "}}}),
            );
            send(
                socket,
                json!({"serverContent": {"outputTranscription": {"text": "hello."}, "turnComplete": true}}),
            );
            let after = next(socket, &mut frames);
            keep.lock()
                .unwrap()
                .extend([setup, request, result, json!(frames), json!(after)]);
        });
        let key = Secret::new("test-key").unwrap();
        let ending = rig
            .live(&url, Some(&key), true)
            .run(rig.ticket, "type hello");
        done.join().unwrap();
        assert!(ending.finished, "{}", rig.problem());
        assert_eq!(ending.answer, "I typed hello.");
        assert_eq!(ending.replies, 2);
        assert_eq!(rig.typed(), "hello");
        assert!(asked.lock().unwrap().ends_with("?key=test-key"));

        let seen = seen.lock().unwrap();
        let setup = &seen[0]["setup"];
        assert_eq!(setup["model"], MODEL);
        assert_eq!(setup["generationConfig"]["responseModalities"][0], "AUDIO");
        assert!(setup["contextWindowCompression"].is_object());
        let declarations = setup["tools"][0]["functionDeclarations"]
            .as_array()
            .unwrap();
        assert_eq!(declarations.len(), TOOLS.len());
        assert!(declarations.iter().all(|one| one["behavior"] == "BLOCKING"));
        let about = setup["systemInstruction"]["parts"][0]["text"]
            .as_str()
            .unwrap();
        assert!(about.contains("video"), "{about}");
        let turns = seen[1]["clientContent"]["turns"].as_array().unwrap();
        assert!(
            turns[0]["parts"][0]["text"]
                .as_str()
                .unwrap()
                .starts_with("type hello")
        );
        let answer = &seen[2]["toolResponse"]["functionResponses"][0];
        assert_eq!(answer["id"], "a");
        assert!(answer["response"]["output"].is_string(), "{answer}");
        // A frame went at once after the action, and the line was closed.
        assert!(seen[3].as_u64().unwrap() >= 2);
        assert!(seen[4].is_null());
    }

    #[test]
    fn a_bad_action_is_an_error_and_stops_the_ones_after_it() {
        let rig = rig();
        let seen = Arc::new(Mutex::new(Value::Null));
        let keep = seen.clone();
        let (url, _, done) = server(move |socket| {
            let mut frames = 0;
            next(socket, &mut frames).unwrap();
            send(socket, json!({"setupComplete": {}}));
            next(socket, &mut frames).unwrap();
            send(
                socket,
                json!({"toolCall": {"functionCalls": [
                    {"id": "a", "name": "act", "args": {"action": "fly"}},
                    {"id": "b", "name": "act", "args": {"action": "type", "text": "no"}},
                ]}}),
            );
            *keep.lock().unwrap() = next(socket, &mut frames).unwrap();
            send(socket, json!({"serverContent": {"turnComplete": true}}));
            let _ = next(socket, &mut frames);
        });
        let start = Instant::now();
        let ending = rig.live(&url, None, true).run(rig.ticket, "do it");
        done.join().unwrap();
        assert!(ending.finished);
        // A silent end of turn after a result counts after a while.
        assert!(start.elapsed() >= QUIET_END);
        assert_eq!(rig.typed(), "");
        let seen = seen.lock().unwrap();
        let answers = seen["toolResponse"]["functionResponses"]
            .as_array()
            .unwrap();
        assert!(answers[0]["response"]["error"].is_string());
        assert!(
            answers[1]["response"]["error"]
                .as_str()
                .unwrap()
                .contains("before it failed")
        );
    }

    #[test]
    fn stopping_ends_it_at_once_and_the_screen_stops_going() {
        let rig = rig();
        let frames_after = Arc::new(Mutex::new(None));
        let keep = frames_after.clone();
        // The time runs from when the request is there, so a busy computer
        // cannot end it before it began.
        let (asked, ready) = std::sync::mpsc::channel();
        let (url, _, done) = server(move |socket| {
            let mut frames = 0;
            next(socket, &mut frames).unwrap();
            send(socket, json!({"setupComplete": {}}));
            next(socket, &mut frames).unwrap();
            asked.send(Instant::now()).unwrap();
            // Silence: read until the other side closes.
            while next(socket, &mut frames).is_some() {}
            *keep.lock().unwrap() = Some(frames);
        });
        let guard = rig.guard.clone();
        let stopper = thread::spawn(move || {
            let start = ready.recv().unwrap();
            thread::sleep(Duration::from_millis(1500));
            guard.stop();
            start
        });
        let ending = rig.live(&url, None, true).run(rig.ticket, "wait");
        let start = stopper.join().unwrap();
        assert!(!ending.finished);
        assert!(start.elapsed() < Duration::from_secs(3));
        assert_eq!(rig.guard.state(), State::Stopped);
        done.join().unwrap();
        // About one frame a second, and none once it was over.
        let frames = frames_after.lock().unwrap().unwrap();
        assert!((1..=3).contains(&frames), "{frames}");
    }

    #[test]
    fn words_only_sends_no_screen_and_no_tools() {
        let (desk, screen, guard) = pretend::rig();
        let ticket = guard.begin_words().unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let keep = seen.clone();
        let (url, _, done) = server(move |socket| {
            let mut frames = 0;
            let setup = next(socket, &mut frames).unwrap();
            send(socket, json!({"setupComplete": {}}));
            next(socket, &mut frames).unwrap();
            send(
                socket,
                json!({"serverContent": {"outputTranscription": {"text": "Hi."}, "turnComplete": true}}),
            );
            let _ = next(socket, &mut frames);
            keep.lock().unwrap().extend([setup, json!(frames)]);
        });
        let hands = Hands::new(guard.clone(), screen.clone(), None);
        let rig = Rig {
            desk,
            screen,
            guard,
            ticket,
            hands,
        };
        let ending = rig.live(&url, None, false).run(ticket, "hello");
        done.join().unwrap();
        assert!(ending.finished);
        assert_eq!(ending.answer, "Hi.");
        let seen = seen.lock().unwrap();
        assert!(seen[0]["setup"].get("tools").is_none());
        assert_eq!(seen[1], 0);
    }

    #[test]
    fn a_close_from_google_is_plain_words_without_the_key() {
        let rig = rig();
        let (url, _, done) = server(move |socket| {
            let mut frames = 0;
            next(socket, &mut frames).unwrap();
            let _ = socket.close(Some(CloseFrame {
                code: CloseCode::Policy,
                reason: "API key secret-key not valid".into(),
            }));
            while next(socket, &mut frames).is_some() {}
        });
        let key = Secret::new("secret-key").unwrap();
        let ending = rig.live(&url, Some(&key), true).run(rig.ticket, "hi");
        done.join().unwrap();
        assert!(!ending.finished);
        let problem = rig.problem();
        assert!(problem.contains("1008"), "{problem}");
        assert!(!problem.contains("secret-key"), "{problem}");
        assert_eq!(rig.guard.state(), State::Ready);
    }

    #[test]
    fn an_unsafe_address_is_never_used() {
        let rig = rig();
        let ending = rig
            .live("ws://example.com/live", None, true)
            .run(rig.ticket, "hi");
        assert!(!ending.finished);
        assert!(rig.problem().contains("safe"), "{}", rig.problem());
    }
}
