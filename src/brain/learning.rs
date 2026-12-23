//! The worker's part of learning: "watch me …", "learn this app", and saved
//! steps that the brain fixed. See `learn` and `safety.md` 12f.

use std::sync::{Arc, atomic::Ordering};

use super::{Pointing, Worker};
use crate::{
    act, blanks,
    guard::{Display, Guard, Trouble},
    learn::{self, Ask, How, Seen},
    memory,
    routines::Routines,
    settings, skills,
    system::{Front, System, WindowAction},
    window::story::{Story, Who},
};

const NAME_IT: &str = "What should I call it? Say what the job is, such as \"watch me export as \
                       PNG\". Later you say \"export as PNG\" and I do it.";

/// Say an answer in words, on the bar and in the chat.
fn say(guard: &Guard, display: &dyn Display, story: &Story, words: &str) {
    if let Ok(ticket) = guard.begin_words() {
        display.say(words);
        guard.finish(ticket);
    }
    story.add(Who::Mikuda, words, None);
}

/// "Watch me" is over: show what was seen, and offer to keep it.
fn watched(
    system: &dyn System,
    guard: &Guard,
    display: &dyn Display,
    story: &Story,
    routines: &Routines,
    seen: &Seen,
) {
    if seen.how == How::Stopped {
        story.add(
            Who::Note,
            "I stopped watching. Nothing of it was kept.",
            None,
        );
        return;
    }
    let time_up = match seen.how {
        How::TimeUp => "5 minutes are over, so I stopped watching. ",
        _ => "",
    };
    let problem = if settings::private(system) {
        Some("Private mode is on, so nothing is learned.".to_string())
    } else {
        seen.problem()
    };
    if let Some(problem) = problem {
        say(guard, display, story, &format!("{time_up}{problem}"));
        if !seen.steps.is_empty() {
            let list = learn::listed(&seen.steps);
            story.add(Who::Note, &format!("What I saw:\n{list}"), None);
        }
        return;
    }
    if !routines.offer(&seen.app, &seen.request, seen.steps.clone()) {
        let words = format!("{time_up}I can't save these steps.");
        return say(guard, display, story, &words);
    }
    // As they will be kept: with blanks for what may change.
    let (request, steps) = routines.waiting().map_or_else(
        || (seen.request.clone(), seen.steps.clone()),
        |routine| (blanks::shown(&routine.request), routine.steps),
    );
    let count = match steps.len() {
        1 => "1 step".into(),
        n => format!("{n} steps"),
    };
    say(
        guard,
        display,
        story,
        &format!("{time_up}I saw {count}. Read them in the chat, then click Keep."),
    );
    story.add(
        Who::Keep,
        &format!(
            "To \"{}\" in {}, with no brain:\n{}\nKeep these steps?",
            request,
            seen.app,
            learn::listed(&steps)
        ),
        None,
    );
}

impl Worker {
    fn tell(&self, words: &str) {
        say(&self.guard, &**self.service.display(), &self.story, words);
    }

    /// While "Watch me" runs, only "done" is a request. True when this one
    /// was taken.
    pub(super) fn while_watching(&self, request: &str) -> bool {
        if !self.watching.on() {
            return false;
        }
        self.story.add(Who::You, request, None);
        if learn::done(request) {
            self.watching.finish();
        } else {
            self.tell("I am watching you now. Say \"done\" when the job is done, or press Stop.");
        }
        true
    }

    /// "Watch me …" and "learn …". False when it is a request like any other,
    /// such as "learn more about cats".
    pub(super) fn learn(&self, ask: Ask) -> bool {
        if let Ask::App(Some(name)) = &ask
            && !self.knows_app(name)
        {
            return false;
        }
        let refuse = |why: &str| {
            self.tell(why);
            true
        };
        if settings::private(&*self.system) {
            return refuse("Private mode is on, so nothing is learned.");
        }
        if !self.may_act() {
            return refuse(match self.showing.pointing() {
                _ if self.answer_only.load(Ordering::Relaxed) => super::ANSWER_ONLY,
                Some(Pointing::Show) => super::SHOW_ONLY,
                Some(Pointing::Guide) => super::GUIDE_ONLY,
                None if self.behind() => super::BACKGROUND_ONLY,
                None => "I can learn only while I may act on this computer.",
            });
        }
        if self.guard.beside() {
            return refuse("A job is running. Wait until it is done, or stop it first.");
        }
        match ask {
            Ask::Watch(job) if job.is_empty() => refuse(NAME_IT),
            Ask::Watch(job) => {
                if memory::private(&job) {
                    return refuse("That looks private, so I don't keep it. Give it another name.");
                }
                if let Some(front) = self.app_in_front(None) {
                    self.watch_job(&job, &front.app);
                }
                true
            }
            Ask::App(name) => {
                if let Some(front) = self.app_in_front(name.as_deref()) {
                    self.learn_app(&front);
                }
                true
            }
        }
    }

