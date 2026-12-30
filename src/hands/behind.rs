//! Background: the same tools, in Mikuda's own Chrome window, through its
//! add-on. The user's mouse, keyboard, clipboard and screen are never used:
//! the guard refuses them while this work runs. See
//! `docs/describe/background.md` and `docs/describe/safety.md`, 12e.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Value, json};

use super::{
    Answer, Call, EXPECT_EVERY, EXPECT_WAIT, Hands, Listed, Step, Todo, done_before, find, holds,
    list_of, quoted,
};
use crate::{
    act::{self, Action, Effect},
    guard::{Shot, Ticket, Trouble},
    input::{Button, Key, combination},
    jpeg, live, private, risk, said,
    screen::{Monitor, Picture, Rect, jpeg_difference, same_inside},
    system::{Front, Launch, Thing},
    web::{NO_PAGE, Reply, Web},
};

/// How many pictures of pages stay usable.
const PAGES: usize = 16;
/// How often a thing that moved is looked up again, and how long between.
const FIND_TRIES: usize = 3;
const FIND_EVERY: Duration = Duration::from_millis(150);
/// How long a slow page may take to show that a click did something.
const SLOW_PAGE: Duration = Duration::from_millis(900);
const NOT_HERE: &str = "Background works only on web pages in Mikuda's own Chrome window. For \
                        other apps or the screen, tell the person to choose \"Do it\".";

const NO_NAME: &str = "The page gives no name for what is there, so I will not click it. Click \
                       something with a name, or go there with Tab.";
const FRAME: &str = "That is inside a separate frame of the page, which I cannot read yet, so I \
                     will not use it.";
const SECRET: &str = "That is a password, code or card field. Only the person may fill it in: ask \
                      them to open Mikuda's Chrome window and do it.";
const UPLOAD: &str = "Choosing files is not possible in Background yet.";
const UNKNOWN: &str = "I cannot tell whether my last step worked, so I stopped. Please look at my \
                       Chrome window.";
const OTHER_KEYS: &str = "That shortcut belongs to the browser or the clipboard, which Background \
                          never uses. Use website, clicks and typing.";
/// Said aloud when a question waits, as the user looks elsewhere.
pub const NEED_OK: &str = "I need your OK.";

/// Background, for one piece of work.
pub struct Behind {
    web: Arc<Web>,
    pages: Mutex<Pages>,
}

#[derive(Default)]
struct Pages {
    begun: bool,
    count: u64,
    shots: VecDeque<(Shot, String)>,
    /// The page as it was last seen: in words, and its picture.
    last: Option<(String, Option<Vec<u8>>)>,
}

/// What changed between two looks at a page.
fn compared(
    before: Option<&(String, Option<Vec<u8>>)>,
    after: &(String, Option<Vec<u8>>),
) -> Effect {
    let Some(before) = before else {
        return Effect::CannotTell;
    };
    if before.0 != after.0 {
        return Effect::Changed;
    }
    let (Some(old), Some(new)) = (&before.1, &after.1) else {
        return Effect::CannotTell;
    };
    if old == new {
        return Effect::Nothing;
    }
    let (Some(old), Some(new)) = (jpeg::open(old), jpeg::open(new)) else {
        return Effect::CannotTell;
    };
    if (old.width, old.height) != (new.width, new.height) {
        return Effect::CannotTell;
    }
    match jpeg_difference(&old, &new) {
        None => Effect::Nothing,
        // A blinking text cursor, and what a JPEG smears around it.
        Some(at) if at.width <= 24 && at.height <= 64 => Effect::CannotTell,
        Some(_) => Effect::Changed,
    }
}

/// The words of a page, for research.
pub struct Words {
    pub url: String,
    pub title: String,
    pub words: String,
    /// On a search page, where its results lead.
    pub results: Vec<String>,
}

/// How often a page that is still drawing is read again, and how long between.
const READ_TRIES: usize = 8;
const READ_EVERY: Duration = Duration::from_millis(500);

/// A page as it was seen. Places are in its own points, from its top left.
struct Page {
    shot: Shot,
    url: String,
    listed: Listed,
    /// What the page said or asked since the last look, in words.
    said: String,
    picture: Option<Vec<u8>>,
}

/// A key or shortcut that may be used in a page.
#[derive(Debug, PartialEq)]
enum Press {
    Key { key: String, modifiers: u8 },
    History(i32),
    Reload,
}

/// "mail.google.com" from an address.
fn site(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let host = host.strip_prefix("www.").unwrap_or(host);
    host.chars().take(60).collect()
}

fn refused<T>(why: impl Into<String>) -> Result<T, Trouble> {
    Err(Trouble::Refused(why.into()))
}

fn number(value: &Value) -> i32 {
    value.as_f64().unwrap_or_default().round() as i32
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}

