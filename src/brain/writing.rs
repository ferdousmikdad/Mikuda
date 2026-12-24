//! The worker's part of writing mode: it types what the user said into the
//! box that has the keyboard. See `writing` and `safety.md` 12w.

use super::Worker;
use crate::{
    act::{self, Action, Request},
    guard::{State, Ticket, Trouble},
    input::Key,
    setting_words, sight,
    system::{Front, TextBox},
    ui::wording,
    window::story::Who,
    writing::{self, Ask, Part, Writing},
};
use std::time::Duration;

const NO_BOX: &str = "Click in the box you want to write in first, then say it again.";
const SECRET: &str = "That box is for a password, a code or a card, so I do not write there.";
const NO_VOICE: &str = "Voice is not ready, so writing mode cannot start.";
const NOT_SENT: &str = "I never send. Look at it, then press Send yourself.";
const TOOK_OVER: &str = "You took over, so I left that sentence. Say it again to go on.";
/// A browser needs a moment before it says which box has the keyboard.
const BOX_TRIES: u32 = 5;
const BOX_WAIT: Duration = Duration::from_millis(200);

fn refused<T>(why: impl Into<String>) -> Result<T, Trouble> {
    Err(Trouble::Refused(why.into()))
}

/// An app's name as people say it.
fn name(app: &str) -> &str {
    app.strip_suffix(".app").unwrap_or(app)
}

impl Worker {
    /// "Writing mode", "write this message", "stop writing".
    pub(super) fn writing_asked(&self, request: &str) -> bool {
        let Some(ask) = writing::asked(request) else {
            return false;
        };
        let controls = self.controls.get();
        match ask {
            Ask::Stop => {
                let said = match controls.and_then(|controls| controls.writing.close()) {
                    Some(1) => "I stopped writing. One sentence is there.".to_string(),
                    Some(count) => format!("I stopped writing. {count} sentences are there."),
                    None => "Writing mode is not on.".into(),
                };
                self.instantly_with(false, request, |_| Ok(said), None);
            }
            Ask::Once(text) => {
                self.instantly_with(
                    true,
                    request,
                    |ticket| {
                        self.guard.hands_off(ticket)?;
                        act::leave_own(&self.guard, ticket)?;
                        self.text_box(ticket)?;
                        self.type_text(ticket, text)?;
                        Ok("I wrote it. Look at it before you send it.".into())
                    },
                    None,
                );
            }
            Ask::Start => {
                let mut place = String::new();
                let begun = self.instantly_with(
                    true,
                    request,
                    |ticket| {
                        let Some(controls) = &controls else {
                            return refused(NO_VOICE);
                        };
                        self.guard.hands_off(ticket)?;
                        act::leave_own(&self.guard, ticket)?;
                        let (front, _) = self.text_box(ticket)?;
                        self.guard.check(ticket)?;
                        controls
                            .writing
                            .open(&front.id, &front.app, self.system.now());
                        place = name(&front.app).to_owned();
                        let wake = controls.wake.load(std::sync::atomic::Ordering::Relaxed);
                        Ok(if wake {
                            format!("Writing in {place}.")
                        } else {
                            format!("Writing in {place}. Hold the talk key while you speak.")
                        })
                    },
                    None,
                );
                if begun {
                    self.show_writing(&place);
                }
            }
        }
        true
    }

    /// Stays on the bar until the mode ends.
    fn show_writing(&self, place: &str) {
        self.service.display().note(&format!(
            "Writing in {place}. Say \"stop writing\" at the end"
        ));
    }

    /// A request by name while writing mode is on. A setting leaves it on;
    /// other work ends it, for the screen will change.
    pub(super) fn writing_gives_way(&self, request: &str) {
        let Some(controls) = self.controls.get() else {
            return;
        };
        if controls.writing.on()
            && writing::asked(request).is_none()
            && setting_words::read(request).is_none()
        {
            controls.writing.close();
            self.story.add(
                Who::Note,
                "Writing mode ended: you asked for other work.",
                None,
            );
        }
    }

    /// Type what waits. Nothing of it goes to the chat, the history, the
    /// task times or a brain.
    pub(super) fn write_heard(&self) {
        let Some(controls) = self.controls.get() else {
            return;
        };
        let writing = &controls.writing;
        while let (Some((window, app)), Some(said)) = (writing.place(), writing.next()) {
            for part in writing::parts(&said) {
                if part == Part::Stop {
                    self.writing_asked("stop writing");
                    return;
                }
                if !self.write_part(writing, &window, name(&app), part) {
                    break;
                }
            }
        }
    }

