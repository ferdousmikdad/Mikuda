//! The worker's part of teaching: "how do I …" (a lesson that points at each
//! thing while its sentence is spoken), "let me try", "now do it" after
//! something was shown, and "show me the names". See `safety.md` 12a.

use std::time::Duration;

use serde_json::{Value, json};

use super::{Choice, Kept, NO_AI, PICTURE, Pointing, Unfinished, Worker, quoted, times};
use crate::{
    act::{self, Action, Point},
    guard::{Hand, Trouble},
    hands::{self, Call, Hands},
    input::Button,
    instant::{bangla, words},
    routines::Routine,
    settings,
    tags::{self, Tag},
    window::story::Who,
};

/// The user clicked "Now do it" on the bar or in the window. Nobody can say
/// or type this.
pub const DO_MARK: &str = "\u{1}now do it";
/// What was shown can be done for this long.
const SHOWN_FOR: Duration = Duration::from_secs(5 * 60);
/// How long the name tags may stay, and be used after.
const TAGS_FOR: Duration = Duration::from_secs(60);
const TAGS_USED_FOR: Duration = Duration::from_secs(120);
/// A thing may move this many pixels and still be the same.
const MOVED: i32 = 4;

/// Asked of the brain for a lesson.
pub(super) const TEACH_ASK: &str = "The person wants to learn this, so teach them: nothing you do \
    with the tools is really done. Mikuda points at each action on the screen while it says that \
    action's reason out loud. Look first. Then send the whole lesson as one act with steps, in \
    the order the person should do them, clicking things by name. The reason of each step is one \
    short spoken sentence that says what to do and why, in the language of the request, such as \
    \"Open the Effects menu, as all blurs are in it.\" What is not on the screen yet can still be \
    a step by its name. At most 12 steps. Then answer with one short sentence that says what they \
    learned. If this has nothing to do with the computer, or needs no steps, just explain it in \
    a few short sentences without the tools.";

/// What was shown and not done, kept in memory only.
pub(super) struct Shown {
    pub request: String,
    pub steps: Vec<Value>,
    /// The steps say all that is needed to do them.
    pub complete: bool,
    pub at: Duration,
}

/// The tags of "show me the names", for "press 2".
pub(super) struct Named {
    tags: Vec<Tag>,
    window: String,
    at: Duration,
}

fn any(request: &str, english: &[&str], bengali: &[&str]) -> bool {
    if bangla::is_bangla(request) {
        let said = bangla::plain(request);
        return bengali.iter().any(|one| bangla::plain(one) == said);
    }
    english.contains(&words::words(request).as_str())
}

/// "How do I blur this?" and the like.
pub fn asks_to_learn(request: &str) -> bool {
    if bangla::is_bangla(request) {
        let said = bangla::plain(request);
        return ["কিভাবে", "কীভাবে", "শেখাও", "শিখিয়ে দাও"]
            .iter()
            .any(|word| said.contains(bangla::plain(word).as_str()));
    }
    let said = words::words(request);
    let starts = [
        "teach me ",
        "how do i ",
        "how can i ",
        "how do you ",
        "how to ",
        "show me how ",
        "explain how to ",
        "explain me how ",
        "explain to me how ",
        "tell me how to ",
        "i want to learn how ",
        "i want to learn to ",
    ];
    // Said to Mikuda about itself or about people, not about an app.
    let others = ["how do you do", "how do you feel", "how do you know"];
    starts.iter().any(|start| said.starts_with(start)) && !others.contains(&said.as_str())
}

pub fn let_me_try(request: &str) -> bool {
    any(
        request,
        &[
            "let me try",
            "now let me try",
            "let me try it",
            "i want to try",
            "i will try",
            "my turn",
        ],
        &["আমাকে করতে দাও", "এবার আমি করি", "আমি করি", "আমি চেষ্টা করি"],
    )
}

pub fn do_it(request: &str) -> bool {
    any(
        request,
        &[
            "now do it",
            "do it",
            "do it now",
            "do it for me",
            "now you do it",
            "do that",
            "now do that",
        ],
        &["এবার করো", "করে দাও", "এখন করো", "এবার তুমি করো"],
    )
}