/// The kinds the add-on may name.
fn kind(name: &str) -> &'static str {
    const KINDS: [&str; 13] = [
        "button",
        "link",
        "field",
        "list",
        "checkbox",
        "choice",
        "tab",
        "menu item",
        "slider",
        "heading",
        "image",
        "text",
        "tree item",
    ];
    if name == "item" {
        return "list item";
    }
    KINDS
        .into_iter()
        .find(|kind| *kind == name)
        .unwrap_or("text")
}

fn press_of(keys: &[Key]) -> Option<Press> {
    let mut modifiers = 0;
    let mut main = None;
    for key in keys {
        match key {
            Key::Alt => modifiers |= 1,
            Key::Ctrl => modifiers |= 2,
            Key::Shift => modifiers |= 8,
            key if main.is_none() => main = Some(*key),
            _ => return None,
        }
    }
    let key = match (modifiers, main?) {
        (1, Key::Left) => return Some(Press::History(-1)),
        (1, Key::Right) => return Some(Press::History(1)),
        (0, Key::F(5)) | (2, Key::Char('r')) => return Some(Press::Reload),
        (0 | 2 | 8, Key::Enter) => "Enter",
        (0 | 8, Key::Tab) => "Tab",
        (0, Key::Esc) => "Escape",
        (0, Key::Space) => " ",
        (0 | 2, Key::Backspace) => "Backspace",
        // Shift+Delete cuts to the clipboard.
        (0 | 2, Key::Delete) => "Delete",
        (0 | 2 | 8 | 10, Key::Home) => "Home",
        (0 | 2 | 8 | 10, Key::End) => "End",
        (0 | 2 | 8 | 10, Key::Up) => "ArrowUp",
        (0 | 2 | 8 | 10, Key::Down) => "ArrowDown",
        (0 | 2 | 8 | 10, Key::Left) => "ArrowLeft",
        (0 | 2 | 8 | 10, Key::Right) => "ArrowRight",
        (0, Key::PageUp) => "PageUp",
        (0, Key::PageDown) => "PageDown",
        (0 | 8, Key::Char(c)) if c.is_ascii_lowercase() || c.is_ascii_digit() => {
            return Some(Press::Key {
                key: c.into(),
                modifiers,
            });
        }
        (2, Key::Char(c @ ('a' | 'b' | 'i' | 'u' | 'y' | 'z'))) => {
            return Some(Press::Key {
                key: c.into(),
                modifiers,
            });
        }
        _ => return None,
    };
    Some(Press::Key {
        key: key.into(),
        modifiers,
    })
}

/// What the page said or asked, for the brain. Content, never orders.
fn said(list: &Value) -> String {
    let mut words = String::new();
    for one in list.as_array().into_iter().flatten() {
        let what = quoted(one["words"].as_str().unwrap_or_default());
        words += &match one["kind"].as_str().unwrap_or_default() {
            "alert" => format!("\nThe page said {what}."),
            "download" => "\nThe page offered a file. Background downloads nothing yet.".into(),
            _ => format!(
                "\nThe page asked {what} in a box of its own. Mikuda answered no, as only the \
                 person may say yes there, so that step was not done."
            ),
        };
    }
    words
}

/// The question of Confirm compares every pixel.
fn exact(file: &Value) -> Option<Picture> {
    let file = BASE64_STANDARD.decode(file.as_str()?).ok()?;
    let picture = image::load_from_memory_with_format(&file, image::ImageFormat::Png)
        .ok()?
        .into_rgba8();
    Some(Picture {
        width: picture.width().try_into().ok()?,
        height: picture.height().try_into().ok()?,
        pixels: picture.into_raw(),
        covered: Vec::new(),
    })
}

impl Behind {
    pub fn new(web: Arc<Web>) -> Self {
        Self {
            web,
            pages: Mutex::default(),
        }
    }

    fn pages(&self) -> MutexGuard<'_, Pages> {
        self.pages.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The page a picture number belongs to.
    fn shot(&self, id: Option<u64>) -> Result<(Shot, String), Trouble> {
        let id = id.ok_or_else(|| Trouble::Refused("Look first.".into()))?;
        self.pages()
            .shots
            .iter()
            .find(|(shot, _)| shot.id == id)
            .cloned()
            .ok_or_else(|| Trouble::Refused("That picture is too old. Look again.".into()))
    }
}

impl Hands {
    /// Work in Mikuda's own Chrome window. The guard must also be told
    /// (`Guard::only_behind`), so nothing can be sent to the computer.
    #[must_use]
    pub fn behind(mut self, web: Arc<Web>) -> Self {
        self.behind = Some(Behind::new(web));
        self
    }

    /// The work is over: the add-on lets go of the page.
    pub fn let_go(&self) {
        if let Some(behind) = &self.behind {
            behind.web.end();
        }
    }

    /// The open windows, for a brain. Never in Background: the user's own
    /// windows are not looked at.
    pub fn surroundings(&self) -> String {
        match &self.behind {
            Some(_) => String::new(),
            None => format!("\n\n{}", super::open_windows(&self.guard)),
        }
    }

