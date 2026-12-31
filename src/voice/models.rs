//! Which model turns speech into text: Mikuda's suggestions, models the user
//! added, and Sarvam in the cloud. Nothing is downloaded until the user asks,
//! and a download is checked before it is used. See `docs/describe/voice.md`,
//! section 4.

use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read, Write},
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use sha2::{Digest, Sha256};

use super::{fast_bangla, tiny};
use crate::{
    brain::messages::tls,
    keys::{self, Key},
    settings,
    system::System,
};

/// The language that is spoken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    English,
    Bangla,
    /// Found out from the sound.
    Any,
}

impl Language {
    pub fn read(word: &str) -> Option<Self> {
        match word {
            "en" => Some(Self::English),
            "bn" => Some(Self::Bangla),
            "auto" => Some(Self::Any),
            _ => None,
        }
    }

    /// As Whisper names it, and as it is written in our files.
    pub fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Bangla => "bn",
            Self::Any => "auto",
        }
    }

    /// As Sarvam names it.
    pub fn sarvam(self) -> &'static str {
        match self {
            Self::English => "en-IN",
            Self::Bangla => "bn-IN",
            Self::Any => "unknown",
        }
    }

    pub fn in_words(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Bangla => "Bangla",
            Self::Any => "Many languages",
        }
    }
}

/// Where the model comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// One of ours, downloaded on request into the Whisper folder.
    Download {
        file: &'static str,
        url: &'static str,
        sha256: &'static str,
    },
    /// The small Bangla model: several files in a folder of their own. The
    /// library of the voice runs it.
    Small,
    /// "Small and fast": several files in a folder of their own, run by
    /// Mikuda itself.
    Tiny,
    /// A Whisper file the user added.
    Own(PathBuf),
    /// Sarvam: the sound goes to the cloud.
    Cloud,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub id: String,
    pub title: String,
    pub about: String,
    /// In bytes, 0 if not known.
    pub size: u64,
    pub language: Language,
    pub kind: Kind,
}

/// What hears, once chosen.
#[derive(Clone, Debug, PartialEq)]
pub enum Ear {
    Whisper {
        model: PathBuf,
        language: Language,
    },
    /// The small Bangla model, in this folder.
    Small {
        model: PathBuf,
    },
    /// "Small and fast", in this folder.
    Tiny {
        model: PathBuf,
        language: Language,
    },
    Sarvam {
        language: Language,
    },
}

impl Ear {
    /// It hears on this PC, and the sound stays here.
    pub fn is_here(&self) -> bool {
        !matches!(self, Self::Sarvam { .. })
    }
}

/// The small, fast Bangla model.
pub const SMALL: &str = "bangla-fast";
/// The bigger one, which makes fewer mistakes.
pub const BANGLA: &str = "bangla";
const SMALL_FOLDER: &str = "bangla-fast";
const SMALL_FROM: &str = "https://huggingface.co/csukuangfj2/sherpa-onnx-streaming-zipformer-bn-vosk-2026-02-09/resolve/4a761bfbd996b144c15ab101c0feb3a10078df0c/";
/// Its files, with their size and SHA-256.
const SMALL_FILES: [(&str, u64, &str); 4] = [
    (
        fast_bangla::ENCODER,
        90_994_145,
        "779f2412d6fa56f76be9fe71349cdf3edd10434ae9b1fc5e49834fb904320516",
    ),
    (
        fast_bangla::DECODER,
        2_093_080,
        "fc03e8ca154593b95748198a56de115d4e6048d97c41692f93dfefb05f3693b4",
    ),
    (
        fast_bangla::JOINER,
        1_026_462,
        "1df7319f4f9c36d7130cacaf629e1d52e904070e7a14bca9d4f209edeb162da6",
    ),
    (
        fast_bangla::WORD_PARTS,
        6_252,
        "6f3a4d64d7da07e7dd7f3fd679e07607be3ec149d1b807726dbb8bbcc80a9fe1",
    ),
];

/// "Small and fast", for English and Bangla: the first choice.
pub const TINY: &str = "small-fast";
const TINY_FOLDER: &str = "small-fast";
const TINY_FROM: &str = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/";
/// Its files, with the size and SHA-256 of what comes: each one packed.
const TINY_FILES: [(&str, u64, &str); 4] = [
    (
        tiny::QUIET,
        1_936_861,
        "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13",
    ),
    (
        tiny::WHICH,
        3_877_996,
        "40237963d6012b31ac8a62a3efe887f0a1a1a07ed6dd99bf0b3e48b739029876",
    ),
    (
        tiny::ENGLISH,
        33_400_935,
        "5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53",
    ),
    (
        tiny::BANGLA,
        35_834_382,
        "acf676cdf33b97072f83224a5af7af105f1a4d86d7e448b6a4afc5d387cba791",
    ),
];
/// Whether "Small and fast" hears only one language.
const ONE_LANGUAGE: &str = "hearing_language";

/// The English model Mikuda has always had. Without a choice it is still used
/// where it is here and "Small and fast" is not.
pub const FIRST: &str = "english";
const OWN_FILE: &str = "hearing-models.txt";
const OWN: &str = "own-";
/// How every Whisper file begins.
const MAGIC: [u8; 4] = *b"lmgg";
/// Read this much at a time.
const PIECE: usize = 1 << 16;
const NAME_LONGEST: usize = 40;

