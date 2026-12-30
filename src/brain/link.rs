//! Connecting any AI: OpenAI, OpenRouter, Command Code, DeepSeek, or the
//! user's own server. The user gives a key or an address, picks a model from
//! the service's own list, and a tiny test shows that it answers and whether
//! it can see. See `docs/describe/brains.md`, section 2b.

use std::{io::Read, net::IpAddr, sync::Arc, time::Duration};

use serde_json::{Value, json};
use ureq::http::Uri;

use super::{
    Choice, PICTURE,
    messages::{Got, Secret, Server, Talks, agent, ask, bad_status, no_connection},
    work,
};
use crate::{
    jpeg,
    keys::{self, Key},
    screen::Picture,
    settings,
    system::System,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    Gemini,
    OpenAi,
    OpenRouter,
    CommandCode,
    DeepSeek,
    /// Ollama, LM Studio, vLLM and the like, at the user's address.
    Own,
}

pub const ALL: [Service; 6] = [
    Service::Gemini,
    Service::OpenRouter,
    Service::CommandCode,
    Service::OpenAi,
    Service::DeepSeek,
    Service::Own,
];

/// A model at a service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub service: Service,
    /// Only for the user's own server: its address.
    pub at: String,
    pub model: String,
    /// It told the colours of the test picture. If not, it can only answer.
    pub sees: bool,
}

const LIST_TIME: Duration = Duration::from_secs(20);
const REPLY_TIME: Duration = Duration::from_secs(120);
/// A server at home may still have to load the model.
const OWN_TIME: Duration = Duration::from_secs(600);
const BIGGEST_LIST: u64 = 16 * 1024 * 1024;
const NAME_LONGEST: usize = 200;
/// Connected models that are remembered.
const KEPT: usize = 12;
const OWN_KEY: &str = "own-server-key";
const SETTING: &str = "links";

impl Service {
    pub fn read(name: &str) -> Option<Self> {
        ALL.into_iter().find(|service| service.id() == name)
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Gemini => "gemini",
            Self::OpenAi => "openai",
            Self::OpenRouter => "openrouter",
            Self::CommandCode => "commandcode",
            Self::DeepSeek => "deepseek",
            Self::Own => "own",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Gemini => "Google Gemini",
            Self::OpenAi => "OpenAI",
            Self::OpenRouter => "OpenRouter",
            Self::CommandCode => "Command Code",
            Self::DeepSeek => "DeepSeek",
            Self::Own => "Your own server",
        }
    }

    fn about(self) -> &'static str {
        match self {
            Self::Gemini => {
                "Gemini models, quick and with a free amount each day. The same key as Gemini \
                 Live and video summaries. Make a key at aistudio.google.com."
            }
            Self::OpenAi => "GPT models. Make a key at platform.openai.com.",
            Self::OpenRouter => {
                "Hundreds of models with one key: Claude, GPT, Gemini, Qwen and more. Make a key \
                 at openrouter.ai."
            }
            Self::CommandCode => {
                "All of Command Code's models. Make a key in its Studio at commandcode.ai. Its Go \
                 plan has no key access; Pro, GOAT, Max or credits do."
            }
            Self::DeepSeek => "Low prices. Make a key at platform.deepseek.com.",
            Self::Own => {
                "Ollama, LM Studio, vLLM, or any address that speaks the OpenAI way. For Ollama on \
                 this computer: http://localhost:11434/v1"
            }
        }
    }

    fn base(self) -> &'static str {
        match self {
            // Google's way for programs that speak the OpenAI way.
            Self::Gemini => "https://generativelanguage.googleapis.com/v1beta/openai",
            Self::OpenAi => "https://api.openai.com/v1",
            Self::OpenRouter => "https://openrouter.ai/api/v1",
            Self::CommandCode => "https://api.commandcode.ai/provider/v1",
            Self::DeepSeek => "https://api.deepseek.com",
            Self::Own => "",
        }
    }

    pub fn key(self) -> Option<Key> {
        match self {
            Self::Gemini => Some(Key::Gemini),
            Self::OpenAi => Some(Key::OpenAi),
            Self::OpenRouter => Some(Key::OpenRouter),
            Self::CommandCode => Some(Key::CommandCode),
            Self::DeepSeek => Some(Key::DeepSeek),
            Self::Own => None,
        }
    }

    /// What this service wants beside the conversation.
    fn extra(self) -> Value {
        match self {
            // Long thinking makes each step slow.
            Self::Gemini => json!({"reasoning_effort": "low"}),
            // Its newer models refuse the older name for this.
            Self::OpenAi => json!({"max_completion_tokens": 8192}),
            // Long thinking makes each step slow.
            Self::OpenRouter => json!({"reasoning": {"effort": "low"}}),
            Self::DeepSeek => json!({"thinking": {"type": "disabled"}}),
            Self::CommandCode | Self::Own => json!({}),
        }
    }
}

