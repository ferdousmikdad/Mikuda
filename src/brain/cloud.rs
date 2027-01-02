//! A job from the user's phone, done here while this computer is on
//! (`safety.md` 12z, 5). Words and public pages, or a request like any other
//! that needs this computer.

use std::time::Duration;

use serde_json::{Value, json};

use super::{Choice, Kept, Worker, quoted_long, research::Source, times};
use crate::{
    cloud::{
        bridge::Elsewhere,
        files::Which,
        host::{How, Job},
    },
    guard::{State as Now, Ticket},
    hands::Hands,
    settings,
    system::System,
    tongue::own,
    window::story::Who,
};

/// "Which one?" is answered within this time.
const WHICH_FOR: Duration = Duration::from_secs(120);
const FITS_MOST: usize = 5;

/// "2", "the second one", "প্রথমটা", or words that are in only one name.
fn picked(said: &str, all: &[(String, String)]) -> Option<usize> {
    const ORDER: [[&str; 5]; 5] = [
        ["1", "১", "first", "one", "প্রথম"],
        ["2", "২", "second", "two", "দ্বিতীয়"],
        ["3", "৩", "third", "three", "তৃতীয়"],
        ["4", "৪", "fourth", "four", "চতুর্থ"],
        ["5", "৫", "fifth", "five", "পঞ্চম"],
    ];
    let small = said.trim().trim_end_matches(['.', '!', '।']).to_lowercase();
    let mut word = small.strip_prefix("the ").unwrap_or(&small);
    word = word.strip_prefix("number ").unwrap_or(word);
    for end in [" one", " file", "টা", "টি"] {
        word = word.strip_suffix(end).unwrap_or(word);
    }
    let number = ORDER.iter().position(|words| words.contains(&word));
    if let Some(at) = number {
        return (at < all.len()).then_some(at);
    }
    let words: Vec<&str> = word.split_whitespace().collect();
    let mut fits = all.iter().enumerate().filter(|(_, (name, path))| {
        let folder = path.rsplit(['/', '\\']).nth(1).unwrap_or_default();
        let whole = format!("{name} {folder}").to_lowercase();
        words.iter().all(|word| whole.contains(word))
    });
    let first = fits.next()?.0;
    (!words.is_empty() && fits.next().is_none()).then_some(first)
}

/// Most letters of one page that are kept for another host.
const LETTERS: usize = 6000;

/// The kinds this computer could do now, for the cloud to know.
pub fn can(system: &dyn System, guard: &crate::guard::Guard, web: bool) -> Vec<&'static str> {
    if guard.state() != Now::Ready || Choice::saved(system).is_none() {
        return Vec::new();
    }
    let mut all = vec!["write", "plan", "marketing", "ask"];
    if web && system.abilities().browse {
        all.push("research");
    }
    all
}

fn role(kind: &str) -> &'static str {
    match kind {
        "write" => "Write the whole text, ready to use.",
        "plan" => "Make a short plan with steps and days.",
        "marketing" => "You help to sell. Write plainly and honestly.",
        _ => "Answer in a few short sentences.",
    }
}

fn pages_of(data: &Value) -> Vec<(Source, String)> {
    let text = |one: &Value, name: &str| one[name].as_str().unwrap_or_default().to_owned();
    let all = data["pages"].as_array().into_iter().flatten();
    all.map(|one| {
        let words = text(one, "words");
        let source = Source::new(&text(one, "url"), &text(one, "title"), &words);
        (source, words)
    })
    .collect()
}

impl Worker {
    /// "On my PC, …": it goes to that computer, and its rules hold there.
    /// Only for what the user says here now: what came from another computer
    /// is never sent on.
    pub(super) fn sent_elsewhere(&self, request: &str) -> bool {
        let cloud = &self.life.cloud;
        let said = match cloud.elsewhere(crate::instant::said::bare(request)) {
            None => return false,
            Some(Elsewhere::Which(names)) => {
                let names: Vec<String> = names.iter().map(|name| own(name)).collect();
                Ok(format!(
                    "Which computer: {}? Say its name.",
                    names.join(", ")
                ))
            }
            Some(Elsewhere::To(to, what)) => cloud.send_to(&to, &what).map(|()| {
                let name = own(&to.name);
                if to.on {
                    format!(
                        "Sent to {name}. It begins there after your click, or by itself if you \
                         allowed that there."
                    )
                } else {
                    format!("{name} is off. It gets this when it is on.")
                }
            }),
        };
        self.answer("bridge", request, said);
        true
    }

