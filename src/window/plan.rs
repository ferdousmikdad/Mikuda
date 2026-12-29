//! What the user says in the first setup: a name, what takes their time, and
//! one job that comes back. Some of it is said before Mikuda can see a real
//! press (`safety.md` 12x), so until then it is only a note. It counts for
//! something at the end of the setup, which needs a real press and shows it
//! first.

use serde_json::{Value, json};

use crate::{
    life::{duties::Duties, manner, when::Moment},
    memory::{self, Memory},
    settings,
    system::System,
};

const SETTING: &str = "setup_plan";
/// What takes the user's time: the page's name for it, and the words that are
/// remembered.
const HELPS: [(&str, &str); 7] = [
    ("mail", "answering mail"),
    ("files", "keeping files in order"),
    ("web", "forms and looking things up on the web"),
    ("shop", "my shop and its orders"),
    ("posts", "writing posts and messages"),
    ("design", "pictures and design"),
    ("day", "planning my day"),
];
const OTHER_AT_MOST: usize = 160;

fn text<'a>(plan: &'a Value, name: &str) -> &'a str {
    plan[name].as_str().unwrap_or_default().trim()
}

/// Keep the answers as a note, or say what is wrong with them.
pub fn note(system: &dyn System, asked: &str) -> Result<(), String> {
    let asked: Value = serde_json::from_str(asked).map_err(|_| "Broken request.")?;
    let name = manner::a_name(text(&asked, "name"))?;
    let helps: Vec<&str> = HELPS
        .iter()
        .map(|(id, _)| *id)
        .filter(|id| {
            asked["helps"]
                .as_array()
                .is_some_and(|all| all.iter().any(|one| one == id))
        })
        .collect();
    let other = memory::clean(text(&asked, "other"));
    let job = memory::clean(text(&asked, "job"));
    if other.chars().count() > OTHER_AT_MOST || job.chars().count() > OTHER_AT_MOST {
        return Err("Say it in fewer words.".into());
    }
    if [&other, &job]
        .into_iter()
        .any(|words| memory::private(words) || memory::tells_secret(words))
    {
        return Err("That looks like something private, so I did not keep it.".into());
    }
    let plan = json!({"name": name, "helps": helps, "other": other, "job": job});
    // The settings file keeps its values between these marks.
    let plan = plan.to_string().replace('\'', "\\u0027");
    settings::set(system, &[(SETTING, Some(plan))])
}

pub fn view(system: &dyn System) -> Value {
    settings::get(system, SETTING)
        .and_then(|plan| serde_json::from_str(&plan).ok())
        .unwrap_or(Value::Null)
}

/// The setup ended with a real press. What could not be kept comes back.
pub fn keep(system: &dyn System, memory: &Memory, duties: &Duties) -> Vec<String> {
    let plan = view(system);
    let _ = settings::set(system, &[(SETTING, None)]);
    let mut wrong = Vec::new();
    let name = text(&plan, "name");
    if !name.is_empty() {
        wrong.extend(manner::set_name(system, name).err());
    }
    let mut helps: Vec<&str> = HELPS
        .iter()
        .filter(|(id, _)| {
            plan["helps"]
                .as_array()
                .is_some_and(|all| all.iter().any(|one| one == id))
        })
        .map(|(_, words)| *words)
        .collect();
    helps.extend(Some(text(&plan, "other")).filter(|other| !other.is_empty()));
    if !helps.is_empty() {
        let fact = format!("I want help with: {}", helps.join(", "));
        wrong.extend(memory.remember(&fact).err());
    }
    let job = text(&plan, "job");
    if !job.is_empty() {
        let kept = Moment::now(system)
            .ok_or_else(|| "I cannot read the clock of this computer yet.".to_owned())
            .and_then(|now| duties.add(job, now));
        wrong.extend(kept.err());
    }
    wrong
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{life::daily, pretend::Pretend};

    #[test]
    fn the_answers_are_a_note_until_the_end() {
        let dir = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(dir.path().to_owned());
        let memory = Memory::new(&desk);
        let duties = Duties::new(&desk);
        let asked = json!({"name": " Rina ", "helps": ["mail", "nonsense", "day"],
            "other": "my son's school", "job": "check my orders every day at 10 am"});
        note(&desk, &asked.to_string()).unwrap();
        // Nothing of it counts yet.
        assert!(manner::name(&desk).is_none());
        assert!(memory.all().is_empty() && duties.all().is_empty());
        let seen = view(&desk);
        assert_eq!(seen["helps"], json!(["mail", "day"]));
        assert_eq!(seen["other"], "my son's school");

        assert_eq!(keep(&desk, &memory, &duties), Vec::<String>::new());
        assert_eq!(manner::name(&desk).as_deref(), Some("Rina"));
        assert_eq!(
            memory.all(),
            ["I want help with: answering mail, planning my day, my son's school"]
        );
        assert_eq!(duties.all()[0].at, Some(600));
        assert_eq!(view(&desk), Value::Null);
        // Once only.
        keep(&desk, &memory, &duties);
        assert_eq!(duties.all().len(), 1);
    }

    #[test]
    fn what_is_private_or_broken_is_not_kept() {
        let dir = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(dir.path().to_owned());
        for asked in [
            "nonsense".to_owned(),
            json!({"name": "<b>"}).to_string(),
            json!({"other": "my password is hunter2"}).to_string(),
            json!({"job": "x".repeat(161)}).to_string(),
        ] {
            assert!(note(&desk, &asked).is_err(), "{asked}");
        }
        assert_eq!(view(&desk), Value::Null);
    }

    /// Each job the page offers has a time that Mikuda understands, and each
    /// thing to help with is known here.
    #[test]
    fn what_the_page_offers_is_understood() {
        let page = include_str!("guide.js");
        let jobs: Vec<&str> = page
            .lines()
            .filter(|line| line.trim_start().starts_with("{ id: \""))
            .filter_map(|line| line.split("job: \"").nth(1)?.split('"').next())
            .collect();
        assert_eq!(jobs.len(), HELPS.len());
        for job in jobs {
            for words in [Some(job), crate::tongue::bangla(job)] {
                let ask = daily::understand(words.unwrap_or_default());
                assert!(matches!(ask, Some(daily::Ask::New { .. })), "{words:?}");
            }
        }
        for (id, _) in HELPS {
            assert!(page.contains(&format!("{{ id: \"{id}\"")), "{id}");
        }
    }
}
