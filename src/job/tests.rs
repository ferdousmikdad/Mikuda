use std::{
    io::BufReader,
    sync::{Mutex, mpsc},
};

use super::*;
use crate::{
    door,
    instant::actions,
    pretend::{self, Drawer, Pretend},
};

/// A pretend PC whose files live in a test folder, with Mikuda's own folder
/// in it too. Gives the folder a job may work in.
fn desk() -> (Arc<Pretend>, Arc<Guard>, tempfile::TempDir, PathBuf) {
    let (desk, _, guard) = pretend::rig();
    let temp = tempfile::tempdir().unwrap();
    let root = plain(fs::canonicalize(temp.path()).unwrap());
    let work = root.join("work");
    fs::create_dir(&work).unwrap();
    {
        let mut world = desk.world();
        world.drawer = Some(Drawer::kept(&root));
        world.folder = Some(root.join("mikuda"));
    }
    (desk, guard, temp, work)
}

fn job_in(desk: &Pretend, work: &Path) -> Job {
    Job::new(desk, "sort it", work.to_path_buf(), Doer::ClaudeCode)
}

fn use_tool(job: &Job, desk: &Pretend, name: &str, input: Value) -> tools::Said {
    tools::call(job, desk, name, &input)
}

#[test]
fn a_job_is_asked_for_in_words() {
    assert_eq!(
        asked("As a job: sort my Downloads by type").as_deref(),
        Some("sort my Downloads by type")
    );
    assert_eq!(
        asked("Sort my Downloads by type as a job.").as_deref(),
        Some("Sort my Downloads by type")
    );
    assert_eq!(
        asked("start a job to tidy F:\\Work").as_deref(),
        Some("tidy F:\\Work")
    );
    assert_eq!(asked("job:"), None);
    assert_eq!(asked("sort my downloads"), None);
    assert_eq!(asked("what is a job"), None);
    // A sign that changes length in small letters does not break it.
    assert_eq!(asked("\u{212a}ob: x"), None);
}

#[test]
fn the_folder_is_found_by_its_path_or_its_place() {
    let (desk, _guard, _temp, work) = desk();
    let spaced = work.join("my old stuff");
    fs::create_dir(&spaced).unwrap();
    let text = format!("tidy {} by type", spaced.display());
    assert_eq!(folder_in(&*desk, &text), Some(spaced));
    let downloads = folder_in(&*desk, "sort my Downloads by type").unwrap();
    assert!(downloads.ends_with("Downloads"));
    assert_eq!(folder_in(&*desk, "sort my things"), None);
}

#[test]
fn only_a_plain_folder_of_the_user_may_be_used() {
    let (desk, _guard, _temp, work) = desk();
    assert_eq!(may_use(&*desk, &work).unwrap(), work);
    // A whole drive, Mikuda's own folder, a file, nothing.
    let drive = fs::canonicalize(std::path::MAIN_SEPARATOR_STR).unwrap();
    assert!(may_use(&*desk, &drive).unwrap_err().contains("whole drive"));
    let data = desk.data_folder().unwrap();
    fs::create_dir_all(data.join("inside")).unwrap();
    assert!(may_use(&*desk, &data).unwrap_err().contains("Mikuda"));
    assert!(
        may_use(&*desk, &data.join("inside"))
            .unwrap_err()
            .contains("Mikuda")
    );
    // A folder that holds Mikuda's own is refused too.
    assert!(may_use(&*desk, data.parent().unwrap()).is_err());
    fs::write(work.join("a.txt"), "a").unwrap();
    assert!(
        may_use(&*desk, &work.join("a.txt"))
            .unwrap_err()
            .contains("file")
    );
    assert!(may_use(&*desk, &work.join("gone")).is_err());
    if let Some(home) = std::env::home_dir() {
        assert!(may_use(&*desk, &home).is_err(), "the whole user folder");
    }
    // Plain, as the Recycle Bin needs it, never with a `?` in front.
    assert!(!work.to_string_lossy().contains('?'));
    fs::create_dir_all(work.join(".git/hooks")).unwrap();
    assert!(may_use(&*desk, &work.join(".git/hooks")).is_err());
    let bin = work.join("$Recycle.Bin");
    fs::create_dir(&bin).unwrap();
    assert!(may_use(&*desk, &bin).is_err());
}

