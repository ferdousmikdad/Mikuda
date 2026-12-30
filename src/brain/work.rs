//! From a request to actions and back, until the brain has nothing more to do.
//! See `docs/describe/action-loop.md`.

use std::{
    sync::{Arc, mpsc::RecvTimeoutError},
    time::{Duration, Instant},
};

use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Value, json};

use super::{
    Ending, Past,
    messages::{CLAUDE, Got, Server, ask},
    times::Used,
};
use crate::{
    guard::{Display, Guard, Ticket, Trouble},
    hands::{self, Answer, Hands},
};

/// How often to look whether the user stopped it.
pub const TURN: Duration = Duration::from_millis(8);
/// A request that needs more replies than this has gone wrong somewhere, and
/// each one costs money.
pub const REPLIES_AT_MOST: u32 = 40;
const LONGEST_REPLY: u32 = 4096;
/// A local model remembers little, so only its newest pictures are kept.
const LOCAL_PICTURES: usize = 2;
pub const TOOLS: [&str; 5] = ["look", "act", "draw", "remind", "photoshop"];

pub struct Talk<'a> {
    pub guard: &'a Guard,
    pub display: &'a dyn Display,
    /// `None` when Mikuda may only answer.
    pub hands: Option<&'a Hands>,
    pub server: &'a Arc<Server>,
    pub model: &'a str,
    /// A quicker model that starts the work, if the request is simple.
    pub quick: Option<&'a str>,
    /// Who it is and how to behave.
    pub about: &'a str,
    pub past: &'a [Past],
    /// What the user marked, to look at with the request.
    pub picture: Option<&'a [u8]>,
}

/// One whole reply: its last words, all its parts, and what came of each
/// request in it.
struct Reply {
    said: String,
    parts: Vec<Value>,
    results: Vec<(String, Answer)>,
    used: Used,
}

pub(super) fn picture(file: &[u8]) -> Value {
    json!({
        "type": "image",
        "source": {
            "type": "base64",
            "media_type": "image/jpeg",
            "data": BASE64_STANDARD.encode(file),
        },
    })
}

/// For the clever model when the quick one hands over.
pub const TAKE_OVER: &str = "You are now the stronger model. The quick model had trouble with this \
                         request and stopped. Take over and go on from where things are now: do \
                         not start over, and undo nothing unless asked.";