impl Worker {
    /// "Now do it", "let me try", "show me the names" and "press 2": what
    /// belongs to something Mikuda just showed. True when it was one of them.
    pub(super) fn after_showing(&self, kept: &mut Kept, request: &str) -> bool {
        let display = self.service.display();
        let now = self.system.now();
        let private = settings::private(&*self.system);
        let shown = kept
            .shown
            .take()
            .filter(|shown| now.saturating_sub(shown.at) < SHOWN_FOR && !private);
        let named = kept
            .named
            .take()
            .filter(|named| now.saturating_sub(named.at) < TAGS_USED_FOR);
        display.offer(false);
        let clicked = request == DO_MARK;
        if clicked || (do_it(request) && shown.is_some()) {
            self.story.add(Who::You, "Now do it", None);
            match shown {
                Some(shown) => self.now_do_it(kept, shown, clicked),
                None => display.problem("What I showed is too long ago. Ask me again."),
            }
            return true;
        }
        if let Some(shown) = shown.filter(|_| let_me_try(request)) {
            self.story.add(Who::You, request, None);
            self.let_try(kept, shown);
            return true;
        }
        if tags::asked(request) {
            self.story.add(Who::You, request, None);
            self.show_names(kept);
            return true;
        }
        if let Some(named) = named
            && let Some(name) = tags::pressed(request)
            && let Some(tag) = tags::meant(&named.tags, &name)
        {
            self.story.add(Who::You, request, None);
            self.press_named(request, &named, tag);
            return true;
        }
        false
    }

    /// Something was shown: offer to do it, or to let the user try.
    pub(super) fn offer_shown(&self, kept: &mut Kept, request: &str, hands: &Hands) {
        let (steps, complete) = hands.shown();
        if steps.is_empty() || settings::private(&*self.system) {
            return;
        }
        kept.shown = Some(Shown {
            request: request.into(),
            steps,
            complete,
            at: self.system.now(),
        });
        self.service.display().offer(true);
        self.story.add(
            Who::Shown,
            "I can do this now, or say \"let me try\" and I wait at each step.",
            None,
        );
    }

    fn set_pointing(&self, pointing: Option<Pointing>) {
        use std::sync::atomic::Ordering::Relaxed;
        self.showing
            .now
            .store(pointing == Some(Pointing::Show), Relaxed);
        self.showing
            .guiding
            .store(pointing == Some(Pointing::Guide), Relaxed);
        self.showing.behind.store(false, Relaxed);
    }

    /// Do what was just shown, this one time. The way of working stays as it
    /// was. A spoken or typed "do it" still needs a real click.
    fn now_do_it(&self, kept: &mut Kept, shown: Shown, clicked: bool) {
        let display = self.service.display();
        self.set_pointing(None);
        if !self.may_act() {
            return display.problem(super::ANSWER_ONLY);
        }
        if !clicked {
            let Ok(ticket) = self.guard.begin_talking() else {
                return;
            };
            let short: String = shown.request.chars().take(80).collect();
            let asked = act::confirm(&self.guard, ticket, &format!("Do it now: {short}"));
            if let Err(why) = asked {
                if let Trouble::Refused(why) = why {
                    self.guard.give_up(ticket, &why);
                }
                return;
            }
            self.guard.leave(ticket);
        }
        // The shown steps are a plan, not a permission: each is found again
        // on the screen as it is now, with every check and Confirm.
        if shown.complete {
            let routine = Routine::shown(&shown.request, shown.steps.clone());
            match self.replay(kept, &shown.request, &routine) {
                None => return,
                Some((cut, _)) => {
                    self.story.add(
                        Who::Note,
                        "It looks different now, so I think again about the rest.",
                        None,
                    );
                    kept.unfinished = Some(cut);
                }
            }
        } else {
            kept.unfinished = Some(Unfinished {
                request: shown.request.clone(),
                how: format!(
                    "you only showed it, and nothing of it was done. The person saw these steps \
                     and now wants exactly them done: {}",
                    quoted(&crate::learn::listed(&shown.steps))
                ),
                done: Vec::new(),
                at: self.system.now(),
                behind: false,
            });
        }
        kept.do_it = true;
        self.one_here(kept, &shown.request);
        kept.do_it = false;
    }

