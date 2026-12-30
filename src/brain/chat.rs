//! The OpenAI way of talking, Chat Completions, which most services and model
//! servers understand. Mikuda's own conversation is kept as Messages; here it
//! is turned into the other form, and the reply back.

use std::io::{BufRead, Read};
use std::sync::mpsc::Sender;

use serde_json::{Map, Value, json};

use super::messages::{CUT_OFF, Got, LONGEST_LINE, Server};

/// The most a reply may hold, thinking included.
const LONGEST_REPLY: u32 = 8192;
/// What some models must get back unchanged, to go on from their thinking.
const THOUGHTS: [&str; 3] = ["reasoning_details", "reasoning_content", "reasoning"];

fn picture(part: &Value) -> Value {
    let source = &part["source"];
    let text = |name: &str| source[name].as_str().unwrap_or_default();
    let url = format!("data:{};base64,{}", text("media_type"), text("data"));
    json!({"type": "image_url", "image_url": {"url": url}})
}

/// One message of ours, as one or more of theirs.
fn message(from: &Value, into: &mut Vec<Value>) {
    let role = from["role"].as_str().unwrap_or("user");
    let Some(parts) = from["content"].as_array() else {
        into.push(json!({"role": role, "content": from["content"]}));
        return;
    };
    if role == "assistant" {
        let mut words = String::new();
        let mut calls = Vec::new();
        let mut out = Map::new();
        for part in parts {
            match part["type"].as_str().unwrap_or_default() {
                "text" => words += part["text"].as_str().unwrap_or_default(),
                "tool_use" => {
                    let mut call = json!({
                        "id": part["id"],
                        "type": "function",
                        "function": {
                            "name": part["name"],
                            "arguments": part["input"].to_string(),
                        },
                    });
                    if !part["extra_content"].is_null() {
                        call["extra_content"] = part["extra_content"].clone();
                    }
                    calls.push(call);
                }
                "thoughts" => {
                    for name in THOUGHTS {
                        if let Some(thought) = part.get(name) {
                            out.insert(name.into(), thought.clone());
                        }
                    }
                }
                _ => {}
            }
        }
        out.insert("role".into(), "assistant".into());
        let content = if words.is_empty() {
            Value::Null
        } else {
            words.into()
        };
        out.insert("content".into(), content);
        if !calls.is_empty() {
            out.insert("tool_calls".into(), calls.into());
        }
        into.push(out.into());
        return;
    }
    let mut rest = Vec::new();
    for part in parts {
        match part["type"].as_str().unwrap_or_default() {
            "tool_result" => {
                let said = part["content"].as_str().unwrap_or_default();
                let said = if part["is_error"] == true {
                    format!("It failed. {said}")
                } else {
                    said.to_owned()
                };
                into.push(
                    json!({"role": "tool", "tool_call_id": part["tool_use_id"], "content": said}),
                );
            }
            "image" => rest.push(picture(part)),
            "text" => rest.push(json!({"type": "text", "text": part["text"]})),
            _ => {}
        }
    }
    if !rest.is_empty() {
        into.push(json!({"role": "user", "content": rest}));
    }
}

/// A request of ours in their form.
pub fn body(server: &Server, from: &Value) -> Value {
    let mut messages = Vec::new();
    if let Some(about) = from["system"].as_str() {
        messages.push(json!({"role": "system", "content": about}));
    }
    for one in from["messages"].as_array().into_iter().flatten() {
        message(one, &mut messages);
    }
    let mut body = json!({"model": from["model"], "stream": true, "messages": messages});
    if let Some(tools) = from["tools"].as_array() {
        body["tools"] = tools
            .iter()
            .map(|tool| {
                json!({"type": "function", "function": {
                    "name": tool["name"],
                    "description": tool["description"],
                    "parameters": tool["input_schema"],
                }})
            })
            .collect();
    }
    for (name, value) in server.extra.as_object().into_iter().flatten() {
        body[name] = value.clone();
    }
    if body.get("max_completion_tokens").is_none() {
        body["max_tokens"] = LONGEST_REPLY.into();
    }
    body
}

/// A request to a tool, while it is still arriving.
#[derive(Default)]
struct Call {
    index: u64,
    id: String,
    name: String,
    input: String,
    extra: Value,
}

/// It has fully arrived: only now may it be used.
fn finish(call: Call, done: &mut Vec<Value>, give: &Sender<Got>) -> Result<(), String> {
    let id = if call.id.is_empty() {
        format!("call_{}", done.len())
    } else {
        call.id
    };
    let input = match call.input.trim() {
        "" => Ok(json!({})),
        text => match serde_json::from_str::<Value>(text) {
            Ok(input @ Value::Object(_)) => Ok(input),
            _ => Err("The request was not complete.".to_string()),
        },
    };
    let mut part = json!({
        "type": "tool_use",
        "id": id,
        "name": call.name,
        "input": input.clone().unwrap_or(json!({})),
    });
    if !call.extra.is_null() {
        part["extra_content"] = call.extra;
    }
    done.push(part);
    give.send(Got::Call {
        id,
        name: call.name,
        input,
    })
    .map_err(|_| CUT_OFF.into())
}