/// How far away an address is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Far {
    Here,
    Home,
    Away,
}

fn far(host: &str) -> Far {
    let host = host.trim_matches(['[', ']']).to_ascii_lowercase();
    if host == "localhost" {
        return Far::Here;
    }
    match host.parse::<IpAddr>() {
        Ok(at) if at.is_loopback() => Far::Here,
        Ok(IpAddr::V4(at)) if at.is_private() || at.is_link_local() => Far::Home,
        Ok(IpAddr::V6(at)) if at.is_unique_local() || at.is_unicast_link_local() => Far::Home,
        Err(_) if host.ends_with(".local") => Far::Home,
        _ => Far::Away,
    }
}

fn distance(address: &str) -> Far {
    address
        .parse::<Uri>()
        .ok()
        .and_then(|uri| uri.host().map(far))
        .unwrap_or(Far::Away)
}

/// The address as it is used: up to `/v1`, and safe to send a key to.
fn tidy(address: &str) -> Result<String, String> {
    const WRONG: &str = "Write the server's address, such as http://localhost:11434/v1";
    let address = address.trim().trim_end_matches('/');
    let address = address
        .strip_suffix("/chat/completions")
        .or_else(|| address.strip_suffix("/models"))
        .unwrap_or(address);
    let uri: Uri = address.parse().map_err(|_| WRONG)?;
    let (Some(scheme), Some(host), Some(place)) = (uri.scheme_str(), uri.host(), uri.authority())
    else {
        return Err(WRONG.into());
    };
    if address.contains(char::is_whitespace)
        || place.as_str().contains('@')
        || uri.query().is_some()
    {
        return Err(WRONG.into());
    }
    match scheme {
        "https" => {}
        "http" if far(host) != Far::Away => {}
        "http" => {
            return Err(
                "That server is on the internet, so its address must start with https://.".into(),
            );
        }
        _ => return Err(WRONG.into()),
    }
    let path = match uri.path() {
        "" | "/" => "/v1",
        path => path,
    };
    Ok(format!("{scheme}://{place}{path}"))
}

impl Link {
    /// `openrouter sees vendor/model`, or `own blind http://… model`.
    pub fn read(text: &str) -> Option<Self> {
        let (service, rest) = text.split_once(' ')?;
        let service = Service::read(service)?;
        let (sees, rest) = rest.split_once(' ')?;
        let sees = match sees {
            "sees" => true,
            "blind" => false,
            _ => return None,
        };
        let (at, model) = if service == Service::Own {
            let (at, model) = rest.split_once(' ')?;
            (tidy(at).ok().filter(|tidy| tidy == at)?, model)
        } else {
            (String::new(), rest)
        };
        let model = good_name(model)?;
        Some(Self {
            service,
            at,
            model,
            sees,
        })
    }