fn ours() -> Vec<Model> {
    let model = |id: &str, title: &str, about: &str, size, language, kind| Model {
        id: id.into(),
        title: title.into(),
        about: about.into(),
        size,
        language,
        kind,
    };
    vec![
        model(
            TINY,
            "Small and fast",
            "English and Bangla. Finds out itself which one you speak. Well under a second a \
             sentence. The big Bangla model makes fewer mistakes. Apache 2.0.",
            TINY_FILES.iter().map(|(_, size, _)| size).sum(),
            Language::Any,
            Kind::Tiny,
        ),
        model(
            FIRST,
            "English, fast",
            "Whisper base.en. Quick on any PC: about 0.3 s a sentence. English only.",
            147_964_211,
            Language::English,
            Kind::Download {
                file: "ggml-base.en.bin",
                url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin",
                sha256: "a03779c86df3323075f5e796cb2ce5029f00ec8869eee3fdfb897afe36c6d002",
            },
        ),
        model(
            "english-clear",
            "English, better recognition",
            "Whisper small.en, quantized. A larger local English model for clearer recognition. It may take longer on a slower PC.",
            190_098_681,
            Language::English,
            Kind::Download {
                file: "ggml-small.en-q5_1.bin",
                url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.en-q5_1.bin",
                sha256: "bfdff4894dcb76bbf647d56263ea2a96645423f1669176f4844a1bf8e478ad30",
            },
        ),
        model(
            SMALL,
            "Bangla, fast",
            "A small model for Bangla only. Well under a second a sentence. Makes more mistakes \
             than the big Bangla model, and writes no commas or full stops. Apache 2.0.",
            SMALL_FILES.iter().map(|(_, size, _)| size).sum(),
            Language::Bangla,
            Kind::Small,
        ),
        model(
            BANGLA,
            "Bangla",
            "Whisper Medium, trained on Bangla. Far fewer mistakes than plain Whisper. \
             About 1 to 3 s a sentence. Apache 2.0.",
            823_414_983,
            Language::Bangla,
            Kind::Download {
                file: "bangla-whisper-medium-q8_0.bin",
                url: "https://huggingface.co/SayedShaun/bengali-whisper-medium-ggml/resolve/main/ggml-model-q8_0.bin",
                sha256: "a6827a244c5041a5c97a9d04e5b0a8076f0aad38faef5dbec8943d833dfe04eb",
            },
        ),
        model(
            "turbo",
            "Many languages",
            "Whisper Turbo, 99 languages, finds the language itself. Slower, and weaker in \
             Bangla than the Bangla model.",
            574_041_195,
            Language::Any,
            Kind::Download {
                file: "ggml-large-v3-turbo-q5_0.bin",
                url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin",
                sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
            },
        ),
        model(
            "sarvam",
            "Cloud: Sarvam",
            "The fewest mistakes in Bangla, and fast. No download. Your voice goes to Sarvam \
             in India. Needs a Sarvam key. Never in private mode.",
            0,
            Language::Bangla,
            Kind::Cloud,
        ),
    ]
}

fn whisper_folder(system: &dyn System) -> Option<PathBuf> {
    super::whisper_folder(system)
}

fn own_file(system: &dyn System) -> Option<PathBuf> {
    Some(system.data_folder()?.join(OWN_FILE))
}

/// The models the user added: one a line, `name<TAB>language<TAB>path`.
fn own(system: &dyn System) -> Vec<Model> {
    let Some(text) = own_file(system).and_then(|file| fs::read_to_string(file).ok()) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            let (name, language, path) = (parts.next()?, parts.next()?, parts.next()?);
            let language = Language::read(language)?;
            Some(Model {
                id: format!("{OWN}{}", slug(name)),
                title: name.into(),
                about: format!("Added by you. {}.", language.in_words()),
                size: fs::metadata(path).map_or(0, |m| m.len()),
                language,
                kind: Kind::Own(PathBuf::from(path)),
            })
        })
        .collect()
}

fn slug(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect()
}

/// Every model there is to choose from, ours first.
pub fn all(system: &dyn System) -> Vec<Model> {
    let mut all = ours();
    // Only where the library that runs it is built. Without the voice files
    // that library comes with it.
    let can = super::pack::engine_files(system).is_some();
    all.retain(|model| can || model.kind != Kind::Small);
    for model in &mut all {
        if model.kind == Kind::Small {
            model.size += super::pack::engine_size(system);
        }
        if model.kind == Kind::Tiny {
            model.language = one_language(system);
        }
    }
    all.extend(own(system));
    all
}

pub fn find(system: &dyn System, id: &str) -> Option<Model> {
    all(system).into_iter().find(|model| model.id == id)
}

/// The folder of the small Bangla model.
fn small_folder(system: &dyn System) -> Option<PathBuf> {
    Some(whisper_folder(system)?.join(SMALL_FOLDER))
}

/// The folder of "Small and fast".
fn tiny_folder(system: &dyn System) -> Option<PathBuf> {
    Some(whisper_folder(system)?.join(TINY_FOLDER))
}

/// What "Small and fast" listens for: one language, or the one it finds.
pub fn one_language(system: &dyn System) -> Language {
    settings::get(system, ONE_LANGUAGE)
        .and_then(|word| Language::read(&word))
        .unwrap_or(Language::Any)
}

/// From the next sentence on.
pub fn set_one_language(system: &dyn System, word: &str) -> Result<(), String> {
    let language = Language::read(word).ok_or("I do not know that language.")?;
    let kept = (language != Language::Any).then(|| language.code().into());
    settings::set(system, &[(ONE_LANGUAGE, kept)])
}

/// Mikuda's own language changed: "Small and fast" must not stay held to the
/// other one.
pub fn hear_too(system: &dyn System, word: &str) {
    let held = one_language(system);
    if chosen_id(system) == TINY && held != Language::Any && held.code() != word {
        let _ = set_one_language(system, "auto");
    }
}

/// All that must be here to hear with this model, apart from Whisper's program.
pub fn files(system: &dyn System, model: &Model) -> Vec<PathBuf> {
    if model.kind == Kind::Tiny {
        let folder = tiny_folder(system).unwrap_or_default();
        return TINY_FILES.map(|(file, ..)| folder.join(file)).into();
    }
    if model.kind != Kind::Small {
        return file(system, model).into_iter().collect();
    }
    let folder = small_folder(system).unwrap_or_default();
    let ours = SMALL_FILES.iter().map(|(file, ..)| folder.join(file));
    ours.chain(super::pack::engine_files(system).unwrap_or_default())
        .collect()
}

/// Which Bangla model to use: the better one, or a fast one when only that
/// is here.
pub fn bangla_here(system: &dyn System) -> &'static str {
    let here = |id| find(system, id).is_some_and(|model| problem(system, &model).is_none());
    [BANGLA, SMALL, TINY]
        .into_iter()
        .find(|id| here(id))
        .unwrap_or(BANGLA)
}

