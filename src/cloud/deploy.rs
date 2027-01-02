//! Putting the cloud program into the user's own Cloudflare account, and
//! taking it out again. Each begins with a real click (`safety.md` 12z).

use serde_json::{Value, json};

use crate::apps::wire::{Ask, Reply, Wire};

const API: &str = "https://api.cloudflare.com/client/v4";
/// Its name in the account.
pub const NAME: &str = "mikuda-home";
/// Which program this is. An older one there does not know the bridge.
pub const VERSION: u64 = 4;
const PROGRAM: &str = include_str!("../../cloud/worker.js");
/// Cloudflare's rules of that day. Never moved without the tests of `cloud/`.
const RULES_OF: &str = "2026-06-01";
/// The page that makes the key, with all filled in: only programs, and
/// reading the account's name.
pub const KEY_PAGE: &str = "https://dash.cloudflare.com/profile/api-tokens?permissionGroupKeys=\
    %5B%7B%22key%22%3A%22workers_scripts%22%2C%22type%22%3A%22edit%22%7D%2C\
    %7B%22key%22%3A%22account_settings%22%2C%22type%22%3A%22read%22%7D%5D\
    &accountId=%2A&zoneId=all&name=Mikuda";
/// Where the keys made before are deleted.
pub const KEYS: &str = "https://dash.cloudflare.com/profile/api-tokens";
pub const THERE: &str = "There is a Mikuda cloud in this account already.";

/// The user's account, and the key for it.
pub struct Account<'a> {
    pub wire: &'a dyn Wire,
    pub token: &'a str,
    pub id: String,
}

/// What Cloudflare said, or why not, in our words where we know them.
fn read(reply: &Reply) -> Result<Value, String> {
    let body = reply.json().unwrap_or_default();
    if reply.ok() && body["success"] != false {
        return Ok(body["result"].clone());
    }
    Err(match reply.status {
        401 | 403 => "Cloudflare does not accept that key. Make it again with the button.".into(),
        429 => "Cloudflare is busy. Try again in some minutes.".into(),
        _ => {
            let why = body["errors"][0]["message"].as_str().unwrap_or("no reason");
            let why: String = why.chars().filter(|c| !c.is_control()).take(160).collect();
            format!("Cloudflare said no: {why}")
        }
    })
}

impl<'a> Account<'a> {
    pub fn new(wire: &'a dyn Wire, token: &'a str) -> Result<Self, String> {
        let plain = (20..300).contains(&token.len()) && token.chars().all(|c| c.is_ascii_graphic());
        if !plain {
            return Err("That does not look like a key.".into());
        }
        let ask = Ask::get(format!("{API}/accounts?per_page=5")).signed(token);
        let all = read(&wire.send(&ask)?)?;
        let ids: Vec<&str> = all
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| one["id"].as_str())
            .filter(|id| id.chars().all(|c| c.is_ascii_alphanumeric()))
            .collect();
        match ids[..] {
            [id] => Ok(Self {
                wire,
                token,
                id: id.into(),
            }),
            [] => Err("That key sees no account. Make it again with the button.".into()),
            _ => Err("That key opens more than one account. Make one for a single account.".into()),
        }
    }

    fn ask(&self, method: &'static str, path: &str, body: Option<Value>) -> Result<Reply, String> {
        let mut ask = Ask::json(
            format!("{API}/accounts/{}/workers/{path}", self.id),
            &body.clone().unwrap_or_default(),
        );
        ask.method = method;
        if body.is_none() {
            ask.body.clear();
            ask.headers.clear();
        }
        self.wire.send(&ask.signed(self.token))
    }

    /// Whether a Mikuda cloud is in the account already.
    pub fn there(&self) -> Result<bool, String> {
        let all = read(&self.ask("GET", "scripts", None)?)?;
        let mut all = all.as_array().into_iter().flatten();
        Ok(all.any(|one| one["id"] == NAME))
    }

    /// The account's own free address, made when it has none.
    fn address(&self) -> Result<String, String> {
        let reply = self.ask("GET", "subdomain", None)?;
        if let Ok(found) = read(&reply)
            && let Some(name) = found["subdomain"].as_str().filter(|name| !name.is_empty())
        {
            return Ok(name.into());
        }
        let name = format!("m{}", &super::random(8)[..12]);
        let made = json!({ "subdomain": name });
        let made = read(&self.ask("PUT", "subdomain", Some(made))?)?;
        Ok(made["subdomain"].as_str().unwrap_or(&name).into())
    }

    /// Put the program there. `owner` is only the mark of the computer's
    /// key. `secret` is a new AI key; the ones before stay.
    pub fn put(
        &self,
        first: bool,
        owner: &str,
        ais: &Value,
        secret: Option<(&str, &str)>,
    ) -> Result<(), String> {
        let mut bindings = vec![
            json!({"type": "durable_object_namespace", "name": "HOME", "class_name": "Home"}),
            json!({"type": "plain_text", "name": "OWNER", "text": owner}),
            json!({"type": "plain_text", "name": "AIS", "text": ais.to_string()}),
        ];
        if let Some((id, key)) = secret {
            let name = format!("AI_{id}");
            bindings.push(json!({"type": "secret_text", "name": name, "text": key}));
        }
        let mut about = json!({
            "main_module": "worker.js",
            "compatibility_date": RULES_OF,
            "bindings": bindings,
            "keep_bindings": ["secret_text"],
            // Nothing of what goes through it is written to a log.
            "observability": {"enabled": false},
        });
        if first {
            about["migrations"] = json!({"new_tag": "v1", "new_sqlite_classes": ["Home"]});
        }
        let line = format!("mikuda-{}", super::random(16));
        let body = format!(
            "--{line}\r\nContent-Disposition: form-data; name=\"metadata\"\r\n\
             Content-Type: application/json\r\n\r\n{about}\r\n\
             --{line}\r\nContent-Disposition: form-data; name=\"worker.js\"; \
             filename=\"worker.js\"\r\nContent-Type: application/javascript+module\r\n\r\n\
             {PROGRAM}\r\n--{line}--\r\n"
        );
        let ask = Ask {
            method: "PUT",
            url: format!("{API}/accounts/{}/workers/scripts/{NAME}", self.id),
            headers: vec![(
                "Content-Type",
                format!("multipart/form-data; boundary={line}"),
            )],
            body: body.into_bytes(),
        };
        read(&self.wire.send(&ask.signed(self.token))?).map(drop)
    }

    /// Open it to the user's devices. Gives its address.
    pub fn open(&self) -> Result<String, String> {
        let name = self.address()?;
        let on = json!({"enabled": true, "previews_enabled": false});
        read(&self.ask("POST", &format!("scripts/{NAME}/subdomain"), Some(on))?)?;
        Ok(format!("https://{NAME}.{name}.workers.dev"))
    }

    /// The program, and with it all it keeps.
    pub fn remove(&self) -> Result<(), String> {
        let reply = self.ask("DELETE", &format!("scripts/{NAME}?force=true"), None)?;
        if reply.status == 404 {
            return Ok(());
        }
        read(&reply).map(drop)
    }
}