    /// Whether this is an app here, open or not.
    fn knows_app(&self, name: &str) -> bool {
        self.system
            .windows()
            .iter()
            .any(|window| learn::is_named(&window.app, name))
            || self
                .system
                .front()
                .is_some_and(|front| learn::is_named(&front.app, name))
            || self
                .system
                .apps()
                .iter()
                .any(|(app, _)| learn::is_named(app, name))
    }

    /// The user's own window in front, or that of the app they named. Says
    /// why when there is none.
    fn app_in_front(&self, name: Option<&str>) -> Option<Front> {
        let ticket = match self.guard.begin_talking() {
            Ok(ticket) => ticket,
            Err(why) => {
                self.service.display().problem(&why);
                return None;
            }
        };
        let found = self.bring(ticket, name);
        self.guard.leave(ticket);
        match found {
            Ok(front) => Some(front),
            Err(Trouble::Refused(why)) => {
                self.tell(&why);
                None
            }
            Err(Trouble::Ended) => None,
        }
    }

    fn bring(&self, ticket: crate::guard::Ticket, name: Option<&str>) -> Result<Front, Trouble> {
        act::leave_own(&self.guard, ticket)?;
        let system = &*self.system;
        let fits = |front: &Front| {
            !system.is_ours(front) && name.is_none_or(|name| learn::is_named(&front.app, name))
        };
        if let Some(front) = system.front().filter(fits) {
            return Ok(front);
        }
        let Some(name) = name else {
            return Err(Trouble::Refused(
                "Click the app's window first, then ask again.".into(),
            ));
        };
        let open = system
            .windows()
            .into_iter()
            .find(|window| learn::is_named(&window.app, name))
            .ok_or_else(|| {
                Trouble::Refused(format!(
                    "Open {name} first, then say \"learn this app\" while it is in front."
                ))
            })?;
        self.guard.check(ticket)?;
        system.window(WindowAction::Show, &open.id);
        self.guard
            .wait(ticket, std::time::Duration::from_millis(300))?;
        system.front().filter(fits).ok_or_else(|| {
            Trouble::Refused(format!(
                "I could not bring {name} to the front. Click its window, then say \"learn this \
                 app\"."
            ))
        })
    }

    fn watch_job(&self, job: &str, app: &str) {
        let over = {
            let system = self.system.clone();
            let guard = self.guard.clone();
            let display = self.service.display().clone();
            let story = self.story.clone();
            let routines = self.routines.clone();
            move |seen: Seen| watched(&*system, &guard, &*display, &story, &routines, &seen)
        };
        // Said first, so that saying it cannot end the watching.
        self.tell(&format!(
            "I'm watching. Do \"{job}\" once in {app}, then say or type \"done\". I note \
             shortcuts and the names of what you click, never what you type."
        ));
        if let Err(why) =
            self.watching
                .start(Arc::clone(&self.system), self.guard.clone(), job, app, over)
        {
            self.tell(&why);
        }
    }

    /// Read the app's menus and offer them as its guide. Nothing is clicked.
    fn learn_app(&self, front: &Front) {
        if let Some(why) = self.guard.eyes.private(&*self.system, front) {
            return self.tell(&format!(
                "This window is private ({why}), so I learn nothing in it."
            ));
        }
        let display = self.service.display();
        let ticket = match self.guard.begin_talking() {
            Ok(ticket) => ticket,
            Err(why) => return display.problem(&why),
        };
        display.title(&format!("Learn {}", front.app));
        display.step(&format!("Reading the menus of {}", front.app));
        let stop = || self.guard.check(ticket).is_err();
        let commands = self.system.menus(front, &stop).unwrap_or_else(|| {
            if stop() {
                return Vec::new();
            }
            let things = self.system.things(front).unwrap_or_default();
            learn::from_things(&front.app, &things)
        });
        // Stop counts, also while the app was slow to answer.
        if self.guard.check(ticket).is_err() {
            return;
        }
        self.guard.leave(ticket);
        let (guide, count) = learn::guide_of(&commands);
        if count == 0 {
            return self.tell(&format!(
                "{} did not give me the names of its menus, so I have nothing to learn from it.",
                front.app
            ));
        }
        let name: String = front.app.chars().take(40).collect();
        self.skills.offer(skills::Learned {
            name: name.clone(),
            app: skills::plain_app(&front.app),
            guide,
            count,
        });
        self.story.open("skills");
        self.tell(&format!(
            "I read {count} commands in {name}, and ran none of them. Read them in Settings, \
             Skills, then click Keep."
        ));
    }
}