    /// The same lesson again, and now it waits until the user has done each
    /// step. No brain, and nothing is sent.
    fn let_try(&self, kept: &mut Kept, shown: Shown) {
        let display = self.service.display();
        self.set_pointing(Some(Pointing::Guide));
        let start = self.system.now();
        let Ok(ticket) = self.guard.begin_talking() else {
            return;
        };
        if self.points().is_none() || self.guard.only_point(ticket).is_err() {
            return self.guard.give_up(ticket, super::ANSWER_ONLY);
        }
        display.title(&shown.request);
        let hands = Hands::new(self.guard.clone(), display.clone(), Some(PICTURE))
            .pointing(Pointing::Guide)
            .teaching();
        let mut said = "You did it yourself. Well done!".to_string();
        for (i, step) in shown.steps.iter().enumerate() {
            let one = json!({"action": "steps", "steps": [step]});
            match hands.run(ticket, hands::read("act", &one)) {
                Ok(answer) if answer.failed => {
                    let what = crate::learn::in_words(step);
                    said = format!(
                        "I can't find step {} here: {what}. Ask me again from this window.",
                        i + 1
                    );
                    break;
                }
                Ok(_) => {}
                // Stopped, or the user went another way.
                Err(_) => return,
            }
        }
        display.say(&said);
        self.guard.finish(ticket);
        let took = self.system.now().saturating_sub(start);
        self.story.answered(None, &said, took, NO_AI.into());
        self.record(
            &times::Task::plain("lesson", &shown.request, took, "finished"),
            &said,
            hands.done(),
        );
        kept.shown = Some(Shown {
            at: self.system.now(),
            ..shown
        });
    }

    /// A tag on each thing that can be pressed. They go away when the user
    /// clicks, scrolls or goes elsewhere, and after a minute.
    fn show_names(&self, kept: &mut Kept) {
        let display = self.service.display();
        self.set_pointing(None);
        let start = self.system.now();
        let ticket = match self.guard.begin_talking() {
            Ok(ticket) => ticket,
            Err(why) => return display.problem(&why),
        };
        let hands = Hands::new(self.guard.clone(), display.clone(), Some(PICTURE));
        let glance = match hands.glance(ticket) {
            Ok(glance) => glance,
            Err(Trouble::Refused(why)) => return self.guard.give_up(ticket, &why),
            Err(Trouble::Ended) => return,
        };
        let front = glance
            .shot
            .front
            .clone()
            .filter(|_| !glance.found.is_empty());
        let things = front.as_ref().and_then(|front| self.system.things(front));
        let (Some(front), Some(things)) = (front, things) else {
            return self
                .guard
                .give_up(ticket, "This window gives me no names to show.");
        };
        let tags = tags::place(&things, front.area, glance.shot.monitor.dpi);
        if tags.is_empty() {
            return self
                .guard
                .give_up(ticket, "I found nothing to press in this window.");
        }
        if self.guard.only_point(ticket).is_err() {
            return;
        }
        display.title("Names");
        display.tags(&tags);
        let said = "Say \"press\" and a name or a number.";
        display.step(said);
        self.story.add(Who::Mikuda, said, None);
        kept.named = Some(Named {
            tags,
            window: front.id.clone(),
            at: start,
        });
        let still = |system: &dyn crate::system::System| {
            system
                .front()
                .is_some_and(|now| now.id == front.id && now.area == front.area)
        };
        loop {
            if self.guard.wait(ticket, Duration::from_millis(100)).is_err() {
                break;
            }
            let moved = self.guard.hands_since(ticket, start).map(|hands| {
                hands
                    .iter()
                    .any(|(_, hand)| matches!(hand, Hand::Scroll | Hand::Press { .. }))
            });
            let over = self.system.now().saturating_sub(start) >= TAGS_FOR;
            if over || moved.unwrap_or(true) || !still(&*self.system) {
                break;
            }
        }
        display.tags(&[]);
        self.guard.leave(ticket);
    }