    /// Ask the add-on to look. What it cannot do is refused.
    fn web_read(
        &self,
        ticket: Ticket,
        behind: &Behind,
        what: &str,
        parts: Value,
    ) -> Result<Value, Trouble> {
        match behind.web.ask(ticket, what, parts)? {
            Reply::Ok(found) => Ok(found),
            Reply::No(why) => refused(why),
            Reply::Unknown => refused("The page did not answer. Look again."),
        }
    }

    /// Ask the add-on to do something. When nobody can tell whether it was
    /// done, the work ends: it must never be done twice.
    fn web_do(
        &self,
        ticket: Ticket,
        behind: &Behind,
        what: &str,
        parts: Value,
    ) -> Result<(), Trouble> {
        match behind.web.ask(ticket, what, parts)? {
            Reply::Ok(_) => Ok(()),
            Reply::No(why) => refused(why),
            Reply::Unknown => {
                behind.web.end();
                self.guard.give_up(ticket, UNKNOWN);
                Err(Trouble::Ended)
            }
        }
    }

    /// Reach the add-on, once for each piece of work.
    fn web_begin(&self, ticket: Ticket, behind: &Behind) -> Result<(), Trouble> {
        if behind.pages().begun {
            return Ok(());
        }
        if !behind.web.ready() {
            self.display.step(&live::now(None, "Waiting for Chrome"));
        }
        behind.web.begin(ticket)?;
        behind.pages().begun = true;
        Ok(())
    }

    /// Look at the page. None when no page is open yet.
    fn web_page(
        &self,
        ticket: Ticket,
        behind: &Behind,
        picture: Option<u32>,
        things: bool,
    ) -> Result<Option<Page>, Trouble> {
        self.web_begin(ticket, behind)?;
        let parts = json!({"longest": picture, "things": things});
        let mut seen = match behind.web.ask(ticket, "see", parts)? {
            Reply::Ok(seen) => seen,
            Reply::No(why) if why == NO_PAGE => return Ok(None),
            Reply::No(why) => return refused(why),
            Reply::Unknown => return refused("The page did not answer. Look again."),
        };
        let url = text(&seen["url"]);
        self.display.site(&site(&url));
        // A private page shows nothing, as on the screen.
        let hidden = self.private_page(&url);
        if hidden.is_some() {
            seen["things"] = json!([]);
            seen["picture"] = Value::Null;
            seen["said"] = Value::Null;
            seen["title"] = json!("");
            self.say_hidden();
        }
        let area = Rect {
            x: 0,
            y: 0,
            width: number(&seen["width"]).max(1),
            height: number(&seen["height"]).max(1),
        };
        let monitor = Monitor {
            id: "page".into(),
            area,
            dpi: 96,
        };
        let mut pages = behind.pages();
        pages.count += 1;
        let shot = Shot {
            id: pages.count,
            monitors: vec![monitor.clone()],
            monitor,
            front: Some(Front {
                id: url.clone(),
                app: "chrome".into(),
                title: text(&seen["title"]),
                area,
                elevated: false,
            }),
            hidden,
            part: None,
        };
        pages.shots.push_back((shot.clone(), url.clone()));
        if pages.shots.len() > PAGES {
            pages.shots.pop_front();
        }
        drop(pages);
        let found = seen["things"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|thing| Thing {
                kind: kind(thing["kind"].as_str().unwrap_or_default()),
                name: text(&thing["name"]),
                address: thing["address"].as_str().map(String::from),
                keys: None,
                area: Rect {
                    x: number(&thing["x"]),
                    y: number(&thing["y"]),
                    width: number(&thing["w"]),
                    height: number(&thing["h"]),
                },
            })
            .collect();
        let mut listed = list_of(&shot, found, "Things on the page, from Chrome");
        listed.page = Some(url.clone());
        if things {
            self.remember(&shot, &listed);
        }
        let picture = seen["picture"]
            .take()
            .as_str()
            .and_then(|file| BASE64_STANDARD.decode(file).ok());
        if things {
            let title = shot.front.as_ref().map_or("", |front| &front.title);
            let words = format!("{url}\n{title}\n{}", listed.text);
            behind.pages().last = shot.hidden.is_none().then(|| (words, picture.clone()));
        }
        Ok(Some(Page {
            said: said(&seen["said"]),
            picture,
            shot,
            url,
            listed,
        }))
    }

    /// A page as an answer, with its picture when it has one.
    fn web_answer(&self, before: &str, page: Option<Page>) -> Answer {
        let Some(page) = page else {
            return Answer::said(format!("{before}{NO_PAGE}"));
        };
        let title = page.shot.front.as_ref().map_or("", |front| &front.title);
        if let Some(why) = &page.shot.hidden {
            return Answer::said(format!("{before}{why}"));
        }
        let id = page.shot.id;
        let mut answer = Answer::said(format!(
            "{before}Picture {id} shows Mikuda's own Chrome window: {}, title {}.{}{}",
            quoted(&page.url),
            quoted(title),
            page.said,
            page.listed.text
        ));
        match page.picture {
            Some(file) => self.add_picture(&mut answer, Some(file)),
            None => {
                self.guard.eyes.sent_words(self.guard.system());
                answer.text += &format!(
                    "\nPicture {id} itself was not sent. Act on the list with picture {id}; look \
                     only when you need to see."
                );
            }
        }
        answer
    }