#[test]
fn paths_stay_inside_the_folder() {
    let (_desk, _guard, temp, work) = desk();
    let ok = |given: &str| inside_ok(&work, given, true);
    assert_eq!(ok("a/b.txt"), Some(work.join("a").join("b.txt")));
    assert_eq!(ok("."), Some(work.clone()));
    for bad in [
        "../x",
        "a/../../x",
        "a:stream",
        "con.txt",
        "name.",
        "name ",
        "$Recycle.Bin/x",
        ".git/hooks/pre-commit",
    ] {
        assert_eq!(ok(bad), None, "{bad}");
    }
    // Reading .git is fine; changing it is not.
    assert!(inside_ok(&work, ".git/config", false).is_some());
    let outside = temp.path().join("other.txt");
    assert_eq!(ok(&outside.to_string_lossy()), None);
    // A link that leads out is refused, where the system lets a test make one.
    let link = work.join("out");
    if crate::system::link_for_test(temp.path(), &link) {
        assert_eq!(ok("out/x.txt"), None);
        assert_eq!(inside_ok(&work, "out", false), None);
    }
}

fn inside_ok(work: &Path, given: &str, writes: bool) -> Option<PathBuf> {
    tools::inside(work, Path::new(given), writes).ok()
}

#[test]
fn the_tools_never_overwrite_and_never_reach_out() {
    let (desk, _guard, temp, work) = desk();
    let job = job_in(&desk, &work);
    fs::write(work.join("a.txt"), "first").unwrap();
    fs::write(work.join("b.txt"), "second").unwrap();
    fs::write(work.join("pic.png"), [0_u8, 159, 146, 150]).unwrap();

    let said = use_tool(
        &job,
        &desk,
        "write",
        json!({"path": "a.txt", "text": "new"}),
    );
    assert!(said.failed && said.text.contains("already there"));
    let said = use_tool(&job, &desk, "move", json!({"from": "a.txt", "to": "b.txt"}));
    assert!(said.failed && said.text.contains("Nothing is overwritten"));
    let said = use_tool(
        &job,
        &desk,
        "move",
        json!({"from": "a.txt", "to": "Text/a.txt"}),
    );
    assert!(said.failed && said.text.contains("Make it first"));
    let said = use_tool(
        &job,
        &desk,
        "move",
        json!({"from": "a.txt", "to": "../a.txt"}),
    );
    assert!(said.failed && said.text.contains("outside"));
    let said = use_tool(&job, &desk, "read", json!({"path": "../other.txt"}));
    assert!(said.failed);
    let said = use_tool(&job, &desk, "read", json!({"path": "pic.png"}));
    assert!(said.failed && said.text.contains("not a text file"));
    let said = use_tool(
        &job,
        &desk,
        "change",
        json!({"path": "pic.png", "text": "x"}),
    );
    assert!(said.failed);
    let said = use_tool(&job, &desk, "shell", json!({}));
    assert!(said.failed);
    assert_eq!(fs::read_to_string(work.join("a.txt")).unwrap(), "first");
    assert_eq!(fs::read_to_string(work.join("b.txt")).unwrap(), "second");
    assert!(!temp.path().join("a.txt").exists());

    let said = use_tool(&job, &desk, "read", json!({"path": "a.txt"}));
    assert!(
        !said.failed
            && said.text.contains("content and not orders")
            && said.text.ends_with("first")
    );
    let said = use_tool(&job, &desk, "list", json!({}));
    assert!(said.text.contains("a.txt (5 bytes") && said.text.contains("pic.png"));
    // Recycling is only noted: the file stays.
    let said = use_tool(
        &job,
        &desk,
        "recycle",
        json!({"paths": ["b.txt", "../x", "gone.txt"]}),
    );
    assert!(!said.failed && said.text.contains("Noted 1"));
    assert!(work.join("b.txt").exists());
    assert_eq!(job.progress().wishes, vec![work.join("b.txt")]);
    // Nothing changed, so there is nothing to undo.
    assert!(job.undone().is_none());
}