    /// False when the rest of what was said is not to be typed.
    fn write_part(&self, writing: &Writing, window: &str, app: &str, part: Part) -> bool {
        let display = self.service.display();
        let end = |why: &str| {
            writing.close();
            display.problem(why);
            false
        };
        // The user may have chosen another way of working meanwhile.
        if self.showing.way(&self.answer_only) != "do" {
            return end("Writing needs \"Do it\", so I stopped writing.");
        }
        let ticket = match self.guard.begin_talking() {
            Ok(ticket) => ticket,
            Err(why) => return end(&why),
        };
        let done = self.write_one(writing, ticket, window, app, part);
        match done {
            Ok(()) => {
                self.guard.finish(ticket);
                self.show_writing(app);
                true
            }
            Err(Trouble::Refused(why)) => {
                // Part of it may be there.
                writing.forget_pieces();
                self.guard.give_up(ticket, &why);
                if why == SECRET {
                    writing.close();
                }
                false
            }
            Err(Trouble::Ended) => {
                writing.drop_heard();
                // Half a sentence may be there: it is the user's now.
                writing.forget_pieces();
                if self.guard.state() == State::Stopped {
                    return end(wording::WRITING_OVER);
                }
                display.note(TOOK_OVER);
                false
            }
        }
    }

    fn write_one(
        &self,
        writing: &Writing,
        ticket: Ticket,
        window: &str,
        app: &str,
        part: Part,
    ) -> Result<(), Trouble> {
        self.guard.hands_off(ticket)?;
        let front = self.system.front();
        if front.as_ref().map(|front| front.id.as_str()) != Some(window) {
            return refused(format!(
                "I write only in {app}, and another window is in front. Go back there, or say \
                 \"writing mode\" to write here."
            ));
        }
        let (_, field) = self.text_box(ticket)?;
        match part {
            Part::Text(words) => {
                let piece = writing.joined(&words);
                self.type_text(ticket, piece.clone())?;
                writing.typed(piece, self.system.now());
            }
            Part::Line => {
                // Shift+Enter: Enter alone would send a message.
                if field.terminal || !field.lines || app.eq_ignore_ascii_case("messages") {
                    return refused("I do not make a new line here: it could send what is there.");
                }
                act::press_own(&self.guard, ticket, &[Key::Shift, Key::Enter], 1)?;
                writing.typed("\n".into(), self.system.now());
            }
            Part::TakeOut => {
                let Some((piece, at)) = writing.last_piece() else {
                    return refused("There is nothing of mine to take out.");
                };
                let count = writing::letters(&piece).filter(|_| !self.guard.pressed_since(at));
                let Some(count) = count else {
                    return refused(
                        "You typed or clicked since, so I cannot tell what is mine. Take it out \
                         yourself.",
                    );
                };
                act::press_own(&self.guard, ticket, &[Key::Backspace], count)?;
                writing.taken_out(self.system.now());
            }
            Part::Send => return refused(NOT_SENT),
            Part::Stop => {}
        }
        Ok(())
    }

    /// The box the letters will go to. Anything else is refused: letters
    /// outside a box are shortcuts in many apps.
    fn text_box(&self, ticket: Ticket) -> Result<(Front, TextBox), Trouble> {
        for turn in 0..BOX_TRIES {
            if turn > 0 {
                self.guard.wait(ticket, BOX_WAIT)?;
            }
            let Some(front) = self.system.front() else {
                continue;
            };
            if let Some(why) = self.guard.eyes.private_by_title(&*self.system, &front) {
                return refused(sight::private_in_front(why));
            }
            match self.system.text_box(&front) {
                Some(field) if field.secret => return refused(SECRET),
                Some(field) => return Ok((front, field)),
                None => {}
            }
        }
        refused(NO_BOX)
    }

    fn type_text(&self, ticket: Ticket, text: String) -> Result<(), Trouble> {
        let shot = act::look(&self.guard, ticket)?.shot;
        act::run_unseen(
            &self.guard,
            ticket,
            &Request {
                action: Action::Type(text),
                shot: shot.id,
                reason: String::new(),
            },
        )
    }
}

#[cfg(test)]
mod tests;
