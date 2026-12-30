//! The window's part of the connected apps, the people book, and what waits
//! to be sent. Every change here came from a real press (`safety.md` 12y).

use serde_json::{Value, json};

use super::{Answer, Window, answered};
use crate::{
    apps::follow,
    brain::second,
    life::{
        projects::{Pile, State},
        when::Moment,
    },
    settings,
    window::story::Who,
};

/// Where each step of the user's own Google project is done.
const GOOGLE_PAGES: [(&str, &str); 5] = [
    ("project", "https://console.cloud.google.com/projectcreate"),
    (
        "services",
        "https://console.cloud.google.com/flows/enableapi?apiid=gmail.googleapis.com,\
         calendar-json.googleapis.com,drive.googleapis.com,docs.googleapis.com,\
         sheets.googleapis.com,slides.googleapis.com",
    ),
    ("name", "https://console.cloud.google.com/auth/branding"),
    ("audience", "https://console.cloud.google.com/auth/audience"),
    ("client", "https://console.cloud.google.com/auth/clients"),
];

/// What this file answers.
pub fn ours(what: &str) -> bool {
    [
        "app-", "power-", "send-", "follow-", "person-", "part-", "project-",
    ]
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
        let parts: Vec<Value> = life
            .projects
            .waiting()
            .into_iter()
            .map(|(id, at, part)| {
                json!({"id": format!("{id} {at}"), "what": part.what, "result": part.result,
                       "doubts": part.doubts, "here": part.kind.pile() == Pile::Shows,
                       "work": life.projects.find(&id).map(|one| one.name)})
            })
            .collect();
        view["parts"] = parts.into();
        view["second"] = second::on(system).into();
        view["said"] = crate::said::on(system).into();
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
            "app-google-page" => match GOOGLE_PAGES.iter().find(|one| one.0 == body) {
                Some((_, page)) => system.open(&crate::system::Launch::Website((*page).into())),
                None => Err("That app has no such page.".into()),
            },
            // The app's own page where a key is made.
            "app-help" => match apps.app(body).map(|app| app.help) {
                Some(page) if !page.is_empty() => {
                    system.open(&crate::system::Launch::Website(page.into()))
                }
                _ => Err("That app has no such page.".into()),
            },
            "app-again" => apps.open_again(),
            "app-add" => apps.add_own(text("title"), text("server")),
            "app-drop" => apps.drop_own(body),
            "app-stop" => {
                apps.stop();
                Ok(())
            }
            "app-change" => apps.let_change(text("id"), form["on"] == true),
            "app-off" => apps.disconnect(body),
            "app-said" => {
                let value = (body != "on").then(|| "off".to_string());
                settings::set(&**system, &[(crate::said::SETTING, value)])
            }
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
            "app-second" => {
                let value = (body == "off").then(|| "off".to_string());
                settings::set(&**system, &[(second::SETTING, value)])
            }
            "project-go" => {
                let Some(one) = life.projects.find(body) else {
                    return Answer::text(409, "That is gone.");
                };
                return self.ask_now(&format!("go on with {}", one.name));
            }
            "project-forget" => life.projects.drop_one(body),
            // The user looked at it, or did it.
            "part-over" | "part-go" => {
                let Some((id, at)) = first.split_once(' ') else {
                    return Answer::text(400, "Broken request.");
                };
                let at: usize = at.parse().unwrap_or(usize::MAX);
                if what == "part-go" {
                    let part = life
                        .projects
                        .find(id)
                        .and_then(|one| one.parts.get(at).cloned());
                    let Some(part) = part.filter(|part| part.state == State::Waits) else {
                        return Answer::text(409, "That is gone.");
                    };
                    // A request like any other, with every check of one.
                    let order = format!("{}. {}", part.what, part.result.replace('\n', " "));
                    let order: String = order.chars().take(1800).collect();
                    // A brain wrote it: no word in it counts as a yes.
                    let free = self.ask_made(&order);
                    if free.status != 200 {
                        return free;
                    }
                }
                life.projects
                    .part(id, at, |part| part.state = State::Over)
                    .map(drop)
            }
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
                    } else if item.app != "gmail" {
                        format!("Done in {name}.")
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