    pub fn written(&self) -> String {
        let sees = if self.sees { "sees" } else { "blind" };
        let at = if self.at.is_empty() {
            String::new()
        } else {
            format!("{} ", self.at)
        };
        format!("{} {sees} {at}{}", self.service.id(), self.model)
    }

    pub fn title(&self) -> String {
        format!("{}: {}", self.service.name(), self.model)
    }

    pub fn cost(&self) -> &'static str {
        match self.service {
            Service::Own if distance(&self.at) == Far::Away => "What that server asks.",
            Service::Own => "Free: it is your own server.",
            _ => "Billed to your own key.",
        }
    }

    pub fn data(&self) -> &'static str {
        match self.service {
            Service::Gemini => {
                "Your request, and pictures and text of the window in front, go to Google."
            }
            Service::OpenAi => {
                "Your request, and pictures and text of the window in front, go to OpenAI."
            }
            Service::OpenRouter => {
                "Your request, and pictures and text of the window in front, go to OpenRouter and to the \
                 company that runs the model."
            }
            Service::CommandCode => {
                "Your request, and pictures and text of the window in front, go to Command Code and to \
                 the company that runs the model."
            }
            Service::DeepSeek => {
                "Your request, and pictures and text of the window in front, go to DeepSeek in China."
            }
            Service::Own if !self.leaves() => {
                "Your request, and pictures and text of the window in front, go to the server on this \
                 computer. Where that server sends them is up to it."
            }
            Service::Own => {
                "Your request, and pictures and text of the window in front, go to the server at the \
                 address you gave."
            }
        }
    }

    /// Whether anything leaves this computer.
    pub fn leaves(&self) -> bool {
        self.service != Service::Own || distance(&self.at) != Far::Here
    }

    fn base(&self) -> &str {
        match self.service {
            Service::Own => &self.at,
            service => service.base(),
        }
    }

    /// Why it cannot be used now.
    pub fn problem(&self, system: &dyn System) -> Option<String> {
        let key = self.service.key()?;
        keys::found(system, key)
            .is_none()
            .then(|| format!("Add your {} first.", key.in_words()))
    }

    /// How to reach it. `session` names one conversation.
    pub fn server(&self, system: &dyn System, session: &str) -> Result<Server, String> {
        if let Some(why) = self.problem(system) {
            return Err(why);
        }
        // Claude at Command Code answers only in its own way.
        let messages = self.service == Service::CommandCode && self.model.starts_with("claude");
        let (talks, path) = if messages {
            (Talks::Messages, "messages")
        } else {
            (Talks::Chat, "chat/completions")
        };
        let key = match self.service.key() {
            Some(key) => keys::get(system, key),
            None => own_key(system, &self.at),
        };
        Ok(Server {
            url: format!("{}/{path}", self.base()),
            key,
            cloud: self.leaves(),
            limit: if self.service == Service::Own {
                OWN_TIME
            } else {
                REPLY_TIME
            },
            name: self.service.name(),
            talks,
            extra: self.service.extra(),
            session: (self.service == Service::CommandCode).then(|| session.to_owned()),
        })
    }
}

fn good_name(model: &str) -> Option<String> {
    let model = model.trim();
    let fine = !model.is_empty()
        && model.chars().count() <= NAME_LONGEST
        && !model.chars().any(char::is_control);
    fine.then(|| model.to_owned())
}

/// The key for the user's own server belongs to one address only.
fn own_key(system: &dyn System, at: &str) -> Option<Secret> {
    let kept = system.secret(OWN_KEY)?;
    let (address, key) = kept.split_once(' ')?;
    (address == at).then(|| Secret::new(key)).flatten()
}

/// The models the user connected, newest first.
pub fn kept(system: &dyn System) -> Vec<Link> {
    settings::get(system, SETTING)
        .unwrap_or_default()
        .lines()
        .filter_map(Link::read)
        .take(KEPT)
        .collect()
}

