//! The Planner and the workflows in the window: what they show, and what a
//! click there does. See `safety.md` 12zc and 12zd.

use serde_json::{Value, json};

use super::{Answer, Window, answered};
use crate::{
    brain::{Choice, plans::TASK_MARK},
    guard::State,
    life::{daily::Place, flows::FLOW_MARK, planner::MIKUDA, when::Moment},
};

const NO_CLOCK: &str = "I cannot read the clock of this computer yet.";

/// Whether this click is one of the Planner's.
pub(super) fn ours(what: &str) -> bool {
    what.starts_with("plan-") || what.starts_with("flow-")
}

impl Window {
    /// Who may be given a task or a step.
    fn people(&self) -> Vec<Value> {
        let team = &self.parts.life.team;
        let mut all = vec![json!({"id": MIKUDA, "name": "Mikuda", "face": "bare-idle"})];
        for one in team.helpers() {
            all.push(json!({"id": one.id, "name": one.name, "chat": one.chat(),
                            "face": format!("own-{}-idle", one.face)}));
        }
        for one in team.branches() {
            all.push(json!({"id": one.id, "name": one.name, "chat": one.chat(),
                            "face": format!("own-{}-idle", one.face)}));
        }
        all
    }

    pub(super) fn chosen_title(&self) -> Option<String> {
        Choice::saved(&*self.parts.system).map(|choice| choice.title())
    }

    pub(super) fn planner(&self) -> Answer {
        let Some(now) = Moment::now(&*self.parts.system) else {
            return Answer::text(409, NO_CLOCK);
        };
        let life = &self.parts.life;
        let tasks: Vec<Value> = life.tasks.all().iter().map(|one| one.to_json()).collect();
        let projects: Vec<Value> = life.planner.all().iter().map(|one| one.written()).collect();
        Answer::json(&json!({
            "today": now.day, "minute": now.minute(), "tasks": tasks, "projects": projects,
            "people": self.people(), "brain": self.chosen_title(),
        }))
    }

    pub(super) fn flows(&self) -> Answer {
        let Some(now) = Moment::now(&*self.parts.system) else {
            return Answer::text(409, NO_CLOCK);
        };
        let life = &self.parts.life;
        let flows: Vec<Value> = life
            .flows
            .all()
            .iter()
            .map(|one| {
                let mut view = one.written();
                if let Some(job) = life.daily.of(&Place::Flow(one.id.clone())) {
                    let days: Vec<usize> = (0..7).filter(|day| job.days[*day]).collect();
                    view["when"] = json!({"days": days, "at": job.at, "on": job.on,
                                          "said": job.when(), "next": job.next_said(now)});
                }
                view
            })
            .collect();
        Answer::json(&json!({
            "today": now.day, "flows": flows, "people": self.people(),
            "brain": self.chosen_title(),
        }))
    }

    pub(super) fn change_planner(&self, what: &str, body: &str) -> Answer {
        let system = &*self.parts.system;
        let Some(now) = Moment::now(system) else {
            return Answer::text(409, NO_CLOCK);
        };
        let life = &self.parts.life;
        let form =
            || serde_json::from_str::<Value>(body).map_err(|_| "Broken request.".to_string());
        answered(match what {
            "plan-save" => form().and_then(|form| {
                let id = life.planner.set_task(&form, &life.tasks, &life.team, now)?;
                if form["start"] == true {
                    return self.start_made(TASK_MARK, &id);
                }
                Ok(())
            }),
            "plan-step" => match body.split_once('\n') {
                Some((id, to)) => life.planner.step(&life.tasks, id, to, now),
                None => Err("Broken request.".into()),
            },
            "plan-start" => match life.tasks.find(body) {
                // One of the user's own is done by the user.
                Some(task) if !task.who.is_empty() => self.start_made(TASK_MARK, body),
                Some(_) => Err("Choose first who does it.".into()),
                None => Err("That task is gone.".into()),
            },
            "plan-project" => form().and_then(|form| life.planner.set(&form)),
            "plan-project-forget" => life.planner.drop_one(body, &life.tasks),
            "flow-save" => form().and_then(|form| {
                let brain = Choice::saved(system).map(|choice| choice.written());
                let id = life
                    .flows
                    .set_from(&form, (&life.daily, &life.team), brain, now)?;
                if form["start"] == true {
                    return self.start_made(FLOW_MARK, &id);
                }
                Ok(())
            }),
            "flow-run" if life.flows.find(body).is_some() => self.start_made(FLOW_MARK, body),
            "flow-forget" => life.flows.drop_one(body, &life.daily),
            _ => Err("That is gone.".into()),
        })
    }

    /// Start one by its id, when nothing else runs.
    pub(super) fn start_made(&self, mark: &str, id: &str) -> Result<(), String> {
        if !matches!(self.parts.guard.state(), State::Ready | State::Stopped) {
            return Err("I am busy. Stop me first, or wait.".into());
        }
        self.send_on(&format!("{mark}{id}"));
        Ok(())
    }
}
