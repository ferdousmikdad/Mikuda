//! Two pretend devices and a pretend line between them, in folders of the
//! test's own. The real cloud program is in between in `cloud/together.mjs`.

use std::{
    fs,
    path::Path,
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
};

use super::*;
use crate::{
    cloud::screen::Line,
    finder,
    pretend::{Drawer, Pretend},
    system::Launch,
};

const KEY: [u8; 32] = [7; 32];
const SESSION: [u8; 16] = [9; 16];

struct Wire {
    out: Sender<Vec<u8>>,
    into: Receiver<Vec<u8>>,
    /// It breaks after so many messages.
    lives: Option<usize>,
}

impl Line for Wire {
    fn send(&mut self, message: Vec<u8>) -> Result<(), String> {
        if let Some(lives) = &mut self.lives {
            *lives = lives.checked_sub(1).ok_or("broke")?;
        }
        self.out.send(message).map_err(|_| "gone".into())
    }

    fn next(&mut self) -> Result<Option<Vec<u8>>, String> {
        match self.into.recv_timeout(Duration::from_millis(2)) {
            Ok(message) => Ok(Some(message)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err("gone".into()),
        }
    }
}

fn wires(lives: Option<usize>) -> (Box<Wire>, Box<Wire>) {
    let ((out, far), (back, into)) = (channel(), channel());
    (
        Box::new(Wire {
            out,
            into,
            lives: None,
        }),
        Box::new(Wire {
            out: back,
            into: far,
            lives,
        }),
    )
}

/// A computer with its own folders.
fn computer(root: &Path, name: &str) -> Arc<Pretend> {
    let home = fs::canonicalize(root).unwrap().join(name);
    fs::create_dir_all(home.join("data")).unwrap();
    let desk = Pretend::new();
    {
        let mut world = desk.world();
        world.folder = Some(home.join("data"));
        world.drawer = Some(Drawer::kept(&home));
        world.search_folders = vec![home.clone()];
        world.bin_here = true;
        world.frozen = true;
    }
    Arc::new(desk)
}

fn home(desk: &Pretend) -> PathBuf {
    desk.search_folders().remove(0)
}

fn write(path: &Path, bytes: &[u8]) -> String {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
    path.to_str().unwrap().to_owned()
}

fn room() -> tempfile::TempDir {
    tempfile::Builder::new().prefix("bridge").tempdir().unwrap()
}

fn set(desk: &Pretend, all: &[(&str, &str)]) {
    let all: Vec<_> = all
        .iter()
        .map(|(name, value)| (*name, Some((*value).to_owned())))
        .collect();
    settings::set(desk, &all).unwrap();
}

/// The giving computer serves in a thread while `asks` runs here.
fn between<T>(
    gives: &Arc<Pretend>,
    asks: &Arc<Pretend>,
    lives: Option<usize>,
    over: &(dyn Fn() -> Option<&'static str> + Sync),
    test: impl FnOnce(&mut Pipe) -> T,
) -> (T, Vec<String>) {
    let (ours, theirs) = wires(lives);
    let told = Mutex::new(Vec::new());
    let done = thread::scope(|scope| {
        scope.spawn(|| {
            let never = || false;
            let mut pipe = Pipe::open(
                gives.clone(),
                theirs,
                Side::Give,
                KEY,
                SESSION,
                ANSWERS,
                &never,
            )
            .unwrap();
            let did = |did: Did| {
                let said = match did {
                    Did::Looks => "looks".into(),
                    Did::Gave(name) => format!("gave {name}"),
                    Did::Got(name) => format!("got {name}"),
                    Did::Moved(name) => format!("moved {name}"),
                    Did::Renamed(name, new) => format!("renamed {name} {new}"),
                    Did::Binned(name) => format!("binned {name}"),
                    Did::Opened(name) => format!("opened {name}"),
                    Did::Broke => "broke".into(),
                    Did::Gives { .. } | Did::Gets { .. } => return,
                };
                told.lock().unwrap().push(said);
            };
            Giver {
                system: &**gives,
                finder: None,
                over: &|| over(),
                did: &did,
            }
            .serve(&mut pipe);
        });
        let never = || false;
        let mut pipe =
            Pipe::open(asks.clone(), ours, Side::Ask, KEY, SESSION, ANSWERS, &never).unwrap();
        hello(&**asks, &mut pipe, &never).unwrap();
        test(&mut pipe)
    });
    (done, told.into_inner().unwrap())
}

fn say(desk: &Pretend, pipe: &mut Pipe, word: Value) -> Result<Value, String> {
    pipe.say(&word)?;
    answer(desk, pipe, &|| false)
}

fn names(said: &Value) -> Vec<&str> {
    let all = said["all"].as_array().unwrap().iter();
    all.map(|one| one["name"].as_str().unwrap()).collect()
}

#[test]
fn nothing_is_shared_at_first_and_only_the_chosen_folders_then() {
    let room = room();
    let desk = computer(room.path(), "pc");
    let root = home(&desk);
    let inside_ = write(&root.join("Work/invoice.pdf"), b"one");
    let outside = write(&root.join("Private/diary.txt"), b"two");
    let near = write(&root.join("Workshop/plan.txt"), b"three");
    assert!(Inside::now(&*desk).is_none() && !allowed(&*desk));
    let work = inside::folder(&*desk, root.join("Work").to_str().unwrap()).unwrap();
    set(
        &desk,
        &[(SHARE, "folders"), (FOLDERS, &json!([work]).to_string())],
    );
    let inside = Inside::now(&*desk).unwrap();
    assert!(inside.check(&inside_).is_ok());
    for no in [
        outside.as_str(),
        &near,
        root.to_str().unwrap(),
        &format!("{work}/../Private/diary.txt"),
        &format!("{work}/./../Private/diary.txt"),
        "Work/invoice.pdf",
        "",
        "/",
        &format!("{work}/nothing.pdf"),
        &format!("{inside_}\0.txt"),
    ] {
        assert_eq!(inside.check(no), Err(inside::NOT_SHARED.into()), "{no:?}");
    }
    // Private mode and the switch count at the next question.
    set(&desk, &[("private", "true")]);
    assert!(Inside::now(&*desk).is_none());
}

#[test]
fn a_link_leads_nowhere_else() {
    use crate::system::link_for_test as link;
    let room = room();
    let desk = computer(room.path(), "pc");
    let root = home(&desk);
    write(&root.join("Work/a.txt"), b"a");
    write(&root.join("Work/Deep/in.txt"), b"a");
    write(&root.join("Private/diary.txt"), b"two");
    let work = root.join("Work");
    if !link(&root.join("Private"), &work.join("door")) {
        return;
    }
    assert!(link(&root.join("Private/diary.txt"), &work.join("b.txt")));
    assert!(link(&work.join("Deep"), &work.join("inner")));
    let text = work.to_str().unwrap().to_owned();
    set(
        &desk,
        &[
            (SHARE, "folders"),
            (FOLDERS, &json!([text]).to_string()),
            (FULL, "true"),
        ],
    );
    let inside = Inside::now(&*desk).unwrap();
    for no in ["door", "door/diary.txt", "b.txt"] {
        assert!(inside.check(&format!("{text}/{no}")).is_err(), "{no}");
        assert!(inside.open(&format!("{text}/{no}")).is_err(), "{no}");
    }
    assert_eq!(
        names(&inside.list(&text).unwrap()),
        ["Deep", "a.txt", "inner"]
    );
    assert!(
        inside.change(&format!("{text}/inner")).is_err(),
        "not through a link"
    );
    assert!(inside.change(&format!("{text}/a.txt")).is_ok());
    // The folder itself was changed into a link later.
    fs::rename(&work, root.join("Old")).unwrap();
    assert!(link(&root.join("Private"), &work));
    let kept = Inside::now(&*desk).unwrap();
    assert!(
        kept.check(&format!("{text}/diary.txt")).is_err(),
        "a shared folder that became a link is not followed"
    );
}

#[test]
fn passwords_keys_and_guarded_folders_stay_also_when_all_is_shared() {
    let room = room();
    let desk = computer(room.path(), "pc");
    let root = home(&desk);
    set(&desk, &[(SHARE, "all"), (FULL, "true")]);
    let inside = Inside::now(&*desk).unwrap();
    for name in [
        "Docs/passwords.kdbx",
        "Docs/server.pem",
        ".ssh/id_rsa",
        "Docs/id_ed25519",
        "Docs/.env",
        "Docs/Passwords.csv",
        "Docs/wallet.dat",
        "AppData/x.txt",
        "Docs/logins.json",
        "Docs/Login Data",
        "data/settings.toml",
        "Docs/server.key",
    ] {
        let path = write(&root.join(name), b"secret");
        assert!(inside.open(&path).is_err(), "{name}");
    }
    let talk = write(&root.join("Docs/talk.key"), b"PK\x03\x04");
    assert!(inside.open(&talk).is_ok(), "Keynote");
    assert!(inside.open(&write(&root.join("Docs/a.txt"), b"a")).is_ok());
    assert!(
        inside.change(root.to_str().unwrap()).is_err(),
        "the shared folder itself"
    );
    assert!(inside.change(root.join("data").to_str().unwrap()).is_err());
    assert!(inside::folder(&*desk, root.join("data").to_str().unwrap()).is_err());
    assert!(inside::folder(&*desk, "Docs").is_err());
}

#[test]
fn a_name_over_the_line_is_only_a_name() {
    for (given, name) in [
        ("../../evil.sh", "_.._evil.sh"),
        ("C:\\Windows\\x.dll", "C__Windows_x.dll"),
        ("CON.txt", "_CON.txt"),
        ("com1", "_com1"),
        ("a\u{202e}fdp.exe", "a_fdp.exe"),
        ("...", "file"),
        ("", "file"),
        ("report. ", "report"),
        ("চালান.pdf", "চালান.pdf"),
        (".bashrc", "bashrc"),
    ] {
        assert_eq!(inside::name(given), name, "{given:?}");
    }
    assert!(inside::name(&"ক".repeat(300)).len() < 200);
    assert_eq!(inside::numbered("a.tar.gz", 2), "a.tar (2).gz");
    assert_eq!(inside::numbered("a", 3), "a (3)");
}

#[test]
fn a_big_file_comes_whole_and_never_replaces_one() {
    let room = room();
    let (pc, mac) = (computer(room.path(), "pc"), computer(room.path(), "mac"));
    let bytes: Vec<u8> = (0..3_000_001_u32).map(|n| (n % 251) as u8).collect();
    let path = write(&home(&pc).join("Work/film.mp4"), &bytes);
    set(&pc, &[(SHARE, "all")]);
    let never = || false;
    let last = Mutex::new(0);
    let (_, told) = between(&pc, &mac, None, &|| None, |pipe| {
        for name in ["film.mp4", "film (2).mp4"] {
            let told = |_: &str, done: u64, _: u64| *last.lock().unwrap() = done;
            let got = take(&*mac, pipe, ("pc", &path), &told, &never).unwrap();
            assert_eq!(got, name);
        }
    });
    assert_eq!(told, ["looks", "gave film.mp4", "gave film.mp4"]);
    assert_eq!(last.into_inner().unwrap(), bytes.len() as u64);
    let folder = home(&mac).join("Downloads").join(inbox::FOLDER);
    for name in ["film.mp4", "film (2).mp4"] {
        assert!(fs::read(folder.join(name)).unwrap() == bytes, "{name}");
    }
    assert_eq!(
        fs::read_dir(&folder).unwrap().count(),
        2,
        "nothing half is left"
    );
}

#[test]
fn a_broken_one_goes_on_where_it_stopped_and_a_changed_one_does_not() {
    let room = room();
    let (pc, mac) = (computer(room.path(), "pc"), computer(room.path(), "mac"));
    let bytes: Vec<u8> = (0..3_000_000_u32).map(|n| (n % 241) as u8).collect();
    let path = write(&home(&pc).join("film.mp4"), &bytes);
    set(&pc, &[(SHARE, "all")]);
    let never = || false;
    let first = Mutex::new(None);
    let tell = |_: &str, done: u64, _: u64| {
        first.lock().unwrap().get_or_insert(done);
    };
    let take = |pipe: &mut Pipe| take(&*mac, pipe, ("pc", &path), &tell, &never);
    // hello, about, read, and two pieces.
    let (broke, _) = between(&pc, &mac, Some(6), &|| None, take);
    assert_eq!(broke, Err(BROKE.into()));
    let half = first.lock().unwrap().take();
    assert_eq!(half, Some(PIECE as u64));
    let (done, _) = between(&pc, &mac, None, &|| None, take);
    assert_eq!(done.as_deref(), Ok("film.mp4"));
    assert!(
        first.lock().unwrap().unwrap() > PIECE as u64,
        "not from the start"
    );
    let folder = home(&mac).join("Downloads").join(inbox::FOLDER);
    assert!(fs::read(folder.join("film.mp4")).unwrap() == bytes);
    // What is here is not the beginning of it: never kept as if it were.
    let tag = "x";
    let mut coming = Coming::new(&*mac, "a.bin", 4, tag).unwrap();
    coming.piece(0, b"ab").unwrap();
    assert!(
        Coming::new(&*mac, "a.bin", 4, tag).is_err(),
        "one at a time"
    );
    drop(coming);
    let mut coming = Coming::new(&*mac, "a.bin", 4, tag).unwrap();
    assert_eq!(coming.at, 2);
    assert!(coming.piece(0, b"ab").is_err() && coming.piece(2, b"cde").is_err());
    coming.piece(2, b"XX").unwrap();
    let whole = sha2::Sha256::digest(b"abcd");
    let whole: String = whole.iter().map(|b| format!("{b:02x}")).collect();
    assert!(coming.done(&*mac, &whole).is_err());
    assert_eq!(Coming::new(&*mac, "a.bin", 4, tag).unwrap().at, 0);
    use sha2::Digest;
}

#[test]
fn one_can_be_sent_there_and_lands_in_the_one_folder() {
    let room = room();
    let (pc, mac) = (computer(room.path(), "pc"), computer(room.path(), "mac"));
    let bytes = vec![5_u8; 1_200_000];
    let path = home(&mac).join("photo.jpg");
    write(&path, &bytes);
    set(&pc, &[(SHARE, "folders")]);
    let (never, quiet) = (|| false, |_: &str, _: u64, _: u64| {});
    let (_, told) = between(&pc, &mac, None, &|| None, |pipe| {
        assert_eq!(
            put(&*mac, pipe, ("mac", &path), &quiet, &never).unwrap(),
            "photo.jpg"
        );
        let word = json!({"op": "put", "name": "../../x.txt", "size": 0, "tag": "t"});
        assert_eq!(say(&mac, pipe, word).unwrap()["from"], 0);
        let sum = super::super::mark("");
        let said = say(&mac, pipe, json!({"end": 0, "sum": sum})).unwrap();
        assert_eq!(said["done"], "_.._x.txt");
        // No room.
        pc.world().free_space = Some(600_000_000);
        let word = json!({"op": "put", "name": "b", "size": 200_000_000, "tag": "t"});
        assert!(say(&mac, pipe, word).unwrap_err().contains("free space"));
    });
    assert_eq!(told, ["looks", "got photo.jpg", "got _.._x.txt"]);
    let folder = home(&pc).join("Downloads").join(inbox::FOLDER);
    assert!(fs::read(folder.join("photo.jpg")).unwrap() == bytes);
    assert!(pc.world().drawer.unwrap().opened.lock().unwrap().is_empty());
}

#[test]
fn only_full_control_changes_something_and_deleting_goes_to_the_bin() {
    let room = room();
    let (pc, mac) = (computer(room.path(), "pc"), computer(room.path(), "mac"));
    let root = home(&pc);
    let path = |name: &str| root.join(name).to_str().unwrap().to_owned();
    for name in ["Work/a.txt", "Work/b.txt", "Work/run.exe", "Other/a.txt"] {
        write(&root.join(name), b"x");
    }
    pc.world().apps = vec![("paint".into(), Launch::App("Paint".into()))];
    set(&pc, &[(SHARE, "all")]);
    let (_, told) = between(&pc, &mac, None, &|| None, |pipe| {
        let mut go = |word: Value| say(&mac, pipe, word);
        for op in ["move", "rename", "bin", "open"] {
            let word =
                json!({"op": op, "path": path("Work/a.txt"), "to": path("Other"), "name": "z"});
            assert!(go(word).unwrap_err().contains("Full control"), "{op}");
        }
        assert!(go(json!({"op": "app", "name": "paint"})).is_err());
        set(&pc, &[(FULL, "true")]);
        let over = json!({"op": "move", "path": path("Work/a.txt"), "to": path("Other")});
        assert!(go(over).unwrap_err().contains("there already"));
        go(json!({"op": "rename", "path": path("Work/a.txt"), "name": "c.txt"})).unwrap();
        go(json!({"op": "move", "path": path("Work/c.txt"), "to": path("Other")})).unwrap();
        for name in ["../c.txt", ".c", "x.pem", "a/b"] {
            let word = json!({"op": "rename", "path": path("Other/c.txt"), "name": name});
            assert!(go(word).is_err(), "{name}");
        }
        assert!(go(json!({"op": "open", "path": path("Work/run.exe")})).is_err());
        go(json!({"op": "open", "path": path("Work/b.txt")})).unwrap();
        go(json!({"op": "app", "name": "Paint"})).unwrap();
        go(json!({"op": "bin", "path": path("Work/b.txt")})).unwrap();
        pc.world().bin_here = false;
        assert!(go(json!({"op": "bin", "path": path("Other/a.txt")})).is_err());
        assert!(go(json!({"op": "what"})).is_err());
    });
    assert_eq!(
        told,
        [
            "looks",
            "renamed a.txt c.txt",
            "moved c.txt",
            "opened b.txt",
            "opened paint",
            "binned b.txt"
        ]
    );
    assert!(root.join("Other/c.txt").exists() && root.join("Other/a.txt").exists());
    assert!(!root.join("Work/b.txt").exists());
}

#[test]
fn stop_and_the_switch_end_it_on_the_giving_side() {
    let room = room();
    let (pc, mac) = (computer(room.path(), "pc"), computer(room.path(), "mac"));
    let path = write(&home(&pc).join("film.mp4"), &vec![1; 9_000_000]);
    set(&pc, &[(SHARE, "all")]);
    let (never, stop) = (|| false, AtomicBool::new(false));
    let over = || {
        stop.load(Ordering::Relaxed)
            .then_some("Stopped on that computer.")
    };
    let (why, told) = between(&pc, &mac, None, &over, |pipe| {
        let tell = |_: &str, _: u64, _: u64| stop.store(true, Ordering::Relaxed);
        take(&*mac, pipe, ("pc", &path), &tell, &never)
    });
    assert_eq!(why, Err("Stopped on that computer.".into()));
    assert_eq!(told, ["looks", "broke"]);
    // Stopped by the one who asked: nothing half is left, and it can ask on.
    let (_, _) = between(&pc, &mac, None, &|| None, |pipe| {
        let asked = AtomicBool::new(false);
        let tell = |_: &str, _: u64, _: u64| asked.store(true, Ordering::Relaxed);
        let stop = || asked.load(Ordering::Relaxed);
        assert_eq!(
            take(&*mac, pipe, ("pc", &path), &tell, &stop),
            Err(STOPPED.into())
        );
    });
    let folder = home(&mac).join("Downloads").join(inbox::FOLDER);
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
    let ((), _) = between(&pc, &mac, None, &|| None, |pipe| {
        settings::set(&*pc, &[(SHARE, None)]).unwrap();
        let said = say(&mac, pipe, json!({"op": "list", "path": home(&pc)}));
        assert!(said.unwrap_err().contains("switched off"));
    });
}

#[test]
fn in_the_same_network_it_comes_straight() {
    for (door_at_pc, door_at_mac) in [(true, false), (false, true), (true, true), (false, false)] {
        let room = room();
        let (pc, mac) = (computer(room.path(), "pc"), computer(room.path(), "mac"));
        let here = Some(std::net::Ipv4Addr::LOCALHOST.into());
        pc.world().near = here.filter(|_| door_at_pc);
        mac.world().near = here.filter(|_| door_at_mac);
        let bytes = vec![3_u8; 1_300_000];
        let path = write(&home(&pc).join("a.bin"), &bytes);
        set(&pc, &[(SHARE, "all")]);
        let (never, quiet) = (|| false, |_: &str, _: u64, _: u64| {});
        between(&pc, &mac, None, &|| None, |pipe| {
            assert_eq!(pipe.is_near(), door_at_pc || door_at_mac);
            take(&*mac, pipe, ("pc", &path), &quiet, &never).unwrap();
        });
        let file = home(&mac)
            .join("Downloads")
            .join(inbox::FOLDER)
            .join("a.bin");
        assert!(fs::read(file).unwrap() == bytes);
    }
}

#[test]
fn an_old_errand_played_again_or_another_key_opens_nothing() {
    let room = room();
    let pc = computer(room.path(), "pc");
    let never = || false;
    // What the asking side said once, seen by the cloud.
    let mut kept = Vec::new();
    for turn in 0..2 {
        let (mut cloud, theirs) = wires(None);
        let give = {
            let pc = pc.clone();
            thread::spawn(move || {
                let mut pipe =
                    Pipe::open(pc, theirs, Side::Give, KEY, SESSION, ANSWERS, &|| false).unwrap();
                loop {
                    match pipe.next() {
                        Ok(Some(Said::Word(word))) => return Ok(word),
                        Ok(_) => {}
                        Err(why) => return Err(why),
                    }
                }
            })
        };
        let here = loop {
            if let Some(here) = cloud.next().unwrap() {
                break here;
            }
        };
        if turn == 0 {
            let (ours, mut between) = wires(None);
            between.send(here).unwrap();
            let mut pipe =
                Pipe::open(pc.clone(), ours, Side::Ask, KEY, SESSION, ANSWERS, &never).unwrap();
            pipe.say(&json!({"op": "bin"})).unwrap();
            kept = between.next().unwrap().unwrap();
        }
        cloud.send(kept.clone()).unwrap();
        let heard = give.join().unwrap();
        assert_eq!(heard.is_ok(), turn == 0, "{heard:?}");
    }
    let (mut cloud, ours) = wires(None);
    cloud.send(vec![1; 90]).unwrap();
    assert!(Pipe::open(pc, ours, Side::Ask, [8; 32], SESSION, ANSWERS, &never).is_err());
}

#[test]
fn a_name_is_found_only_where_it_is_shared() {
    let room = room();
    let desk = computer(room.path(), "pc");
    let root = home(&desk);
    for name in [
        "Work/Deep/Invoice May.pdf",
        "Private/invoice.pdf",
        "Work/.old/invoice.pdf",
        "Work/note.txt",
    ] {
        write(&root.join(name), b"x");
    }
    let work = root.join("Work").to_str().unwrap().to_owned();
    set(
        &desk,
        &[(SHARE, "folders"), (FOLDERS, &json!([work]).to_string())],
    );
    let inside = Inside::now(&*desk).unwrap();
    let query = finder::asked("search my files for the invoice pdf").unwrap();
    assert_eq!(
        names(&inside.find(&*desk, None, &query)),
        ["Invoice May.pdf"]
    );
    let list = Finder::default();
    assert_eq!(
        names(&inside.find(&*desk, Some(&list), &query)),
        ["Invoice May.pdf"]
    );
    list.refresh(&*desk, &|| false);
    assert_eq!(
        names(&inside.find(&*desk, Some(&list), &query)),
        ["Invoice May.pdf"]
    );
    let up = inside.list(&format!("{work}/Deep")).unwrap();
    assert_eq!(up["up"], work.as_str());
    assert_eq!(
        inside.list(&work).unwrap()["up"],
        Value::Null,
        "not out of it"
    );
}

#[test]
fn who_asks_is_read_with_care() {
    let hex = |long| "a".repeat(long);
    let one = |kind: &str, session: &str, key: &str| {
        Asked::all(
            &json!([{"session": session, "device": "d", "name": "X", "kind": kind, "key": key}]),
        )
        .len()
    };
    assert_eq!(one("mac", &hex(32), ""), 1);
    assert_eq!(one("phone", &hex(32), &hex(16)), 1);
    assert_eq!(one("phone", &hex(32), ""), 0, "a phone shows its own key");
    assert_eq!(one("mac", "../x", ""), 0);
    assert!(Asked::all(&Value::Null).is_empty());
}
