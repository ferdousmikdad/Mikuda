//! Signing in to an app: the app's own page in the browser, then a key that
//! only this computer can fetch (OAuth 2.1 with PKCE). Mikuda never sees a
//! password. Keys are kept in the system's safe store (`safety.md` 12y).

use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::wire::{Ask, Wire, query, read_query};
use crate::system::System;

/// How long the user has for the page in the browser.
const PATIENCE: Duration = Duration::from_secs(300);
/// A key is renewed a little before it ends.
const EARLY: u64 = 120;

/// What an app gave us. Kept as one secret for each app.
#[derive(Clone, Default, PartialEq)]
pub struct Keys {
    pub access: String,
    pub refresh: String,
    /// Seconds since 1970. 0 is never.
    pub until: u64,
    pub client: String,
    pub client_secret: String,
    pub token_url: String,
    pub resource: String,
    /// The app wants its two names at the top and not among the fields.
    pub on_top: bool,
    /// It was asked only for reading: changing needs a new sign-in.
    pub reads_only: bool,
    /// What the user allowed, when the app says it. Not kept.
    pub gave: String,
}

impl std::fmt::Debug for Keys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("(keys)")
    }
}

fn name_of(app: &str) -> String {
    format!("app-{app}")
}

impl Keys {
    pub fn kept(system: &dyn System, app: &str) -> Option<Self> {
        let value: Value = serde_json::from_str(&system.secret(&name_of(app))?).ok()?;
        let text = |name: &str| value[name].as_str().unwrap_or_default().to_owned();
        Some(Self {
            access: text("access"),
            refresh: text("refresh"),
            until: value["until"].as_u64().unwrap_or(0),
            client: text("client"),
            client_secret: text("client_secret"),
            token_url: text("token_url"),
            resource: text("resource"),
            on_top: value["on_top"] == true,
            reads_only: value["reads_only"] == true,
            gave: String::new(),
        })
        .filter(|keys| !keys.access.is_empty())
    }

    pub fn keep(&self, system: &dyn System, app: &str) -> Result<(), String> {
        let value = json!({
            "access": self.access,
            "refresh": self.refresh,
            "until": self.until,
            "client": self.client,
            "client_secret": self.client_secret,
            "token_url": self.token_url,
            "resource": self.resource,
            "on_top": self.on_top,
            "reads_only": self.reads_only,
        });
        system.keep_secret(&name_of(app), Some(&value.to_string()))
    }

    pub fn forget(system: &dyn System, app: &str) -> Result<(), String> {
        system.keep_secret(&name_of(app), None)
    }

    fn take(&mut self, answer: &Value, now: u64) -> Result<(), String> {
        let access = answer["access_token"].as_str().unwrap_or_default();
        if access.is_empty() {
            return Err("The app gave no key.".into());
        }
        self.access = access.into();
        self.gave = answer["scope"].as_str().unwrap_or_default().into();
        if let Some(refresh) = answer["refresh_token"].as_str() {
            self.refresh = refresh.into();
        }
        self.until = answer["expires_in"].as_u64().map_or(0, |long| now + long);
        Ok(())
    }

    /// Still good, or renewed. True when it changed and must be kept.
    pub fn renew(&mut self, wire: &dyn Wire, now: u64, anyway: bool) -> Result<bool, String> {
        if !anyway && (self.until == 0 || now + EARLY < self.until) {
            return Ok(false);
        }
        const AGAIN: &str = "The sign-in has ended. Connect it again in Settings, Apps.";
        if self.refresh.is_empty() {
            return Err(AGAIN.into());
        }
        let mut fields = vec![
            ("grant_type", "refresh_token"),
            ("refresh_token", &*self.refresh),
            ("client_id", &*self.client),
        ];
        if !self.resource.is_empty() {
            fields.push(("resource", &*self.resource));
        }
        let names = (&*self.client, &*self.client_secret, self.on_top);
        let reply = wire.send(&for_keys(&self.token_url, fields, names))?;
        match reply.json().filter(|_| reply.ok()) {
            // Slack says no with a 200.
            Some(answer) if answer["ok"] == false => Err(AGAIN.into()),
            Some(answer) => self.take(&answer, now).map(|()| true),
            None if (400..500).contains(&reply.status) => Err(AGAIN.into()),
            None => Err("That app does not answer well just now.".into()),
        }
    }
}

