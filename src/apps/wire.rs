//! One question to a connected app over the internet, and its answer. The
//! tests put a pretend one here, so they never leave this computer.

use std::{io::Read, time::Duration};

use serde_json::Value;

use crate::brain::messages::tls;

/// The biggest answer read.
const MOST: u64 = 30 * 1024 * 1024;
const LIMIT: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, Default)]
pub struct Ask {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(&'static str, String)>,
    pub body: Vec<u8>,
}

impl Ask {
    pub fn get(url: impl Into<String>) -> Self {
        Self {
            method: "GET",
            url: url.into(),
            ..Self::default()
        }
    }

    pub fn json(url: impl Into<String>, body: &Value) -> Self {
        Self {
            method: "POST",
            url: url.into(),
            headers: vec![("Content-Type", "application/json".into())],
            body: body.to_string().into_bytes(),
        }
    }

    pub fn form(url: impl Into<String>, fields: &[(&str, &str)]) -> Self {
        Self {
            method: "POST",
            url: url.into(),
            headers: vec![("Content-Type", "application/x-www-form-urlencoded".into())],
            body: query(fields).into_bytes(),
        }
    }

    pub fn with(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.headers.push((name, value.into()));
        self
    }

    pub fn signed(self, token: &str) -> Self {
        self.with("Authorization", format!("Bearer {token}"))
    }

    #[cfg(test)]
    pub fn header(&self, name: &str) -> Option<&str> {
        let same = |one: &&(&str, String)| one.0.eq_ignore_ascii_case(name);
        self.headers.iter().find(same).map(|one| one.1.as_str())
    }
}

#[derive(Clone, Debug, Default)]
pub struct Reply {
    pub status: u16,
    /// Names in small letters.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn header(&self, name: &str) -> Option<&str> {
        let found = self.headers.iter().find(|one| one.0 == name);
        found.map(|one| one.1.as_str())
    }

    pub fn json(&self) -> Option<Value> {
        serde_json::from_slice(&self.body).ok()
    }

    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

pub trait Wire: Send + Sync {
    fn send(&self, ask: &Ask) -> Result<Reply, String>;
}

/// The internet itself. Only https, and it follows no redirect: a key must
/// never go to a place we did not choose.
pub struct Internet;

impl Wire for Internet {
    fn send(&self, ask: &Ask) -> Result<Reply, String> {
        if !ask.url.starts_with("https://") {
            return Err("Mikuda talks to apps only over https.".into());
        }
        let agent = ureq::Agent::config_builder()
            .tls_config(tls())
            .timeout_global(Some(LIMIT))
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .user_agent("Mikuda")
            .build()
            .new_agent();
        let mut request = ureq::http::Request::builder()
            .method(ask.method)
            .uri(&ask.url);
        for (name, value) in &ask.headers {
            request = request.header(*name, value);
        }
        // Said without the address: it may hold what the user looks for.
        let no = |_| "That app did not answer. Is the internet on?".to_string();
        let answer = if ask.method == "GET" || ask.method == "DELETE" {
            let request = request.body(()).map_err(|_| "A broken request.")?;
            agent.run(request).map_err(no)?
        } else {
            let body = ask.body.as_slice();
            let request = request.body(body).map_err(|_| "A broken request.")?;
            agent.run(request).map_err(no)?
        };
        let status = answer.status().as_u16();
        let headers = answer
            .headers()
            .iter()
            .filter_map(|(name, value)| {
                Some((
                    name.as_str().to_lowercase(),
                    value.to_str().ok()?.to_owned(),
                ))
            })
            .collect();
        let mut body = Vec::new();
        answer
            .into_body()
            .into_reader()
            .take(MOST)
            .read_to_end(&mut body)
            .map_err(|_| "The answer of that app broke off.")?;
        Ok(Reply {
            status,
            headers,
            body,
        })
    }
}

/// A piece of an address, with everything but plain letters written as %XX.
pub fn escaped(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(char::from(byte));
            }
            other => out += &format!("%{other:02X}"),
        }
    }
    out
}

pub fn query(fields: &[(&str, &str)]) -> String {
    let all: Vec<String> = fields
        .iter()
        .map(|(name, value)| format!("{}={}", escaped(name), escaped(value)))
        .collect();
    all.join("&")
}

/// The other way: what a browser sent back.
pub fn read_query(text: &str) -> Vec<(String, String)> {
    let plain = |text: &str| {
        let mut out = Vec::new();
        let bytes = text.as_bytes();
        let mut at = 0;
        while at < bytes.len() {
            let hex = |at: usize| char::from(*bytes.get(at)?).to_digit(16);
            match bytes[at] {
                b'%' => {
                    if let (Some(high), Some(low)) = (hex(at + 1), hex(at + 2)) {
                        out.push((high * 16 + low) as u8);
                        at += 2;
                    }
                }
                b'+' => out.push(b' '),
                other => out.push(other),
            }
            at += 1;
        }
        String::from_utf8_lossy(&out).into_owned()
    };
    text.split('&')
        .filter_map(|pair| {
            let (name, value) = pair.split_once('=')?;
            Some((plain(name), plain(value)))
        })
        .collect()
}

#[cfg(test)]
pub mod pretend {
    use super::*;
    use std::sync::Mutex;

    type Answers = dyn Fn(&Ask) -> Reply + Send + Sync;

    /// Apps that answer from a function, and remember what they were asked.
    pub struct Pretended {
        pub asked: Mutex<Vec<Ask>>,
        answer: Box<Answers>,
    }

    impl Pretended {
        pub fn new(answer: impl Fn(&Ask) -> Reply + Send + Sync + 'static) -> Self {
            Self {
                asked: Mutex::default(),
                answer: Box::new(answer),
            }
        }

        pub fn urls(&self) -> Vec<String> {
            let asked = self.asked.lock().unwrap();
            let line = |ask: &Ask| format!("{} {}", ask.method, ask.url);
            asked.iter().map(line).collect()
        }
    }

    impl Wire for Pretended {
        fn send(&self, ask: &Ask) -> Result<Reply, String> {
            self.asked.lock().unwrap().push(ask.clone());
            Ok((self.answer)(ask))
        }
    }

    pub fn json(status: u16, body: Value) -> Reply {
        Reply {
            status,
            headers: vec![("content-type".into(), "application/json".into())],
            body: body.to_string().into_bytes(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_written_and_read_back() {
        let text = query(&[("q", "a b&c=ü"), ("n", "1")]);
        assert_eq!(text, "q=a%20b%26c%3D%C3%BC&n=1");
        assert_eq!(read_query(&text)[0].1, "a b&c=ü");
        assert_eq!(read_query("a=1+2&b=%zz&c")[0].1, "1 2");
    }

    #[test]
    fn only_https_leaves_this_computer() {
        assert!(Internet.send(&Ask::get("http://example.com/")).is_err());
    }
}