fn keep(system: &dyn System, links: &[Link]) -> Result<(), String> {
    let lines: Vec<String> = links.iter().take(KEPT).map(Link::written).collect();
    let value = (!lines.is_empty()).then(|| lines.join("\n"));
    settings::set(system, &[(SETTING, value)])
}

/// Forget a connected model. Its key stays until the user removes that.
pub fn forget(system: &dyn System, written: &str) -> Result<(), String> {
    if settings::get(system, "brain").as_deref() == Some(written) {
        return Err("It is the brain now. Choose another brain first.".into());
    }
    let mut links = kept(system);
    links.retain(|link| link.written() != written);
    keep(system, &links)
}

/// A model in a service's list.
#[derive(Debug, PartialEq)]
struct Listed {
    id: String,
    name: String,
    /// None when the service does not say.
    sees: Option<bool>,
}

/// Models that make pictures, sound or numbers, not conversation.
fn other_work(id: &str) -> bool {
    const WORDS: [&str; 14] = [
        "embed",
        "whisper",
        "tts",
        "audio",
        "realtime",
        "transcribe",
        "moderation",
        "dall-e",
        "image",
        "rerank",
        "sora",
        "search",
        "typesafe/",
        ":batch",
    ];
    let id = id.to_lowercase();
    WORDS.iter().any(|word| id.contains(word))
}

fn has(list: &Value, word: &str) -> Option<bool> {
    Some(list.as_array()?.iter().any(|one| one == word))
}

fn listed(service: Service, answer: &Value) -> Vec<Listed> {
    let all = answer["data"].as_array().into_iter().flatten();
    let mut list: Vec<Listed> = all
        .filter_map(|model| {
            let id = model["id"].as_str()?;
            // Google names them "models/gemini-…"; the name alone is used.
            let id = good_name(id.strip_prefix("models/").unwrap_or(id))?;
            let chat = match service {
                // Live and speech models do not take a conversation.
                Service::Gemini => id.starts_with("gemini") && !id.contains("live"),
                // A model that cannot use tools cannot work for Mikuda.
                Service::OpenRouter => has(&model["supported_parameters"], "tools").unwrap_or(true),
                Service::CommandCode => {
                    let ways = &model["supported_endpoints"];
                    let way = if id.starts_with("claude") {
                        "/messages"
                    } else {
                        "/chat/completions"
                    };
                    has(ways, way).unwrap_or(true)
                }
                Service::OpenAi => {
                    !id.contains("instruct") && (id.starts_with("gpt-") || id.starts_with('o'))
                }
                _ => true,
            };
            (chat && !other_work(&id)).then(|| Listed {
                name: model["name"].as_str().unwrap_or(&id).to_owned(),
                sees: has(&model["architecture"]["input_modalities"], "image"),
                id,
            })
        })
        .collect();
    // Those that can see come first; otherwise the service's own order.
    list.sort_by_key(|model| model.sees == Some(false));
    list
}

fn link_for(service: Service, address: &str) -> Result<Link, String> {
    Ok(Link {
        service,
        at: if service == Service::Own {
            tidy(address)?
        } else {
            String::new()
        },
        model: String::new(),
        sees: false,
    })
}

fn allowed(system: &dyn System, link: &Link) -> Result<(), String> {
    if link.leaves() && settings::private(system) {
        return Err(settings::PRIVATE.into());
    }
    Ok(())
}