/// A question for keys, with the app's secret for us where it wants it.
fn for_keys<'a>(
    url: &str,
    mut fields: Vec<(&'a str, &'a str)>,
    (client, secret, on_top): (&'a str, &'a str, bool),
) -> Ask {
    if secret.is_empty() {
        return Ask::form(url, &fields);
    }
    if on_top {
        let plain = |text: &str| query(&[("", text)])[1..].to_owned();
        let both = STANDARD.encode(format!("{}:{}", plain(client), plain(secret)));
        return Ask::form(url, &fields).with("Authorization", format!("Basic {both}"));
    }
    fields.push(("client_secret", secret));
    Ask::form(url, &fields)
}

/// Where and how to sign in to one app.
#[derive(Clone, Debug, Default)]
pub struct Door {
    pub page: String,
    pub token_url: String,
    pub client: String,
    pub client_secret: String,
    pub scopes: String,
    pub resource: String,
    pub on_top: bool,
    pub reads_only: bool,
    /// Only what this service wants beside the rest.
    pub extra: Vec<(&'static str, &'static str)>,
}

fn https(url: &str) -> Result<String, String> {
    if url.starts_with("https://") && !url.contains(char::is_whitespace) {
        Ok(url.into())
    } else {
        Err("The app named a page that is not safe.".into())
    }
}

/// The beginning of an address: https and the name.
fn origin(url: &str) -> String {
    let rest = url.strip_prefix("https://").unwrap_or(url);
    let name = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    format!("https://{name}")
}

/// What to ask an app for, from what it offers, and whether that is only
/// reading. Reading only until the user allows changes, and never what
/// deletes, pays or manages.
fn wanted(offers: &[&str], more: &[&str], change: bool) -> (String, bool) {
    let has = |scope: &str, any: &[&str]| {
        let small = scope.to_lowercase();
        small
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|word| any.contains(&word))
    };
    let mut all: Vec<String> = Vec::new();
    let mut less = false;
    for scope in offers {
        if has(
            scope,
            &[
                "delete",
                "destructive",
                "admin",
                "manage",
                "payment",
                "payments",
                "billing",
                "secrets",
                "refund",
                "payouts",
            ],
        ) {
            continue;
        }
        let writes = has(scope, &["write", "readwrite"]);
        // The same for reading only, when the app has it.
        let twin = ["read_write", "readwrite", "write"]
            .iter()
            .find(|word| scope.contains(**word))
            .map(|word| scope.replacen(word, "read", 1))
            .filter(|twin| offers.contains(&&**twin) || more.contains(&&**twin));
        let one = match twin {
            Some(twin) if writes && !change => {
                less = true;
                twin
            }
            _ => (*scope).to_owned(),
        };
        if !all.contains(&one) {
            all.push(one);
        }
    }
    // Without this some apps ask for a new sign-in every hour.
    if more.contains(&"offline_access") && !all.iter().any(|one| one == "offline_access") {
        all.push("offline_access".into());
    }
    (all.join(" "), less)
}