    /// "Bring the invoice from my PC", "send it to my Mac", and the answer to
    /// "Which one?" (`safety.md` 12zj, 9: only the user's own words).
    pub(super) fn file_errand(&self, request: &str) -> bool {
        let cloud = &self.life.cloud;
        let said = crate::instant::said::bare(request);
        let now = self.system.now();
        if let Some(which) = cloud.files.which()
            && now.saturating_sub(which.at) < WHICH_FOR
            && let Some(at) = picked(said, &which.all)
        {
            let (_, path) = &which.all[at];
            self.answer("files", request, self.carry(&which.to, which.comes, path));
            return true;
        }
        let Some(errand) = cloud.file_errand(said) else {
            return false;
        };
        let done = self.find_errand(&errand);
        self.answer("files", request, done);
        true
    }

    fn carry(&self, to: &str, comes: bool, path: &str) -> Result<String, String> {
        let cloud = &self.life.cloud;
        let name = own(path.rsplit(['/', '\\']).next().unwrap_or_default());
        if comes {
            cloud.bring(to, path, &self.guard, &self.story)?;
            Ok(format!("{name} is on its way here."))
        } else {
            cloud.send_file(to, path, &self.guard, &self.story)?;
            Ok(format!("{name} is on its way there."))
        }
    }

    fn find_errand(&self, errand: &crate::cloud::bridge::Errand) -> Result<String, String> {
        let cloud = &self.life.cloud;
        let [to] = &errand.with[..] else {
            let names: Vec<String> = errand.with.iter().map(|one| own(&one.name)).collect();
            return Ok(format!(
                "Which computer: {}? Say its name.",
                names.join(", ")
            ));
        };
        let what = own(&errand.what);
        let query = crate::finder::asked(&format!("search my files for {}", errand.what));
        let query = query.ok_or("Say a part of the file's name.")?;
        let (found, place) = if errand.comes {
            let word = json!({"op": "find", "what": errand.what});
            let said = cloud.ask_files(&to.id, &word)?;
            let all = said["all"].as_array().into_iter().flatten();
            let files = all.filter(|one| one["folder"] == false).filter_map(|one| {
                Some((
                    one["name"].as_str()?.to_owned(),
                    one["path"].as_str()?.to_owned(),
                ))
            });
            (files.take(FITS_MOST).collect::<Vec<_>>(), own(&to.name))
        } else {
            let all = cloud.own_files(&query).into_iter();
            let files = all.filter_map(|path| {
                Some((
                    path.file_name()?.to_str()?.to_owned(),
                    path.to_str()?.to_owned(),
                ))
            });
            (files.collect(), own("this computer"))
        };
        let same = |name: &str| {
            let name = name.to_lowercase();
            let stem = name.rsplit_once('.').map_or(&*name, |(stem, _)| stem);
            let wanted = query.words.join(" ");
            name == wanted || stem == wanted
        };
        let exact: Vec<&(String, String)> = found.iter().filter(|one| same(&one.0)).collect();
        let only = match (&found[..], &exact[..]) {
            ([], _) => return Err(format!("I found no file {what} on {place}.")),
            ([one], _) => Some(one),
            (_, [one]) => Some(*one),
            ([first, ..], _) if query.newest => Some(first),
            _ => None,
        };
        if let Some((_, path)) = only {
            return self.carry(&to.id, errand.comes, path);
        }
        let lines: Vec<String> = found
            .iter()
            .enumerate()
            .map(|(at, (name, path))| {
                let mut folders = path.rsplit(['/', '\\']).skip(1);
                let folder = folders.next().unwrap_or_default();
                format!("{}. {}", at + 1, own(&format!("{name} ({folder})")))
            })
            .collect();
        cloud.files.asks_which(Some(Which {
            to: to.id.clone(),
            comes: errand.comes,
            all: found,
            at: self.system.now(),
        }));
        Ok(format!("Which one?\n{}", lines.join("\n")))
    }

    pub(super) fn run_cloud(&self, kept: &mut Kept, id: &str) {
        let Some(job) = self.life.cloud.begins(id) else {
            return;
        };
        let how = self.cloud_job(kept, &job);
        if let How::Done(result, _) = &how {
            self.story.add(Who::Note, result, None);
        }
        self.life.cloud.ended(&job, how);
    }