/// The models there are. For the user's own server a key may come along; it
/// is kept, for that address only, once the server has answered.
pub fn models(
    system: &dyn System,
    service: Service,
    address: &str,
    key: &str,
) -> Result<Value, String> {
    let link = link_for(service, address)?;
    allowed(system, &link)?;
    let mut server = link.server(system, "")?;
    server.limit = LIST_TIME;
    server.url = format!("{}/models", link.base());
    let given = Secret::new(key).filter(|_| service == Service::Own);
    if let Some(given) = &given {
        if given.reveal().contains(char::is_whitespace) || given.reveal().len() > 400 {
            return Err("That does not look like a key.".into());
        }
        server.key = Some(given.clone());
    }
    let mut request = agent(&server).get(&server.url);
    if let Some(key) = &server.key {
        request = request.header("authorization", format!("Bearer {}", key.reveal()));
    }
    let answer = request
        .call()
        .map_err(|error| no_connection(&server, &error))?;
    let status = answer.status().as_u16();
    let mut text = Vec::new();
    answer
        .into_body()
        .into_reader()
        .take(BIGGEST_LIST)
        .read_to_end(&mut text)
        .map_err(|_| "The list of models broke off. Try again.")?;
    // Some servers have no list. The user can still write the model's name.
    let none = service == Service::Own && matches!(status, 404 | 405 | 501);
    if status != 200 && !none {
        return Err(bad_status(&server, status, &String::from_utf8_lossy(&text)));
    }
    let answer: Value = serde_json::from_slice(&text).unwrap_or_default();
    if let Some(given) = given {
        system.keep_secret(OWN_KEY, Some(&format!("{} {}", link.at, given.reveal())))?;
    }
    let list: Vec<Value> = listed(service, &answer)
        .into_iter()
        .map(|one| json!({"id": one.id, "name": one.name, "sees": one.sees}))
        .collect();
    Ok(json!({"address": link.at, "models": list}))
}

/// What is left at a service, where it can be asked: a few numbers, with the
/// key that is saved, and nothing of the user's work.
pub fn credit(system: &dyn System, service: Service) -> Result<super::left::Credit, String> {
    const SAID_NOTHING: &str = "It did not say how much is left.";
    let link = link_for(service, "")?;
    allowed(system, &link)?;
    let (path, read): (&str, fn(&Value) -> Option<super::left::Credit>) = match service {
        Service::OpenRouter => ("/key", super::left::of_openrouter),
        Service::DeepSeek => ("/user/balance", super::left::of_deepseek),
        _ => return Err(SAID_NOTHING.into()),
    };
    let mut server = link.server(system, "")?;
    server.limit = LIST_TIME;
    server.url = format!("{}{path}", link.base());
    let key = server.key.clone().ok_or("There is no key for it.")?;
    let answer = agent(&server)
        .get(&server.url)
        .header("authorization", format!("Bearer {}", key.reveal()))
        .call()
        .map_err(|error| no_connection(&server, &error))?;
    let status = answer.status().as_u16();
    let mut text = Vec::new();
    answer
        .into_body()
        .into_reader()
        .take(64 * 1024)
        .read_to_end(&mut text)
        .map_err(|_| SAID_NOTHING)?;
    if status != 200 {
        return Err(bad_status(&server, status, &String::from_utf8_lossy(&text)));
    }
    let answer: Value = serde_json::from_slice(&text).unwrap_or_default();
    read(&answer).ok_or(SAID_NOTHING.into())
}

/// Red on the left, blue on the right. Made here, never the user's screen.
fn test_picture() -> Option<Vec<u8>> {
    const SIDE: i32 = 64;
    // The screen's order: blue, green, red.
    let pixels = (0..SIDE * SIDE)
        .flat_map(|at| {
            if at % SIDE < SIDE / 2 {
                [20, 20, 230, 255]
            } else {
                [230, 20, 20, 255]
            }
        })
        .collect();
    let picture = Picture {
        width: SIDE,
        height: SIDE,
        pixels,
        covered: Vec::new(),
    };
    jpeg::shrink(&picture, PICTURE)
}

/// One small question, and the words that came back.
fn question(server: &Arc<Server>, model: &str, content: Value) -> Result<String, String> {
    let body = json!({
        "model": model,
        "max_tokens": 1024,
        "stream": true,
        "messages": [{"role": "user", "content": content}],
    });
    let mut words = String::new();
    for got in ask(server, body) {
        match got {
            Got::Words(more) => words += &more,
            Got::Call { .. } | Got::Used(..) => {}
            Got::End(end) => return end.map(|_| words),
        }
    }
    Err("The brain stopped answering.".into())
}