/// A QR picture of this text: how wide it is, with its white edge, and the
/// path of its black squares.
pub fn qr(text: &str) -> Result<(i32, String), String> {
    use qrcodegen::{QrCode, QrCodeEcc};
    let code = QrCode::encode_text(text, QrCodeEcc::Medium).map_err(|_| "No picture of that.")?;
    let mut path = String::new();
    for y in 0..code.size() {
        for x in 0..code.size() {
            if code.get_module(x, y) {
                path += &format!("M{} {}h1v1h-1z", x + 4, y + 4);
            }
        }
    }
    Ok((code.size() + 8, path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::wire::pretend::{Pretended, json as says};

    #[test]
    fn the_program_goes_in_with_the_marks_and_the_key_as_a_secret() {
        let wire = Pretended::new(|ask| {
            let result = if ask.url.contains("/accounts?") {
                json!([{"id": "acc1"}])
            } else if ask.url.ends_with("/workers/scripts") {
                json!([{"id": "other"}])
            } else if ask.url.ends_with("workers/subdomain") && ask.method == "GET" {
                return says(404, json!({"success": false, "errors": []}));
            } else if ask.url.ends_with("workers/subdomain") {
                serde_json::from_slice(&ask.body).unwrap()
            } else {
                json!({})
            };
            says(200, json!({"success": true, "result": result}))
        });
        let token = "t".repeat(40);
        let account = Account::new(&wire, &token).unwrap();
        assert!(!account.there().unwrap());
        account
            .put(true, "mark", &json!([]), Some(("DEEPSEEK", "sk-1")))
            .unwrap();
        let address = account.open().unwrap();
        assert!(address.starts_with("https://mikuda-home.m"), "{address}");
        account.remove().unwrap();
        let asked = wire.asked.lock().unwrap();
        assert!(
            asked
                .iter()
                .all(|ask| ask.header("Authorization") == Some(&format!("Bearer {token}")))
        );
        let put = asked
            .iter()
            .find(|ask| ask.url.ends_with(&format!("scripts/{NAME}")))
            .unwrap();
        let body = String::from_utf8_lossy(&put.body);
        assert!(body.contains("new_sqlite_classes") && body.contains("class Home"));
        assert!(
            body.contains(r#""text":"sk-1","type":"secret_text""#),
            "{}",
            &body[..900]
        );
        assert!(!body.contains(&token), "the account's key stays here");
        // A key for two accounts, and one that is not accepted.
        let two = Pretended::new(|_| says(200, json!({"result": [{"id": "a"}, {"id": "b"}]})));
        assert!(Account::new(&two, &token).is_err());
        let no = Pretended::new(|_| says(403, json!({"success": false})));
        assert!(
            Account::new(&no, &token)
                .err()
                .unwrap()
                .contains("not accept")
        );
        assert!(Account::new(&no, "short").is_err());
    }

    #[test]
    fn the_number_here_is_the_programs_own() {
        assert!(PROGRAM.contains(&format!("\nconst VERSION = {VERSION};\n")));
    }

    #[test]
    fn a_code_becomes_a_picture() {
        let (wide, path) = qr("mikuda://link?u=x&c=y").unwrap();
        assert!((29..60).contains(&wide));
        // The first corner mark begins after the white edge.
        assert!(path.starts_with("M4 4h1v1h-1zM5 4"), "{path}");
    }
}