/// Where the model's file is, if it is one file.
pub fn file(system: &dyn System, model: &Model) -> Option<PathBuf> {
    match &model.kind {
        Kind::Download { file, .. } => Some(whisper_folder(system)?.join(file)),
        Kind::Own(path) => Some(path.clone()),
        Kind::Small | Kind::Tiny | Kind::Cloud => None,
    }
}

/// Whether it can be used now, or why not.
pub fn problem(system: &dyn System, model: &Model) -> Option<String> {
    match &model.kind {
        Kind::Cloud if settings::private(system) => Some(settings::PRIVATE.into()),
        Kind::Cloud if keys::found(system, Key::Sarvam).is_none() => {
            Some("Add your Sarvam key first.".into())
        }
        Kind::Cloud => None,
        Kind::Download { .. } => file(system, model)
            .filter(|file| file.is_file())
            .is_none()
            .then(|| "Not downloaded yet.".into()),
        Kind::Small | Kind::Tiny => (whisper_folder(system).is_none()
            || files(system, model).iter().any(|file| !file.is_file()))
        .then(|| "Not downloaded yet.".into()),
        Kind::Own(path) => {
            (!path.is_file()).then(|| format!("The file is not there any more: {}", path.display()))
        }
    }
}

pub fn chosen_id(system: &dyn System) -> String {
    settings::get(system, "hearing")
        .filter(|id| find(system, id).is_some())
        .unwrap_or_else(|| first(system).into())
}

/// Used when nothing is chosen. Who has only the English model keeps it.
fn first(system: &dyn System) -> &'static str {
    let here = |id| find(system, id).is_some_and(|model| problem(system, &model).is_none());
    if !here(TINY) && here(FIRST) {
        FIRST
    } else {
        TINY
    }
}

pub fn chosen(system: &dyn System) -> Model {
    find(system, &chosen_id(system))
        .or_else(|| find(system, TINY))
        .expect("the first model is always there")
}

/// What hears now. An error says why it cannot.
pub fn ear(system: &dyn System) -> Result<Ear, String> {
    let model = chosen(system);
    if let Some(why) = problem(system, &model) {
        return Err(why);
    }
    if model.kind == Kind::Small {
        let model = small_folder(system).ok_or("There is no folder for models here.")?;
        return Ok(Ear::Small { model });
    }
    if model.kind == Kind::Tiny {
        return Ok(Ear::Tiny {
            model: tiny_folder(system).ok_or("There is no folder for models here.")?,
            language: model.language,
        });
    }
    Ok(match file(system, &model) {
        Some(model_file) => Ear::Whisper {
            model: model_file,
            language: model.language,
        },
        None => Ear::Sarvam {
            language: model.language,
        },
    })
}

/// Use this one from the next sentence on.
pub fn choose(system: &dyn System, id: &str) -> Result<Model, String> {
    let model = find(system, id).ok_or("I do not know that model.")?;
    if let Some(why) = problem(system, &model) {
        return Err(why);
    }
    settings::set(system, &[("hearing", Some(id.into()))])?;
    Ok(model)
}

/// Whether a file is a model that Mikuda's Whisper can read.
pub fn is_whisper(path: &Path) -> Result<(), String> {
    let mut start = [0; 4];
    let read = fs::File::open(path).and_then(|mut file| file.read_exact(&mut start));
    match read {
        Err(_) if !path.is_file() => Err(format!("There is no file at {}.", path.display())),
        Err(_) => Err("I cannot read that file.".into()),
        Ok(()) if start == MAGIC => Ok(()),
        Ok(()) => Err(
            "That is not a Whisper model for whisper.cpp. Use a ggml .bin file: \
                       other formats, such as .safetensors, .onnx, .nemo or .gguf, do not work."
                .into(),
        ),
    }
}

/// Add a model the user downloaded. Returns its id.
pub fn add(system: &dyn System, name: &str, language: &str, path: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > NAME_LONGEST || name.chars().any(char::is_control)
    {
        return Err(format!("Give it a name of 1 to {NAME_LONGEST} letters."));
    }
    let language = Language::read(language).ok_or("Choose its language.")?;
    // "Copy as path" puts quotes around it.
    let path = path.trim().trim_matches('"').trim();
    if path.is_empty() || path.contains(['\t', '\n']) {
        return Err("Paste the path of the model file.".into());
    }
    is_whisper(Path::new(path))?;
    let id = format!("{OWN}{}", slug(name));
    if all(system).iter().any(|model| model.id == id) {
        return Err("A model with that name is there already.".into());
    }
    let file = own_file(system).ok_or("I could not remember that model.")?;
    let mut text = fs::read_to_string(&file).unwrap_or_default();
    text += &format!("{name}\t{}\t{path}\n", language.code());
    settings::write_safely(&file, &text).map_err(|_| "I could not remember that model.")?;
    Ok(id)
}

/// Forget a model the user added. Its file is not touched.
pub fn remove(system: &dyn System, id: &str) -> Result<(), String> {
    if !id.starts_with(OWN) {
        return Err("Only models you added can be removed.".into());
    }
    let file = own_file(system).ok_or("Nothing to remove.")?;
    let text = fs::read_to_string(&file).map_err(|_| "Nothing to remove.")?;
    let kept: String = text
        .lines()
        .filter(|line| {
            let name = line.split('\t').next().unwrap_or_default();
            format!("{OWN}{}", slug(name)) != id
        })
        .map(|line| format!("{line}\n"))
        .collect();
    settings::write_safely(&file, &kept).map_err(|_| "I could not change the list.")?;
    if settings::get(system, "hearing").as_deref() == Some(id) {
        settings::set(system, &[("hearing", None)])?;
    }
    Ok(())
}

/// How a download goes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Progress {
    pub got: u64,
    pub total: u64,
    /// Set when it failed.
    pub problem: Option<String>,
}

struct Going {
    progress: Progress,
    stop: Arc<AtomicBool>,
}

static GOING: Mutex<BTreeMap<String, Going>> = Mutex::new(BTreeMap::new());

fn going() -> std::sync::MutexGuard<'static, BTreeMap<String, Going>> {
    GOING.lock().unwrap_or_else(|e| e.into_inner())
}

