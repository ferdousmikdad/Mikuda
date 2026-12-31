//! "Small and fast": English and Bangla with tinyasr, in the process
//! `mikuda tiny-process`. Sound comes in and words go out; both stay in
//! memory. The other side is `fast_bangla::Small`.

use std::{fs, path::Path};

use tinyasr::{
    DEFAULT_BEAM, Models, Transcription,
    lid::{self, Mode},
};

use super::{fast_bangla::give_words, heard, models::Language, who::take};
use crate::system::HEAR_RATE;

/// Tells speech from quiet.
pub const QUIET: &str = "silero_vad.onnx";
/// Tells the languages apart.
pub const WHICH: &str = "tinylid.bin";
pub const ENGLISH: &str = "en-ru-uk.tzf";
pub const BANGLA: &str = "bn.tzf";

/// More than this is not a sentence.
const LONGEST: usize = HEAR_RATE as usize * 60;
/// Quiet before and after the sound. Without it short commands are not heard.
/// With one length of it the model may give nothing for a word, and with
/// another the right one: the next is tried only when nothing came.
const EDGES: [usize; 3] = [
    HEAR_RATE as usize / 2,
    HEAR_RATE as usize * 3 / 10,
    HEAR_RATE as usize,
];
/// Surer than this of the language, and the other one is not tried.
const SURE: f32 = 0.95;
/// How much the names are preferred. In tries, 2.5 was the least that wrote
/// Mikuda's name right in every Bangla sentence, and changed no other word.
const NAMES_SCORE: f32 = 2.5;
const BROKEN: &str = "The small speech model could not be loaded.";

/// One language: its model, and the names it has to expect.
struct Ear {
    models: Models,
    code: &'static str,
    names: &'static [&'static str],
}

impl Ear {
    fn load(folder: &Path, language: Language) -> Result<Self, String> {
        let (file, names): (_, &[&str]) = match language {
            Language::Bangla => (BANGLA, &["মিকুডা", "হেই মিকুডা"]),
            _ => (
                ENGLISH,
                &["Mikuda", "Hey Mikuda", "Mikuda stop", "Claude Code"],
            ),
        };
        let mut models =
            Models::load_file(folder.join(file), folder.join(QUIET)).map_err(|_| BROKEN)?;
        models.set_threads(threads());
        Ok(Self {
            models,
            code: language.code(),
            names,
        })
    }

    fn write(&self, sound: &[f32]) -> String {
        let Ok(mut all) = Transcription::new(&self.models, self.code, DEFAULT_BEAM) else {
            return String::new();
        };
        all.set_context_phrases(self.names, NAMES_SCORE);
        all.push(sound);
        all.finish();
        let mut text = String::new();
        for word in all.flatten() {
            if !word.join && !text.is_empty() {
                text.push(' ');
            }
            text.push_str(word.text.trim());
        }
        text
    }
}

struct Engine {
    ears: Vec<Ear>,
    /// Only with more than one language.
    which: Option<lid::Model>,
}

impl Engine {
    fn load(folder: &Path, language: Language) -> Result<Self, String> {
        let (languages, which): (&[_], _) = match language {
            Language::English => (&[Language::English], None),
            Language::Bangla => (&[Language::Bangla], None),
            Language::Any => {
                let read = |file| fs::read(folder.join(file)).map_err(|_| BROKEN);
                let mut which = lid::Model::from_bytes(&read(WHICH)?).map_err(|_| BROKEN)?;
                which.set_vad(&read(QUIET)?).map_err(|_| BROKEN)?;
                which.set_threads(threads());
                (&[Language::English, Language::Bangla], Some(which))
            }
        };
        let ears = languages.iter().map(|one| Ear::load(folder, *one));
        Ok(Self {
            ears: ears.collect::<Result<_, _>>()?,
            which,
        })
    }

    fn write(&self, sound: &[f32]) -> String {
        if sound.is_empty() {
            return String::new();
        }
        EDGES
            .iter()
            .map(|edge| {
                let edge = vec![0.0; *edge];
                self.hear(&[&edge, sound, &edge].concat())
            })
            .find(|text| !text.is_empty())
            .unwrap_or_default()
    }

