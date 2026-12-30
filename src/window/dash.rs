//! The dashboard in the window: what each card shows, and what a click there
//! does. Cards with no question are made here from what Mikuda knows on this
//! computer already. See `safety.md` 12ze.

use serde_json::{Value, json};

use super::{Answer, Window, answered};
use crate::{
    brain::Choice,
    life::{
        daily::Place,
        dash::{CARD_MARK, LIVE},
        when::Moment,
    },
    speed, tongue,
};

const NO_CLOCK: &str = "I cannot read the clock of this computer yet.";
/// How many days a chart goes back.
const DAYS: i64 = 14;
const ROWS: usize = 6;

pub(super) fn ours(what: &str) -> bool {
    what.starts_with("dash-")
}

fn item(what: &str, more: impl Into<Value>) -> Value {
    json!({"what": what, "more": more.into()})
}

impl Window {
    pub(super) fn dash(&self) -> Answer {
        let system = &*self.parts.system;
        let Some((now, ahead)) = self.here() else {
            return Answer::text(409, NO_CLOCK);
        };
        let life = &self.parts.life;
        let mut cards = Vec::new();
        for card in life.dash.all() {
            let mut view = card.written();
            if card.live.is_empty() {
                if let Some(job) = life.daily.of(&Place::Card(card.id.clone())) {
                    let days: Vec<usize> = (0..7).filter(|day| job.days[*day]).collect();
                    view["when"] = json!({"days": days, "at": job.at, "on": job.on,
                                          "said": job.when(), "next": job.next_said(now)});
                }
            } else {
                view["shown"] = self.live_card(&card.live, now, ahead);
            }
            cards.push(view);
        }
        let live: Vec<Value> = LIVE
            .iter()
            .map(|(name, title)| json!({"name": name, "title": title}))
            .collect();
        Answer::json(&json!({
            "today": now.day, "minute": now.minute(), "cards": cards, "live": live,
            "reading": life.dash.reading(),
            "brain": Choice::saved(system).map(|choice| choice.title()),
        }))
    }

    /// The jobs of the clock that come next: day, minute and name.
    pub(super) fn coming(&self, now: Moment) -> Vec<(i64, u32, String, &'static str)> {
        let life = &self.parts.life;
        let mut all: Vec<_> = life
            .daily
            .all()
            .into_iter()
            .filter_map(|job| {
                let kind = match job.place {
                    Place::Remind => "Reminder",
                    Place::Flow(_) => "Workflow",
                    Place::Card(_) => "Dashboard",
                    _ => "Daily job",
                };
                Some((job.next(now)?, job.at, job.what, kind))
            })
            .collect();
        all.sort();
        all
    }

    fn live_card(&self, name: &str, now: Moment, ahead: i64) -> Value {
        let life = &self.parts.life;
        let mut open = life.tasks.open();
        open.sort_by_key(|task| (task.day.is_none(), task.day, task.at));
        match name {
            "waiting" => {
                let all = life.waiting(now, self.parts.jobs.as_deref());
                let bangla = tongue::chosen(&*self.parts.system);
                let items: Vec<Value> = all
                    .iter()
                    .take(ROWS)
                    .map(|one| item(&tongue::finish(&one.what, bangla), ""))
                    .collect();
                json!({"count": all.len(), "items": items, "place": "work"})
            }
            "deadlines" => {
                let due = open.iter().filter(|task| task.day.is_some());
                let items: Vec<Value> = due
                    .take(ROWS)
                    .map(|task| json!({"what": task.what, "day": task.day, "at": task.at}))
                    .collect();
                json!({"items": items, "place": "day"})
            }
            "open" => {
                let late = open
                    .iter()
                    .filter(|task| task.day.is_some_and(|day| day < now.day));
                json!({"number": {"value": open.len().to_string(), "label": "", "sure": true},
                       "late": late.count(), "place": "day"})
            }
            "done" => {
                let done = life.tasks.all();
                let points: Vec<Value> = (now.day - DAYS + 1..=now.day)
                    .map(|day| {
                        let many = done.iter().filter(|task| task.done == Some(day)).count();
                        json!({"day": day, "value": many, "sure": true})
                    })
                    .collect();
                json!({"points": points, "place": "day"})
            }
            "next" => {
                let items: Vec<Value> = self
                    .coming(now)
                    .into_iter()
                    .take(ROWS)
                    .map(|(day, at, what, _)| json!({"what": what, "day": day, "at": at}))
                    .collect();
                json!({"items": items, "place": "work"})
            }
            "projects" => {
                let tasks = life.tasks.all();
                let bars: Vec<Value> = life
                    .planner
                    .all()
                    .iter()
                    .take(ROWS)
                    .map(|one| {
                        let own: Vec<_> =
                            tasks.iter().filter(|task| task.project == one.id).collect();
                        let done = own.iter().filter(|task| task.done.is_some()).count();
                        json!({"what": one.name, "colour": one.colour, "done": done,
                               "all": own.len()})
                    })
                    .collect();
                json!({"bars": bars, "place": "day"})
            }
            "ai" => {
                let folder = self.parts.system.data_folder();
                let rows = folder.map_or_else(Vec::new, |folder| speed::all_rows(&folder));
                let points: Vec<Value> = (now.day - DAYS + 1..=now.day)
                    .map(|day| {
                        let of_day = rows
                            .iter()
                            .filter(|row| super::look::local_day(&row.time, ahead) == Some(day));
                        let tokens: u64 = of_day.map(|row| row.read + row.written).sum();
                        json!({"day": day, "value": tokens, "sure": true})
                    })
                    .collect();
                json!({"points": points, "place": "usage"})
            }
            _ => {
                let mut runs: Vec<_> = life
                    .flows
                    .all()
                    .into_iter()
                    .filter_map(|flow| Some((flow.runs.first()?.clone(), flow.name)))
                    .collect();
                runs.sort_by_key(|(run, _)| std::cmp::Reverse((run.day, run.at)));
                let items: Vec<Value> = runs
                    .into_iter()
                    .take(ROWS)
                    .map(|(run, name)| {
                        json!({"what": name, "day": run.day, "at": run.at,
                               "bad": run.how != "finished"})
                    })
                    .collect();
                json!({"items": items, "place": "flows"})
            }
        }
    }

    pub(super) fn change_dash(&self, what: &str, body: &str) -> Answer {
        let system = &*self.parts.system;
        let Some(now) = Moment::now(system) else {
            return Answer::text(409, NO_CLOCK);
        };
        let life = &self.parts.life;
        let dash = &life.dash;
        answered(match what {
            "dash-save" => serde_json::from_str::<Value>(body)
                .map_err(|_| "Broken request.".to_string())
                .and_then(|form| {
                    let brain = Choice::saved(system).map(|choice| choice.written());
                    let id = dash.set_from(&form, &life.daily, brain, now)?;
                    if form["start"] == true {
                        return self.start_made(CARD_MARK, &id);
                    }
                    Ok(())
                }),
            "dash-live" => dash.add_live(body),
            "dash-run" if body == "all" || dash.find(body).is_some() => {
                self.start_made(CARD_MARK, body)
            }
            "dash-forget" => dash.drop_one(body, &life.daily),
            "dash-back" => dash.step(body, true),
            "dash-front" => dash.step(body, false),
            "dash-wide" => dash.widen(body),
            _ => Err("That is gone.".into()),
        })
    }
}