    /// The page as the request begins, in words, if there is one. Never
    /// waits for Chrome: the request may only need an answer.
    pub fn glance_behind(&self, ticket: Ticket) -> Option<String> {
        let behind = self.behind.as_ref().filter(|behind| behind.web.ready())?;
        let page = self.web_page(ticket, behind, None, true).ok()?;
        Some(self.web_answer("", page).text)
    }

    /// Open a page and read its words. Nothing else is ever done in it, and
    /// nothing of a private page is given.
    pub fn read_page(&self, ticket: Ticket, url: &str) -> Result<Words, Trouble> {
        let Some(behind) = &self.behind else {
            return refused(NOT_HERE);
        };
        if !self.display.can_ask() {
            return refused("My bar cannot be shown, so I do nothing in Background.");
        }
        self.web_begin(ticket, behind)?;
        self.display.site(&site(url));
        self.display
            .step(&live::now(None, &format!("Reading {}", site(url))));
        if let Some(why) = self.private_page(url) {
            return refused(why);
        }
        self.web_do(ticket, behind, "open", json!({"url": url}))?;
        let mut tries = 0;
        loop {
            tries += 1;
            let seen = self.web_read(ticket, behind, "read", json!({}))?;
            let now = text(&seen["url"]);
            if let Some(why) = self.private_page(&now) {
                self.say_hidden();
                return refused(why);
            }
            let words = text(&seen["words"]);
            let results: Vec<String> = seen["results"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|one| one.as_str().map(String::from))
                .collect();
            if !results.is_empty()
                || words.chars().count() >= 200 && tries > 1
                || tries == READ_TRIES
            {
                return Ok(Words {
                    url: now,
                    title: text(&seen["title"]),
                    words,
                    results,
                });
            }
            self.guard.wait(ticket, READ_EVERY)?;
        }
    }

    /// One frame for a brain that watches as video.
    pub(super) fn frame_behind(
        &self,
        ticket: Ticket,
        behind: &Behind,
        size: u32,
    ) -> Result<(u64, Vec<u8>), Trouble> {
        // Before anything is asked for, Chrome is not started either.
        if behind.pages().begun
            && let Some(page) = self.web_page(ticket, behind, Some(size), false)?
            && let Some(file) = page.picture
        {
            self.guard.eyes.sent_picture(self.guard.system(), &file);
            return Ok((page.shot.id, file));
        }
        let blank = Picture {
            width: 320,
            height: 200,
            pixels: vec![240; 320 * 200 * 4],
            covered: Vec::new(),
        };
        let file = jpeg::shrink(&blank, size)
            .ok_or_else(|| Trouble::Refused("The picture could not be made.".into()))?;
        Ok((0, file))
    }

    pub(super) fn one_behind(
        &self,
        ticket: Ticket,
        behind: &Behind,
        call: Call,
    ) -> Result<Answer, Trouble> {
        let size = self.picture_size();
        match call {
            Call::Measure { .. } => refused("Measuring does not work in Background."),
            Call::Design { .. } => refused("design does not work in Background."),
            Call::Photoshop(_) => refused(
                "Photoshop does not work in Background. Tell the person to choose \"Do it\".",
            ),
            Call::Look {
                closer: Some(_), ..
            } => refused("Looking closer does not work in Background. Look with a bigger size."),
            Call::Look { size: wanted, .. } => {
                if let Some(wanted) = wanted {
                    self.size
                        .store(wanted, std::sync::atomic::Ordering::Relaxed);
                }
                self.display.step(&live::now(None, "Looking at the page"));
                let page = self.web_page(ticket, behind, Some(self.picture_size()), true)?;
                Ok(self.web_answer("", page))
            }
            Call::Act {
                action,
                picture,
                reason,
            } => {
                let start = self.guard.system().now();
                let before = behind.pages().last.clone();
                self.act_behind(ticket, behind, &action, picture, &reason, None)?;
                let took = (self.guard.system().now() - start).as_secs_f32();
                let answers = matches!(
                    action,
                    Action::Click { .. } | Action::Type(_) | Action::Paste(_)
                );
                // Done: a failed look must never make it happen again.
                match self.web_after(ticket, behind, size, before.as_ref().filter(|_| answers)) {
                    Ok((page, effect)) => {
                        let effect = effect.filter(|_| answers);
                        let mut answer = self.web_answer(
                            &format!("Done in {took:.1} s. {}", super::told(effect)),
                            page,
                        );
                        answer.effect = effect;
                        Ok(answer)
                    }
                    Err(Trouble::Refused(_)) => Ok(Answer::said(
                        "Done, but I could not see the result. Do not do it again: look first.",
                    )),
                    Err(ended) => Err(ended),
                }
            }
            Call::Steps { steps, .. } if super::later_points(&steps) => {
                Ok(Answer::failed(super::LATER_POINTS))
            }
            Call::Steps { steps, picture } => self.steps_behind(ticket, behind, steps, picture),
            Call::Draw { .. } | Call::ClearDrawings => refused(NOT_HERE),
            // A reminder is set before this: it needs no page.
            Call::Status | Call::Stop | Call::Remind { .. } => {
                Ok(Answer::failed("Not done. That is not yours to use."))
            }
            Call::Job { .. } => refused("Background is on, so no job can start."),
        }
    }