    /// Press what a tag names, if it is still there. One with no name asks
    /// first, as nothing says what it does.
    fn press_named(&self, request: &str, named: &Named, tag: &Tag) {
        const CHANGED: &str = "The window has changed. Say \"show me the names\" again.";
        let display = self.service.display();
        self.set_pointing(None);
        if !self.may_act() {
            return display.problem(super::ANSWER_ONLY);
        }
        let start = self.system.now();
        let ticket = match self.guard.begin_talking() {
            Ok(ticket) => ticket,
            Err(why) => return display.problem(&why),
        };
        let mut hands = Hands::new(self.guard.clone(), display.clone(), Some(PICTURE));
        let find = |hands: &Hands| -> Result<(u64, Point), Trouble> {
            let glance = hands.glance(ticket)?;
            let changed = || Trouble::Refused(CHANGED.into());
            let front = glance.shot.front.as_ref().ok_or_else(changed)?;
            let there = front.id == named.window
                && self.system.things(front).is_some_and(|things| {
                    things.iter().any(|thing| {
                        thing.name == tag.thing.name
                            && thing.kind == tag.thing.kind
                            && (thing.area.x - tag.thing.area.x).abs() <= MOVED
                            && (thing.area.y - tag.thing.area.y).abs() <= MOVED
                    })
                });
            if !there {
                return Err(changed());
            }
            let (x, y) = tag.thing.area.middle();
            Ok((glance.shot.id, glance.shot.monitor.part(x, y)))
        };
        let name = tag
            .thing
            .name
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let shown = if name.is_empty() {
            format!("number {}", tag.label)
        } else {
            name
        };
        let mut press = || -> Result<hands::Answer, Trouble> {
            let mut found = find(&hands)?;
            if tag.thing.name.trim().is_empty() {
                let question = format!("Press {shown}, which has no name");
                act::confirm(&self.guard, ticket, &question)?;
                hands = Hands::new(self.guard.clone(), display.clone(), Some(PICTURE));
                found = find(&hands)?;
            }
            hands.run(
                ticket,
                Ok(Call::Act {
                    action: Action::Click {
                        at: found.1,
                        button: Button::Left,
                        times: 1,
                        name: shown.clone(),
                        held: Vec::new(),
                    },
                    picture: Some(found.0),
                    reason: String::new(),
                }),
            )
        };
        let (how, said) = match press() {
            Ok(answer) if !answer.failed => {
                let said = if answer.effect == Some(act::Effect::Nothing) {
                    format!("I pressed \"{shown}\", but nothing changed.")
                } else {
                    format!("Pressed \"{shown}\".")
                };
                display.say(&said);
                self.guard.finish(ticket);
                ("finished", said)
            }
            Ok(answer) => {
                let why = answer.text.lines().next().unwrap_or(CHANGED).to_string();
                self.guard.give_up(ticket, &why);
                ("error", why)
            }
            Err(Trouble::Refused(why)) => {
                self.guard.give_up(ticket, &why);
                ("error", why)
            }
            Err(Trouble::Ended) => return,
        };
        let took = self.system.now().saturating_sub(start);
        if how == "finished" {
            self.story.answered(None, &said, took, NO_AI.into());
        }
        self.record(
            &times::Task::plain("names", request, took, how),
            &said,
            Vec::new(),
        );
    }

    /// Whether this request is a lesson: it only points, whatever way of
    /// working is chosen, and never in Answer only or Background.
    pub(super) fn is_lesson(&self, kept: &Kept, request: &str) -> bool {
        !kept.do_it
            && !kept.repeat_once
            && self.brains
            && matches!(self.showing.way(&self.answer_only), "do" | "show" | "guide")
            && asks_to_learn(request)
            && Choice::saved(&*self.system).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_how_is_a_lesson_and_an_order_is_not() {
        for yes in [
            "How do I blur the background here?",
            "Mikuda, teach me to use layers",
            "how to export as PNG",
            "ছবিটা কীভাবে ঝাপসা করব?",
        ] {
            assert!(asks_to_learn(yes), "{yes}");
        }
        for no in [
            "blur the background",
            "how are you",
            "how do you do",
            "what is this",
        ] {
            assert!(!asks_to_learn(no), "{no}");
        }
        assert!(do_it("Now do it.") && do_it("এবার করো") && !do_it("do it again tomorrow"));
        assert!(let_me_try("Now let me try") && !let_me_try("let me try the other font"));
    }
}
