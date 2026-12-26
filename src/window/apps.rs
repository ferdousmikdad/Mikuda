//! The window's part of the connected apps, the people book, and what waits
//! to be sent. Every change here came from a real press (`safety.md` 12y).

use serde_json::{Value, json};

use super::{Answer, Window, answered};
use crate::{apps::follow, life::when::Moment, settings, window::story::Who};

/// What this file answers.
pub fn ours(what: &str) -> bool {
    ["app-", "power-", "send-", "follow-", "person-"]
        .iter()
        .any(|start| what.starts_with(start))
}

impl Window {
    pub(super) fn apps_view(&self) -> Answer {
        let system = &*self.parts.system;
        let life = &self.parts.life;
        let mut view = life.apps.view();
        let people: Vec<Value> = life.people.all().iter().map(|one| one.written()).collect();
        view["people"] = people.into();
        view["follow"] = (settings::on(system, follow::ON) == Some(true)).into();
        Answer::json(&view)
    }

    pub(super) fn change_apps(&self, what: &str, body: &str) -> Answer {
        let system = &self.parts.system;
        let life = &self.parts.life;
        let apps = &life.apps;
        let form: Value = serde_json::from_str(body).unwrap_or(Value::Null);
        let text = |name: &str| form[name].as_str().unwrap_or_default();
        let (first, rest) = body.split_once('\n').unwrap_or((body, ""));
        let now = Moment::now(&**system);
        let today = now.map_or(0, |now| now.day);
        answered(match what {
            "app-connect" => apps.connect(text("id"), form["change"] == true),
            "app-key" => apps.connect_with(text("id"), text("key"), form["change"] == true),
            "app-google" => apps.keep_google(text("client"), text("secret")),
            // The app's own page where a key is made.
            "app-help" => match crate::apps::app(body).map(|app| app.help) {
                Some(page) if !page.is_empty() => {
                    system.open(&crate::system::Launch::Website(page.into()))
                }
                _ => Err("That app has no such page.".into()),
            },
            "app-stop" => {
                apps.stop();
                Ok(())
            }
            "app-change" => apps.let_change(text("id"), form["on"] == true),
            "app-off" => apps.disconnect(body),
            "app-follow" => {
                let value = (body == "on").then(|| "true".to_string());
                settings::set(&**system, &[(follow::ON, value)])
            }
            // Two real clicks: the first gets the whole sentence, the second
            // agrees to exactly that.
            "power-ask" => {
                let people: Vec<String> = form["people"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|one| one.as_str())
                    .filter(|id| life.people.by_id(id).is_some_and(|one| !one.waits))
                    .map(str::to_owned)
                    .collect();
                let names = people
                    .iter()
                    .filter_map(|id| life.people.by_id(id))
                    .map(|one| one.name)
                    .collect::<Vec<_>>();
                let a_day = form["a_day"].as_u64().unwrap_or(0) as u32;
                return match apps
                    .powers
                    .ask(text("app"), people, &names, a_day, system.now())
                {
                    Ok(said) => Answer::text(200, &said),
                    Err(why) => Answer::text(409, &why),
                };
            }
            "power-give" => apps.powers.agree(system.now()),
            "power-end" => apps.powers.end(Some(body)),
            "send-go" => {
                if settings::private(&**system) {
                    return Answer::text(409, settings::PRIVATE);
                }
                let changed = if rest.is_empty() {
                    Ok(())
                } else {
                    apps.outbox.change(first, rest)
                };
                changed.and_then(|()| apps.send(first)).map(|item| {
                    life.sent(&item);
                    let name = item.to.split(['<', '+']).next().unwrap_or_default().trim();
                    let said = if item.app == "whatsapp" {
                        format!("The chat with {name} is open. Press Send there.")
                    } else {
                        format!("Sent to {name}.")
                    };
                    self.story.add(Who::Note, &said, None);
                })
            }
            "send-no" => apps.outbox.drop_one(body),
            "follow-forget" => apps.follow.forget(body),
            "follow-task" => {
                let Some((one, now)) = apps.follow.find(body).zip(now) else {
                    return Answer::text(409, "That is gone.");
                };
                let what = match one.about {
                    follow::About::NoAnswer => format!("Ask {} about {}", one.who, one.subject),
                    follow::About::Promise => format!("For {}: {}", one.who, one.words),
                };
                life.tasks
                    .add(&what, Some(today + 1), None, now)
                    .and_then(|_| apps.follow.forget(body))
            }
            "follow-write" => apps.reminder(body, today).map(drop),
            "person-save" => life.people.set(&form).map(drop),
            "person-line" => life.people.line(first, rest, false),
            "person-keep" => life.people.keep(body),
            "person-drop" => {
                apps.powers.without(body);
                life.people.drop_one(body)
            }
            _ => return Answer::text(404, "Not here."),
        })
    }
}

/// How one that waits is shown: whole, and never what only the app needs.
pub fn shown(item: &crate::apps::outbox::Item) -> Value {
    let text = |name: &str| item.data[name].as_str().unwrap_or_default();
    json!({
        "id": item.id, "app": item.app, "to": item.to, "words": item.words,
        "state": item.state.word(), "why": item.why, "subject": text("subject"),
        "file": text("file_name"), "changes": item.data["body"].is_string(),
    })
}