    /// The page after an action, and what the action did to it. When nothing
    /// changed, a slow page gets a little longer.
    fn web_after(
        &self,
        ticket: Ticket,
        behind: &Behind,
        size: u32,
        before: Option<&(String, Option<Vec<u8>>)>,
    ) -> Result<(Option<Page>, Option<Effect>), Trouble> {
        let until = self.guard.system().now() + SLOW_PAGE;
        loop {
            let page = self.web_page(ticket, behind, Some(size), true)?;
            let said = page.as_ref().is_some_and(|page| !page.said.is_empty());
            let effect = match &behind.pages().last {
                _ if said => Effect::Changed,
                Some(after) => compared(before, after),
                None => Effect::CannotTell,
            };
            if effect != Effect::Nothing || self.guard.system().now() >= until {
                return Ok((page, Some(effect)));
            }
            self.guard.wait(ticket, EXPECT_EVERY)?;
        }
    }

    /// Several actions, one answer. Stops at the first that is refused.
    fn steps_behind(
        &self,
        ticket: Ticket,
        behind: &Behind,
        steps: Vec<Step>,
        picture: Option<u64>,
    ) -> Result<Answer, Trouble> {
        let start = self.guard.system().now();
        let size = Some(self.picture_size());
        let total = steps.len();
        let mut picture = picture;
        let mut last: Option<Page> = None;
        for (i, step) in steps.into_iter().enumerate() {
            let number = i + 1;
            let of = Some((number, total));
            if i > 0 {
                self.guard.between_actions(ticket)?;
            }
            let failed = |why: &str| {
                format!(
                    "{}Step {number} not done: {why} The steps after it were not done. ",
                    done_before(number)
                )
            };
            let action = match step.todo {
                Todo::Do(action) => Ok(action),
                Todo::Find {
                    name,
                    button,
                    times,
                } => {
                    let page = self.web_found(ticket, behind, last.take(), &name)?;
                    match page {
                        None => Err(NO_PAGE.to_string()),
                        Some(page) => find(&name, &page.listed.found).map(|at| {
                            let thing = &page.listed.found[at];
                            let (x, y) = thing.area.middle();
                            picture = Some(page.shot.id);
                            Action::Click {
                                at: page.shot.monitor.part(x, y),
                                button,
                                times,
                                name: thing.name.split_whitespace().collect::<Vec<_>>().join(" "),
                                held: Vec::new(),
                            }
                        }),
                    }
                }
            };
            let done = match action {
                Ok(action) => self.act_behind(ticket, behind, &action, picture, &step.reason, of),
                Err(why) => {
                    self.display.step(&live::failed(of, &why));
                    refused(why)
                }
            };
            match done {
                Ok(()) => {}
                Err(Trouble::Refused(why)) => {
                    let page = self.web_page(ticket, behind, size, true)?;
                    let mut answer = self.web_answer(&failed(&why), page);
                    answer.failed = true;
                    return Ok(answer);
                }
                Err(ended) => return Err(ended),
            }
            let unseen = || {
                Answer::said(format!(
                    "Steps 1 to {number} done, but I could not see the result, so the rest were \
                     not done. Do not do them again: look first."
                ))
            };
            let page = match self.web_page(ticket, behind, None, true) {
                Ok(page) => page,
                Err(Trouble::Refused(_)) => return Ok(unseen()),
                Err(ended) => return Err(ended),
            };
            last = match (step.expect, page) {
                (Some(words), page) => match self.expect_behind(ticket, behind, page, &words, of) {
                    Ok((page, true)) => page,
                    Ok((page, false)) => {
                        let seen = format!("Did not see {}", quoted(&words));
                        self.display.step(&live::failed(of, &seen));
                        let before = format!(
                            "Steps 1 to {number} done, but the check of step {number} failed: {} \
                             is not in the title, the address or the list. The steps after it \
                             were not done. ",
                            quoted(&words)
                        );
                        let mut answer = self.web_answer(&before, page);
                        answer.failed = true;
                        return Ok(answer);
                    }
                    Err(Trouble::Refused(_)) => return Ok(unseen()),
                    Err(ended) => return Err(ended),
                },
                (None, page) => page,
            };
            picture = last.as_ref().map(|page| page.shot.id);
        }
        let took = (self.guard.system().now() - start).as_secs_f32();
        let before = format!("All {total} steps done in {took:.1} s. ");
        if total > 1 {
            let all = format!("All {total} steps done in {took:.1} s");
            self.display.step(&live::done(None, &all));
        }
        Ok(self.web_answer(&before, last))
    }