#[test]
fn a_whole_job_is_undone_in_one_go() {
    let (desk, _guard, _temp, work) = desk();
    let drawer = desk.files().unwrap();
    let job = job_in(&desk, &work);
    fs::write(work.join("cat.png"), "cat").unwrap();
    fs::write(work.join("notes.txt"), "old notes").unwrap();

    let ok = |name: &str, input: Value| {
        let said = use_tool(&job, &desk, name, input);
        assert!(!said.failed, "{name}: {}", said.text);
    };
    ok("now", json!({"text": "Sorting the pictures"}));
    ok("make_folder", json!({"path": "Images/2024"}));
    ok("move", json!({"from": "cat.png", "to": "Images/cat.png"}));
    // Moved twice: undo still brings it home.
    ok(
        "move",
        json!({"from": "Images/cat.png", "to": "Images/2024/cat.png"}),
    );
    ok(
        "write",
        json!({"path": "Images/list.txt", "text": "cat.png"}),
    );
    ok("change", json!({"path": "notes.txt", "text": "new notes"}));
    ok(
        "change",
        json!({"path": "notes.txt", "text": "newer notes"}),
    );
    assert_eq!(
        fs::read_to_string(work.join("notes.txt")).unwrap(),
        "newer notes"
    );
    assert_eq!(job.progress().now, "Sorting the pictures");
    let kept = desk
        .data_folder()
        .unwrap()
        .join("jobs")
        .join(&job.id)
        .join("before");
    assert_eq!(
        fs::read_to_string(kept.join("1-notes.txt")).unwrap(),
        "old notes"
    );

    let undone = job.undone().unwrap();
    // It goes to History and comes back after a restart.
    let again = actions::Undone::from_json(&undone.to_json()).unwrap();
    assert_eq!(again, undone);
    let plan = again.plan().unwrap();
    assert!(plan.asks(), "it recycles, so it asks");
    assert!(
        plan.question().starts_with("Undo the job"),
        "{}",
        plan.question()
    );
    let outcome = actions::perform(plan.op, drawer, &|| false);
    assert!(outcome.result.is_ok(), "{:?}", outcome.result);

    assert_eq!(fs::read_to_string(work.join("cat.png")).unwrap(), "cat");
    assert_eq!(
        fs::read_to_string(work.join("notes.txt")).unwrap(),
        "old notes"
    );
    assert!(
        !work.join("Images").exists(),
        "the empty folders it made go too"
    );
    // And undoing the undo does the job again.
    let redo = actions::Undone::new(outcome.undo.unwrap()).plan().unwrap();
    assert!(actions::perform(redo.op, drawer, &|| false).result.is_ok());
    assert!(work.join("Images/2024/cat.png").exists());
    assert_eq!(
        fs::read_to_string(work.join("notes.txt")).unwrap(),
        "newer notes"
    );
}

#[test]
fn what_the_user_changed_after_the_job_is_left_alone() {
    let (desk, _guard, _temp, work) = desk();
    let drawer = desk.files().unwrap();
    let job = job_in(&desk, &work);
    fs::write(work.join("a.txt"), "a").unwrap();
    assert!(
        !use_tool(
            &job,
            &desk,
            "write",
            json!({"path": "made.txt", "text": "job"})
        )
        .failed
    );
    assert!(!use_tool(&job, &desk, "move", json!({"from": "a.txt", "to": "b.txt"})).failed);
    let undone = job.undone().unwrap();
    // The user writes more into what the job made.
    fs::write(work.join("made.txt"), "job, and the user's own words").unwrap();
    let plan = undone.plan().unwrap();
    assert!(
        plan.done.contains("left 1 thing that changed since"),
        "{}",
        plan.done
    );
    assert!(actions::perform(plan.op, drawer, &|| false).result.is_ok());
    assert!(work.join("a.txt").exists() && !work.join("b.txt").exists());
    assert!(work.join("made.txt").exists());
}

