//! The window's part of the user's own cloud and phone. Every change here
//! came from a real press (`safety.md` 12z).

use serde_json::{Value, json};

use super::{Answer, Window, answered};
use crate::{
    cloud::{CHATS, CONTROL, PHONE_JOBS, SCREEN, deploy, files},
    finder,
    guard::State,
    settings,
    system::Launch,
    tongue::{chosen, finish},
};

pub fn ours(what: &str) -> bool {
    what.starts_with("cloud-") || what.starts_with("phone-")
}

impl Window {
    pub(super) fn change_cloud(&self, what: &str, body: &str) -> Answer {
        let system = &*self.parts.system;
        let cloud = &self.parts.life.cloud;
        let form: Value = serde_json::from_str(body).unwrap_or(Value::Null);
        let text = |name: &str| form[name].as_str().unwrap_or_default();
        let switch = |name: &str, value: Option<&str>| {
            settings::set(system, &[(name, value.map(str::to_owned))])
        };
        // To end something always works.
        if settings::private(system)
            && !(matches!(
                what,
                "cloud-remove"
                    | "cloud-stop"
                    | "cloud-leave"
                    | "cloud-unlink"
                    | "cloud-join-cancel"
                    | "cloud-files-stop"
                    | "cloud-files-history"
            ) || (matches!(
                what,
                "cloud-screen" | "cloud-control" | "cloud-share" | "cloud-share-full"
            ) && body == "off")
                || (what == "cloud-share-folder" && form["on"] == false))
        {
            return Answer::text(409, settings::PRIVATE);
        }
        // A name of the user's is marked for the Bangla words: not on the page.
        let plain = |done: Result<(), String>| done.map_err(|why| finish(&why, chosen(system)));
        answered(plain(match what {
            "cloud-help" => system.open(&Launch::Website(deploy::KEY_PAGE.into())),
            "cloud-keys" => system.open(&Launch::Website(deploy::KEYS.into())),
            "cloud-begin" => cloud.begin(text("token"), text("ai"), form["again"] == true),
            "cloud-link" => {
                return match cloud.link() {
                    Ok(made) => Answer::text(200, &made.to_string()),
                    Err(why) => Answer::text(409, &why),
                };
            }
            "cloud-computer" => {
                return match cloud.add_computer() {
                    Ok(made) => Answer::text(200, &made.to_string()),
                    Err(why) => Answer::text(409, &why),
                };
            }
            "cloud-let-in" => cloud.let_in(text("id"), form["yes"] == true),
            "cloud-join" => cloud.join(body),
            "cloud-join-cancel" => {
                cloud.join_cancel();
                Ok(())
            }
            "cloud-rename" => cloud.rename(text("id"), text("name")),
            "cloud-first" => cloud.first(body),
            "cloud-leave" => cloud.leave(),
            "cloud-unlink" => cloud.unlink(body),
            "cloud-limit" => match body.trim().parse() {
                Ok(a_day) => cloud.limit(a_day),
                Err(_) => Err("Write a number.".into()),
            },
            "cloud-chats" => switch(CHATS, (body == "off").then_some("false")),
            "cloud-phone-jobs" => switch(PHONE_JOBS, (body == "on").then_some("true")),
            "cloud-screen" if body == "on" => switch(SCREEN, Some("true")),
            // Who cannot see cannot steer.
            "cloud-screen" => settings::set(system, &[(SCREEN, None), (CONTROL, None)]),
            "cloud-control" if body != "on" => switch(CONTROL, None),
            "cloud-control" if settings::on(system, SCREEN) != Some(true) => {
                Err("First switch on \"My phone may see this screen\".".into())
            }
            "cloud-control" if !self.parts.guard.may_act() => {
                Err("This computer cannot be controlled yet.".into())
            }
            "cloud-control" => switch(CONTROL, Some("true")),
            "cloud-share" => cloud.share(body),
            "cloud-share-folder" => cloud.share_folder(text("path"), form["on"] == true),
            "cloud-share-full" if body != "on" => switch(files::FULL, None),
            "cloud-share-full" if !files::allowed(system) => {
                Err("First choose what your other devices may reach.".into())
            }
            "cloud-share-full" => switch(files::FULL, Some("true")),
            // What a click on the page may ask of another computer.
            "cloud-files"
                if [
                    "hello", "list", "find", "move", "rename", "bin", "open", "app",
                ]
                .contains(&text("op")) =>
            {
                return match cloud.ask_files(text("to"), &form) {
                    Ok(said) => Answer::text(200, &said.to_string()),
                    Err(why) => Answer::text(409, &finish(&why, chosen(system))),
                };
            }
            "cloud-files-bring" => {
                cloud.bring(text("to"), text("path"), &self.parts.guard, &self.story)
            }
            "cloud-files-send" => {
                cloud.send_file(text("to"), text("path"), &self.parts.guard, &self.story)
            }
            "cloud-files-stop" => {
                cloud.files.stop(body.parse().ok());
                Ok(())
            }
            "cloud-files-history" => {
                return Answer::text(200, &cloud.files_history().to_string());
            }
            "cloud-files-own" => {
                let found = finder::asked(&format!("search my files for {body}"));
                let found = found
                    .map(|query| cloud.own_files(&query))
                    .unwrap_or_default();
                let found: Vec<Value> = found
                    .iter()
                    .map(|path| {
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        json!({"name": name, "path": path.to_string_lossy()})
                    })
                    .collect();
                return Answer::text(200, &Value::Array(found).to_string());
            }
            "cloud-renew" => cloud.renew(),
            "cloud-ai" => cloud.add_ai(body),
            "cloud-stop" => cloud.stop_all(),
            "cloud-remove" => cloud.remove(),
            "phone-go" => {
                if !matches!(self.parts.guard.state(), State::Ready | State::Stopped) {
                    return Answer::text(409, "I am busy. Stop me first, or wait.");
                }
                cloud.phone_go(body).map(|request| self.send_on(&request))
            }
            "phone-no" => cloud.phone_no(body),
            _ => return Answer::text(404, "Not here."),
        }))
    }
}