fn told_colours(words: &str) -> bool {
    let words = words.to_lowercase();
    matches!((words.find("red"), words.find("blue")), (Some(red), Some(blue)) if red < blue)
}

/// Test a model with the tiny picture, and make it the brain if it answers.
pub fn choose(
    system: &dyn System,
    service: Service,
    address: &str,
    model: &str,
) -> Result<Choice, String> {
    let mut link = link_for(service, address)?;
    allowed(system, &link)?;
    link.model = good_name(model).ok_or("Choose a model, or write its name.")?;
    let server = Arc::new(link.server(system, "mikuda-test")?);
    let picture = test_picture().ok_or("The test picture could not be made.")?;
    let seen = question(
        &server,
        &link.model,
        json!([
            work::picture(&picture),
            {"type": "text", "text": "This picture has two halves, each in one colour. Name the \
                                      colour on the left, then the one on the right. Answer with \
                                      two English words."},
        ]),
    );
    link.sees = seen.as_ref().is_ok_and(|words| told_colours(words));
    if !link.sees {
        // It may refuse pictures and still answer words. If not, say why.
        let words = question(&server, &link.model, json!("Say hello in one word."))?;
        if words.trim().is_empty() {
            return Err("That model gave no answer. Choose another.".into());
        }
    }
    let mut links = kept(system);
    links.retain(|one| (one.service, &one.at, &one.model) != (link.service, &link.at, &link.model));
    links.insert(0, link.clone());
    keep(system, &links)?;
    let choice = Choice::Linked(link);
    choice.save(system)?;
    Ok(choice)
}