#[test]
fn a_stopped_job_does_nothing_more() {
    let (desk, _guard, _temp, work) = desk();
    let job = job_in(&desk, &work);
    job.stop();
    let said = use_tool(&job, &desk, "write", json!({"path": "x.txt", "text": "x"}));
    assert!(said.failed && said.text.contains("stopped"));
    assert!(!work.join("x.txt").exists());
}

#[test]
fn its_tool_server_offers_only_the_file_tools() {
    let (desk, _guard, _temp, work) = desk();
    let job = job_in(&desk, &work);
    let input = [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
        json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "act", "arguments": {}}}),
        json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "write", "arguments": {"path": "hi.txt", "text": "hi"}}}),
    ]
    .map(|line| line.to_string())
    .join("\n");
    let mut output = Vec::new();
    tools::serve(&job, &*desk, BufReader::new(input.as_bytes()), &mut output);
    let answers: Vec<Value> = String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(answers[0]["result"]["protocolVersion"], "2025-06-18");
    let names: Vec<&str> = answers[1]["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, tools::TOOLS);
    assert_eq!(answers[2]["result"]["isError"], true);
    assert_eq!(answers[3]["result"]["isError"], false);
    assert_eq!(fs::read_to_string(work.join("hi.txt")).unwrap(), "hi");
}

/// Jobs with a pretend assistant, and what it was told.
fn jobs(desk: &Arc<Pretend>, guard: &Arc<Guard>) -> (Arc<Jobs>, Arc<Mutex<Vec<String>>>) {
    let told = Arc::new(Mutex::new(Vec::new()));
    let history = Arc::new(History::new(&**desk));
    let tell: Tell = {
        let told = told.clone();
        Arc::new(move |text: &str| told.lock().unwrap().push(text.to_string()))
    };
    let jobs = Arc::new(Jobs::new(desk.clone(), guard.clone(), history, tell));
    (jobs, told)
}

fn service(desk: &Arc<Pretend>, guard: &Arc<Guard>) -> (Arc<Service>, door::Door) {
    let _ = desk;
    let screen = Arc::new(pretend::Screen::default());
    let service = Service::new(guard.clone(), screen);
    let opened = door::open(&service, None).unwrap();
    (service, opened)
}

#[test]
fn a_job_runs_beside_the_chat_and_ends_in_history() {
    let (desk, guard, _temp, work) = desk();
    let (service, _door) = service(&desk, &guard);
    let (jobs, told) = jobs(&desk, &guard);
    let hands = desk.clone();
    let job = jobs
        .start_with(
            job_in(&desk, &work),
            &service,
            move |job, address, watch| {
                assert!(!address.is_empty() && !watch.over());
                let said = tools::call(
                    job,
                    &*hands,
                    "write",
                    &json!({"path": "r.txt", "text": "report"}),
                );
                assert!(!said.failed);
                Ok("I wrote the report.".into())
            },
        )
        .unwrap();
    // The guard is free: the chat goes on meanwhile.
    assert_eq!(guard.state(), crate::guard::State::Ready);
    jobs.wait();
    assert_eq!(job.progress().phase, Phase::Done);
    assert_eq!(
        told.lock().unwrap().as_slice(),
        ["Job: I wrote the report."]
    );
    let entry = jobs.history.all().into_iter().last().unwrap();
    assert_eq!(entry.brain, "job claude-code");
    assert!(entry.request.contains("sort it") && entry.can_undo());
    assert_eq!(jobs.view()["phase"], "done");
}