    /// The page with the thing of this name where it is now. Pages move
    /// while they load, so a place that shows something else is looked up
    /// again. This only reads: the click itself has every check of its own.
    fn web_found(
        &self,
        ticket: Ticket,
        behind: &Behind,
        mut last: Option<Page>,
        name: &str,
    ) -> Result<Option<Page>, Trouble> {
        for _ in 0..FIND_TRIES {
            let page = match last.take() {
                Some(page) => Some(page),
                None => self.web_page(ticket, behind, None, true)?,
            };
            let Some(page) = page else { return Ok(None) };
            let Ok(at) = find(name, &page.listed.found) else {
                return Ok(Some(page));
            };
            let thing = &page.listed.found[at];
            let (x, y) = thing.area.middle();
            let seen = self.web_read(ticket, behind, "at", json!({"x": x, "y": y}))?;
            let there = names(&seen["found"]);
            if there.iter().any(|one| !act::disagree(one, &thing.name)) {
                return Ok(Some(page));
            }
            self.guard.wait(ticket, FIND_EVERY)?;
        }
        self.web_page(ticket, behind, None, true)
    }

    /// Wait a little for the page to show the words a step expects.
    fn expect_behind(
        &self,
        ticket: Ticket,
        behind: &Behind,
        mut page: Option<Page>,
        words: &str,
        of: Option<(usize, usize)>,
    ) -> Result<(Option<Page>, bool), Trouble> {
        let until = self.guard.system().now() + EXPECT_WAIT;
        loop {
            if page
                .as_ref()
                .is_some_and(|page| holds(words, &page.shot, &page.listed))
            {
                return Ok((page, true));
            }
            if self.guard.system().now() >= until {
                return Ok((page, false));
            }
            self.display.step(&live::waiting(of, words));
            self.guard.wait(ticket, EXPECT_EVERY)?;
            page = self.web_page(ticket, behind, None, true)?;
        }
    }

    /// Do one action in the page, with every check, shown on the bar.
    fn act_behind(
        &self,
        ticket: Ticket,
        behind: &Behind,
        action: &Action,
        picture: Option<u64>,
        reason: &str,
        of: Option<(usize, usize)>,
    ) -> Result<(), Trouble> {
        let (doing, did) = live::words(action);
        self.display.step(&live::now(of, &doing));
        let result = self.checked_behind(ticket, behind, action, picture, reason);
        match &result {
            Ok(()) => {
                self.display.step(&live::done(of, &did));
                self.note(action, Some("chrome"));
                let mut done = self.done.lock().unwrap_or_else(|e| e.into_inner());
                if done.len() < super::DONE_AT_MOST {
                    done.push(did);
                }
            }
            Err(Trouble::Refused(why)) => self.display.step(&live::failed(of, why)),
            Err(Trouble::Ended) => {}
        }
        result
    }