/// Ask an app's official server how to sign in, and make Mikuda known to it
/// (RFC 9728, 8414 and 7591).
pub fn find_door(wire: &dyn Wire, server: &str, back: &str, change: bool) -> Result<Door, String> {
    const NO: &str = "That app does not say how to sign in.";
    let base = origin(server);
    let path = server.strip_prefix(&base).unwrap_or("");
    let get = |url: String| {
        let reply = wire.send(&Ask::get(url)).ok()?;
        reply.json().filter(|_| reply.ok())
    };
    let about = get(format!("{base}/.well-known/oauth-protected-resource{path}"))
        .or_else(|| get(format!("{base}/.well-known/oauth-protected-resource")));
    let issuer = about
        .as_ref()
        .and_then(|about| about["authorization_servers"][0].as_str())
        .unwrap_or(&base);
    let issuer = https(issuer)?;
    let issuer = issuer.trim_end_matches('/');
    let root = origin(issuer);
    let rest = issuer.strip_prefix(&root).unwrap_or("");
    let known = get(format!(
        "{root}/.well-known/oauth-authorization-server{rest}"
    ))
    .or_else(|| get(format!("{issuer}/.well-known/openid-configuration")))
    .ok_or(NO)?;
    let place = |name: &str| https(known[name].as_str().ok_or(NO)?);
    let (page, token_url) = (place("authorization_endpoint")?, place("token_endpoint")?);
    let register = place("registration_endpoint")?;
    let list = |from: &Value, name: &str| -> Vec<String> {
        let all = from[name].as_array().into_iter().flatten();
        all.filter_map(|one| one.as_str().map(str::to_owned))
            .collect()
    };
    let offers = about.as_ref().map(|about| list(about, "scopes_supported"));
    let more = list(&known, "scopes_supported");
    let words = |all: &[String]| -> (String, bool) {
        let all: Vec<&str> = all.iter().map(String::as_str).collect();
        let more: Vec<&str> = more.iter().map(String::as_str).collect();
        wanted(&all, &more, change)
    };
    let (scopes, reads_only) = words(&offers.unwrap_or_default());
    // No secret when it can be: this program is on the user's computer.
    let ways = list(&known, "token_endpoint_auth_methods_supported");
    let way = ["none", "client_secret_post", "client_secret_basic"]
        .into_iter()
        .find(|way| ways.iter().any(|one| one == way))
        .unwrap_or("none");
    let mut us = json!({
        "client_name": "Mikuda",
        "redirect_uris": [back],
        "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"],
        "token_endpoint_auth_method": way,
    });
    if !scopes.is_empty() {
        us["scope"] = scopes.as_str().into();
    }
    let reply = wire.send(&Ask::json(register, &us))?;
    if (400..500).contains(&reply.status) {
        return Err("This app does not let Mikuda in yet. It may work through Zapier.".into());
    }
    let given = reply.json().filter(|_| reply.ok()).ok_or(NO)?;
    let text = |name: &str| given[name].as_str().unwrap_or_default().to_owned();
    if text("client_id").is_empty() {
        return Err(NO.into());
    }
    Ok(Door {
        page,
        token_url,
        client: text("client_id"),
        client_secret: text("client_secret"),
        scopes,
        // The name the app gives itself, when it is of the same place.
        resource: about
            .as_ref()
            .and_then(|about| about["resource"].as_str())
            .filter(|name| origin(name) == base)
            .unwrap_or(server)
            .into(),
        on_top: way == "client_secret_basic",
        reads_only,
        extra: Vec::new(),
    })
}

fn random() -> String {
    let mut bytes = [0_u8; 32];
    // With no good dice nothing may be signed.
    getrandom::fill(&mut bytes).expect("the system gives random numbers");
    URL_SAFE_NO_PAD.encode(bytes)
}

/// One sign-in that waits for the browser.
pub struct Waiting {
    listener: TcpListener,
    pub back: String,
    state: String,
    proof: String,
}

impl Waiting {
    /// A small door on this computer only, for the browser to come back to.
    pub fn new() -> Result<Self, String> {
        Self::open(&[0], "127.0.0.1")
    }

    /// The same at one of a few known places, for an app that must know the
    /// address beforehand.
    pub fn at(ports: &[u16]) -> Result<Self, String> {
        Self::open(ports, "localhost")
    }