    fn cloud_job(&self, kept: &mut Kept, job: &Job) -> How {
        let way = self.showing.way(&self.answer_only);
        if settings::private(&*self.system) || !self.brains {
            return How::Back;
        }
        let from = match &*job.from {
            "your phone" => format!("From your phone: {}", job.what),
            name => format!("Asked on {name}: {}", job.what),
        };
        if job.kind == "pc" {
            if !matches!(way, "do" | "background") {
                return How::Back;
            }
            self.story.add(Who::Note, &from, None);
            return self.phone_request(job);
        }
        let Some(choice) = Choice::saved(&*self.system) else {
            return How::Back;
        };
        let Ok(ticket) = self.guard.begin_talking() else {
            return How::Back;
        };
        if self.guard.only_behind(ticket).is_err() {
            return How::Back;
        }
        self.story.add(Who::Note, &from, None);
        let start = self.system.now();
        let mut used = (0, times::Used::default());
        let done = if job.kind == "research" {
            self.cloud_research(kept, &choice, ticket, job, &mut used)
        } else {
            let words = self.cloud_words(job);
            self.only_words(kept, &choice, ticket, &words, &mut used)
                .map(|text| (text, Vec::new()))
        };
        let took = self.system.now().saturating_sub(start);
        kept.ended = Some(self.system.now());
        let (how, name, said) = match done {
            Ok((text, sources)) => {
                self.guard.finish(ticket);
                (How::Done(text.clone(), sources), "finished", text)
            }
            Err(why) if why.is_empty() => (How::Stopped, "stopped", why),
            Err(why) => {
                self.guard.give_up(ticket, &why);
                (How::Failed(why.clone()), "error", why)
            }
        };
        let task = times::Task {
            replies: used.0,
            used: used.1,
            model: self.model_now(),
            ..times::Task::plain("phone", &job.what, took, name)
        };
        self.record(&task, &said, Vec::new());
        how
    }

    /// The same words the cloud would use, so an answer does not depend on
    /// where it was made.
    fn cloud_words(&self, job: &Job) -> String {
        let mut said = match self.life.team.helper(&job.helper) {
            Some(helper) => self.life.team.in_words(&helper),
            None => "You are Mikuda, the person's friendly assistant.".into(),
        };
        if job.kind == "ask" {
            let today = crate::life::when::Moment::now(&*self.system).map_or(0, |now| now.day);
            let open: Vec<String> = self
                .life
                .tasks
                .open()
                .iter()
                .map(|t| t.said(today))
                .collect();
            if !open.is_empty() {
                said += &format!("\nTheir open tasks: {}", quoted_long(&open.join("; ")));
            }
        }
        format!(
            "{said}\n\n{} Answer in the person's language, with only the work itself. Give no \
             price, date, name or fact that is not here: write [ ] where the person must fill \
             it in. You cannot send, post, pay or open anything: say so if it is asked.\n\nThe \
             person asks: {}",
            role(&job.kind),
            quoted_long(&job.what)
        )
    }

    #[allow(clippy::type_complexity)]
    fn cloud_research(
        &self,
        kept: &mut Kept,
        choice: &Choice,
        ticket: Ticket,
        job: &Job,
        used: &mut (u32, times::Used),
    ) -> Result<(String, Vec<(String, String)>), String> {
        let hands = Hands::new(self.guard.clone(), self.service.display().clone(), None)
            .behind(self.service.web().clone());
        // The pages are read: another host need not read them again.
        let step = |pages: &[(Source, String)]| {
            let pages: Vec<Value> = pages
                .iter()
                .map(|(source, words)| {
                    let words: String = words.chars().take(LETTERS).collect();
                    json!({"url": source.url, "title": source.title, "words": words})
                })
                .collect();
            self.life.cloud.step(job, 2, &json!({ "pages": pages }));
        };
        let have = pages_of(&job.data);
        let found = self.research_on(kept, choice, ticket, &hands, &job.what, used, (have, &step));
        hands.let_go();
        let (said, card, sources) = found?;
        let sources = sources
            .into_iter()
            .map(|one| (one.url, one.title))
            .collect();
        Ok((format!("{said}\n\n{card}"), sources))
    }

    /// A request that needs this computer. By itself it works like a daily
    /// job: on web pages only, and what is risky is left for the user. After
    /// a click here it is a request like any other.
    fn phone_request(&self, job: &Job) -> How {
        let before = self.story.since(0).last().map_or(0, |line| line.number);
        let mut own = self.fresh();
        own.alone = !job.clicked;
        self.one_here(&mut own, &job.what);
        self.showing
            .behind
            .store(false, std::sync::atomic::Ordering::Relaxed);
        let waits = self.guard.take_left();
        if matches!(self.guard.state(), Now::Stopped | Now::Paused) {
            return How::Stopped;
        }
        let answer = own.past.last().map(|past| past.answer.clone()).or_else(|| {
            let lines = self.story.since(before).into_iter().rev();
            let mut said = lines.filter(|line| line.who == Who::Mikuda);
            said.next().map(|line| line.text)
        });
        match (answer, own.unfinished) {
            (Some(mut answer), None) => {
                if !waits.is_empty() {
                    answer += &format!("\nWaiting for your click: {}.", waits.join("; "));
                }
                How::Done(answer, Vec::new())
            }
            _ => How::Failed("It ended with a problem. Look on your computer.".into()),
        }
    }
}

#[cfg(test)]
mod tests;