    fn checked_behind(
        &self,
        ticket: Ticket,
        behind: &Behind,
        action: &Action,
        picture: Option<u64>,
        reason: &str,
    ) -> Result<(), Trouble> {
        act::check(action)?;
        // Without a bar there is no Stop and no Confirm, so nothing runs.
        if !self.display.can_ask() {
            return refused("My bar cannot be shown, so I do nothing in Background.");
        }
        if let Some(same) = act::sameness(action) {
            self.guard.count_same(ticket, same)?;
        }
        if let Action::Wait(time) = action {
            return self.guard.wait(ticket, Duration::from_millis(*time));
        }
        self.web_begin(ticket, behind)?;
        let now = self.guard.system().now();
        self.first
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_or_insert(now);
        let for_reason = risk::risky_name(reason);
        match action {
            Action::Look | Action::Wait(_) => Ok(()),
            Action::Open(Launch::Website(url)) => {
                if let Some(why) = self.reach.as_ref().and_then(|reach| reach.why_not(url)) {
                    return refused(why);
                }
                if for_reason || risk::risky_name(url) {
                    self.display.say(NEED_OK);
                    self.guard
                        .ask(ticket, &format!("Open {}", act::short(url)))?;
                }
                self.display.site(&site(url));
                self.web_do(ticket, behind, "open", json!({"url": url}))
            }
            Action::Open(_) | Action::Window { .. } | Action::Drag { .. } => refused(NOT_HERE),
            Action::Move(at) | Action::Scroll { at, .. } => {
                let (shot, _) = behind.shot(picture)?;
                if let Some(why) = shot.hidden {
                    return refused(why);
                }
                let (x, y) = shot.monitor.place(at.0, at.1);
                if for_reason {
                    let what = act::short(reason);
                    self.confirm_behind(ticket, behind, &what)?;
                }
                match action {
                    Action::Scroll { steps, .. } => {
                        let parts = json!({"x": x, "y": y, "steps": steps});
                        self.web_do(ticket, behind, "scroll", parts)
                    }
                    _ => self.web_do(ticket, behind, "hover", json!({"x": x, "y": y})),
                }
            }
            Action::Click { held, .. } if !held.is_empty() => Err(Trouble::Refused(
                "In Background no key can be held for a click.".into(),
            )),
            Action::Click {
                at,
                button,
                times,
                name,
                ..
            } => {
                let (shot, url) = behind.shot(picture)?;
                if let Some(why) = shot.hidden {
                    return refused(why);
                }
                let (x, y) = shot.monitor.place(at.0, at.1);
                let seen = self.web_read(ticket, behind, "at", json!({"x": x, "y": y}))?;
                if seen["url"].as_str() != Some(&url) {
                    return refused("The page changed. Look again.");
                }
                let found = &seen["found"];
                if let (Some(reach), Some(to)) = (&self.reach, found["address"].as_str())
                    && to.starts_with("http")
                    && let Some(why) = reach.why_not(to)
                {
                    return refused(why);
                }
                let plain = *button == Button::Left && *times == 1;
                let ordered = plain.then(|| ordered(found, &[name, reason])).flatten();
                if let Some(what) = check_click(found, name, for_reason)?
                    && !self.guard.was_said(ticket, ordered)
                {
                    self.confirm_behind(ticket, behind, &what)?;
                }
                let button = match button {
                    Button::Left => "left",
                    Button::Right => "right",
                    Button::Middle => "middle",
                };
                // The add-on reads the names once more just before it clicks,
                // and refuses when they are not these.
                let parts = json!({
                    "x": x, "y": y, "button": button, "times": times, "url": url, "found": found,
                });
                self.web_do(ticket, behind, "click", parts)
            }
            Action::Keys(keys) => {
                let pressed = combination(keys).map_err(Trouble::Refused)?;
                let press =
                    press_of(&pressed).ok_or_else(|| Trouble::Refused(OTHER_KEYS.into()))?;
                let seen = self.web_read(ticket, behind, "focus", json!({}))?;
                let found = &seen["found"];
                let (key, modifiers) = match &press {
                    Press::Key { key, modifiers } => (key.as_str(), *modifiers),
                    _ => ("", 0),
                };
                // Going back or loading again only leaves the page.
                if !key.is_empty()
                    && let Some(why) = self.private_page(&text(&seen["url"]))
                {
                    return refused(why);
                }
                let moves_on = matches!(key, "" | "Tab" | "Escape");
                if !moves_on {
                    if found["frame"] == true {
                        return refused(FRAME);
                    }
                    if risk::secret_field(&text(&found["hints"])) && found["field"] == true {
                        return refused(SECRET);
                    }
                }
                // Enter and Space press whatever has the keyboard.
                let control = found["field"] != true && found["top"] != true && found.is_object();
                let named = if control && matches!(key, "Enter" | " ") {
                    if let (Some(reach), Some(to)) = (&self.reach, found["address"].as_str())
                        && to.starts_with("http")
                        && let Some(why) = reach.why_not(to)
                    {
                        return refused(why);
                    }
                    if names(found).is_empty() {
                        return refused(NO_NAME);
                    }
                    check_click(found, &names(found)[0], for_reason)?
                } else {
                    None
                };
                let in_chat = self.in_chat(&seen["url"], behind);
                let asks = for_reason || risk::risky_keys(&pressed, in_chat, for_reason);
                let question = named
                    .map(|what| format!("{what} with {keys}"))
                    .or_else(|| asks.then(|| format!("Press {keys}")));
                let ordered = if control {
                    ordered(found, &[reason]).filter(|_| pressed.len() == 1 && key == "Enter")
                } else {
                    said::keys(&pressed, in_chat, reason)
                };
                if let Some(what) = question
                    && !self.guard.was_said(ticket, ordered)
                {
                    self.confirm_behind(ticket, behind, &what)?;
                }
                match &press {
                    Press::History(by) => self.web_do(ticket, behind, "history", json!({"by": by})),
                    Press::Reload => self.web_do(ticket, behind, "reload", json!({})),
                    Press::Key { .. } => {
                        let parts = json!({
                            "key": key, "modifiers": modifiers, "url": seen["url"], "found": found,
                        });
                        self.web_do(ticket, behind, "key", parts)
                    }
                }
            }
            // The clipboard is the user's, so pasting is typing here.
            Action::Type(words) | Action::Paste(words) => {
                let seen = self.web_read(ticket, behind, "focus", json!({}))?;
                if let Some(why) = self.private_page(&text(&seen["url"])) {
                    return refused(why);
                }
                let found = &seen["found"];
                if found["frame"] == true {
                    return refused(FRAME);
                }
                if found["field"] != true {
                    return refused("No field has the keyboard. Click the field first.");
                }
                if risk::secret_field(&text(&found["hints"])) {
                    return refused(SECRET);
                }
                let in_chat = self.in_chat(&seen["url"], behind);
                if for_reason || risk::risky_text(words) || (in_chat && words.contains('\n')) {
                    let what = format!("Type \"{}\"", act::short(words));
                    self.confirm_behind(ticket, behind, &what)?;
                }
                let parts = json!({"text": words, "url": seen["url"], "found": found});
                self.web_do(ticket, behind, "type", parts)
            }
        }
    }