/// The services for the Brain page. Keys are only "there" or not.
pub fn view() -> Value {
    ALL.iter()
        .map(|service| {
            json!({
                "id": service.id(),
                "name": service.name(),
                "about": service.about(),
                "own": *service == Service::Own,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_made_tidy_and_unsafe_ones_refused() {
        for (given, tidied) in [
            ("http://localhost:11434", "http://localhost:11434/v1"),
            (" http://127.0.0.1:1234/v1/ ", "http://127.0.0.1:1234/v1"),
            (
                "http://192.168.1.5:8080/v1/chat/completions",
                "http://192.168.1.5:8080/v1",
            ),
            (
                "http://studio.local:8000/api",
                "http://studio.local:8000/api",
            ),
            ("https://ai.example.com", "https://ai.example.com/v1"),
        ] {
            assert_eq!(tidy(given).as_deref(), Ok(tidied), "{given}");
        }
        for wrong in [
            "",
            "localhost",
            "http://ai.example.com/v1",
            "http://localhost.example.com/v1",
            "ftp://localhost/v1",
            "https://me:pass@example.com/v1",
            "https://example.com/v1?key=1",
        ] {
            assert!(tidy(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn only_a_server_on_this_computer_keeps_everything_here() {
        let own = |at: &str| Link::read(&format!("own sees {at} llava")).unwrap();
        assert!(!own("http://localhost:11434/v1").leaves());
        assert!(!own("http://[::1]:11434/v1").leaves());
        assert!(own("http://192.168.1.5:8080/v1").leaves());
        assert!(own("https://example.com/v1").leaves());
        assert!(Link::read("openai sees gpt-6.1").unwrap().leaves());
    }

    #[test]
    fn a_link_is_read_back_as_written() {
        for text in [
            "openrouter sees anthropic/claude-sonnet-5.5",
            "commandcode blind claude-haiku-5-5",
            "own sees http://localhost:11434/v1 my model:latest",
        ] {
            assert_eq!(Link::read(text).unwrap().written(), text);
        }
        for wrong in [
            "openrouter",
            "openrouter sees ",
            "openrouter maybe x",
            "own sees llava",
            "own sees http://example.com/v1 llava",
            "nobody sees x",
        ] {
            assert_eq!(Link::read(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn lists_keep_only_models_that_can_work_here() {
        let names = |service, data: Value| -> Vec<String> {
            let list = listed(service, &json!({"data": data}));
            list.into_iter().map(|one| one.id).collect()
        };
        let model = |id: &str, tools: &str, sight: &str| {
            json!({"id": id, "supported_parameters": [tools],
                   "architecture": {"input_modalities": ["text", sight]}})
        };
        assert_eq!(
            names(
                Service::OpenRouter,
                json!([
                    model("a/words-only", "tools", "file"),
                    model("a/sees", "tools", "image"),
                    model("a/no-tools", "stop", "image"),
                    model("a/sees:batch", "tools", "image"),
                ])
            ),
            ["a/sees", "a/words-only"]
        );
        assert_eq!(
            names(
                Service::CommandCode,
                json!([
                    {"id": "claude-x", "supported_endpoints": ["/messages"]},
                    {"id": "gpt-x", "supported_endpoints": ["/responses"]},
                    {"id": "qwen-x", "supported_endpoints": ["/chat/completions"]},
                    {"id": "typesafe/jev"},
                ])
            ),
            ["claude-x", "qwen-x"]
        );
        assert_eq!(
            names(
                Service::OpenAi,
                json!([{"id": "gpt-6.1"}, {"id": "text-embedding-3"}, {"id": "gpt-realtime-2"}])
            ),
            ["gpt-6.1"]
        );
        assert_eq!(
            names(
                Service::Gemini,
                json!([
                    {"id": "models/gemini-flash-latest"},
                    {"id": "models/gemini-embedding-001"},
                    {"id": "models/gemini-live-1"},
                    {"id": "models/gemini-2.5-flash-preview-tts"},
                    {"id": "models/gemma-3-27b-it"},
                    {"id": "models/gemini-pro-latest"},
                ])
            ),
            ["gemini-flash-latest", "gemini-pro-latest"]
        );
    }

    #[test]
    fn gemini_is_reached_the_openai_way_with_the_gemini_key() {
        let desk = crate::pretend::Pretend::new();
        let link = Link::read("gemini sees gemini-flash-latest").unwrap();
        assert_eq!(link.title(), "Google Gemini: gemini-flash-latest");
        assert!(link.leaves());
        assert_eq!(
            link.server(&desk, "").err().as_deref(),
            Some("Add your Gemini API key first.")
        );
        keys::keep(&desk, Key::Gemini, Some("not-a-real-key-123456")).unwrap();
        let server = link.server(&desk, "").unwrap();
        assert_eq!(
            server.url,
            "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions"
        );
        assert_eq!(server.extra, json!({"reasoning_effort": "low"}));
    }

    /// With a key that is not real: the lists are public, the answers not.
    #[test]
    #[ignore = "asks the real OpenRouter and Command Code"]
    fn the_real_services_are_understood() {
        let desk = crate::pretend::Pretend::new();
        for service in [Service::OpenRouter, Service::CommandCode] {
            let key = service.key().unwrap();
            keys::keep(&desk, key, Some("not-a-real-key-123456")).unwrap();
            let got = models(&desk, service, "", "").unwrap();
            let all = got["models"].as_array().unwrap();
            println!("{}: {} models, first {}", service.name(), all.len(), all[0]);
            assert!(all.len() > 20);
            let why = choose(&desk, service, "", all[0]["id"].as_str().unwrap()).unwrap_err();
            println!("{why}");
            assert!(why.contains("does not accept the key"), "{why}");
        }
    }

    #[test]
    fn the_test_picture_counts_only_in_the_right_order() {
        assert!(told_colours("Red, Blue."));
        assert!(!told_colours("Blue, red"));
        assert!(!told_colours("I cannot see pictures."));
        assert!(test_picture().is_some());
    }
}