/// Thoughts come in pieces: words are joined, and lists made longer.
fn think(thoughts: &mut Map<String, Value>, delta: &Value) {
    for name in THOUGHTS {
        match (&delta[name], thoughts.get_mut(name)) {
            (Value::Null, _) => {}
            (Value::String(more), Some(Value::String(old))) => old.push_str(more),
            (Value::Array(more), Some(Value::Array(old))) => old.extend(more.iter().cloned()),
            (new, _) => {
                thoughts.insert(name.into(), new.clone());
            }
        }
    }
}

/// Read a reply as it arrives, and give its parts in our own form.
pub fn read(mut from: impl BufRead, give: &Sender<Got>) -> Result<Vec<Value>, String> {
    let mut words = String::new();
    let mut thoughts = Map::new();
    let mut done: Vec<Value> = Vec::new();
    let mut open: Option<Call> = None;
    let mut why = String::new();
    let mut used = super::times::Used::default();
    let mut line = Vec::new();
    loop {
        line.clear();
        let count = (&mut from)
            .take(LONGEST_LINE as u64)
            .read_until(b'\n', &mut line)
            .unwrap_or(0);
        if count == LONGEST_LINE {
            return Err(CUT_OFF.into());
        }
        if count == 0 {
            break;
        }
        let Some(data) = line.strip_prefix(b"data:") else {
            continue;
        };
        let data = data.trim_ascii();
        if data == b"[DONE]" {
            break;
        }
        let event: Value = serde_json::from_slice(data).map_err(|_| CUT_OFF)?;
        if !event["error"].is_null() {
            return Err("The brain had an error in the middle of its answer.".into());
        }
        // Counted up to now, so the last one counts.
        let usage = &event["usage"];
        let count = |name: &str, before: u64| usage[name].as_u64().unwrap_or(before);
        // Two ways to say what was kept from before.
        let again = usage["prompt_tokens_details"]["cached_tokens"]
            .as_u64()
            .or_else(|| usage["prompt_cache_hit_tokens"].as_u64());
        used = super::times::Used {
            read: count("prompt_tokens", used.read),
            written: count("completion_tokens", used.written),
            kept: again.unwrap_or(used.kept),
        };
        let choice = &event["choices"][0];
        let delta = &choice["delta"];
        think(&mut thoughts, delta);
        if let Some(more) = delta["content"].as_str().filter(|more| !more.is_empty()) {
            words += more;
            // The receiver is gone: the user stopped it.
            give.send(Got::Words(more.into())).map_err(|_| CUT_OFF)?;
        }
        for piece in delta["tool_calls"].as_array().into_iter().flatten() {
            let index = piece["index"].as_u64().unwrap_or(0);
            let id = piece["id"].as_str().unwrap_or_default();
            let another = open.as_ref().is_some_and(|call| {
                call.index != index || (!id.is_empty() && !call.id.is_empty() && call.id != id)
            });
            if another && let Some(call) = open.take() {
                finish(call, &mut done, give)?;
            }
            let call = open.get_or_insert_with(|| Call {
                index,
                ..Call::default()
            });
            if call.id.is_empty() {
                call.id = id.into();
            }
            let function = &piece["function"];
            if call.name.is_empty() {
                call.name = function["name"].as_str().unwrap_or_default().into();
            }
            call.input += function["arguments"].as_str().unwrap_or_default();
            if !piece["extra_content"].is_null() {
                call.extra = piece["extra_content"].clone();
            }
        }
        if let Some(reason) = choice["finish_reason"].as_str() {
            why = reason.into();
        }
    }
    let _ = give.send(Got::Used(used));
    match why.as_str() {
        "" | "error" => return Err(CUT_OFF.into()),
        "length" => return Err("The answer was too long and was cut off.".into()),
        "content_filter" => return Err("The brain declined this request.".into()),
        _ => {}
    }
    if let Some(call) = open.take() {
        finish(call, &mut done, give)?;
    }
    let mut parts = Vec::new();
    // Only needed to go on after a tool.
    if !thoughts.is_empty() && !done.is_empty() {
        thoughts.insert("type".into(), "thoughts".into());
        parts.push(thoughts.into());
    }
    if !words.is_empty() {
        parts.push(json!({"type": "text", "text": words}));
    }
    parts.append(&mut done);
    Ok(parts)
}
