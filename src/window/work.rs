//! The work page: what needs the user, who works now, what comes next, and
//! what was done today. It only shows; its buttons are those of the places
//! they belong to.

use serde_json::{Value, json};

use super::{Answer, Window};
use crate::{
    guard::State,
    life::{planner, tasks::Stage, when::Moment},
};

const DAY: i64 = 86_400;
/// How far ahead "next" looks, in days.
const AHEAD: i64 = 1;
const DONE_AT_MOST: usize = 40;

impl Window {
    pub(super) fn work(&self) -> Answer {
        let Some((now, ahead)) = self.here() else {
            return Answer::text(409, "I cannot read the clock of this computer yet.");
        };
        let life = &self.parts.life;
        let who = |id: &str| planner::name_of(id, &life.team);
        let state = self.parts.guard.state();
        let busy = matches!(state, State::Running | State::Asking | State::Paused);
        // The step that is shown on the bar.
        let (_, _, words) = self.parts.panel.now();
        let crew: Vec<Value> = life
            .crew
            .all()
            .iter()
            .map(|one| {
                json!({"number": one.number, "id": one.id, "name": one.name, "step": one.step})
            })
            .collect();
        let open = life.tasks.open();
        let doing = open.iter().find(|task| task.stage == Stage::Doing);
        let main = busy.then(|| {
            json!({"asks": state == State::Asking, "paused": state == State::Paused, "step": words,
                   "task": doing.map(|task| task.what.clone())})
        });
        let mut next: Vec<Value> = self
            .coming(now)
            .into_iter()
            .filter(|(day, ..)| *day <= now.day + AHEAD)
            .map(|(day, at, what, kind)| json!({"what": what, "day": day, "at": at, "kind": kind}))
            .collect();
        // Given to somebody, and nobody pressed Start.
        let given = open
            .iter()
            .filter(|task| task.stage == Stage::Todo && !task.who.is_empty());
        next.extend(given.map(|task| {
            json!({"what": task.what, "id": task.id, "day": task.day, "at": task.at,
                   "who": who(&task.who), "bad": task.failed})
        }));
        let check: Vec<Value> = open
            .iter()
            .filter(|task| task.stage == Stage::Check)
            .map(|task| {
                json!({"id": task.id, "what": task.what, "who": who(&task.who),
                       "result": task.result})
            })
            .collect();
        let done: Vec<Value> = self
            .parts
            .history
            .all()
            .into_iter()
            .filter(|one| self.is_today(one.at, ahead, now))
            .take(DONE_AT_MOST)
            .map(|one| {
                let minute = (one.at.cast_signed() + ahead).rem_euclid(DAY) / 60;
                json!({"what": one.request, "said": one.answer, "how": one.how, "at": minute})
            })
            .collect();
        Answer::json(&json!({
            "today": now.day, "main": main, "crew": crew, "next": next, "check": check,
            "done": done, "ticked": life.tasks.done_on(now.day).len(),
        }))
    }

    fn is_today(&self, at: u64, ahead: i64, now: Moment) -> bool {
        (at.cast_signed() + ahead).div_euclid(DAY) == now.day
    }
}