/// How the download of a model goes, if one was started since Mikuda began.
pub fn progress(id: &str) -> Option<Progress> {
    going().get(id).map(|going| going.progress.clone())
}

/// Stop a download. What was fetched is thrown away.
pub fn stop(id: &str) {
    if let Some(going) = going().get(id) {
        going.stop.store(true, Ordering::Relaxed);
    }
}

/// How big a download is, once that is known.
pub(crate) fn set_total(id: &str, total: u64) {
    if let Some(going) = going().get_mut(id) {
        going.progress.total = total;
    }
}

/// Whether it is downloading now.
pub fn is_going(id: &str) -> bool {
    progress(id).is_some_and(|progress| progress.problem.is_none())
}

/// Start downloading one of ours, beside everything else.
pub fn download(system: Arc<dyn System>, id: &str) -> Result<(), String> {
    let model = find(&*system, id).ok_or("I do not know that model.")?;
    // The voice files bring the model that is used now too.
    let coming = super::pack::brings(&*system, id) && is_going(super::pack::PACK);
    if coming {
        return Err("It is coming with the voice files already.".into());
    }
    if model.kind == Kind::Tiny {
        if problem(&*system, &model).is_none() {
            return Err("It is downloaded already.".into());
        }
        return begin(id, model.size, move |stop, tell| {
            fetch_tiny(&*system, stop, tell, &grab)
        });
    }
    if model.kind == Kind::Small {
        if problem(&*system, &model).is_none() {
            return Err("It is downloaded already.".into());
        }
        // Both would write the same library.
        if is_going(super::pack::PACK) && super::pack::engine_size(&*system) > 0 {
            return Err("The voice files are downloading. Wait for them, or stop them.".into());
        }
        return begin(id, model.size, move |stop, tell| {
            fetch_small(&*system, stop, tell, &grab)
        });
    }
    let Kind::Download { url, sha256, .. } = model.kind else {
        return Err("Only Mikuda's own models can be downloaded here.".into());
    };
    let to = file(&*system, &model).ok_or("There is no folder for models here.")?;
    if to.is_file() {
        return Err("It is downloaded already.".into());
    }
    begin(id, model.size, move |stop, tell| {
        grab(url, &to, model.size, sha256, stop, tell)
    })
}

/// The small Bangla model, and the library that runs it when it is not here.
fn fetch_small(
    system: &dyn System,
    stop: &AtomicBool,
    tell: &dyn Fn(u64),
    grab: &super::pack::Grab,
) -> Result<(), String> {
    let mut before = super::pack::engine_size(system);
    super::pack::fetch_engine(system, stop, tell, grab)?;
    let folder = small_folder(system).ok_or("There is no folder for models here.")?;
    for (file, size, sha256) in SMALL_FILES {
        let to = folder.join(file);
        // From an earlier try. Only a file that was checked has this name.
        if !to.is_file() {
            let so_far = |got| tell(before + got);
            grab(
                &format!("{SMALL_FROM}{file}"),
                &to,
                size,
                sha256,
                stop,
                &so_far,
            )?;
        }
        before += size;
        tell(before);
    }
    Ok(())
}

/// The files of "Small and fast". Each comes packed, is checked, and gets its
/// own name only when it is whole.
pub(super) fn fetch_tiny(
    system: &dyn System,
    stop: &AtomicBool,
    tell: &dyn Fn(u64),
    grab: &super::pack::Grab,
) -> Result<(), String> {
    let folder = tiny_folder(system).ok_or("There is no folder for models here.")?;
    let mut before = 0;
    for (file, size, sha256) in TINY_FILES {
        let to = folder.join(file);
        if !to.is_file() {
            let packed = folder.join(format!("{file}.gz"));
            let so_far = |got| tell(before + got);
            let url = format!("{TINY_FROM}{file}.gz");
            grab(&url, &packed, size, sha256, stop, &so_far)?;
            let done = unpack(&packed, &to);
            let _ = fs::remove_file(&packed);
            done.map_err(|_| "I could not unpack the model. Is the disk full?")?;
        }
        before += size;
        tell(before);
    }
    Ok(())
}

fn unpack(packed: &Path, to: &Path) -> io::Result<()> {
    let fresh = part_of(to);
    let done = (|| {
        let mut from = flate2::read::GzDecoder::new(fs::File::open(packed)?);
        io::copy(&mut from, &mut fs::File::create(&fresh)?)?;
        fs::rename(&fresh, to)
    })();
    if done.is_err() {
        let _ = fs::remove_file(&fresh);
    }
    done
}

/// Run a download beside everything else, with its progress under this name.
pub(crate) fn begin(
    id: &str,
    total: u64,
    work: impl FnOnce(&AtomicBool, &dyn Fn(u64)) -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    let stop = Arc::new(AtomicBool::new(false));
    {
        let mut going = going();
        if going
            .get(id)
            .is_some_and(|going| going.progress.problem.is_none())
        {
            return Err("It is downloading already.".into());
        }
        let progress = Progress {
            total,
            ..Progress::default()
        };
        let entry = Going {
            progress,
            stop: stop.clone(),
        };
        going.insert(id.into(), entry);
    }
    let id = id.to_owned();
    thread::spawn(move || {
        let tell = |got| {
            if let Some(going) = going().get_mut(&id) {
                going.progress.got = got;
            }
        };
        // If it crashes, the user must see that, not a percent that stands still.
        let done = catch_unwind(AssertUnwindSafe(|| work(&stop, &tell)))
            .unwrap_or_else(|_| Err("The download failed. Try again.".into()));
        let mut going = going();
        match done {
            // Done: the file itself now says it is there.
            Ok(()) => drop(going.remove(&id)),
            Err(why) => {
                if let Some(entry) = going.get_mut(&id) {
                    entry.progress.problem = Some(why);
                }
            }
        }
    });
    Ok(())
}