    fn open(ports: &[u16], name: &str) -> Result<Self, String> {
        const NO: &str = "I could not open a place for the browser to come back to.";
        let mut free = ports
            .iter()
            .filter_map(|port| TcpListener::bind(("127.0.0.1", *port)).ok());
        let listener = free.next().ok_or(NO)?;
        listener.set_nonblocking(true).map_err(|_| NO)?;
        let port = listener.local_addr().map_err(|_| NO)?.port();
        Ok(Self {
            listener,
            back: format!("http://{name}:{port}/connected"),
            state: random(),
            proof: random(),
        })
    }

    /// The app's own page, for the browser.
    pub fn page(&self, door: &Door) -> String {
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(self.proof.as_bytes()));
        let mut fields = vec![
            ("response_type", "code"),
            ("client_id", &*door.client),
            ("redirect_uri", &*self.back),
            ("state", &*self.state),
            ("code_challenge", &*challenge),
            ("code_challenge_method", "S256"),
        ];
        if !door.scopes.is_empty() {
            fields.push(("scope", &*door.scopes));
        }
        if !door.resource.is_empty() {
            fields.push(("resource", &*door.resource));
        }
        fields.extend(door.extra.iter().copied());
        let joint = if door.page.contains('?') { '&' } else { '?' };
        format!("{}{joint}{}", door.page, query(&fields))
    }

    /// The code the browser brings, once the user said yes there.
    pub fn code(&self, stop: &AtomicBool) -> Result<String, String> {
        let until = Instant::now() + PATIENCE;
        while Instant::now() < until {
            if stop.load(Ordering::Relaxed) {
                return Err("Stopped.".into());
            }
            let Ok((mut stream, _)) = self.listener.accept() else {
                std::thread::sleep(Duration::from_millis(50));
                continue;
            };
            let Some(asked) = first_line(&mut stream) else {
                continue;
            };
            let Some(fields) = asked.strip_prefix("/connected?") else {
                say(&mut stream, 404, "Not here.");
                continue;
            };
            let fields = read_query(fields);
            let get = |name: &str| {
                let found = fields.iter().find(|field| field.0 == name);
                found.map(|field| field.1.as_str()).unwrap_or_default()
            };
            // Another page may knock here too: only ours knows this word.
            if get("state") != self.state {
                say(&mut stream, 400, "That is not the sign-in I wait for.");
                continue;
            }
            if get("code").is_empty() {
                say(&mut stream, 200, "Not connected. You can close this page.");
                return Err("You did not allow it, so nothing is connected.".into());
            }
            say(
                &mut stream,
                200,
                "Mikuda is connected. You can close this page.",
            );
            return Ok(get("code").into());
        }
        Err("The sign-in took too long. Press Connect again.".into())
    }

    /// The code becomes keys.
    pub fn keys(&self, wire: &dyn Wire, door: &Door, code: &str, now: u64) -> Result<Keys, String> {
        let mut fields = vec![
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", &*self.back),
            ("client_id", &*door.client),
            ("code_verifier", &*self.proof),
        ];
        if !door.resource.is_empty() {
            fields.push(("resource", &*door.resource));
        }
        let names = (&*door.client, &*door.client_secret, door.on_top);
        let reply = wire.send(&for_keys(&door.token_url, fields, names))?;
        let answer = reply
            .json()
            .filter(|_| reply.ok())
            .ok_or("The app did not accept the sign-in. Try again.")?;
        let mut keys = Keys {
            client: door.client.clone(),
            client_secret: door.client_secret.clone(),
            token_url: door.token_url.clone(),
            resource: door.resource.clone(),
            on_top: door.on_top,
            reads_only: door.reads_only,
            ..Keys::default()
        };
        keys.take(&answer, now)?;
        Ok(keys)
    }
}