    fn hear(&self, sound: &[f32]) -> String {
        let ([english, bangla], Some(which)) = (&self.ears[..], &self.which) else {
            return self
                .ears
                .first()
                .map_or_else(String::new, |ear| ear.write(sound));
        };
        let Some(speech) = which.speech(sound).filter(|speech| !speech.is_empty()) else {
            return String::new();
        };
        let all = which.predict_parallel(&speech, Mode::Fast);
        let of = |code: &str| {
            let place = which.languages().iter().position(|one| one == code);
            place.and_then(|at| all.get(at)).copied().unwrap_or(0.0)
        };
        let share = share(of(english.code), of(bangla.code));
        if share > SURE {
            return english.write(sound);
        }
        if share < 1.0 - SURE {
            return bangla.write(sound);
        }
        better(share, english.write(sound), bangla.write(sound))
    }
}

/// How much of the two belongs to English, 0 to 1.
fn share(english: f32, bangla: f32) -> f32 {
    let both = english + bangla;
    if both > 0.0 { english / both } else { 0.5 }
}

/// It is not sure which language was spoken, as with most short commands:
/// the one that gives words Mikuda knows, or else the likelier one.
fn better(share: f32, english: String, bangla: String) -> String {
    let (one, other) = (heard::known(&english), heard::known(&bangla));
    if one > other || (one == other && share >= 0.5) {
        english
    } else {
        bangla
    }
}

/// More than the quick cores make it slower.
fn threads() -> usize {
    let all = std::thread::available_parallelism().map_or(2, usize::from);
    (all / 2).clamp(1, 4)
}

/// Be the process: until Mikuda closes the pipe.
pub fn serve(folder: &Path, language: &str) -> Result<(), String> {
    let engine = Engine::load(folder, Language::read(language).ok_or(BROKEN)?)?;
    let mut out = std::io::stdout().lock();
    let mut sounds = std::io::stdin().lock();
    let gone = |e: std::io::Error| e.to_string();
    give_words(&mut out, "").map_err(gone)?;
    while let Ok(sound) = take(&mut sounds, LONGEST) {
        give_words(&mut out, &engine.write(&sound)).map_err(gone)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With `MIKUDA_TINY` (the folder of the four files) and
    /// `MIKUDA_TINY_SOUNDS` (a folder of WAVs, 16,000 a second, 16-bit, one
    /// channel). Prints what it hears, in each way.
    #[test]
    #[ignore = "needs the real model and recordings"]
    fn the_real_model_hears() {
        let path = |name| std::path::PathBuf::from(std::env::var_os(name).unwrap());
        let folder = path("MIKUDA_TINY");
        let engine = Engine::load(&folder, Language::Any).unwrap();
        let mut files: Vec<_> = fs::read_dir(path("MIKUDA_TINY_SOUNDS"))
            .unwrap()
            .map(|file| file.unwrap().path())
            .collect();
        files.sort();
        for file in files {
            let data = fs::read(&file).unwrap();
            let start = data.windows(4).position(|four| four == b"data").unwrap() + 8;
            let sound: Vec<f32> = data[start..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|two| f32::from(i16::from_le_bytes(*two)) / 32768.0)
                .collect();
            let began = std::time::Instant::now();
            let words = engine.write(&sound);
            println!(
                "{} {:>4} ms: {words}",
                file.file_stem().unwrap().display(),
                began.elapsed().as_millis()
            );
        }
        assert_eq!(engine.write(&[0.0; 32_000]), "");
        assert_eq!(engine.write(&[]), "");
    }

    #[test]
    fn a_short_command_goes_to_the_language_that_knows_it() {
        let pick =
            |share, english: &str, bangla: &str| better(share, english.into(), bangla.into());
        // The sound was taken for Bangla, and is not.
        assert_eq!(pick(0.3, "Mikuda, stop!", "মি কুদা স্টক"), "Mikuda, stop!");
        assert_eq!(pick(0.6, "Hammy could a tham", "মিকুডা, থামো।"), "মিকুডা, থামো।");
        assert_eq!(pick(0.3, "Stop.", "স্টাফ"), "Stop.");
        // Neither is known: the likelier.
        assert_eq!(pick(0.6, "Good morning.", "গুড মর্নিং"), "Good morning.");
        assert_eq!(pick(0.4, "Shuvo shokal", "শুভ সকাল"), "শুভ সকাল");
        assert_eq!(share(0.0, 0.0), 0.5);
    }
}