/// Fetch a file, check it and put it in its place. What an earlier try left,
/// also before Mikuda was closed, is not fetched again.
pub(crate) fn grab(
    url: &str,
    to: &Path,
    size: u64,
    sha256: &str,
    stop: &AtomicBool,
    tell: &dyn Fn(u64),
) -> Result<(), String> {
    let agent = agent();
    let mut open = |from| open(&agent, url, from);
    let before = left(to, size);
    let mut steady = Steady {
        open: &mut open,
        stop,
        size,
        got: before,
        reader: None,
        tries: 0,
        wait: Duration::from_secs(1),
    };
    save_on(&mut steady, to, before, size, sha256, stop, tell)
}

/// How much of this file an earlier try left. Its check number is still
/// counted over all of it, so a wrong beginning is never used.
fn left(to: &Path, size: u64) -> u64 {
    fs::metadata(part_of(to))
        .map(|part| part.len())
        .ok()
        .filter(|got| *got < size)
        .unwrap_or(0)
}

fn part_of(to: &Path) -> PathBuf {
    to.with_extension("part")
}

/// No limit for the whole download, as a slow line may take an hour. But a
/// line that gives nothing for `SILENCE` counts as broken.
fn agent() -> ureq::Agent {
    const SILENCE: Option<Duration> = Some(Duration::from_secs(15));
    ureq::Agent::config_builder()
        .tls_config(tls())
        .timeout_resolve(SILENCE)
        .timeout_connect(SILENCE)
        .timeout_recv_response(SILENCE)
        .timeout_per_read(SILENCE)
        .build()
        .new_agent()
}

/// Ask for the file, from this byte on.
fn open(agent: &ureq::Agent, url: &str, from: u64) -> Result<Box<dyn Read>, &'static str> {
    let mut ask = agent.get(url);
    if from > 0 {
        ask = ask.header("Range", format!("bytes={from}-"));
    }
    let answer = ask.call().map_err(|_| NO_START)?;
    // Anything else would be the file from its beginning again.
    if from > 0 && answer.status() != 206 {
        return Err(BROKE_OFF);
    }
    Ok(Box::new(answer.into_body().into_reader()))
}

const NO_START: &str = "The download could not start. Is the internet on?";
const BROKE_OFF: &str = "The download broke off. Is the internet on? Try again.";
/// So many times in a row with nothing new, and it gives up.
const TRIES: u32 = 4;

/// Asks for the file, from a byte on.
type Open<'a> = dyn FnMut(u64) -> Result<Box<dyn Read>, &'static str> + 'a;

/// A download that goes on where it was when the line breaks.
struct Steady<'a> {
    open: &'a mut Open<'a>,
    stop: &'a AtomicBool,
    size: u64,
    got: u64,
    reader: Option<Box<dyn Read>>,
    tries: u32,
    /// Before the second try; longer before each one after it.
    wait: Duration,
}

impl Steady<'_> {
    /// Wait a little before the next try, or give up.
    fn again(&mut self) -> io::Result<()> {
        self.reader = None;
        self.tries += 1;
        if self.tries >= TRIES {
            let why = if self.got == 0 { NO_START } else { BROKE_OFF };
            return Err(io::Error::other(why));
        }
        let until = Instant::now() + self.wait * self.tries;
        while Instant::now() < until && !self.stop.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(50));
        }
        Ok(())
    }
}

impl Read for Steady<'_> {
    fn read(&mut self, piece: &mut [u8]) -> io::Result<usize> {
        loop {
            if self.stop.load(Ordering::Relaxed) {
                return Err(io::Error::other(STOPPED));
            }
            let Some(reader) = &mut self.reader else {
                match (self.open)(self.got) {
                    Ok(reader) => self.reader = Some(reader),
                    Err(_) => self.again()?,
                }
                continue;
            };
            match reader.read(piece) {
                // It ended too early.
                Ok(0) if self.got < self.size => self.again()?,
                Ok(count) => {
                    self.got += count as u64;
                    self.tries = 0;
                    return Ok(count);
                }
                Err(_) => self.again()?,
            }
        }
    }
}

const STOPPED: &str = "Download stopped.";

/// Write it beside its place, check it, and only then put it in its place.
#[cfg(test)]
pub(crate) fn save(
    from: &mut dyn Read,
    to: &Path,
    size: u64,
    sha256: &str,
    stop: &AtomicBool,
    tell: &dyn Fn(u64),
) -> Result<(), String> {
    save_on(from, to, 0, size, sha256, stop, tell)
}

/// The same, after the first `before` bytes that are there already.
fn save_on(
    from: &mut dyn Read,
    to: &Path,
    before: u64,
    size: u64,
    sha256: &str,
    stop: &AtomicBool,
    tell: &dyn Fn(u64),
) -> Result<(), String> {
    const BROKEN: &str = "The download was broken. Try again.";
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder).map_err(|_| "I cannot write the model's folder.")?;
    }
    const NO_FILE: &str = "I cannot write the model's file.";
    let part = part_of(to);
    // A line that broke off keeps what came. Stopped or wrong, it goes.
    let mut keep = false;
    let result = (|| {
        let mut hash = Sha256::new();
        let mut piece = vec![0; PIECE];
        let mut out = if before == 0 {
            fs::File::create(&part).map_err(|_| NO_FILE)?
        } else {
            let mut old = fs::File::open(&part).map_err(|_| NO_FILE)?;
            loop {
                let count = old.read(&mut piece).map_err(|_| NO_FILE)?;
                if count == 0 {
                    break;
                }
                hash.update(&piece[..count]);
            }
            tell(before);
            fs::OpenOptions::new()
                .append(true)
                .open(&part)
                .map_err(|_| NO_FILE)?
        };
        let mut got = before;
        loop {
            if stop.load(Ordering::Relaxed) {
                return Err(STOPPED.to_owned());
            }
            let count = from.read(&mut piece).map_err(|why| {
                let why = why.to_string();
                keep = why == BROKE_OFF && got > 0;
                why
            })?;
            if count == 0 {
                break;
            }
            got += count as u64;
            if size > 0 && got > size {
                return Err(BROKEN.into());
            }
            hash.update(&piece[..count]);
            out.write_all(&piece[..count])
                .map_err(|_| "The disk is full, or I cannot write there.")?;
            tell(got);
        }
        out.flush().map_err(|_| BROKEN)?;
        let found: String = hash
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        if (size > 0 && got != size) || found != sha256 {
            return Err(BROKEN.into());
        }
        Ok(())
    })();
    match result {
        Ok(()) => {
            fs::rename(&part, to).map_err(|_| "I could not put the model in its place.".into())
        }
        Err(why) => {
            if !keep {
                let _ = fs::remove_file(&part);
            }
            Err(why)
        }
    }
}

