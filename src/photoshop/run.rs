//! One open script: its private folder, and the sign that Mikuda is alive.
//! When the work ends in any way, the script is told to stop. If Mikuda dies,
//! the sign no longer changes and the script ends by itself.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{RecvTimeoutError, Sender, channel},
    },
    thread,
    time::Duration,
};

use serde_json::{Value, json};

use crate::{
    guard::{Guard, Ticket},
    settings::write_safely,
};

/// How often the watcher looks whether the work goes on. In real time.
const LOOK: Duration = Duration::from_millis(100);

pub(super) struct Run {
    pub ticket: Ticket,
    /// The user's window from before, and until when it is brought back.
    pub back: Option<(String, Duration)>,
    folder: PathBuf,
    said: AtomicU64,
    heard: AtomicU64,
    /// The watcher ends when this goes.
    _over: Sender<()>,
}

impl Run {
    pub fn new(
        guard: &Arc<Guard>,
        ticket: Ticket,
        folder: &Path,
        files: &Path,
        script: &str,
        mine: &Value,
    ) -> Result<Self, String> {
        let failed = |_| "I could not write my Photoshop script.".to_string();
        super::sweep(folder);
        let mut bytes = [0_u8; 8];
        getrandom::fill(&mut bytes).map_err(|_| "The system gave me no random numbers.")?;
        let folder = folder.join(format!("run-{}", super::hex(&bytes)));
        fs::create_dir_all(&folder).map_err(failed)?;
        // Photoshop's own way of writing a place, also on Windows.
        let place = |path: &Path| path.to_string_lossy().replace('\\', "/");
        let start = json!({
            "run": place(&folder),
            "files": place(files),
            "mine": mine,
        });
        write_safely(&folder.join("alive"), "0").map_err(failed)?;
        let text = format!("const MIKUDA = {start};\n{script}");
        write_safely(&folder.join("mikuda.psjs"), &text).map_err(failed)?;
        let (over, ended) = channel::<()>();
        let (guard, place) = (guard.clone(), folder.clone());
        thread::spawn(move || {
            let mut count = 0_u64;
            loop {
                match ended.recv_timeout(LOOK) {
                    Err(RecvTimeoutError::Timeout) if guard.check(ticket).is_ok() => {
                        count += 1;
                        if count.is_multiple_of(10) {
                            let _ = write_safely(&place.join("alive"), &count.to_string());
                        }
                    }
                    _ => break,
                }
            }
            let _ = fs::write(place.join("stop"), b"");
        });
        Ok(Self {
            ticket,
            back: None,
            folder,
            said: AtomicU64::new(0),
            heard: AtomicU64::new(0),
            _over: over,
        })
    }

    pub fn script(&self) -> PathBuf {
        self.folder.join("mikuda.psjs")
    }

    pub fn say(&self, what: &Value) -> Result<(), String> {
        let number = self.said.fetch_add(1, Ordering::Relaxed) + 1;
        let file = self.folder.join(format!("say-{number}.json"));
        write_safely(&file, &what.to_string()).map_err(|e| e.to_string())
    }

    /// The next thing the script said, once it is whole.
    pub fn hear(&self) -> Option<Value> {
        let next = self.heard.load(Ordering::Relaxed) + 1;
        let file = self.folder.join(format!("heard-{next}.json"));
        let said = serde_json::from_slice(&fs::read(&file).ok()?).ok()?;
        self.heard.store(next, Ordering::Relaxed);
        // A picture can be big, and nobody reads it twice.
        let _ = fs::remove_file(file);
        Some(said)
    }

    pub fn stop(&self) {
        let _ = fs::write(self.folder.join("stop"), b"");
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        self.stop();
    }
}
