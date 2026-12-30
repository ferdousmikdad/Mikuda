//! The worker's part of the dashboard: a question is read again, and what
//! came back is made into a card. It only reads. See `safety.md` 12ze.

use super::{Choice, Kept, Worker, times};
use crate::{
    life::{
        dash::{self, Card},
        flows::Kind,
        planner,
        when::Moment,
    },
    window::story::Who,
};

const NO_CLOCK: &str = "I cannot read the clock of this computer yet.";
const READ_ONLY: &str = "This is for a card on the person's dashboard, and nobody is there. Only \
    read: open pages and look. Change nothing, send nothing and fill in nothing but a search. \
    Answer with the plain facts and numbers that were asked for, nothing else.";
const NOTHING: &str = "I found nothing to show for this card.";
/// Of what was read, so much goes into a card.
const SOURCE_AT_MOST: usize = 12_000;

impl Worker {
    /// The dashboard by voice. True when the request was about it.
    pub(super) fn card_asked(&self, request: &str) -> bool {
        let Some(ask) = dash::understand(request) else {
            return false;
        };
        match ask {
            dash::Ask::Refresh => {
                self.story.add(Who::You, request, None);
                self.story.open("dash");
                self.cards_now("all");
            }
            dash::Ask::New { ask, when } => {
                let dash = &self.life.dash;
                let made = Moment::now(&*self.system)
                    .ok_or(NO_CLOCK.to_string())
                    .and_then(|now| {
                        let id = dash.set("", "", &ask, "auto")?;
                        let title = dash.find(&id).map_or(String::new(), |one| one.title);
                        // Its times are kept, but off: turning it on is a click.
                        let place = crate::life::daily::Place::Card(id.clone());
                        crate::life::daily::clock(
                            &self.life.daily,
                            place,
                            &title,
                            when,
                            None,
                            now,
                        )?;
                        Ok(id)
                    });
                let id = match made {
                    Ok(id) => id,
                    Err(why) => {
                        self.answer("dashboard", request, Err(why));
                        return true;
                    }
                };
                self.story.add(Who::You, request, None);
                self.story.open("dash");
                self.cards_now(&id);
            }
        }
        true
    }

    /// The user wants this card read now, or all of them.
    pub(super) fn cards_now(&self, which: &str) {
        let cards: Vec<Card> = self
            .life
            .dash
            .all()
            .into_iter()
            .filter(|one| one.live.is_empty() && (which == "all" || one.id == which))
            .collect();
        let many = cards.len();
        let mut failed = Vec::new();
        for card in cards {
            let (how, said) = self.read_card(&card);
            if how == "finished" {
                if many == 1 {
                    let line = format!("{}: {said}", card.title);
                    self.story.add(Who::Mikuda, &line, None);
                }
                continue;
            }
            failed.push(format!("{}: {said}", card.title));
            // Stopped, or nothing can be read now: the others would not work
            // either.
            if how != "error" {
                break;
            }
        }
        if let Some(why) = failed.first() {
            self.story.add(Who::Note, why, None);
            self.service.display().problem(why);
        } else if many > 1 {
            self.service.display().say("The dashboard is new again.");
        }
    }

    /// Read one card. How it went, and what is said of it.
    pub(super) fn read_card(&self, card: &Card) -> (&'static str, String) {
        let Some(now) = Moment::now(&*self.system) else {
            return ("let go", NO_CLOCK.into());
        };
        let dash = &self.life.dash;
        let let_go = |why: String| {
            dash.ran(&card.id, Err(why.clone()), now);
            ("let go", why)
        };
        if let Some(why) = self.not_now(false) {
            return let_go(why);
        }
        let ticket = match self.whole(&card.title) {
            Ok(ticket) => ticket,
            Err(why) => return let_go(why),
        };
        let start = self.system.now();
        dash.reads(&card.id);
        self.service
            .display()
            .step(&format!("Reading for the dashboard: {}", card.title));
        // The user's own plan is here already; the rest is looked up.
        let kind = if planner::speaks_of_plan(&card.ask) {
            Kind::Think
        } else {
            Kind::Get
        };
        let (went, source, _) =
            self.own_step(ticket, kind, &card.ask, Some(READ_ONLY.into()), true);
        let mut spent = (0, times::Used::default());
        let done = if went == "finished" {
            self.made_card(ticket, card, &source, &mut spent)
        } else {
            Err(source)
        };
        dash.reads("");
        let took = self.system.now().saturating_sub(start);
        let name = format!("Dashboard, {}", card.title);
        let (how, said) = if self.guard.is_over(ticket) {
            dash.ran(&card.id, Err(super::team::STOPPED.into()), now);
            ("stopped", super::team::STOPPED.to_string())
        } else {
            match done {
                Ok(shown) => {
                    let said = shown.said();
                    dash.ran(&card.id, Ok(shown), now);
                    self.service
                        .display()
                        .say(&format!("{}: {said}", card.title));
                    self.guard.finish(ticket);
                    ("finished", said)
                }
                Err(why) => {
                    dash.ran(&card.id, Err(why.clone()), now);
                    self.guard.give_up(ticket, &why);
                    ("error", why)
                }
            }
        };
        // What was read stays on the card, not in the history.
        self.record(
            &times::Task {
                replies: spent.0,
                used: spent.1,
                model: self.model_now(),
                ..times::Task::plain("dashboard", &name, took, how)
            },
            "",
            Vec::new(),
        );
        (how, said)
    }

    fn made_card(
        &self,
        ticket: crate::guard::Ticket,
        card: &Card,
        source: &str,
        spent: &mut (u32, times::Used),
    ) -> Result<dash::Shown, String> {
        let choice = Choice::saved(&*self.system).ok_or(super::NO_BRAIN)?;
        let source: String = source.chars().take(SOURCE_AT_MOST).collect();
        let mut own: Kept = self.fresh();
        if choice.cloud() {
            self.guard.eyes.sent_words(&*self.system);
        }
        // No hands: it gets no tools at all.
        let ending = self.ask(
            &mut own,
            &choice,
            ticket,
            None,
            &dash::ask(card, &source),
            true,
        )?;
        *spent = (ending.replies, ending.used);
        if !ending.finished {
            return Err("The AI did not answer.".into());
        }
        let shown = dash::read(&ending.answer, &source);
        if shown.is_empty() {
            return Err(NOTHING.into());
        }
        Ok(shown)
    }
}
