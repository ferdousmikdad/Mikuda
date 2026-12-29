use std::{fs, path::PathBuf, sync::Arc, time::Instant};

use super::{watch::Watch, *};
use crate::{
    pretend::{Pretend, rig},
    settings,
    system::System,
};

#[test]
fn a_no_is_never_an_act() {
    for text in [
        "don't delete this",
        "dont send it",
        "never close Figma",
        "nevre send it",
        "dno't send it",
        "should i send it",
        "when he replies send it",
        "eta delete koro na",
        "eta pathabo ki",
        "এটা মুছে দিও না",
        "এটা পাঠাব কি",
        "ফাইলটা ডিলিট হয়েছে",
    ] {
        for action in ["send", "pay", "publish", "delete", "close"] {
            assert!(careful::held_back(text, action), "{text}");
        }
    }
    for text in ["delete this", "eta delete koro", "এটা মুছে দাও", "মেইলটা পাঠাও"]
    {
        assert!(!careful::held_back(text, "delete"), "{text}");
    }
}

/// `cargo test the_fixed_words_say_the_same -- --ignored --nocapture`
#[test]
#[ignore = "needs the mikuda-small-brain repository and its model"]
fn the_fixed_words_say_the_same_as_where_it_was_trained() {
    let place =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../mikuda-small-brain/models/mikuda");
    let careful: Vec<(String, bool, bool, bool)> =
        serde_json::from_str(&fs::read_to_string(place.join("careful.json")).unwrap()).unwrap();
    for (text, zip, delete, record) in &careful {
        for (action, held) in [("zip", zip), ("delete", delete), ("record_screen", record)] {
            assert_eq!(careful::held_back(text, action), *held, "{action}: {text}");
        }
    }
    println!("{} sentences: the fixed words say the same", careful.len());
}

#[test]
fn a_no_about_a_harmless_job_is_never_an_act() {
    for text in [
        "don't zip it",
        "please do not open this",
        "should i zip this",
        "how do i zip this",
        "zip it when he replies",
        "after that zip it",
        "i don't want a zip",
        "i already zipped it",
        "zip koro na",
        "zip na koro",
        "zip korbo",
        "zip korbo naki",
        "zip korechi",
        "mail er por zip koro",
        "o asle zip koro",
        "zip koro na ami kaj korbo",
        "জিপ করো না",
        "জিপ করব কি",
        "জিপ করেছি",
        "মেইলের পর জিপ করো",
    ] {
        assert!(careful::held_back(text, "zip"), "{text}");
    }
}

#[test]
fn a_reason_is_not_a_no_but_only_for_harmless_jobs() {
    for text in [
        "zip banao mail korbo",
        "word khule na, pdf koro",
        "folder boro mail e jabe na zip koro",
        "he can't open it so zip it",
        "নতুন ট্যাব খোলো",
        "সব জিপ করো",
        "জিপ করে দাও মেইল করব",
    ] {
        assert!(!careful::held_back(text, "zip"), "{text}");
    }
    assert!(careful::held_back("lagbe na delete koro", "delete"));
    assert!(careful::held_back("he can't open it so send it", "send"));
    assert!(!careful::held_back("ট্যাব বন্ধ করো", "close"));
}

#[test]
fn typos_and_bangla_are_the_same_name() {
    for said in [
        "open figgma",
        "figma te jao",
        "ফিগমা খোলো",
        "ফিগমায় যাও",
        "opne fimga",
    ] {
        let windows = letters::windows(said);
        assert!(letters::score(&windows, "Figma") > 0.7, "{said}");
        assert!(letters::score(&windows, "Photoshop") < 0.5, "{said}");
    }
    let windows = letters::windows("open budget plan");
    assert_eq!(letters::score(&windows, "Budget plan.xlsx"), 1.0);
    assert_eq!(letters::latin("গান থামাও"), "gan thamao");
}

#[test]
fn a_broken_file_is_refused() {
    assert!(SmallBrain::read(Vec::new()).is_none());
    assert!(SmallBrain::read(b"MSB1\xff\xff\xff\xff{}".to_vec()).is_none());
    let head = br#"{"actions":["open"],"longest":64,"limit":0.9,"round":1,"pieces":[["<s>",0]],"letters":{},"tables":{}}"#;
    let mut file = b"MSB1".to_vec();
    file.extend(u32::try_from(head.len()).unwrap().to_le_bytes());
    file.extend(head);
    assert!(SmallBrain::read(file).is_none());
}

