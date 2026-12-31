//! Speech to text with our own whisper.cpp server, which only this PC can
//! reach.

use std::{
    net::TcpListener,
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        mpsc::{Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use super::{
    Unwanted,
    fast_bangla::Small,
    heard,
    models::{self, Ear, Language},
    sarvam,
};
use crate::{
    settings,
    system::{HEAR_RATE, System},
    ui::wording,
};

const LOAD_TIME: Duration = Duration::from_secs(30);
const ONE_TIME: Duration = Duration::from_secs(20);
const THREADS: usize = 8;
/// Shorter recordings are filled up with silence, or Whisper refuses them.
const SHORTEST: usize = HEAR_RATE as usize * 5 / 4;

pub enum Job {
    /// Load it: somebody is about to speak.
    Warm,
    Write {
        id: u64,
        sound: Vec<f32>,
        hint: String,
    },
}

pub type Text = (u64, Result<String, &'static str>);

/// Said when the chosen model cannot be used.
const NOT_READY: &str = "The speech model you chose is not ready. Choose one in Settings, Voice.";

/// A sound file in memory: 16-bit, one channel.
pub fn wav(sound: &[f32]) -> Vec<u8> {
    let samples = sound.len().max(SHORTEST);
    let size = samples as u32 * 2;
    let mut file = Vec::with_capacity(44 + samples * 2);
    file.extend(b"RIFF");
    file.extend((36 + size).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16_u32.to_le_bytes());
    // Plain numbers, one channel.
    file.extend(1_u16.to_le_bytes());
    file.extend(1_u16.to_le_bytes());
    file.extend(HEAR_RATE.to_le_bytes());
    file.extend((HEAR_RATE * 2).to_le_bytes());
    file.extend(2_u16.to_le_bytes());
    file.extend(16_u16.to_le_bytes());
    file.extend(b"data");
    file.extend(size.to_le_bytes());
    for at in 0..samples {
        let sample = sound.get(at).copied().unwrap_or(0.0);
        file.extend(((sample.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    file
}

const EDGE: &str = "mikuda-sound-7f3a91c2";

/// The file and the settings, the way a web form sends them.
fn form(sound: &[f32], hint: &str) -> Vec<u8> {
    let mut body = Vec::new();
    for (name, value) in [
        ("response_format", "text"),
        ("temperature", "0"),
        ("prompt", hint),
    ] {
        let part = format!(
            "--{EDGE}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
        );
        body.extend(part.bytes());
    }
    let head = format!(
        "--{EDGE}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.wav\"\r\n\
         Content-Type: audio/wav\r\n\r\n"
    );
    body.extend(head.bytes());
    body.extend(wav(sound));
    body.extend(format!("\r\n--{EDGE}--\r\n").bytes());
    body
}

/// The running server. Dropping it ends the program.
pub struct Whisper {
    child: Child,
    url: String,
    agent: ureq::Agent,
}

impl Whisper {
    /// Start it, and wait until it can be used. Less than a second, usually.
    pub fn start(
        system: &dyn System,
        program: &Path,
        model: &Path,
        language: Language,
    ) -> Result<Self, String> {
        let port = TcpListener::bind("127.0.0.1:0")
            .and_then(|door| door.local_addr())
            .map_err(|_| "There is no free port for my ears.")?
            .port();
        let threads = system.quick_cores().min(THREADS);
        let folder = program.parent().ok_or("Whisper has no folder.")?;
        let child = Command::new(program)
            .current_dir(folder)
            .arg("--model")
            .arg(model)
            .args(["--host", "127.0.0.1", "--port", &port.to_string()])
            .args([
                "--threads",
                &threads.to_string(),
                "--language",
                language.code(),
            ])
            .args(["--no-timestamps", "--no-gpu"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Whisper could not be started.")?;
        system.keep_with_us(&child);
        let agent = ureq::Agent::config_builder()
            // What is said must not go through a proxy.
            .proxy(None)
            .timeout_global(Some(ONE_TIME))
            .build()
            .new_agent();
        let mut whisper = Self {
            child,
            url: format!("http://127.0.0.1:{port}"),
            agent,
        };
        let start = Instant::now();
        while whisper.agent.get(&whisper.url).call().is_err() {
            if whisper.child.try_wait().is_ok_and(|end| end.is_some()) {
                return Err("Whisper ended by itself.".into());
            }
            if start.elapsed() > LOAD_TIME {
                return Err("Whisper did not load.".into());
            }
            thread::sleep(Duration::from_millis(30));
        }
        Ok(whisper)
    }

    pub fn write(&self, sound: &[f32], hint: &str) -> Result<String, &'static str> {
        self.agent
            .post(format!("{}/inference", self.url))
            .header(
                "content-type",
                format!("multipart/form-data; boundary={EDGE}"),
            )
            .send(&form(sound, hint)[..])
            .and_then(|mut answer| answer.body_mut().read_to_string())
            .map_err(|_| wording::NO_EARS)
    }
}

impl Drop for Whisper {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A model that hears on this PC, running.
pub struct Local {
    /// What it was started with.
    ear: Ear,
    engine: Engine,
}

enum Engine {
    Whisper(Whisper),
    Small(Small),
}

impl Local {
    /// `None` when the chosen one is in the cloud.
    pub fn start(system: &dyn System, ear: &Ear) -> Result<Option<Self>, String> {
        const NO_FILES: &str = "Get the voice files first, in Settings, Voice.";
        let engine = match ear {
            Ear::Whisper { model, language } => {
                let program = super::ears_file(system)
                    .filter(|program| program.is_file())
                    .ok_or(NO_FILES)?;
                Engine::Whisper(Whisper::start(system, &program, model, *language)?)
            }
            Ear::Small { model } => {
                let us = std::env::current_exe().map_err(|_| NO_FILES)?;
                let library = super::voice_folder(system).ok_or(NO_FILES)?;
                Engine::Small(Small::start(system, &us, &library, model)?)
            }
            Ear::Tiny { model, language } => {
                let us = std::env::current_exe().map_err(|_| NO_FILES)?;
                Engine::Small(Small::start_tiny(system, &us, model, language.code())?)
            }
            Ear::Sarvam { .. } => return Ok(None),
        };
        Ok(Some(Self {
            ear: ear.clone(),
            engine,
        }))
    }

    /// The hint is only for Whisper.
    pub fn write(&mut self, sound: &[f32], hint: &str) -> Result<String, &'static str> {
        match &mut self.engine {
            Engine::Whisper(whisper) => whisper.write(sound, hint),
            Engine::Small(small) => small.write(sound),
        }
    }
}

/// What hears now. A running model is kept while it is still the chosen one,
/// and started or changed when another one is. The cloud needs none here.
fn ready(system: &dyn System, local: &mut Option<Local>) -> Result<Ear, &'static str> {
    let ear = models::ear(system).map_err(|why| {
        if why == settings::PRIVATE {
            settings::PRIVATE
        } else {
            NOT_READY
        }
    })?;
    if local.as_ref().is_some_and(|running| running.ear != ear) {
        *local = None;
    }
    if local.is_none() {
        *local = Local::start(system, &ear).map_err(|_| wording::NO_EARS)?;
    }
    Ok(ear)
}

/// Listen a second time to a short call that may be a setting heard wrong,
/// with the settings' names as the hint. Used only when it is a whole setting
/// then; anything else stays as it was heard.
pub(super) fn again(
    text: String,
    write: impl FnOnce(&str) -> Result<String, &'static str>,
) -> String {
    if !heard::unclear(&text) {
        return text;
    }
    write(heard::SETTINGS_PROMPT)
        .ok()
        .filter(|second| heard::is_setting(second))
        .unwrap_or(text)
}

/// Do the jobs one after the other. Each writing job gets exactly one
/// answer, and those that are not needed any more an empty one.
pub fn run(
    system: &Arc<dyn System>,
    jobs: &Receiver<Job>,
    texts: &Sender<Text>,
    unwanted: &Unwanted,
) {
    let mut local = None;
    for job in jobs {
        let Job::Write { id, sound, hint } = job else {
            // A problem is told when it matters.
            let _ = ready(&**system, &mut local);
            continue;
        };
        let skip = {
            let mut unwanted = unwanted.lock().unwrap_or_else(|e| e.into_inner());
            let found = unwanted.iter().position(|other| *other == id);
            unwanted.retain(|other| *other > id);
            found.is_some()
        };
        let text = if skip {
            Ok(String::new())
        } else {
            match ready(&**system, &mut local) {
                Err(why) => Err(why),
                Ok(Ear::Sarvam { language }) => sarvam::hear(&**system, &wav(&sound), language),
                Ok(ear) => {
                    // The hint is English, and would pull other languages
                    // towards it.
                    let english = matches!(
                        ear,
                        Ear::Whisper {
                            language: Language::English,
                            ..
                        }
                    );
                    let hint = if english { &hint[..] } else { "" };
                    let written = match &mut local {
                        Some(running) => running.write(&sound, hint).map(|text| {
                            if english {
                                again(text, |hint| running.write(&sound, hint))
                            } else {
                                text
                            }
                        }),
                        None => Err(wording::NO_EARS),
                    };
                    if written.is_err() {
                        // One that fails is started again next time.
                        local = None;
                    }
                    written
                }
            }
        };
        if texts.send((id, text)).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_unclear_call_is_heard_twice_and_only_a_setting_counts() {
        let twice = |first: &str, second: &'static str| {
            let mut asked = false;
            let text = again(first.into(), |hint| {
                assert!(!hint.contains("Hey Mikuda"));
                asked = true;
                Ok(second.into())
            });
            (text, asked)
        };
        let setting = "Hey Mikuda, Bangla mode on.";
        let (text, asked) = twice("Hey Mikuda, song to a dong.", setting);
        assert!(asked && text == setting);
        // The second time gave no setting: the first words stay.
        let first = "Hey Mikuda, order a pizza.";
        assert_eq!(
            twice(first, "Hey Mikuda, open a pizza."),
            (first.into(), true)
        );
        // Clear requests, whole settings, and talk that is not for Mikuda.
        for first in [
            "Hey Mikuda, open Chrome.",
            "Hey Mikuda, dark mode.",
            "I will be there at five.",
            "Hey Mikuda, I need you to look at the long letter from my school.",
            "Hey Mikuda.",
        ] {
            assert_eq!(twice(first, setting), (first.into(), false), "{first}");
        }
    }

    #[test]
    fn the_sound_file_is_plain_and_never_too_short() {
        let file = wav(&[0.0, 1.0, -2.0]);
        assert_eq!(&file[..4], b"RIFF");
        assert_eq!(file.len(), 44 + SHORTEST * 2);
        assert_eq!(&file[40..44], (SHORTEST as u32 * 2).to_le_bytes());
        assert_eq!(&file[44..50], [0, 0, 255, 127, 1, 128]);
        assert_eq!(wav(&vec![0.0; 30_000]).len(), 44 + 60_000);
    }

    /// With `MIKUDA_EARS` (the program), `MIKUDA_EARS_MODEL` (base.en) and
    /// `MIKUDA_EARS_SOUND`: a WAV, 16,000 a second, 16-bit, one channel, in
    /// which somebody says "Open my calendar".
    #[test]
    #[ignore = "needs the real Whisper and a recording"]
    fn the_real_ears_hear() {
        let path = |name| std::path::PathBuf::from(std::env::var_os(name).unwrap());
        let file = std::fs::read(path("MIKUDA_EARS_SOUND")).unwrap();
        let start = file.windows(4).position(|four| four == b"data").unwrap() + 8;
        let sound: Vec<f32> = file[start..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|two| f32::from(i16::from_le_bytes(*two)) / 32768.0)
            .collect();
        let system = crate::system::shared();
        let ears = Whisper::start(
            &*system,
            &path("MIKUDA_EARS"),
            &path("MIKUDA_EARS_MODEL"),
            Language::English,
        )
        .unwrap();
        for _ in 0..4 {
            let start = Instant::now();
            let text = ears.write(&sound, "").unwrap();
            println!("{:?} {text}", start.elapsed());
            assert!(text.to_lowercase().contains("open my calendar"), "{text}");
        }
    }
}