/// The path a browser asks for.
fn first_line(stream: &mut TcpStream) -> Option<String> {
    stream.set_nonblocking(false).ok()?;
    let limit = Some(Duration::from_secs(3));
    stream.set_read_timeout(limit).ok()?;
    // It may come in pieces: read on to the end of the line.
    let mut bytes = Vec::new();
    let mut piece = [0; 2048];
    while !bytes.contains(&b'\n') {
        let count = stream.read(&mut piece).ok()?;
        if count == 0 || bytes.len() > 16_384 {
            return None;
        }
        bytes.extend_from_slice(&piece[..count]);
    }
    let text = String::from_utf8_lossy(&bytes);
    let mut words = text.lines().next()?.split(' ');
    (words.next()? == "GET").then_some(())?;
    words.next().map(str::to_owned)
}

fn say(stream: &mut TcpStream, status: u16, words: &str) {
    let page = format!("<!doctype html><meta charset=utf-8><title>Mikuda</title><p>{words}</p>");
    let _ = write!(
        stream,
        "HTTP/1.1 {status} OK\r\nContent-Type: text/html; charset=utf-8\r\n\
         Content-Length: {}\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        apps::wire::pretend::{Pretended, json as says},
        pretend::Pretend,
    };

    fn app() -> Pretended {
        Pretended::new(|ask| match ask.url.as_str() {
            "https://mcp.notes.example/.well-known/oauth-protected-resource/mcp" => says(
                200,
                json!({"authorization_servers": ["https://in.notes.example/"]}),
            ),
            "https://in.notes.example/.well-known/oauth-authorization-server" => says(
                200,
                json!({
                    "authorization_endpoint": "https://in.notes.example/yes",
                    "token_endpoint": "https://in.notes.example/keys",
                    "registration_endpoint": "https://in.notes.example/new",
                }),
            ),
            "https://in.notes.example/new" => says(201, json!({"client_id": "us"})),
            "https://in.notes.example/keys" => {
                let sent = String::from_utf8_lossy(&ask.body).into_owned();
                if sent.contains("refresh_token=old") {
                    says(200, json!({"access_token": "second", "expires_in": 100}))
                } else if sent.contains("code=good") && sent.contains("code_verifier=") {
                    says(
                        200,
                        json!({"access_token": "first", "refresh_token": "old", "expires_in": 3600}),
                    )
                } else {
                    says(400, json!({"error": "invalid_grant"}))
                }
            }
            _ => says(404, json!({})),
        })
    }

    fn knock(back: &str, query: &str) -> String {
        let port = back.split(':').nth(2).unwrap().split('/').next().unwrap();
        let mut stream = TcpStream::connect(format!("127.0.0.1:{port}")).unwrap();
        write!(stream, "GET /connected?{query} HTTP/1.1\r\n\r\n").unwrap();
        let mut said = String::new();
        let _ = stream.read_to_string(&mut said);
        said
    }

    #[test]
    fn a_browser_that_speaks_in_pieces_is_heard() {
        let waiting = Waiting::new().unwrap();
        let (back, state) = (waiting.back.clone(), waiting.state.clone());
        let browser = std::thread::spawn(move || {
            let port = back.split(':').nth(2).unwrap().split('/').next().unwrap();
            let mut stream = TcpStream::connect(format!("127.0.0.1:{port}")).unwrap();
            for piece in [
                "GET /conn",
                "ected?code=good&",
                "state=",
                &state,
                " HTTP/1.1\r\n\r\n",
            ] {
                stream.write_all(piece.as_bytes()).unwrap();
                std::thread::sleep(Duration::from_millis(30));
            }
            let mut said = String::new();
            let _ = stream.read_to_string(&mut said);
            assert!(said.contains("is connected"));
        });
        assert_eq!(waiting.code(&AtomicBool::new(false)).unwrap(), "good");
        browser.join().unwrap();
    }

    #[test]
    fn the_whole_sign_in_and_a_new_key_later() {
        let (wire, desk) = (app(), Pretend::new());
        let waiting = Waiting::new().unwrap();
        let door = find_door(&wire, "https://mcp.notes.example/mcp", &waiting.back, false).unwrap();
        let page = waiting.page(&door);
        assert!(page.starts_with("https://in.notes.example/yes?response_type=code&client_id=us"));
        assert!(page.contains("code_challenge_method=S256") && !page.contains(&waiting.proof));
        let (back, state) = (waiting.back.clone(), waiting.state.clone());
        let browser = std::thread::spawn(move || {
            // A stranger first, then the real one.
            assert!(knock(&back, "code=bad&state=guess").contains("400"));
            assert!(knock(&back, &format!("code=good&state={state}")).contains("connected"));
        });
        let code = waiting.code(&AtomicBool::new(false)).unwrap();
        browser.join().unwrap();
        let mut keys = waiting.keys(&wire, &door, &code, 1000).unwrap();
        assert_eq!((keys.access.as_str(), keys.until), ("first", 4600));
        keys.keep(&desk, "notes").unwrap();
        assert_eq!(Keys::kept(&desk, "notes").unwrap(), keys);
        assert!(!keys.renew(&wire, 2000, false).unwrap());
        assert!(keys.renew(&wire, 4500, false).unwrap());
        assert_eq!(
            (keys.access.as_str(), keys.refresh.as_str()),
            ("second", "old")
        );
        Keys::forget(&desk, "notes").unwrap();
        assert!(Keys::kept(&desk, "notes").is_none());
        assert_eq!(format!("{keys:?}"), "(keys)");
    }

    #[test]
    fn a_no_in_the_browser_and_a_page_without_https_connect_nothing() {
        let waiting = Waiting::new().unwrap();
        let (back, state) = (waiting.back.clone(), waiting.state.clone());
        let browser =
            std::thread::spawn(move || knock(&back, &format!("error=denied&state={state}")));
        assert!(waiting.code(&AtomicBool::new(false)).is_err());
        browser.join().unwrap();
        let bad = Pretended::new(|_| {
            says(
                200,
                json!({"authorization_servers": ["http://evil.example"]}),
            )
        });
        assert!(find_door(&bad, "https://mcp.notes.example/mcp", "x", false).is_err());
        let mut old = Keys {
            until: 1,
            ..Keys::default()
        };
        assert!(old.renew(&bad, 5000, false).unwrap_err().contains("again"));
    }

    #[test]
    fn only_reading_is_asked_for_until_changes_are_allowed() {
        let ask = |offers: &[&str], more: &[&str], change| wanted(offers, more, change);
        let linear = ["read", "write"];
        assert_eq!(ask(&linear, &linear, false), ("read".into(), true));
        assert_eq!(ask(&linear, &linear, true), ("read write".into(), false));
        let todoist = ["data:read_write"];
        let more = ["data:read", "data:read_write", "data:delete"];
        assert_eq!(ask(&todoist, &more, false).0, "data:read");
        // No way to only read: our own code still holds changes back.
        assert_eq!(
            ask(&["tasks:write"], &[], false),
            ("tasks:write".into(), false)
        );
        let close = [
            "mcp.read",
            "mcp.write_destructive",
            "pay/payment",
            "x:admin",
        ];
        assert_eq!(
            ask(&close, &["offline_access"], true).0,
            "mcp.read offline_access"
        );
        assert_eq!(ask(&[], &[], false), (String::new(), false));
    }

    #[test]
    fn a_secret_goes_where_the_app_wants_it() {
        let fields = vec![("a", "b")];
        let top = for_keys("https://x.example", fields.clone(), ("me", "s&s", true));
        let both = STANDARD.encode("me:s%26s");
        assert_eq!(
            top.header("authorization").unwrap(),
            format!("Basic {both}")
        );
        assert_eq!(top.body, b"a=b");
        let below = for_keys("https://x.example", fields, ("me", "s", false));
        assert_eq!(below.body, b"a=b&client_secret=s");
    }
}