/// A pretend desktop with a file where the model should be. The file is not
/// a model, so the small brain has nothing to say.
fn desk(on: bool) -> (tempfile::TempDir, Arc<Pretend>, Arc<dyn System>) {
    let home = tempfile::tempdir().unwrap();
    let desk = Arc::new(Pretend::new());
    desk.world().folder = Some(home.path().into());
    fs::create_dir_all(home.path().join("small-brain")).unwrap();
    fs::write(home.path().join("small-brain/small-brain.bin"), "no").unwrap();
    let system: Arc<dyn System> = desk.clone();
    if on {
        Watch::default().switch(&*system, true).unwrap();
    }
    (home, desk, system)
}

#[test]
fn it_is_off_until_the_user_switches_it_on_and_needs_its_file() {
    let (home, _, system) = desk(false);
    assert!(!watch::on(&*system));
    let watch = Watch::default();
    fs::remove_file(home.path().join("small-brain/small-brain.bin")).unwrap();
    assert!(watch.switch(&*system, true).is_err());
    assert!(!watch::on(&*system));
}

#[test]
fn a_note_has_both_halves_and_can_be_marked_saved_and_cleared() {
    let (home, _, system) = desk(true);
    let watch = Watch::default();
    watch.pretend(&*system, "gan ta thamao", "play pause", 0.97);
    watch.did(&*system, "instant", "Paused.", &[]);
    // Only the first thing that was done counts for a request.
    watch.did(&*system, "instant", "Something else.", &[]);
    watch.pretend(&*system, "write a poem", "give it to the main brain", 0.9);
    watch.did(&*system, "claude", "Roses are red", &[]);
    let view = watch.view(&*system);
    assert_eq!(view["count"], 2);
    assert_eq!(view["notes"][1]["did"], "Paused. (instant)");
    assert_eq!(view["notes"][0]["did"], "answered in words (claude)");
    assert!(watch.save_for_training(&*system).is_err(), "none marked");
    let id = view["notes"][1]["id"].as_str().unwrap().to_owned();
    watch.mark(&*system, &id, true).unwrap();
    let saved = fs::read_to_string(watch.save_for_training(&*system).unwrap()).unwrap();
    assert!(saved.contains("gan ta thamao") && !saved.contains("poem"));
    // They are there again after a new start.
    let again = Watch::default();
    assert_eq!(again.view(&*system)["right"], 1);
    again.mark(&*system, &id, true).unwrap();
    assert_eq!(again.view(&*system)["right"], 0, "taken back");
    assert_eq!(again.clear(&*system), 2);
    assert!(!home.path().join("small-brain/small-brain.jsonl").exists());
    assert!(!home.path().join("small-brain/for-training.jsonl").exists());
    assert!(home.path().join("small-brain/small-brain.bin").exists());
}

#[test]
fn nothing_is_noted_when_it_is_off_private_or_a_secret() {
    let (_home, _, system) = desk(true);
    let (_, _, guard) = rig();
    let watch = Arc::new(Watch::default());
    let asked = |said: &str| {
        watch.begin(&system, &guard, said);
        watch.is_open()
    };
    assert!(!asked("my password is hunter2 remember it"));
    assert!(!asked("\u{1}undo from history"));
    settings::set(&*system, &[("private", Some("yes".into()))]).unwrap();
    assert!(!asked("open figma"));
    settings::set(&*system, &[("private", None)]).unwrap();
    watch.switch(&*system, false).unwrap();
    assert!(!asked("open figma"));
    // Switched off, or private, while it was thinking.
    watch.pretend(&*system, "open figma", "open: Figma", 0.9);
    watch.did(&*system, "instant", "Opened Figma.", &[]);
    assert_eq!(watch.view(&*system)["count"], 0);
}

#[test]
fn acting_needs_watching_and_its_own_click() {
    let (_home, _, system) = desk(false);
    let watch = Watch::default();
    assert!(watch.let_act(&*system, true).is_err(), "it does not watch");
    watch.switch(&*system, true).unwrap();
    assert!(!watch::acts(&*system), "watching is not a yes to acting");
    watch.let_act(&*system, true).unwrap();
    assert!(watch::acts(&*system));
    // Off and on again: the yes is gone.
    watch.switch(&*system, false).unwrap();
    watch.switch(&*system, true).unwrap();
    assert!(!watch::acts(&*system));
}