impl Talk<'_> {
    fn body(&self, messages: &[Value], model: &str) -> Value {
        let mut body = json!({
            "model": model,
            "max_tokens": LONGEST_REPLY,
            "stream": true,
            "system": self.about,
            "messages": messages,
        });
        if self.hands.is_some() {
            body["tools"] = hands::tools(&TOOLS)
                .into_iter()
                .map(|(name, about, parts)| {
                    json!({"name": name, "description": about, "input_schema": parts})
                })
                .collect();
        }
        if self.server.name == CLAUDE {
            body["output_config"] = json!({"effort": "low"});
            // What was sent before costs a twentieth when it is sent again.
            // The automatic mark follows the growing conversation; the one
            // on who it is keeps the tools and that part for the next
            // request too, whatever came after them.
            body["cache_control"] = json!({"type": "ephemeral"});
            body["system"] = json!([{
                "type": "text",
                "text": self.about,
                "cache_control": {"type": "ephemeral"},
            }]);
        }
        body
    }

    /// Do the request. The guard already counts it as running.
    pub fn run(&self, ticket: Ticket, request: &str) -> Ending {
        let mut messages = Vec::new();
        for past in self.past {
            messages.push(json!({"role": "user", "content": past.request}));
            messages.push(json!({"role": "assistant", "content": past.answer}));
        }
        let request = match self.hands {
            Some(hands) => format!("{request}{}", hands.surroundings()),
            None => request.to_string(),
        };
        let content = match self.picture {
            Some(file) => json!([picture(file), {"type": "text", "text": request}]),
            None => json!(request),
        };
        messages.push(json!({"role": "user", "content": content}));

        let mut ending = Ending::default();
        while ending.replies < REPLIES_AT_MOST {
            ending.replies += 1;
            // The quick model works until it fails too often; then the
            // clever one goes on with everything that happened.
            let model = match (self.quick, self.hands) {
                (Some(_), Some(hands)) if hands.wants_step_up() => {
                    hands.step_up();
                    messages.push(json!({"role": "user", "content": TAKE_OVER}));
                    self.model
                }
                (Some(quick), Some(hands)) if !hands.stepped_up() => quick,
                (Some(quick), None) => quick,
                _ => self.model,
            };
            let Ok(reply) = self.one_reply(ticket, &messages, model) else {
                return ending;
            };
            ending.used.more(reply.used);
            if !reply.said.is_empty() {
                ending.answer = reply.said;
            }
            if reply.results.is_empty() {
                ending.finished = true;
                return ending;
            }
            // Only added to, never changed: Claude checks that.
            messages.push(json!({"role": "assistant", "content": reply.parts}));
            self.add_results(&mut messages, reply.results);
        }
        self.guard
            .give_up(ticket, "That took too many steps, so I stopped.");
        ending
    }

    fn add_results(&self, messages: &mut Vec<Value>, results: Vec<(String, Answer)>) {
        // The newest pictures are enough: the others were only passed by.
        let mut newest = Vec::new();
        let results: Vec<Value> = results
            .into_iter()
            .map(|(id, answer)| {
                if !answer.pictures.is_empty() {
                    newest = answer.pictures;
                }
                json!({
                    "type": "tool_result",
                    "tool_use_id": id,
                    "content": answer.text,
                    "is_error": answer.failed,
                })
            })
            .collect();
        messages.push(json!({"role": "user", "content": results}));
        if !newest.is_empty() {
            let pictures: Vec<Value> = newest.iter().map(|file| picture(file)).collect();
            messages.push(json!({"role": "user", "content": pictures}));
        }
        if !self.server.cloud {
            forget_pictures(messages);
        }
    }

    /// Each action runs as soon as it has fully arrived.
    fn one_reply(&self, ticket: Ticket, messages: &[Value], model: &str) -> Result<Reply, Trouble> {
        let pieces = ask(self.server, self.body(messages, model));
        let mut used = Used::default();
        let mut said = String::new();
        let mut results: Vec<(String, Answer)> = Vec::new();
        // Only waiting counts, not the time an action or a question takes.
        let mut waited = Duration::ZERO;
        loop {
            self.guard.check(ticket)?;
            let start = Instant::now();
            let got = pieces.recv_timeout(TURN);
            waited += start.elapsed();
            match got {
                Ok(Got::Words(words)) => {
                    said += &words;
                    self.display.say(said.trim());
                }
                Ok(Got::Call { id, name, input }) => {
                    // One bad action stops everything after it.
                    let answer = if results.iter().any(|(_, answer)| answer.failed) {
                        Answer::failed("Not done, because something before it failed.")
                    } else if let Some(hands) = self.hands {
                        hands.run(ticket, input.and_then(|input| hands::read(&name, &input)))?
                    } else {
                        Answer::failed("Not done. You can only answer.")
                    };
                    results.push((id, answer));
                }
                Ok(Got::Used(more)) => used.more(more),
                Ok(Got::End(Ok(parts))) => {
                    return Ok(Reply {
                        said: said.trim().into(),
                        parts,
                        results,
                        used,
                    });
                }
                Ok(Got::End(Err(why))) => {
                    self.guard.give_up(ticket, &why);
                    return Err(Trouble::Ended);
                }
                Err(RecvTimeoutError::Timeout) if waited < self.server.limit => {}
                Err(_) => {
                    self.guard
                        .give_up(ticket, "The brain took too long to answer.");
                    return Err(Trouble::Ended);
                }
            }
        }
    }
}

/// Keep only the newest pictures.
fn forget_pictures(messages: &mut [Value]) {
    let mut kept = 0;
    for message in messages.iter_mut().rev() {
        let Some(parts) = message["content"].as_array_mut() else {
            continue;
        };
        for part in parts.iter_mut().rev() {
            if part["type"] == "image" {
                kept += 1;
                if kept > LOCAL_PICTURES {
                    *part = json!({"type": "text", "text": "(an older picture)"});
                }
            }
        }
    }
}