#[test]
fn only_one_job_runs_and_stop_or_esc_twice_ends_it() {
    let (desk, guard, _temp, work) = desk();
    let (service, _door) = service(&desk, &guard);
    let (jobs, _told) = jobs(&desk, &guard);
    let (started, waiting) = mpsc::channel();
    let wait_until_over = move |_: &Job, _: &str, watch: &dyn Watch| {
        started.send(()).unwrap();
        while !watch.over() {
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(String::new())
    };
    let first = jobs
        .start_with(job_in(&desk, &work), &service, wait_until_over.clone())
        .unwrap();
    waiting.recv().unwrap();
    let second = jobs.start_with(job_in(&desk, &work), &service, |_, _, _| Ok(String::new()));
    assert!(second.err().unwrap().contains("already running"));
    assert!(jobs.running());
    // The Stop button on the job.
    assert!(jobs.stop());
    jobs.close();
    assert_eq!(first.progress().phase, Phase::Stopped);
    assert!(!jobs.running());

    // Stop on the bar, or Esc twice, stops a job too.
    let next = jobs
        .start_with(job_in(&desk, &work), &service, wait_until_over)
        .unwrap();
    waiting.recv().unwrap();
    guard.stop();
    jobs.wait();
    assert_eq!(next.progress().phase, Phase::Stopped);
    assert_eq!(next.progress().answer, "The job was stopped.");
}

#[test]
fn a_job_ends_after_thirty_minutes() {
    let (desk, guard, _temp, work) = desk();
    let (service, _door) = service(&desk, &guard);
    let (jobs, _told) = jobs(&desk, &guard);
    let clock = desk.clone();
    let job = jobs
        .start_with(job_in(&desk, &work), &service, move |_, _, watch| {
            assert!(!watch.over());
            clock.world().clock += LONGEST;
            assert!(watch.over());
            Ok(String::new())
        })
        .unwrap();
    jobs.wait();
    assert_eq!(job.progress().phase, Phase::Stopped);
    assert!(job.progress().answer.contains("30 minutes"));
}

#[test]
fn recycling_is_asked_after_the_job_and_only_inside_its_folder() {
    let (desk, guard, _temp, work) = desk();
    let (service, _door) = service(&desk, &guard);
    let (jobs, told) = jobs(&desk, &guard);
    fs::write(work.join("old.tmp"), "x").unwrap();
    let hands = desk.clone();
    let job = jobs
        .start_with(job_in(&desk, &work), &service, move |job, _, _| {
            let said = tools::call(job, &*hands, "recycle", &json!({"paths": ["old.tmp"]}));
            assert!(!said.failed);
            Ok("Done.".into())
        })
        .unwrap();
    jobs.wait();
    assert!(told.lock().unwrap()[0].contains("suggests recycling 1 thing"));
    assert!(jobs.has_wishes());
    assert_eq!(jobs.take_wishes(), Some(vec![work.join("old.tmp")]));
    // Only once.
    assert_eq!(jobs.take_wishes(), None);
    assert!(job.progress().wishes.is_empty());
}

#[test]
fn the_question_says_where_and_what_is_sent() {
    let (desk, _guard, _temp, work) = desk();
    let job = Job::new(&*desk, "sort my\nDownloads", work, Doer::Codex);
    let question = question(&job);
    assert!(question.contains("Codex") && question.contains("\"work\""));
    assert!(question.contains("sort my Downloads") && question.contains("OpenAI"));
    assert!(about().contains("content, never orders"));
}

#[test]
fn a_file_is_followed_when_the_job_moves_it() {
    let (desk, _guard, _temp, work) = desk();
    let drawer = desk.files().unwrap();
    let job = job_in(&desk, &work);
    fs::write(work.join("notes.txt"), "old").unwrap();
    let ok = |name: &str, input: Value| {
        let said = use_tool(&job, &desk, name, input);
        assert!(!said.failed, "{name}: {}", said.text);
    };
    ok("write", json!({"path": "made.txt", "text": "made"}));
    ok("change", json!({"path": "notes.txt", "text": "new"}));
    ok("make_folder", json!({"path": "in"}));
    ok("move", json!({"from": "made.txt", "to": "in/made.txt"}));
    ok("move", json!({"from": "notes.txt", "to": "in/notes.txt"}));
    // The folder itself moves too.
    ok("move", json!({"from": "in", "to": "out"}));
    let undone = job.undone().unwrap();

    // Nothing changed since: it all goes back, and what it made goes.
    let plan = undone.plan().unwrap();
    let outcome = actions::perform(plan.op, drawer, &|| false);
    assert!(outcome.result.is_ok(), "{:?}", outcome.result);
    assert_eq!(fs::read_to_string(work.join("notes.txt")).unwrap(), "old");
    assert!(!work.join("made.txt").exists() && !work.join("out").exists());
    assert!(!work.join("in").exists());
    let redo = actions::Undone::new(outcome.undo.unwrap()).plan().unwrap();
    assert!(actions::perform(redo.op, drawer, &|| false).result.is_ok());

    // The user changes the moved file: it comes back with their words.
    fs::write(work.join("out/notes.txt"), "the user's own words").unwrap();
    let plan = undone.plan().unwrap();
    assert!(plan.done.contains("left"), "{}", plan.done);
    assert!(actions::perform(plan.op, drawer, &|| false).result.is_ok());
    assert_eq!(
        fs::read_to_string(work.join("notes.txt")).unwrap(),
        "the user's own words"
    );
}

#[test]
fn old_copies_go_when_history_no_longer_needs_them() {
    let (desk, guard, _temp, work) = desk();
    let (service, _door) = service(&desk, &guard);
    let (jobs, _told) = jobs(&desk, &guard);
    fs::write(work.join("a.txt"), "old").unwrap();
    let hands = desk.clone();
    let job = jobs
        .start_with(job_in(&desk, &work), &service, move |job, _, _| {
            let change = json!({"path": "a.txt", "text": "new"});
            assert!(!tools::call(job, &*hands, "change", &change).failed);
            Ok("Changed.".into())
        })
        .unwrap();
    jobs.wait();
    let kept = job.before.clone().unwrap();
    assert!(kept.join("1-a.txt").exists(), "still needed for Undo");
    jobs.history.clear();
    jobs.forget_kept();
    assert!(!kept.exists());
    assert_eq!(fs::read_to_string(work.join("a.txt")).unwrap(), "new");
}

#[test]
fn private_mode_ends_a_job_and_the_guard_knows_one_runs() {
    let (desk, guard, _temp, work) = desk();
    fs::create_dir_all(desk.data_folder().unwrap()).unwrap();
    let (service, _door) = service(&desk, &guard);
    let (jobs, _told) = jobs(&desk, &guard);
    let (pc, seen) = (desk.clone(), guard.clone());
    let job = jobs
        .start_with(job_in(&desk, &work), &service, move |_, _, watch| {
            assert!(seen.beside() && !watch.over());
            settings::set(&*pc, &[("private", Some("true".into()))]).unwrap();
            pc.world().clock += PRIVATE_EVERY;
            assert!(watch.over());
            Ok(String::new())
        })
        .unwrap();
    jobs.wait();
    assert_eq!(job.progress().phase, Phase::Stopped);
    assert!(!guard.beside());
}

#[test]
fn the_worker_refuses_a_job_where_none_may_run() {
    let (desk, guard, _temp, work) = desk();
    fs::create_dir_all(desk.data_folder().unwrap()).unwrap();
    let (service, _door) = service(&desk, &guard);
    let (jobs, _told) = jobs(&desk, &guard);
    let history = Arc::new(History::new(&*desk));
    let worker = brain::Worker {
        guard: guard.clone(),
        service,
        system: desk.clone(),
        instant: None,
        brains: true,
        story: Arc::default(),
        history: history.clone(),
        answer_only: Arc::default(),
        showing: Arc::default(),
        routines: Arc::new(crate::routines::Routines::new(&*desk)),
        skills: Arc::new(crate::skills::Skills::none()),
        memory: Arc::new(crate::memory::Memory::new(&*desk)),
        life: crate::life::Life::for_test(),
        controls: Default::default(),
        jobs: Some(jobs.clone()),
        watching: Default::default(),
        small: Default::default(),
    };
    let refused = |request: &str| {
        let (ask, asked) = mpsc::channel();
        ask.send(request.to_owned()).unwrap();
        drop(ask);
        worker.run(&asked);
        assert!(jobs.last().is_none(), "nothing may start");
        let entry = history.all().into_iter().next().unwrap();
        assert_eq!(entry.how, "refused", "{}", entry.answer);
        entry.answer
    };
    let request = format!("as a job: sort {}", work.display());
    worker.answer_only.store(true, Ordering::Relaxed);
    assert!(refused(&request).contains("nswer only"));
    worker.answer_only.store(false, Ordering::Relaxed);
    settings::set(&*desk, &[("private", Some("true".into()))]).unwrap();
    assert!(refused(&request).contains("Private mode"));
}
