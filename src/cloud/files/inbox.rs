//! Where files from the user's other devices land: one folder in Downloads.
//! Nothing there is ever replaced, and nothing opens by itself.

use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use sha2::{Digest, Sha256};

use super::{giver, inside};
use crate::{
    cloud::mark,
    system::{Place, System},
};

pub const FOLDER: &str = "From my devices";
const HIDDEN: &str = ".mikuda-";
const PART: &str = ".part";
/// A broken one waits so long for the rest.
const KEPT: Duration = Duration::from_secs(7 * 86_400);
/// So much stays free on the disk.
const FREE: u64 = 500_000_000;
const WRITE: &str = "The file could not be written.";

/// A file on its way in.
pub struct Coming {
    file: File,
    part: PathBuf,
    folder: PathBuf,
    name: String,
    size: u64,
    sum: Sha256,
    /// So much is here.
    pub at: u64,
}

fn folder(system: &dyn System) -> Result<PathBuf, String> {
    let files = system
        .files()
        .ok_or("Files cannot come to this system yet.")?;
    let folder = files.place(Place::Downloads)?.join(FOLDER);
    fs::create_dir_all(&folder).map_err(|_| WRITE)?;
    // A link put there would lead away.
    let own = fs::symlink_metadata(&folder).is_ok_and(|data| data.is_dir());
    own.then_some(folder).ok_or_else(|| WRITE.into())
}

/// Broken ones nobody went on with.
fn tidy(folder: &Path) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let old = entry
            .metadata()
            .and_then(|data| data.modified())
            .is_ok_and(|time| {
                SystemTime::now()
                    .duration_since(time)
                    .is_ok_and(|age| age > KEPT)
            });
        if old && name.starts_with(HIDDEN) && name.ends_with(PART) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

impl Coming {
    /// `tag` says which file of which device it is: with the same one it goes
    /// on where it stopped.
    pub fn new(system: &dyn System, name: &str, size: u64, tag: &str) -> Result<Self, String> {
        let folder = folder(system)?;
        tidy(&folder);
        let part = folder.join(format!(
            "{HIDDEN}{}{PART}",
            &mark(&format!("{tag} {size}"))[..24]
        ));
        let here = fs::symlink_metadata(&part);
        if here
            .as_ref()
            .is_ok_and(|data| !data.is_file() || data.len() > size)
        {
            return Err(WRITE.into());
        }
        let at = here.map_or(0, |data| data.len());
        if system
            .free_space(&folder)
            .is_some_and(|free| free < (size - at).saturating_add(FREE))
        {
            return Err("There is not enough free space for that file.".into());
        }
        let file = OpenOptions::new()
            .read(true)
            .append(true)
            .create(true)
            .open(&part);
        let mut file = file.map_err(|_| "That file is on its way already.")?;
        // Two at once would write into each other.
        file.try_lock()
            .map_err(|_| "That file is on its way already.")?;
        let sum = giver::count(&mut file, at, &mut || Ok(()))?;
        let name = inside::name(name);
        Ok(Self {
            file,
            part,
            folder,
            name,
            size,
            sum,
            at,
        })
    }

    pub fn piece(&mut self, at: u64, piece: &[u8]) -> Result<(), String> {
        let ends = at.checked_add(piece.len() as u64);
        if at != self.at || ends.is_none_or(|ends| ends > self.size) {
            return Err("The file did not come in order.".into());
        }
        self.file.write_all(piece).map_err(|_| WRITE)?;
        self.sum.update(piece);
        self.at += piece.len() as u64;
        Ok(())
    }

    /// All is here: it gets its name, if it is the same as there.
    pub fn done(self, system: &dyn System, sum: &str) -> Result<PathBuf, String> {
        if self.at != self.size || giver::told(self.sum) != sum {
            drop(self.file);
            let _ = fs::remove_file(&self.part);
            return Err("The file did not come over whole. Try again.".into());
        }
        self.file.sync_all().map_err(|_| WRITE)?;
        drop(self.file);
        let files = system.files().ok_or(WRITE)?;
        for number in 1..1000 {
            let to = self.folder.join(inside::numbered(&self.name, number));
            match files.move_one(&self.part, &to) {
                Ok(()) => return Ok(to),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(_) => break,
            }
        }
        Err(WRITE.into())
    }

    /// The user does not want the rest.
    pub fn drop_it(self) {
        drop(self.file);
        let _ = fs::remove_file(&self.part);
    }
}