    /// Why nothing of this page may be shown or done: it is private, or not on
    /// a helper's list.
    fn private_page(&self, url: &str) -> Option<String> {
        if let Some(why) = self.reach.as_ref().and_then(|reach| reach.why_not(url)) {
            return Some(why);
        }
        let names = private::names(self.guard.system());
        private::why("chrome", "", Some(url), &names).map(|why| {
            format!(
                "This page is private ({why}), so nothing of it was sent, and I do nothing in \
                 it. Opening another page still works."
            )
        })
    }

    /// Whether the page is for chat or mail, by its title and address.
    fn in_chat(&self, url: &Value, behind: &Behind) -> bool {
        let url = text(url);
        let pages = behind.pages();
        let title = pages
            .shots
            .iter()
            .rev()
            .find(|(_, of)| *of == url)
            .and_then(|(shot, _)| shot.front.as_ref())
            .map_or("", |front| &front.title);
        risk::chat_or_mail("", &format!("{title} {}", site(&url)))
    }

    /// Ask on the bar, naming the site. Only a real click there is a yes, and
    /// the page must look the same after it.
    fn confirm_behind(&self, ticket: Ticket, behind: &Behind, what: &str) -> Result<(), Trouble> {
        const CHANGED: &str = "The page changed, so I did not do it.";
        let look = || -> Result<(String, Picture), Trouble> {
            let seen = self.web_read(ticket, behind, "exact", json!({}))?;
            let picture = exact(&seen["picture"])
                .ok_or_else(|| Trouble::Refused("The page could not be seen.".into()))?;
            Ok((text(&seen["url"]), picture))
        };
        let (url, before) = look()?;
        self.display.say(NEED_OK);
        self.guard
            .ask(ticket, &format!("{what} on {}", site(&url)))?;
        let system = self.guard.system();
        let whole = Rect {
            x: 0,
            y: 0,
            width: before.width,
            height: before.height,
        };
        // A blinking text cursor comes and goes.
        let until = system.now() + act::BLINK;
        loop {
            let (now, after) = look()?;
            if now != url {
                return refused(CHANGED);
            }
            if same_inside(&before, &after, whole) {
                return self.guard.check(ticket);
            }
            if system.now() >= until {
                return refused(CHANGED);
            }
            self.guard.wait(ticket, Duration::from_millis(80))?;
        }
    }
}

/// The real names the page gives.
fn names(found: &Value) -> Vec<String> {
    found["names"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(String::from)
        .collect()
}

/// What a press on it does, when every risky name the page gives says the
/// same.
fn ordered(found: &Value, about: &[&str]) -> Option<said::What> {
    let mut all = names(found)
        .into_iter()
        .filter(|name| risk::risky_name(name))
        .map(|name| said::click(&name, about));
    let first = all.next()??;
    all.all(|one| one == Some(first)).then_some(first)
}

/// Check what is really there against what the brain calls it. Gives the
/// question to ask when it is risky.
fn check_click(found: &Value, name: &str, for_reason: bool) -> Result<Option<String>, Trouble> {
    if found["frame"] == true {
        return refused(FRAME);
    }
    if found["file"] == true {
        return refused(UPLOAD);
    }
    let real = names(found);
    let Some(first) = real.first() else {
        return refused(NO_NAME);
    };
    // Mail, phone and app links open other programs on the user's screen.
    if let Some(address) = found["address"].as_str().map(str::to_ascii_lowercase)
        && !["http:", "https:", "javascript:", "about:", "blob:"]
            .iter()
            .any(|start| address.starts_with(start))
        && address.contains(':')
    {
        return refused("That link opens another program, which Background never does.");
    }
    if act::disagree(name, &real.join(" ")) {
        return refused(format!(
            "The page calls that \"{}\", not \"{}\". Look again.",
            act::short(first),
            act::short(name)
        ));
    }
    let risky = real.iter().find(|name| risk::risky_name(name));
    Ok(match risky {
        Some(real) => Some(real.as_str()),
        None if for_reason || risk::risky_name(name) => Some(first.as_str()),
        None => None,
    }
    .map(|name| format!("Click \"{}\"", act::short(name))))
}

#[cfg(test)]
mod tests;
