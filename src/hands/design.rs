//! A design made by hand in Figma, one part after the other: a shape is
//! dragged out, a text is typed, then the exact numbers and colours are typed
//! into the panel on the right. The brain sends short lines and nothing goes
//! back to it between two parts. Every click and key has the usual checks.

use std::{sync::atomic::Ordering, time::Duration};

use super::{Answer, Hands};
use crate::{
    act::{self, Action, Seen},
    craft::{self, Fields, Page, Part, Place},
    guard::{Shot, Ticket, Trouble},
    input::Button,
    live,
    screen::{Picture, Rect},
};

/// How long the panel may take to show a new layer, and the page to be shown.
const SHOWS_WITHIN: Duration = Duration::from_millis(2_500);
const EVERY: Duration = Duration::from_millis(60);
/// Figma moves a layer, or the view, within this time.
const MOVES_WITHIN: Duration = Duration::from_millis(250);

const ONLY_FIGMA: &str = "design only works in Figma, with a design file in front.";
const NO_PAGE: &str = "Begin with a page: \"page 3000 0 1440 900 #F4F6FA\".";
const MOVED: &str = "The window changed or moved, so the page's place is old. Look, then go on \
                     with steps, or begin a new page.";

fn refused<T>(why: &str) -> Result<T, Trouble> {
    Err(Trouble::Refused(why.into()))
}

fn keys(keys: &str) -> Action {
    Action::Keys(keys.into())
}

/// A place on the screen as a part of the picture, in the middle of its pixel.
fn part_of(shot: &Shot, (x, y): (i32, i32)) -> act::Point {
    let area = shot.monitor.area;
    (
        ((x - area.x) as f32 + 0.5) / area.width as f32,
        ((y - area.y) as f32 + 0.5) / area.height as f32,
    )
}

fn click(shot: &Shot, at: (i32, i32), name: &str) -> Action {
    Action::Click {
        at: part_of(shot, at),
        button: Button::Left,
        times: 1,
        name: name.into(),
        held: Vec::new(),
    }
}

/// How one kind of layer is placed: what was seen to be right, what is likely,
/// and the screen before it came.
struct Placing {
    known: Option<bool>,
    likely: bool,
    before: Option<Picture>,
}

impl Hands {
    pub(super) fn design(
        &self,
        ticket: Ticket,
        name: &str,
        parts: &[Part],
    ) -> Result<Answer, Trouble> {
        let start = self.guard.system().now();
        let total = parts.len();
        for (i, part) in parts.iter().enumerate() {
            let of = Some((i + 1, total));
            let words = if name.is_empty() {
                part.words()
            } else {
                format!("{name}: {}", part.words())
            };
            self.display.step(&live::now(of, &words));
            match self.one_part(ticket, part) {
                Ok(()) => {}
                Err(Trouble::Ended) => return Err(Trouble::Ended),
                Err(Trouble::Refused(why)) => {
                    self.display.step(&live::failed(of, &why));
                    let seen = act::look(&self.guard, ticket)?;
                    let before = if i == 0 {
                        String::new()
                    } else {
                        format!("Parts 1 to {i} done. ")
                    };
                    let mut answer = self.show(
                        &format!(
                            "{before}Part {} not done: {why} What it began may still be there. \
                             The parts after it were not done. ",
                            i + 1
                        ),
                        &[seen],
                    )?;
                    answer.failed = true;
                    return Ok(answer);
                }
            }
        }
        let took = (self.guard.system().now() - start).as_secs_f32();
        let seen = act::look(&self.guard, ticket)?;
        self.told.store(seen.shot.id, Ordering::Relaxed);
        self.display.step(&live::done(
            None,
            &format!("All {total} parts done in {took:.1} s"),
        ));
        Ok(Answer::said(format!(
            "All {total} parts done in {took:.1} s; no picture was taken. Send the next ones, or \
             look when all are in."
        )))
    }

    /// Quick inputs with every check, decided on this picture.
    fn hand(
        &self,
        ticket: Ticket,
        shot: &Shot,
        actions: impl IntoIterator<Item = Action>,
    ) -> Result<(), Trouble> {
        for action in actions {
            self.guard.between_actions(ticket)?;
            self.perform_quietly(ticket, action, Some(shot.id), String::new(), true)?;
        }
        Ok(())
    }

    /// Type one value into a field.
    fn fill(
        &self,
        ticket: Ticket,
        shot: &Shot,
        (at, name): ((i32, i32), &str),
        value: String,
    ) -> Result<(), Trouble> {
        self.hand(
            ticket,
            shot,
            [
                click(shot, at, name),
                keys("ctrl+a"),
                Action::Type(value),
                keys("Enter"),
            ],
        )
    }

