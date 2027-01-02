//! The side whose files they are. It answers one question after the other,
//! and looks at the switches anew for each (`safety.md` 12zj).

use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::Duration,
};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{
    STOPPED,
    inbox::Coming,
    inside::{self, Inside, NOT_SHARED},
    pipe::{PIECE, Pipe, Said},
};
use crate::{finder::Finder, system::System};

/// So much may be on its way: the line stays full, and Stop is quick.
const AHEAD: u64 = 4 * PIECE as u64;
/// No word for so long: nobody is there any more.
const QUIET: Duration = Duration::from_secs(120);
const STILL: Duration = Duration::from_secs(2);
const WORK: &str = "That did not work there.";

/// What happened, for the history and the chat.
pub enum Did<'a> {
    /// It looks at the files.
    Looks,
    Gives {
        name: &'a str,
        done: u64,
        size: u64,
    },
    Gets {
        name: &'a str,
        done: u64,
        size: u64,
    },
    Gave(&'a str),
    Got(&'a str),
    Moved(&'a str),
    Renamed(&'a str, &'a str),
    Binned(&'a str),
    Opened(&'a str),
    Broke,
}

pub struct Giver<'a> {
    pub system: &'a dyn System,
    pub finder: Option<&'a Finder>,
    /// Why it must end now, if it must.
    pub over: &'a dyn Fn() -> Option<&'static str>,
    pub did: &'a dyn Fn(Did),
}

fn last(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

fn hex(sum: impl AsRef<[u8]>) -> String {
    sum.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

impl Giver<'_> {
    /// Until the other side goes, or it is ended here.
    pub fn serve(&self, pipe: &mut Pipe) {
        let mut heard = self.system.now();
        loop {
            if let Some(why) = (self.over)() {
                let _ = pipe.say(&json!({ "over": why }));
                return;
            }
            match pipe.next() {
                // What was still on its way when a file ended.
                Ok(Some(Said::Word(word))) if word["op"].is_null() => {}
                Ok(Some(Said::Word(word))) => {
                    let done = self.answer(pipe, &word);
                    heard = self.system.now();
                    if done.is_err() {
                        return;
                    }
                }
                // A piece that was on its way when its file ended.
                Ok(Some(Said::Piece(..))) => {}
                Ok(None) if self.system.now().saturating_sub(heard) > QUIET => return,
                Ok(None) => {}
                Err(_) => return,
            }
        }
    }

    /// An error only when the line is broken or it is over.
    fn answer(&self, pipe: &mut Pipe, word: &Value) -> Result<(), String> {
        let text = |name: &str| word[name].as_str().unwrap_or_default();
        let Some(inside) = Inside::now(self.system) else {
            return pipe.say(&json!({"no": "It was switched off there."}));
        };
        let said = match text("op") {
            "hello" => {
                let door = text("door");
                let near = !door.is_empty() && pipe.go(door);
                let door = (door.is_empty() && !near).then(|| pipe.door()).flatten();
                (self.did)(Did::Looks);
                Ok(json!({"hi": 1, "roots": inside.roots(), "all": inside.all,
                          "full": inside.full, "door": door}))
            }
            "list" => inside.list(text("path")),
            "find" => {
                match crate::finder::asked(&format!("search my files for {}", text("what"))) {
                    Some(query) => Ok(inside.find(self.system, self.finder, &query)),
                    None => Err("Say a part of its name.".into()),
                }
            }
            "about" => inside.open(text("path")).map(
                |(path, _, size, time)| json!({"name": last(&path), "size": size, "time": time}),
            ),
            "read" => match inside.open(text("path")) {
                Ok(open) => return self.give(pipe, open, word),
                Err(why) => Err(why),
            },
            "put" => return self.get(pipe, word),
            "move" | "rename" | "bin" | "open" => self.change(&inside, word),
            "app" => self.app(&inside, text("name")),
            _ => Err("This Mikuda is older and cannot do that.".into()),
        };
        pipe.say(&said.unwrap_or_else(|why| json!({ "no": why })))
    }

    fn give(
        &self,
        pipe: &mut Pipe,
        (path, mut file, size, time): (PathBuf, File, u64, u64),
        word: &Value,
    ) -> Result<(), String> {
        let name = last(&path);
        let same = word["size"] == size && word["time"] == time;
        let from = word["from"].as_u64().filter(|from| same && *from <= size);
        let from = from.unwrap_or(0);
        pipe.say(&json!({"size": size, "time": time, "name": name, "from": from}))?;
        let (mut sum, mut at, mut got) = (Sha256::new(), 0_u64, from);
        let mut piece = vec![0; PIECE];
        let mut told = self.system.now();
        let mut heard = told;
        loop {
            if let Some(why) = (self.over)() {
                (self.did)(Did::Broke);
                let _ = pipe.say(&json!({ "over": why }));
                return Err(STOPPED.into());
            }
            let now = self.system.now();
            match pipe.next() {
                Ok(Some(Said::Word(word))) => {
                    heard = now;
                    got = got.max(word["got"].as_u64().unwrap_or(0));
                    if word["enough"] == true {
                        (self.did)(Did::Broke);
                        return pipe.say(&json!({"no": STOPPED}));
                    }
                    (self.did)(Did::Gives {
                        name: &name,
                        done: got.min(size),
                        size,
                    });
                }
                Ok(_) => {}
                Err(why) => {
                    (self.did)(Did::Broke);
                    return Err(why);
                }
            }
            if at < size && at < got + AHEAD {
                let want = usize::try_from(size - at).map_or(PIECE, |left| left.min(PIECE));
                if file.read_exact(&mut piece[..want]).is_err() {
                    (self.did)(Did::Broke);
                    return pipe.say(&json!({"no": "The file changed meanwhile."}));
                }
                sum.update(&piece[..want]);
                // What the other side has already is only counted.
                let (begins, ends) = (at, at + want as u64);
                if ends > from {
                    let skip = usize::try_from(from.saturating_sub(begins)).unwrap_or(0);
                    pipe.piece(begins + skip as u64, &piece[skip..want])?;
                } else if now.saturating_sub(told) > STILL {
                    told = now;
                    pipe.say(&json!({"still": true}))?;
                }
                at = ends;
                if at < size {
                    continue;
                }
            }
            if at == size {
                // It may have been written to while it was read.
                let after = file.metadata().map(|data| data.len());
                let after = after.ok().filter(|after| *after == size);
                if after.is_none() {
                    (self.did)(Did::Broke);
                    return pipe.say(&json!({"no": "The file changed meanwhile."}));
                }
                pipe.say(&json!({"end": size, "sum": hex(sum.finalize())}))?;
                (self.did)(Did::Gave(&name));
                return Ok(());
            }
            if now.saturating_sub(heard) > QUIET {
                (self.did)(Did::Broke);
                return Err(super::pipe::BROKE.into());
            }
        }
    }

    /// A file comes: always into the one folder for it.
    fn get(&self, pipe: &mut Pipe, word: &Value) -> Result<(), String> {
        let name = inside::name(word["name"].as_str().unwrap_or_default());
        let size = word["size"].as_u64().unwrap_or(0);
        let tag = word["tag"].as_str().unwrap_or_default();
        let mut coming = match Coming::new(self.system, &name, size, tag) {
            Ok(coming) => coming,
            Err(why) => return pipe.say(&json!({ "no": why })),
        };
        pipe.say(&json!({"from": coming.at}))?;
        let mut heard = self.system.now();
        loop {
            if let Some(why) = (self.over)() {
                (self.did)(Did::Broke);
                let _ = pipe.say(&json!({ "over": why }));
                return Err(STOPPED.into());
            }
            let now = self.system.now();
            let said = pipe.next().inspect_err(|_| (self.did)(Did::Broke))?;
            if said.is_some() {
                heard = now;
            }
            match said {
                Some(Said::Piece(at, piece)) => {
                    if let Err(why) = coming.piece(at, &piece) {
                        (self.did)(Did::Broke);
                        return pipe.say(&json!({ "no": why }));
                    }
                    (self.did)(Did::Gets {
                        name: &name,
                        done: coming.at,
                        size,
                    });
                    pipe.say(&json!({"got": coming.at}))?;
                }
                Some(Said::Word(word)) if word["end"].is_u64() => {
                    let sum = word["sum"].as_str().unwrap_or_default();
                    let said = match coming.done(self.system, sum) {
                        Ok(file) => {
                            let name = last(&file);
                            (self.did)(Did::Got(&name));
                            json!({ "done": name })
                        }
                        Err(why) => {
                            (self.did)(Did::Broke);
                            json!({ "no": why })
                        }
                    };
                    return pipe.say(&said);
                }
                Some(Said::Word(word)) if word["enough"] == true => {
                    (self.did)(Did::Broke);
                    coming.drop_it();
                    return pipe.say(&json!({"no": STOPPED}));
                }
                Some(Said::Word(_)) => {}
                None if now.saturating_sub(heard) > QUIET => {
                    (self.did)(Did::Broke);
                    return Err(super::pipe::BROKE.into());
                }
                None => {}
            }
        }
    }

    // ---- With full control ----

    fn change(&self, inside: &Inside, word: &Value) -> Result<Value, String> {
        let text = |name: &str| word[name].as_str().unwrap_or_default();
        let files = self
            .system
            .files()
            .ok_or("That is not built on that system yet.")?;
        let path = inside.change(text("path"))?;
        let name = last(&path);
        match text("op") {
            "bin" => {
                if !self.system.recycle_bin_here(&path) {
                    return Err(
                        "There is no Recycle Bin for that file there, so I do not delete \
                                it."
                        .into(),
                    );
                }
                files.recycle(std::slice::from_ref(&path))?;
                (self.did)(Did::Binned(&name));
            }
            "open" => {
                if !inside::opens(&path) {
                    return Err("I do not open that kind of file from here.".into());
                }
                files.open(&path)?;
                (self.did)(Did::Opened(&name));
            }
            what => {
                let (folder, new) = if what == "move" {
                    let folder = inside.check(text("to"))?;
                    (folder, name.clone())
                } else {
                    let folder = path.parent().ok_or(NOT_SHARED)?;
                    (folder.to_owned(), text("name").trim().to_owned())
                };
                if !folder.is_dir() || (path.is_dir() && folder.starts_with(&path)) {
                    return Err(NOT_SHARED.into());
                }
                if new != inside::name(&new) || inside::never(&new) {
                    return Err("That name does not work.".into());
                }
                let to = folder.join(&new);
                files
                    .move_one(&path, &to)
                    .map_err(|error| match error.kind() {
                        std::io::ErrorKind::AlreadyExists => {
                            "Something with that name is there already."
                        }
                        _ => WORK,
                    })?;
                (self.did)(match what {
                    "move" => Did::Moved(&name),
                    _ => Did::Renamed(&name, &new),
                });
            }
        }
        Ok(json!({"done": name}))
    }

    /// Only one from the Start menu or the Applications, by its name.
    fn app(&self, inside: &Inside, name: &str) -> Result<Value, String> {
        if !inside.full || !inside.all {
            return Err("Full control of the whole computer is off there.".into());
        }
        let wanted = name.trim().to_lowercase();
        let found = self.system.apps().into_iter().find(|one| one.0 == wanted);
        let (name, launch) = found.ok_or("There is no app with that name there.")?;
        launch.check()?;
        self.system.open(&launch)?;
        (self.did)(Did::Opened(&name));
        Ok(json!({ "done": name }))
    }
}

/// Goes on from where a file was broken off: what was sent before is counted
/// again, so the sum is of the whole file.
pub fn count(
    file: &mut File,
    upto: u64,
    each: &mut dyn FnMut() -> Result<(), String>,
) -> Result<Sha256, String> {
    const WHY: &str = "The file could not be read.";
    file.seek(SeekFrom::Start(0)).map_err(|_| WHY)?;
    let (mut sum, mut left, mut piece) = (Sha256::new(), upto, vec![0; PIECE]);
    while left > 0 {
        let want = usize::try_from(left).map_or(PIECE, |left| left.min(PIECE));
        file.read_exact(&mut piece[..want]).map_err(|_| WHY)?;
        sum.update(&piece[..want]);
        left -= want as u64;
        each()?;
    }
    Ok(sum)
}

pub fn told(sum: Sha256) -> String {
    hex(sum.finalize())
}