#[test]
fn only_the_jobs_of_the_short_list_ever_come_out() {
    let (_home, _, system) = desk(true);
    let (_, _, guard) = rig();
    let watch = Arc::new(Watch::default());
    let asked = |would: &'static str, sure: f32| {
        // The one before may still be thinking, and would take this thought.
        for _ in 0..400 {
            if !watch.is_thinking() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        watch.next.lock().unwrap().push((would, sure));
        watch.begin(&system, &guard, "a sentence nobody knows");
        let got = watch.instead(&*system);
        watch.next.lock().unwrap().clear();
        got
    };
    assert_eq!(asked("scroll down", 0.99), None, "it may only watch");
    watch.let_act(&*system, true).unwrap();
    assert_eq!(asked("scroll down", 0.99).as_deref(), Some("scroll down"));
    assert_eq!(asked("open: Figma", 0.99).as_deref(), Some("open Figma"));
    assert_eq!(asked("scroll down", 0.9), None, "not sure");
    for never in [
        "open",
        "close: Figma",
        "press: Send",
        "send",
        "pay",
        "publish",
        "delete",
        "type",
        "paste",
        "lock",
        "sleep",
        "restart",
        "shut down",
        "rename",
        "move",
        "save",
        "print",
        "main brain",
        "remember",
        "undo",
        "cut",
        "mute mic",
        "wifi off",
        "record screen",
    ] {
        assert_eq!(asked(never, 1.0), None, "{never}");
    }
    settings::set(&*system, &[("private", Some("yes".into()))]).unwrap();
    assert_eq!(watch.instead(&*system), None, "private mode");
}

#[test]
fn only_the_notes_use_the_small_brain() {
    // Whoever reads its answer could act on it. Nobody may but `watch`.
    fn look(folder: &std::path::Path, found: &mut Vec<PathBuf>) {
        for one in fs::read_dir(folder).unwrap().flatten() {
            let path = one.path();
            if path.is_dir() {
                look(&path, found);
            } else if path.extension().is_some_and(|end| end == "rs") {
                let text = fs::read_to_string(&path).unwrap();
                if ["small::SmallBrain", "small::Would", "small::{", "small::*"]
                    .iter()
                    .any(|name| text.contains(name))
                {
                    found.push(path);
                }
            }
        }
    }
    let mut found = Vec::new();
    look(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut found,
    );
    found.retain(|path| !path.ends_with("small/tests.rs"));
    assert!(found.is_empty(), "{found:?}");
}

/// With the real file, against the answers of the code that trained it:
/// `cargo test --release same_answers -- --ignored --nocapture`
#[test]
#[ignore = "needs the mikuda-small-brain repository and its model"]
fn the_same_answers_as_where_it_was_trained() {
    let place =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../mikuda-small-brain/models/mikuda");
    let start = Instant::now();
    let brain = SmallBrain::read(fs::read(place.join("small-brain.bin")).unwrap()).unwrap();
    println!("read in {:?}", start.elapsed());
    let answers: Value =
        serde_json::from_str(&fs::read_to_string(place.join("answers.json")).unwrap()).unwrap();
    let answers = answers.as_array().unwrap();
    let (mut same, mut far, mut times) = (0, 0.0_f32, Vec::new());
    for one in answers {
        let text = one["text"].as_str().unwrap();
        let said = text.trim_end_matches([' ', '.', ',', '!', '?', '।']);
        let ids: Vec<u64> = brain
            .pieces
            .cut(&format!("query: {said}"))
            .into_iter()
            .map(u64::from)
            .collect();
        assert_eq!(json(&ids), one["ids"], "pieces of {text}");
        assert_eq!(letters::latin(text), one["latin"].as_str().unwrap());
        assert_eq!(letters::plain(text), one["plain"].as_str().unwrap());
        assert_eq!(
            careful::held_back(text, "delete"),
            one["held"].as_bool().unwrap(),
            "{text}"
        );
        let windows = letters::windows(text);
        let names: Vec<Named> = one["screen"]
            .as_array()
            .unwrap()
            .iter()
            .zip(one["letters"].as_array().unwrap())
            .map(|(thing, score)| {
                let (kind, name) = (thing[0].as_str().unwrap(), thing[1].as_str().unwrap());
                let off = letters::score(&windows, name) - score.as_f64().unwrap() as f32;
                assert!(off.abs() < 0.001, "{text}: {name}");
                brain.name(kind, name)
            })
            .collect();
        let start = Instant::now();
        let would = brain.look(text, &names.iter().collect::<Vec<_>>());
        times.push(start.elapsed());
        let place = would.name.map_or(-2, |at| i64::try_from(at).unwrap());
        if would.action == one["action"].as_str().unwrap()
            && place == one["place"].as_i64().unwrap()
        {
            same += 1;
            far = far.max((would.sure - one["sure"].as_f64().unwrap() as f32).abs());
        } else {
            println!("{text}: {would:?}, there {} {}", one["action"], one["sure"]);
        }
    }
    times.sort();
    println!(
        "{same} of {} the same; sure differs by {far:.3} at most; one takes {:?}, the slowest {:?}",
        answers.len(),
        times[times.len() / 2],
        times[times.len() - 1]
    );
    assert!(same * 100 >= answers.len() * 98);
}

fn json(ids: &[u64]) -> Value {
    Value::from(ids.to_vec())
}