    /// Type two numbers side by side, such as X and Y.
    fn fill_two(
        &self,
        ticket: Ticket,
        shot: &Shot,
        (at, name): ((i32, i32), &str),
        (one, two): (f32, f32),
    ) -> Result<(), Trouble> {
        self.hand(
            ticket,
            shot,
            [
                click(shot, at, name),
                keys("ctrl+a"),
                Action::Type(craft::written(one)),
                keys("Tab"),
                keys("ctrl+a"),
                Action::Type(craft::written(two)),
                keys("Enter"),
            ],
        )
    }

    /// Wait for the panel to show the new layer.
    fn panel(
        &self,
        ticket: Ticket,
        enough: impl Fn(&Fields) -> bool,
    ) -> Result<(Shot, Fields), Trouble> {
        let until = self.guard.system().now() + SHOWS_WITHIN;
        loop {
            let shot = act::look(&self.guard, ticket)?.shot;
            if let Some(fields) = Fields::find(&self.things(&shot).found)
                && enough(&fields)
            {
                return Ok((shot, fields));
            }
            if self.guard.system().now() >= until {
                return refused(
                    "Figma's Design panel does not show the new layer. Is the panel open on the \
                     right, and may this file be edited?",
                );
            }
            self.guard.wait(ticket, EVERY)?;
        }
    }

    fn one_part(&self, ticket: Ticket, part: &Part) -> Result<(), Trouble> {
        act::leave_own(&self.guard, ticket)?;
        let shot = act::look(&self.guard, ticket)?.shot;
        let figma = shot.front.as_ref().is_some_and(|front| {
            front.app.eq_ignore_ascii_case("figma")
                || front.title.trim().to_lowercase().ends_with("figma")
        });
        if !figma {
            return refused(ONLY_FIGMA);
        }
        let kept = || self.page.lock().unwrap_or_else(|e| e.into_inner());
        let old = kept().clone();
        if !matches!(part, Part::Page(..)) {
            match &old {
                None => return refused(NO_PAGE),
                Some(page) if !page.still(&shot) => return refused(MOVED),
                Some(_) => {}
            }
        }
        // End any tool or typing, and choose nothing.
        self.hand(ticket, &shot, [keys("Escape"), keys("Escape")])?;
        let page = match (part, old) {
            (Part::Page(at, colour), _) => self.new_page(ticket, &shot, *at, colour)?,
            (_, None) => return refused(NO_PAGE),
            (Part::Colours(colours), Some(page)) => {
                let (at, code) = craft::colour_sheet(colours);
                self.paste_part(ticket, &shot, page, at, &code)?
            }
            (Part::Svg(at, code), Some(page)) => self.paste_part(ticket, &shot, page, *at, code)?,
            (
                Part::Box {
                    at,
                    oval,
                    colour,
                    round,
                },
                Some(page),
            ) => self.draw_part(ticket, &shot, page, (*at, *oval), (colour, *round))?,
            (
                Part::Text {
                    x,
                    y,
                    size,
                    colour,
                    bold,
                    words,
                },
                Some(page),
            ) => {
                let at = Place {
                    x: *x,
                    y: craft::text_top(*y, *size),
                    width: size * 0.5 * words.chars().count() as f32,
                    height: size * 1.2,
                };
                self.type_part(ticket, &shot, page, (at, words), (*size, colour, *bold))?
            }
        };
        *kept() = Some(page);
        Ok(())
    }

    fn new_page(
        &self,
        ticket: Ticket,
        shot: &Shot,
        at: Place,
        colour: &str,
    ) -> Result<Page, Trouble> {
        self.hand(ticket, shot, [Action::Paste(craft::page_code(at, colour))])?;
        let (shot, fields) = self.panel(ticket, |_| true)?;
        self.fill_two(ticket, &shot, (fields.x, "X-position"), (at.x, at.y))?;
        self.hand(ticket, &shot, [keys("shift+2")])?;
        // The view glides there: wait until it is found twice in one place.
        let until = self.guard.system().now() + SHOWS_WITHIN;
        let mut before: Option<Page> = None;
        loop {
            self.guard.wait(ticket, MOVES_WITHIN)?;
            let Seen { shot, picture, .. } = act::look(&self.guard, ticket)?;
            let found = Page::find(at, colour, &shot, &picture);
            if let (Some(a), Some(b)) = (&before, &found)
                && (a.left, a.top, a.scale) == (b.left, b.top, b.scale)
            {
                return Ok(b.clone());
            }
            if self.guard.system().now() >= until {
                return refused(
                    "The new page was pasted but could not be found on the screen. Use another \
                     page colour, or go on with steps.",
                );
            }
            before = found;
        }
    }