/// How big, in words.
pub fn size_in_words(bytes: u64) -> String {
    const MB: u64 = 1_000_000;
    match bytes {
        0 => String::new(),
        bytes if bytes >= 1_000 * MB => format!("{:.1} GB", bytes as f64 / (1_000 * MB) as f64),
        bytes => format!("{} MB", (bytes + MB / 2) / MB),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;

    fn desk() -> (Pretend, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(dir.path().to_owned());
        // The big folder, where Whisper lives, needs this.
        desk.world().knows_voices = true;
        (desk, dir)
    }

    use crate::voice::pack::pretend_grab;

    fn whisper_file(dir: &Path, name: &str) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, b"lmgg and the rest").unwrap();
        path
    }

    #[test]
    fn a_download_goes_on_where_an_earlier_one_broke_off() {
        let dir = tempfile::tempdir().unwrap();
        let to = dir.path().join("model.bin");
        let whole = b"all of the model".to_vec();
        let sum: String = Sha256::digest(&whole)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let size = whole.len() as u64;
        struct Broken(Vec<u8>);
        impl Read for Broken {
            fn read(&mut self, piece: &mut [u8]) -> io::Result<usize> {
                if self.0.is_empty() {
                    return Err(io::Error::other(BROKE_OFF));
                }
                piece[..self.0.len()].copy_from_slice(&self.0);
                Ok(std::mem::take(&mut self.0).len())
            }
        }
        let stop = AtomicBool::new(false);
        let mut first = Broken(whole[..6].to_vec());
        assert!(save(&mut first, &to, size, &sum, &stop, &|_| {}).is_err());
        assert_eq!(left(&to, size), 6);
        let mut rest = &whole[6..];
        save_on(&mut rest, &to, 6, size, &sum, &stop, &|_| {}).unwrap();
        assert_eq!(fs::read(&to).unwrap(), whole);
        assert_eq!(left(&to, size), 0);

        // A wrong beginning is found by the check number, and goes.
        fs::remove_file(&to).unwrap();
        fs::write(part_of(&to), b"wrong!").unwrap();
        let mut rest = &whole[6..];
        assert!(save_on(&mut rest, &to, 6, size, &sum, &stop, &|_| {}).is_err());
        assert!(!to.exists() && !part_of(&to).exists());

        // The user's own Stop leaves nothing.
        fs::write(part_of(&to), &whole[..6]).unwrap();
        stop.store(true, Ordering::Relaxed);
        let mut rest = &whole[6..];
        assert!(save_on(&mut rest, &to, 6, size, &sum, &stop, &|_| {}).is_err());
        assert!(!part_of(&to).exists());
    }

    /// Puts an empty English model where it belongs.
    fn old_english(desk: &Pretend) {
        let to = file(desk, &find(desk, FIRST).unwrap()).unwrap();
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::write(to, MAGIC).unwrap();
    }

    #[test]
    fn small_and_fast_is_first_and_who_has_english_keeps_it_until_it_is_here() {
        let (desk, _dir) = desk();
        assert_eq!(all(&desk)[0].id, TINY);
        assert_eq!(chosen_id(&desk), TINY);
        assert_eq!(size_in_words(chosen(&desk).size), "75 MB");
        assert!(ear(&desk).is_err() && super::super::cannot_hear(&desk).is_some());
        // Not downloaded: it cannot be chosen.
        assert!(choose(&desk, "bangla").is_err());
        assert!(choose(&desk, "klingon").is_err());

        old_english(&desk);
        assert_eq!(chosen_id(&desk), FIRST);
        assert_eq!(chosen(&desk).language, Language::English);
        let (stop, tell) = (AtomicBool::new(false), |_| {});
        fetch_tiny(&desk, &stop, &tell, &pretend_grab).unwrap();
        assert_eq!(chosen_id(&desk), TINY);
        // A choice stays.
        choose(&desk, FIRST).unwrap();
        assert_eq!(chosen_id(&desk), FIRST);
    }

    #[test]
    fn small_and_fast_is_unpacked_whole_and_hears_two_languages_or_one() {
        let (desk, dir) = desk();
        let (stop, seen) = (AtomicBool::new(false), Mutex::new(0));
        let tell = |got| *seen.lock().unwrap() = got;
        let folder = dir.path().join("whisper").join(TINY_FOLDER);
        // What came is no packed file: nothing is left of it, nor used.
        let bad = |_: &str, to: &Path, _, _: &str, _: &AtomicBool, _: &dyn Fn(u64)| {
            fs::create_dir_all(to.parent().unwrap()).unwrap();
            fs::write(to, b"nonsense").map_err(|e| e.to_string())
        };
        assert!(fetch_tiny(&desk, &stop, &tell, &bad).is_err());
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
        assert!(problem(&desk, &chosen(&desk)).is_some());

        fetch_tiny(&desk, &stop, &tell, &pretend_grab).unwrap();
        assert_eq!(*seen.lock().unwrap(), chosen(&desk).size);
        assert_eq!(fs::read_dir(&folder).unwrap().count(), TINY_FILES.len());
        let english = fs::read_to_string(folder.join(tiny::ENGLISH)).unwrap();
        assert!(english.ends_with("en-ru-uk.tzf.gz"), "{english}");
        let hears = |language| {
            Ok(Ear::Tiny {
                model: folder.clone(),
                language,
            })
        };
        assert_eq!(ear(&desk), hears(Language::Any));
        // It needs no Whisper, and stays on this PC in private mode.
        assert_eq!(super::super::cannot_hear(&desk), None);
        settings::set(&desk, &[("private", Some("true".into()))]).unwrap();
        assert!(ear(&desk).unwrap().is_here());
        assert_eq!(bangla_here(&desk), TINY);

        set_one_language(&desk, "bn").unwrap();
        assert_eq!(ear(&desk), hears(Language::Bangla));
        assert!(set_one_language(&desk, "xx").is_err());
        hear_too(&desk, "bn");
        assert_eq!(one_language(&desk), Language::Bangla, "already right");
        hear_too(&desk, "en");
        assert_eq!(one_language(&desk), Language::Any);
        set_one_language(&desk, "en").unwrap();
        set_one_language(&desk, "auto").unwrap();
        assert_eq!(ear(&desk), hears(Language::Any));
    }

    #[test]
    fn a_downloaded_model_can_be_chosen_and_hears_its_language() {
        let (desk, _dir) = desk();
        let bangla = find(&desk, "bangla").unwrap();
        let path = file(&desk, &bangla).unwrap();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        whisper_file(path.parent().unwrap(), "bangla-whisper-medium-q8_0.bin");
        assert_eq!(problem(&desk, &bangla), None);
        choose(&desk, "bangla").unwrap();
        assert_eq!(
            ear(&desk),
            Ok(Ear::Whisper {
                model: path.clone(),
                language: Language::Bangla
            })
        );
        // Gone again: it says so, and is not used.
        fs::remove_file(&path).unwrap();
        assert!(ear(&desk).is_err());
    }

    #[test]
    fn the_small_bangla_model_comes_with_its_library_and_hears() {
        let (desk, dir) = desk();
        let small = || find(&desk, SMALL).unwrap();
        assert_eq!(size_in_words(small().size), "123 MB", "with the library");
        assert!(choose(&desk, SMALL).is_err());
        let (stop, seen) = (AtomicBool::new(false), Mutex::new(0));
        let total = small().size;
        let tell = |got| {
            let mut seen = seen.lock().unwrap();
            assert!(got >= *seen && got <= total, "{got} after {seen}");
            *seen = got;
        };
        // It breaks off at the last file: not used, and the rest stays.
        let breaks =
            |url: &str, to: &Path, size, sum: &str, stop: &AtomicBool, tell: &dyn Fn(u64)| {
                if url.ends_with(fast_bangla::WORD_PARTS) {
                    return Err("broke off".into());
                }
                pretend_grab(url, to, size, sum, stop, tell)
            };
        assert!(fetch_small(&desk, &stop, &tell, &breaks).is_err());
        assert!(problem(&desk, &small()).is_some());
        assert_eq!(size_in_words(small().size), "94 MB", "the library is here");

        *seen.lock().unwrap() = 0;
        let asked = Mutex::new(Vec::new());
        let count =
            |url: &str, to: &Path, size, sum: &str, stop: &AtomicBool, tell: &dyn Fn(u64)| {
                asked.lock().unwrap().push(url.to_owned());
                pretend_grab(url, to, size, sum, stop, tell)
            };
        fetch_small(&desk, &stop, &tell, &count).unwrap();
        assert_eq!(*seen.lock().unwrap(), small().size);
        assert_eq!(asked.lock().unwrap().len(), 1, "only what was missing");
        assert_eq!(bangla_here(&desk), SMALL);
        choose(&desk, SMALL).unwrap();
        let model = dir.path().join("whisper").join(SMALL_FOLDER);
        assert_eq!(
            ear(&desk),
            Ok(Ear::Small {
                model: model.clone()
            })
        );
        // It needs no Whisper, and stays on this PC in private mode.
        assert_eq!(super::super::cannot_hear(&desk), None);
        settings::set(&desk, &[("private", Some("true".into()))]).unwrap();
        assert!(ear(&desk).unwrap().is_here());
        // With both here, "Bangla" means the one with fewer mistakes.
        let big = file(&desk, &find(&desk, BANGLA).unwrap()).unwrap();
        fs::write(big, MAGIC).unwrap();
        assert_eq!(bangla_here(&desk), BANGLA);
        fs::remove_file(model.join(fast_bangla::ENCODER)).unwrap();
        assert!(ear(&desk).is_err() && super::super::cannot_hear(&desk).is_some());
    }

    #[test]
    fn the_small_bangla_model_is_not_offered_where_its_library_is_not_built() {
        let (desk, dir) = desk();
        desk.world().ears = Some(dir.path().join("ears"));
        assert_eq!(find(&desk, SMALL), None);
        assert_eq!(bangla_here(&desk), BANGLA);
    }

    #[test]
    fn the_cloud_needs_a_key_and_never_works_in_private_mode() {
        let (desk, _dir) = desk();
        if keys::found(&desk, Key::Sarvam).is_some() {
            return;
        }
        let sarvam = find(&desk, "sarvam").unwrap();
        assert!(problem(&desk, &sarvam).unwrap().contains("Sarvam key"));
        keys::keep(&desk, Key::Sarvam, Some("sk_test_12345678")).unwrap();
        assert_eq!(problem(&desk, &sarvam), None);
        choose(&desk, "sarvam").unwrap();
        assert_eq!(
            ear(&desk),
            Ok(Ear::Sarvam {
                language: Language::Bangla
            })
        );
        settings::set(&desk, &[("private", Some("true".into()))]).unwrap();
        assert_eq!(ear(&desk), Err(settings::PRIVATE.into()));
    }

    #[test]
    fn only_whisper_files_can_be_added() {
        let (desk, dir) = desk();
        let good = whisper_file(dir.path(), "my model.bin");
        let bad = dir.path().join("model.safetensors");
        fs::write(&bad, b"{\"not\": 1}").unwrap();
        assert!(add(&desk, "Mine", "bn", &bad.display().to_string()).is_err());
        assert!(add(&desk, "Mine", "xx", &good.display().to_string()).is_err());
        assert!(add(&desk, "", "bn", &good.display().to_string()).is_err());
        assert!(add(&desk, "Mine", "bn", "C:\\not\\there.bin").is_err());
        // "Copy as path" adds quotes.
        let id = add(&desk, "My Bangla", "bn", &format!("\"{}\"", good.display())).unwrap();
        assert_eq!(id, "own-my-bangla");
        assert!(add(&desk, "My Bangla", "bn", &good.display().to_string()).is_err());
        let mine = find(&desk, &id).unwrap();
        assert_eq!(mine.kind, Kind::Own(good.clone()));
        assert_eq!(mine.language, Language::Bangla);
        choose(&desk, &id).unwrap();
        assert!(matches!(
            ear(&desk),
            Ok(Ear::Whisper {
                language: Language::Bangla,
                ..
            })
        ));
        // Removing forgets it, keeps the file, and the first one comes back.
        assert!(remove(&desk, "bangla").is_err());
        remove(&desk, &id).unwrap();
        assert!(good.is_file());
        assert_eq!(find(&desk, &id), None);
        assert_eq!(chosen_id(&desk), TINY);
    }

    #[test]
    fn a_download_is_used_only_when_it_is_whole_and_right() {
        let dir = tempfile::tempdir().unwrap();
        let to = dir.path().join("m.bin");
        let bytes = b"lmgg model";
        let right = "3413e69ff2db8852911b82a07a9a49e44d056d5fd4ba84272ce27f2822c3a921";
        let stop = AtomicBool::new(false);
        let seen = Mutex::new(0);
        let tell = |got| *seen.lock().unwrap() = got;
        // A wrong check, a wrong size, and a stop leave nothing behind.
        let wrong = "0".repeat(64);
        assert!(save(&mut &bytes[..], &to, 10, &wrong, &stop, &tell).is_err());
        assert!(save(&mut &bytes[..], &to, 9, right, &stop, &tell).is_err());
        assert!(save(&mut &bytes[..], &to, 11, right, &stop, &tell).is_err());
        stop.store(true, Ordering::Relaxed);
        assert_eq!(
            save(&mut &bytes[..], &to, 10, right, &stop, &tell),
            Err("Download stopped.".into())
        );
        assert!(!to.exists() && !to.with_extension("part").exists());
        stop.store(false, Ordering::Relaxed);
        save(&mut &bytes[..], &to, 10, right, &stop, &tell).unwrap();
        assert_eq!(fs::read(&to).unwrap(), bytes);
        assert_eq!(*seen.lock().unwrap(), 10);
    }

    #[test]
    fn our_models_are_whisper_files_with_a_check() {
        for model in ours() {
            if let Kind::Download { url, sha256, file } = model.kind {
                assert!(url.starts_with("https://huggingface.co/"), "{url}");
                assert_eq!(sha256.len(), 64);
                assert!(file.ends_with(".bin"));
                assert!(model.size > 100_000_000);
            }
        }
        assert_eq!(size_in_words(823_414_983), "823 MB");
        assert_eq!(size_in_words(1_600_000_000), "1.6 GB");
    }

    #[test]
    fn downloads_use_the_https_that_is_built_in() {
        let agent = agent();
        let provider = agent.config().tls_config().provider();
        assert_eq!(provider, ureq::tls::TlsProvider::NativeTls);
    }

    /// Reads all of "0123456789" through lines that each break after `each` bytes.
    fn through_broken_lines(each: usize, stop: &AtomicBool) -> (io::Result<Vec<u8>>, Vec<u64>) {
        let mut asked = Vec::new();
        let mut open = |from: u64| {
            asked.push(from);
            let rest = &b"0123456789"[from as usize..];
            Ok(Box::new(&rest[..each.min(rest.len())]) as Box<dyn Read>)
        };
        let mut steady = Steady {
            open: &mut open,
            stop,
            size: 10,
            got: 0,
            reader: None,
            tries: 0,
            wait: Duration::ZERO,
        };
        let mut all = Vec::new();
        let read = steady.read_to_end(&mut all).map(|_| all);
        (read, asked)
    }

    #[test]
    fn a_broken_line_goes_on_where_it_was() {
        let stop = AtomicBool::new(false);
        let (all, asked) = through_broken_lines(4, &stop);
        assert_eq!(all.unwrap(), b"0123456789");
        assert_eq!(asked, [0, 4, 8]);
        // Nothing ever comes: it gives up and says so.
        let (all, asked) = through_broken_lines(0, &stop);
        assert_eq!(all.unwrap_err().to_string(), NO_START);
        assert_eq!(asked.len(), TRIES as usize);
        stop.store(true, Ordering::Relaxed);
        let (all, asked) = through_broken_lines(4, &stop);
        assert_eq!(all.unwrap_err().to_string(), STOPPED);
        assert!(asked.is_empty());
    }

    #[test]
    fn a_crashed_download_says_so_and_can_be_tried_again() {
        begin("crash-test", 10, |_, _| panic!("on purpose")).unwrap();
        let until = Instant::now() + Duration::from_secs(10);
        while is_going("crash-test") && Instant::now() < until {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(progress("crash-test").unwrap().problem.is_some());
        begin("crash-test", 10, |_, _| Ok(())).unwrap();
    }

    /// The real "Small and fast", over the real internet, into a new folder.
    #[test]
    #[ignore = "downloads 75 MB"]
    fn the_real_small_and_fast_downloads() {
        let (desk, _dir) = desk();
        fetch_tiny(&desk, &AtomicBool::new(false), &|_| {}, &grab).unwrap();
        assert_eq!(problem(&desk, &chosen(&desk)), None);
        for file in files(&desk, &chosen(&desk)) {
            println!("{} {}", file.display(), fs::metadata(&file).unwrap().len());
        }
    }

    /// The real English model, over the real internet, into a new folder. Not
    /// part of the normal tests: it fetches 148 MB.
    #[test]
    #[ignore = "downloads 148 MB"]
    fn the_real_english_model_downloads() {
        let (_, dir) = desk();
        let model = ours().into_iter().find(|model| model.id == FIRST).unwrap();
        let Kind::Download { url, sha256, .. } = model.kind else {
            panic!("the English model is a download");
        };
        let to = dir.path().join("model.bin");
        let stop = AtomicBool::new(false);
        grab(url, &to, model.size, sha256, &stop, &|_| {}).unwrap();
        is_whisper(&to).unwrap();
        // The server goes on from the middle when asked to.
        let mut end = Vec::new();
        let mut rest = open(&super::agent(), url, model.size - 1_000).unwrap();
        rest.read_to_end(&mut end).unwrap();
        assert!(fs::read(&to).unwrap().ends_with(&end) && end.len() == 1_000);
    }
}
