//! Saying the answers, sentence by sentence while they arrive, and being quiet
//! at once.

use std::{
    collections::VecDeque,
    io::{BufReader, Read, Write},
    path::PathBuf,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{
        Arc, Condvar, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use super::{can_say, sarvam, words::sentences};
use crate::{
    settings,
    system::{SAY_RATE, Speaker, System},
};

/// The room still carries the sound for this long.
const ECHO: Duration = Duration::from_millis(300);
/// The answer has not grown for this long, so its last sentence is whole.
const GROWN: Duration = Duration::from_millis(400);
/// Two minutes. More than this is not a sentence.
const LONGEST_SOUND: usize = SAY_RATE as usize * 2 * 120;

/// Makes sound from a sentence.
pub trait Maker: Send {
    /// Get ready, which takes some seconds the first time.
    fn warm(&mut self) -> Result<(), String>;
    fn make(&mut self, sentence: &str) -> Result<Vec<f32>, String>;
}

#[derive(Default)]
struct Inner {
    /// The message so far, as it was last given.
    given: String,
    /// The end of it, which may still grow.
    rest: String,
    grown: Duration,
    queue: VecDeque<String>,
    making: bool,
    /// Goes up with every cut. Sound made for an older one is thrown away.
    turn: u64,
    /// Everything said since the last cut, to know our own echo.
    own: String,
    fresh: bool,
    last_sound: Option<Duration>,
    warm: bool,
    closed: bool,
    trouble: bool,
}

impl Inner {
    fn whole(&mut self) {
        let rest = std::mem::take(&mut self.rest);
        if rest.chars().any(char::is_alphanumeric) {
            self.queue.push_back(rest.trim().to_owned());
        }
    }
}

pub struct Mouth {
    system: Arc<dyn System>,
    speaker: Arc<dyn Speaker>,
    /// Answers are only shown, not said.
    muted: AtomicBool,
    inner: Mutex<Inner>,
    more: Condvar,
}

impl Mouth {
    pub fn new(system: Arc<dyn System>, speaker: Arc<dyn Speaker>) -> Arc<Self> {
        Arc::new(Self {
            system,
            speaker,
            muted: AtomicBool::new(false),
            inner: Mutex::default(),
            more: Condvar::new(),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The answer as far as it has come. Only what is new in it is said.
    pub fn say(&self, words: &str) {
        if self.muted.load(Ordering::Relaxed) {
            return;
        }
        let mut inner = self.lock();
        if std::mem::take(&mut inner.fresh) {
            inner.own.clear();
        }
        let new = match words.strip_prefix(&inner.given) {
            Some(new) => new.to_owned(),
            None => {
                // The brain started a new message.
                inner.whole();
                inner.own.push(' ');
                words.to_owned()
            }
        };
        if new.is_empty() {
            return;
        }
        inner.given = words.to_owned();
        inner.grown = self.system.now();
        inner.own.push_str(&new);
        inner.rest.push_str(&new);
        let mut rest = std::mem::take(&mut inner.rest);
        inner.queue.extend(sentences(&mut rest));
        inner.rest = rest;
        self.more.notify_one();
    }

    /// The answer is complete.
    pub fn finish(&self) {
        self.lock().whole();
        self.more.notify_one();
    }

    /// Be quiet now.
    pub fn cut(&self) {
        let mut inner = self.lock();
        inner.turn += 1;
        inner.given.clear();
        inner.rest.clear();
        inner.queue.clear();
        inner.fresh = true;
        // While the lock is held, so no older sound can slip in after it.
        self.speaker.cut();
    }

    /// Say nothing from now on, or speak again.
    pub fn mute(&self, muted: bool) {
        self.muted.store(muted, Ordering::Relaxed);
        if muted {
            self.cut();
        }
    }

    /// Load the voice: an answer is on its way.
    pub fn warm(&self) {
        if self.muted.load(Ordering::Relaxed) {
            return;
        }
        self.lock().warm = true;
        self.more.notify_one();
    }

    /// Whether something is being said, or about to be.
    pub fn busy(&self) -> bool {
        let inner = self.lock();
        let waiting = !inner.queue.is_empty() || !inner.rest.is_empty() || inner.making;
        waiting || self.speaker.playing()
    }

    /// Whether it can be heard now, or still echoes. Ask often.
    pub fn audible(&self) -> bool {
        let now = self.system.now();
        let mut inner = self.lock();
        if self.speaker.playing() {
            inner.last_sound = Some(now);
        }
        inner
            .last_sound
            .is_some_and(|last| now.saturating_sub(last) < ECHO)
    }

    /// What was said last.
    pub fn own(&self) -> String {
        self.lock().own.clone()
    }

    /// Whether the voice broke since this was last asked.
    pub fn trouble(&self) -> bool {
        std::mem::take(&mut self.lock().trouble)
    }

    pub fn close(&self) {
        self.cut();
        self.lock().closed = true;
        self.more.notify_one();
    }

    /// Make the sentences into sound, one while the last one plays. Ends with
    /// [`Mouth::close`].
    pub fn run(&self, maker: &mut dyn Maker) {
        while self.one(maker, Duration::from_millis(50)) {}
    }

    /// One sentence, if there is one within `wait`. False once closed.
    pub fn one(&self, maker: &mut dyn Maker, wait: Duration) -> bool {
        let mut inner = self.lock();
        if inner.queue.is_empty() && !inner.warm && !inner.closed {
            inner = self
                .more
                .wait_timeout(inner, wait)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
        if inner.closed {
            return false;
        }
        let ends = inner.rest.trim_end().ends_with(['.', '!', '?', '\u{0964}']);
        if ends && self.system.now().saturating_sub(inner.grown) >= GROWN {
            inner.whole();
        }
        let next = inner.queue.pop_front();
        if next.is_none() && !std::mem::take(&mut inner.warm) {
            return true;
        }
        let turn = inner.turn;
        inner.making = next.is_some();
        drop(inner);
        let made = match &next {
            Some(sentence) => maker.make(sentence),
            None => maker.warm().map(|()| Vec::new()),
        };
        let mut inner = self.lock();
        inner.making = false;
        match made {
            Ok(sound) if inner.turn == turn && !sound.is_empty() => self.speaker.play(&sound),
            Ok(_) => {}
            Err(_) => {
                inner.trouble = true;
                inner.queue.clear();
                inner.rest.clear();
            }
        }
        true
    }
}

/// Play faster and so higher, by the same sound at fewer samples.
fn raise(sound: &[f32], by: f32) -> Vec<f32> {
    let count = (sound.len() as f32 / by) as usize;
    (0..count)
        .map(|n| {
            let at = n as f64 * f64::from(by);
            let (index, part) = (at as usize, at.fract() as f32);
            let a = sound.get(index).copied().unwrap_or(0.0);
            let b = sound.get(index + 1).copied().unwrap_or(a);
            a + (b - a) * part
        })
        .collect()
}

struct Running {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Kokoro, in a process of its own.
pub struct Kokoro {
    system: Arc<dyn System>,
    /// Mikuda itself, which is also the voice process.
    us: PathBuf,
    folder: PathBuf,
    boy: bool,
    running: Option<Running>,
}

/// The boy is raised this much to sound younger, and speaks slower by as much.
const YOUNGER: f32 = 1.15;

impl Kokoro {
    pub fn new(system: Arc<dyn System>, us: PathBuf, folder: PathBuf, boy: bool) -> Self {
        Self {
            system,
            us,
            folder,
            boy,
            running: None,
        }
    }

    fn start(&self) -> Result<Running, String> {
        const WHY: &str = "My voice could not be started.";
        let mut child = Command::new(&self.us)
            .arg("voice-process")
            .arg(&self.folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| WHY)?;
        self.system.keep_with_us(&child);
        let (input, output) = child.stdin.take().zip(child.stdout.take()).ok_or(WHY)?;
        let mut running = Running {
            child,
            input,
            output: BufReader::new(output),
        };
        // An empty answer first means that it is ready.
        answer(&mut running.output)?;
        Ok(running)
    }
}

fn answer(from: &mut impl Read) -> Result<Vec<f32>, String> {
    const WHY: &str = "My voice stopped.";
    let mut size = [0; 4];
    from.read_exact(&mut size).map_err(|_| WHY)?;
    let size = u32::from_le_bytes(size) as usize;
    if size > LONGEST_SOUND {
        return Err(WHY.into());
    }
    let mut bytes = vec![0; size];
    from.read_exact(&mut bytes).map_err(|_| WHY)?;
    Ok(bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| f32::from(i16::from_le_bytes(*pair)) / 32768.0)
        .collect())
}

impl Maker for Kokoro {
    fn warm(&mut self) -> Result<(), String> {
        if self.running.is_none() {
            self.running = Some(self.start()?);
        }
        Ok(())
    }

    fn make(&mut self, sentence: &str) -> Result<Vec<f32>, String> {
        let (who, speed) = if self.boy {
            (16, 1.0 / YOUNGER)
        } else {
            (3, 1.0)
        };
        // One line is one sentence.
        let sentence = sentence.replace(['\t', '\r', '\n'], " ");
        let line = format!("{who} {speed}\t{sentence}\n");
        // If it crashed, once more with a new one.
        for _ in 0..2 {
            self.warm()?;
            let Some(running) = &mut self.running else {
                break;
            };
            let sent = running.input.write_all(line.as_bytes());
            if sent.is_ok()
                && let Ok(sound) = answer(&mut running.output)
            {
                return Ok(if self.boy {
                    raise(&sound, YOUNGER)
                } else {
                    sound
                });
            }
            self.running = None;
        }
        Err("My voice stopped.".into())
    }
}

/// Kokoro for English, and Sarvam for sentences in Bangla, which Kokoro cannot
/// say. Without a Sarvam key, or in private mode, the system's own Bangla
/// voice says it; where there is none, it is only shown.
pub struct Voices {
    system: Arc<dyn System>,
    kokoro: Kokoro,
    boy: bool,
}

impl Voices {
    pub fn new(system: Arc<dyn System>, kokoro: Kokoro, boy: bool) -> Self {
        Self {
            system,
            kokoro,
            boy,
        }
    }
}

impl Voices {
    /// Girl or boy, as chosen now.
    fn choose(&mut self) {
        self.boy = settings::get(&*self.system, "voice").as_deref() == Some("boy");
        self.kokoro.boy = self.boy;
    }
}

impl Maker for Voices {
    fn warm(&mut self) -> Result<(), String> {
        if !can_say(&*self.system) {
            return Ok(());
        }
        self.kokoro.warm()
    }

    fn make(&mut self, sentence: &str) -> Result<Vec<f32>, String> {
        self.choose();
        if !sarvam::is_bangla(sentence) {
            // Not downloaded yet: the answer is only shown.
            if !can_say(&*self.system) {
                return Ok(Vec::new());
            }
            return self.kokoro.make(sentence);
        }
        match sarvam::say(&*self.system, sentence, self.boy) {
            Ok(sound) => Ok(sound),
            // The system's own Bangla voice, if it has one: free, and
            // nothing leaves the computer.
            Err(why) if sarvam::not_asked(why) => {
                Ok(self.system.say_bangla(sentence).unwrap_or_default())
            }
            Err(why) => Err(why.into()),
        }
    }
}

/// Start saying things beside everything else.
pub fn start(mouth: &Arc<Mouth>, mut maker: impl Maker + 'static) -> thread::JoinHandle<()> {
    let mouth = mouth.clone();
    thread::spawn(move || mouth.run(&mut maker))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::{Loud, Pretend, ms};

    /// Makes one sample for each letter.
    #[derive(Default)]
    struct Letters {
        said: Vec<String>,
        breaks: bool,
        /// Runs while a sentence is being made.
        during: Option<Box<dyn FnOnce() + Send>>,
    }

    impl Maker for Letters {
        fn warm(&mut self) -> Result<(), String> {
            Ok(())
        }

        fn make(&mut self, sentence: &str) -> Result<Vec<f32>, String> {
            if let Some(during) = self.during.take() {
                during();
            }
            if self.breaks {
                return Err("broken".into());
            }
            self.said.push(sentence.into());
            Ok(vec![0.5; sentence.len()])
        }
    }

    fn rig() -> (Arc<Pretend>, Arc<Loud>, Arc<Mouth>) {
        let desk = Arc::new(Pretend::new());
        desk.world().frozen = true;
        let loud = Arc::new(Loud::default());
        let mouth = Mouth::new(desk.clone(), loud.clone());
        (desk, loud, mouth)
    }

    fn all(mouth: &Mouth, maker: &mut Letters) {
        for _ in 0..8 {
            assert!(mouth.one(maker, Duration::ZERO));
        }
    }

    #[test]
    fn sentences_are_said_while_the_answer_arrives() {
        let (desk, loud, mouth) = rig();
        let mut maker = Letters::default();
        mouth.say("I opened");
        all(&mouth, &mut maker);
        assert!(maker.said.is_empty() && mouth.busy());
        mouth.say("I opened it. It took 3.5");
        all(&mouth, &mut maker);
        assert_eq!(maker.said, ["I opened it."]);
        // The same words again, as at the end of every request, add nothing.
        mouth.say("I opened it. It took 3.5 s.");
        mouth.say("I opened it. It took 3.5 s.");
        mouth.finish();
        all(&mouth, &mut maker);
        assert_eq!(maker.said, ["I opened it.", "It took 3.5 s."]);
        assert_eq!(loud.heard(), 12 + 14);
        // A last sentence does not wait for the next action to end.
        mouth.say("Let me look.");
        all(&mouth, &mut maker);
        assert_eq!(maker.said.len(), 2);
        desk.world().clock += GROWN;
        all(&mouth, &mut maker);
        mouth.say("Done");
        mouth.finish();
        all(&mouth, &mut maker);
        assert_eq!(maker.said[2..], ["Let me look.", "Done"]);
    }

    #[test]
    fn a_cut_is_at_once_and_nothing_comes_after_it() {
        let (desk, loud, mouth) = rig();
        let mut maker = Letters::default();
        mouth.say("One is here. Two is here. Three");
        // It is cut while the first one is being made.
        let ours = mouth.clone();
        maker.during = Some(Box::new(move || ours.cut()));
        all(&mouth, &mut maker);
        assert_eq!(maker.said, ["One is here."]);
        assert_eq!(loud.heard(), 0);
        assert!(!mouth.busy());
        // It still knows its own words while the room echoes.
        assert!(mouth.own().contains("Two"));

        mouth.say("New words.");
        mouth.finish();
        all(&mouth, &mut maker);
        assert_eq!(mouth.own(), "New words.");
        assert!(mouth.audible());
        mouth.cut();
        assert!(!loud.playing());
        assert!(mouth.audible(), "the echo");
        desk.world().clock += ms(301);
        assert!(!mouth.audible());
    }

    #[test]
    fn a_broken_voice_is_told_once_and_does_not_hold_anything_up() {
        let (_, _, mouth) = rig();
        let mut maker = Letters {
            breaks: true,
            ..Letters::default()
        };
        mouth.say("One is here. Two is here. ");
        all(&mouth, &mut maker);
        assert!(!mouth.busy());
        assert!(mouth.trouble() && !mouth.trouble());
        mouth.close();
        assert!(!mouth.one(&mut maker, Duration::ZERO));
    }

    #[test]
    fn a_raised_voice_is_shorter() {
        assert_eq!(raise(&[0.0, 1.0, 2.0, 3.0], 2.0), [0.0, 2.0]);
        assert_eq!(answer(&mut &[2, 0, 0, 0, 0, 64][..]).unwrap(), [0.5]);
        assert!(answer(&mut &[255, 255, 255, 255][..]).is_err());
    }
}