    /// The screen before the first layer of its kind.
    fn placing(
        &self,
        ticket: Ticket,
        known: Option<bool>,
        likely: bool,
    ) -> Result<Placing, Trouble> {
        let before = match known {
            Some(_) => None,
            None => Some(act::look(&self.guard, ticket)?.picture),
        };
        Ok(Placing {
            known,
            likely,
            before,
        })
    }

    /// Type X and Y. Until it is known, see whether the layer came where it
    /// should. If not, count from the canvas instead of from the page, or the
    /// other way round. Gives what was seen to be right.
    fn put(
        &self,
        ticket: Ticket,
        page: &Page,
        (shot, field): (&Shot, (i32, i32)),
        at: Place,
        placing: &Placing,
    ) -> Result<Option<bool>, Trouble> {
        let numbers = |inside| {
            self.fill_two(
                ticket,
                shot,
                (field, "X-position"),
                page.numbers(at, inside),
            )
        };
        let Some(before) = &placing.before else {
            numbers(placing.known.unwrap_or(placing.likely))?;
            return Ok(placing.known);
        };
        let (area, monitor) = (page.area(at), shot.monitor.area);
        let area = Rect {
            x: area.x - monitor.x,
            y: area.y - monitor.y,
            ..area
        };
        for inside in [placing.likely, !placing.likely] {
            numbers(inside)?;
            self.guard.wait(ticket, MOVES_WITHIN)?;
            let after = act::look(&self.guard, ticket)?.picture;
            match craft::changed(before, &after, area) {
                Some(true) => return Ok(Some(inside)),
                Some(false) => {}
                // It is not on the screen, so nobody can tell.
                None => return Ok(None),
            }
        }
        // Perhaps it looks just like what is below it.
        numbers(placing.likely)?;
        Ok(None)
    }

    fn paste_part(
        &self,
        ticket: Ticket,
        shot: &Shot,
        mut page: Page,
        at: Place,
        code: &str,
    ) -> Result<Page, Trouble> {
        let placing = self.placing(ticket, page.pasted_inside, false)?;
        self.hand(ticket, shot, [Action::Paste(code.into())])?;
        let (shot, fields) = self.panel(ticket, |_| true)?;
        page.pasted_inside = self.put(ticket, &page, (&shot, fields.x), at, &placing)?;
        Ok(page)
    }

    fn draw_part(
        &self,
        ticket: Ticket,
        shot: &Shot,
        mut page: Page,
        (at, oval): (Place, bool),
        (colour, round): (&str, f32),
    ) -> Result<Page, Trouble> {
        let placing = self.placing(ticket, page.drawn_inside, true)?;
        let area = page.area(at);
        // Smaller drags count as a click and give a square of 100.
        let to = (area.x + area.width.max(8), area.y + area.height.max(8));
        self.hand(
            ticket,
            shot,
            [
                keys(if oval { "o" } else { "r" }),
                Action::Drag {
                    from: part_of(shot, (area.x, area.y)),
                    to: part_of(shot, to),
                    name: "canvas".into(),
                },
            ],
        )?;
        let (shot, fields) = self.panel(ticket, |fields| fields.colour.is_some())?;
        self.fill_two(
            ticket,
            &shot,
            (fields.width, "Width"),
            (at.width, at.height),
        )?;
        if let Some(field) = fields.colour {
            self.fill(ticket, &shot, (field, "Color"), colour.into())?;
        }
        if let Some(field) = fields.round.filter(|_| round > 0.0 && !oval) {
            let round = craft::written(round);
            self.fill(ticket, &shot, (field, "Corner radius"), round)?;
        }
        page.drawn_inside = self.put(ticket, &page, (&shot, fields.x), at, &placing)?;
        Ok(page)
    }

    fn type_part(
        &self,
        ticket: Ticket,
        shot: &Shot,
        mut page: Page,
        (at, words): (Place, &str),
        (size, colour, bold): (f32, &str, bool),
    ) -> Result<Page, Trouble> {
        let placing = self.placing(ticket, page.drawn_inside, true)?;
        let area = page.area(at);
        self.hand(
            ticket,
            shot,
            [
                keys("t"),
                click(shot, (area.x, area.middle().1), "canvas"),
                Action::Type(words.into()),
                keys("Escape"),
            ],
        )?;
        let (shot, fields) = self.panel(ticket, |fields| {
            fields.colour.is_some() && fields.size.is_some()
        })?;
        if bold {
            self.hand(ticket, &shot, [keys("ctrl+b")])?;
        }
        if let Some((field, name)) = &fields.size {
            self.fill(ticket, &shot, (*field, name), craft::written(size))?;
        }
        if let Some(field) = fields.colour {
            self.fill(ticket, &shot, (field, "Color"), colour.into())?;
        }
        page.drawn_inside = self.put(ticket, &page, (&shot, fields.x), at, &placing)?;
        Ok(page)
    }
}
