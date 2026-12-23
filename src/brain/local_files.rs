//! What a local model needs on this computer: the engine, llama.cpp, and the
//! models we suggest. Nothing is downloaded until the user asks, and a
//! download is checked before it is used. See `docs/describe/dependencies.md`.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use serde_json::{Value, json};

use super::{Choice, local_model, program};
use crate::{
    system::{LocalEngine, System},
    voice::models::{self, size_in_words},
};

/// The engine's name among the downloads.
pub const ENGINE: &str = "local-engine";
/// Kept free on the disk after a download.
const SPARE: u64 = 1_000_000_000;
const NO_FOLDER: &str = "There is no folder for models here.";
const NOT_OFFERED: &str = "The local AI engine is not offered for this computer yet.";

#[derive(Debug)]
struct Engine {
    url: &'static str,
    size: u64,
    sha256: &'static str,
    /// The folder inside the archive, with its slash.
    inside: &'static str,
    /// Put in place in this order. The server itself is last, so it is only
    /// there when everything it needs is.
    files: &'static [&'static str],
}

/// llama.cpp v1.2.0 is build b13368. Both from its own GitHub releases.
static WINDOWS: Engine = Engine {
    url: "https://github.com/ggml-org/llama.cpp/releases/download/b13368/llama-b13368-bin-win-vulkan-x64.zip",
    size: 30_696_248,
    sha256: "77549767d85ad0fa04d8c5823394baad7b24ee032e2f444b065c65d51e125a07",
    inside: "",
    files: &[
        "LICENSE-LLVM-OpenMP",
        "libomp.dll",
        "ggml-base.dll",
        "ggml.dll",
        // The graphics card, and one for each kind of processor: it picks.
        "ggml-vulkan.dll",
        "ggml-cpu-alderlake.dll",
        "ggml-cpu-cannonlake.dll",
        "ggml-cpu-cascadelake.dll",
        "ggml-cpu-cooperlake.dll",
        "ggml-cpu-haswell.dll",
        "ggml-cpu-icelake.dll",
        "ggml-cpu-ivybridge.dll",
        "ggml-cpu-piledriver.dll",
        "ggml-cpu-sandybridge.dll",
        "ggml-cpu-sapphirerapids.dll",
        "ggml-cpu-skylakex.dll",
        "ggml-cpu-sse42.dll",
        "ggml-cpu-x64.dll",
        "ggml-cpu-zen4.dll",
        "llama.dll",
        "mtmd.dll",
        "llama-common.dll",
        "llama-server-impl.dll",
        "llama-server.exe",
    ],
};

static MAC: Engine = Engine {
    url: "https://github.com/ggml-org/llama.cpp/releases/download/b13368/llama-b13368-bin-macos-arm64.tar.gz",
    size: 17_629_551,
    sha256: "615d610946ca893197d29d6fe4fced29db4a65aafc06c6883617902cdf8b066c",
    inside: "llama-b13368/",
    // Each library, and the short name it is asked for by, which is a link.
    files: &[
        "LICENSE",
        "libggml-base.1.3.0.dylib",
        "libggml-base.1.dylib",
        "libggml-cpu.1.3.0.dylib",
        "libggml-cpu.1.dylib",
        "libggml-blas.1.3.0.dylib",
        "libggml-blas.1.dylib",
        "libggml-metal.1.3.0.dylib",
        "libggml-metal.1.dylib",
        "libggml-rpc.1.3.0.dylib",
        "libggml-rpc.1.dylib",
        "libggml.1.3.0.dylib",
        "libggml.1.dylib",
        "libllama.1.2.0.dylib",
        "libllama.1.dylib",
        "libmtmd.1.2.0.dylib",
        "libmtmd.1.dylib",
        "libllama-common.1.2.0.dylib",
        "libllama-common.1.dylib",
        "libllama-server-impl.dylib",
        "llama-server",
    ],
};

fn engine(system: &dyn System) -> Option<&'static Engine> {
    Some(match system.local_engine()? {
        LocalEngine::WindowsVulkan => &WINDOWS,
        LocalEngine::MacMetal => &MAC,
    })
}

#[derive(Debug)]
struct File {
    name: &'static str,
    url: &'static str,
    size: u64,
    sha256: &'static str,
}

#[derive(Debug)]
struct Model {
    id: &'static str,
    title: &'static str,
    about: &'static str,
    folder: &'static str,
    /// The memory it wants, in bytes. Our estimate.
    memory: u64,
    /// What lets it see comes first: a model is never there without it.
    files: [File; 2],
}

const GB: u64 = 1_000_000_000;

/// All from Qwen, Apache 2.0, at one fixed version each.
static MODELS: [Model; 3] = [
    Model {
        id: "local-small",
        title: "Small",
        about: "Qwen3-VL 2B. The quickest, for simple tasks. Sees the screen. Apache 2.0.",
        folder: "qwen3-vl-2b",
        memory: 8 * GB,
        files: [
            File {
                name: "mmproj-Qwen3VL-2B-Instruct-Q8_0.gguf",
                url: "https://huggingface.co/Qwen/Qwen3-VL-2B-Instruct-GGUF/resolve/52d6c8ffea26cc873ac5ad116f8631268d7eb503/mmproj-Qwen3VL-2B-Instruct-Q8_0.gguf",
                size: 445_053_216,
                sha256: "f9a68fabba69c3b81e153367b2c7521030b0fa8bb0de400c9599c8e6725f9c82",
            },
            File {
                name: "Qwen3VL-2B-Instruct-Q4_K_M.gguf",
                url: "https://huggingface.co/Qwen/Qwen3-VL-2B-Instruct-GGUF/resolve/52d6c8ffea26cc873ac5ad116f8631268d7eb503/Qwen3VL-2B-Instruct-Q4_K_M.gguf",
                size: 1_107_409_952,
                sha256: "089d75c52f4b7ffc56ba998ffc50aae89fcafc755f9e7208aacca281dca6c2ae",
            },
        ],
    },
    Model {
        id: "local-medium",
        title: "Medium",
        about: "Qwen3-VL 4B. Understands more, and is slower. Sees the screen. Apache 2.0.",
        folder: "qwen3-vl-4b",
        memory: 16 * GB,
        files: [
            File {
                name: "mmproj-Qwen3VL-4B-Instruct-Q8_0.gguf",
                url: "https://huggingface.co/Qwen/Qwen3-VL-4B-Instruct-GGUF/resolve/1cd86afb9a95c410a6038ab3b40d8b578c892266/mmproj-Qwen3VL-4B-Instruct-Q8_0.gguf",
                size: 453_974_304,
                sha256: "30ba2c7dd3127a4561b6cba9d13d0f711c91bdb38742e2f56d73c8cb596bd06d",
            },
            File {
                name: "Qwen3VL-4B-Instruct-Q4_K_M.gguf",
                url: "https://huggingface.co/Qwen/Qwen3-VL-4B-Instruct-GGUF/resolve/1cd86afb9a95c410a6038ab3b40d8b578c892266/Qwen3VL-4B-Instruct-Q4_K_M.gguf",
                size: 2_497_281_664,
                sha256: "66358cb18bb6b3b1b6675aa412c7a88ef01d228f481184d13668e5201c730a0a",
            },
        ],
    },
    Model {
        id: "local-large",
        title: "Large",
        about: "Qwen3-VL 8B. The cleverest of the three. Best with a graphics card of 8 GB or more. Sees the screen. Apache 2.0.",
        folder: "qwen3-vl-8b",
        memory: 16 * GB,
        files: [
            File {
                name: "mmproj-Qwen3VL-8B-Instruct-Q8_0.gguf",
                url: "https://huggingface.co/Qwen/Qwen3-VL-8B-Instruct-GGUF/resolve/f982a07559d4a2f6c8744d840bf6fccab30eea96/mmproj-Qwen3VL-8B-Instruct-Q8_0.gguf",
                size: 752_289_728,
                sha256: "c6ba85508d82f42590e6eb77d5340369ab6fecf107a7561d809523d8aa5f3bfd",
            },
            File {
                name: "Qwen3VL-8B-Instruct-Q4_K_M.gguf",
                url: "https://huggingface.co/Qwen/Qwen3-VL-8B-Instruct-GGUF/resolve/f982a07559d4a2f6c8744d840bf6fccab30eea96/Qwen3VL-8B-Instruct-Q4_K_M.gguf",
                size: 5_027_784_800,
                sha256: "67d1659bfe71b89d50b45a4ad1a9e5b997e5bb16ce5da66a6a6167abd569e9e2",
            },
        ],
    },
];

fn model(id: &str) -> Option<&'static Model> {
    MODELS.iter().find(|model| model.id == id)
}

fn engine_folder(system: &dyn System) -> Option<PathBuf> {
    Some(system.big_folder()?.join("llama.cpp"))
}

fn model_folder(system: &dyn System, model: &Model) -> Option<PathBuf> {
    Some(system.big_folder()?.join("models").join(model.folder))
}

/// The files of a model that are not here.
fn gone(folder: &Path, model: &'static Model) -> Vec<&'static File> {
    model
        .files
        .iter()
        .filter(|file| !folder.join(file.name).is_file())
        .collect()
}

fn is_here(system: &dyn System, model: &'static Model) -> bool {
    model_folder(system, model).is_some_and(|folder| gone(&folder, model).is_empty())
}

/// The folders of our models that are here and whole.
pub fn here(system: &dyn System) -> Vec<PathBuf> {
    MODELS
        .iter()
        .filter(|model| is_here(system, model))
        .filter_map(|model| model_folder(system, model))
        .collect()
}

/// Whether the engine in Mikuda's folder is the one Mikuda fetched.
fn engine_is_ours(system: &dyn System) -> bool {
    match (engine(system), engine_folder(system)) {
        (Some(engine), Some(folder)) => engine.files.iter().all(|file| folder.join(file).is_file()),
        _ => false,
    }
}

/// How many bytes a click on Download fetches.
fn missing(system: &dyn System, wanted: Option<&'static Model>) -> u64 {
    let engine = if local_model::llama(system).is_err() {
        engine(system).map_or(0, |engine| engine.size)
    } else {
        0
    };
    let model = wanted.and_then(|model| Some((model_folder(system, model)?, model)));
    engine
        + model.map_or(0, |(folder, model)| {
            gone(&folder, model).iter().map(|f| f.size).sum()
        })
}

/// Whether the disk has room. A folder that is not there yet is on the same
/// disk as the one around it.
fn room(system: &dyn System, folder: &Path, needed: u64) -> Result<(), String> {
    let there = folder.ancestors().find(|folder| folder.is_dir());
    let Some(free) = there.and_then(|folder| system.free_space(folder)) else {
        return Ok(());
    };
    let wanted = needed + SPARE;
    if free >= wanted {
        return Ok(());
    }
    Err(format!(
        "The disk is too full. Free {} more, then try again.",
        size_in_words((wanted - free).max(1_000_000))
    ))
}

/// Fetches a file, checks it and puts it in its place.
type Grab<'a> =
    dyn Fn(&str, &Path, u64, &str, &AtomicBool, &dyn Fn(u64)) -> Result<(), String> + 'a;

fn install(
    system: &dyn System,
    wanted: Option<&'static Model>,
    stop: &AtomicBool,
    tell: &dyn Fn(u64),
    grab: &Grab,
) -> Result<(), String> {
    let mut before = 0;
    if local_model::llama(system).is_err() {
        let engine = engine(system).ok_or(NOT_OFFERED)?;
        let into = engine_folder(system).ok_or(NO_FOLDER)?;
        let fresh = into.join("unpacking");
        let _ = fs::remove_dir_all(&fresh);
        fs::create_dir_all(&fresh).map_err(|_| "I cannot write the engine's folder.")?;
        let done = put_engine(system, engine, &fresh, &into, stop, tell, grab);
        let _ = fs::remove_dir_all(&fresh);
        done?;
        before = engine.size;
    }
    let Some(model) = wanted else { return Ok(()) };
    let folder = model_folder(system, model).ok_or(NO_FOLDER)?;
    for file in gone(&folder, model) {
        let so_far = |got| tell(before + got);
        let to = folder.join(file.name);
        grab(file.url, &to, file.size, file.sha256, stop, &so_far)?;
        before += file.size;
    }
    Ok(())
}

/// Only the files we name come out of the archive.
fn put_engine(
    system: &dyn System,
    engine: &Engine,
    fresh: &Path,
    into: &Path,
    stop: &AtomicBool,
    tell: &dyn Fn(u64),
    grab: &Grab,
) -> Result<(), String> {
    let archive = fresh.join("archive");
    grab(engine.url, &archive, engine.size, engine.sha256, stop, tell)?;
    let names: Vec<String> = engine
        .files
        .iter()
        .map(|file| format!("{}{file}", engine.inside))
        .collect();
    system.unpack(&archive, &names, fresh)?;
    if stop.load(Ordering::Relaxed) {
        return Err("Download stopped.".into());
    }
    for (name, file) in names.iter().zip(engine.files) {
        fs::rename(fresh.join(name), into.join(file))
            .map_err(|_| "I could not put the engine in its place. Is the disk full?")?;
    }
    Ok(())
}

fn ids() -> impl Iterator<Item = &'static str> {
    [ENGINE].into_iter().chain(MODELS.iter().map(|m| m.id))
}

fn any_going() -> bool {
    ids().any(models::is_going)
}

/// Start fetching the engine, or a model and the engine if it is missing.
pub fn download(system: Arc<dyn System>, id: &str) -> Result<(), String> {
    let wanted = model(id);
    if wanted.is_none() && id != ENGINE {
        return Err("I do not know that model.".into());
    }
    if local_model::llama(&*system).is_err() && engine(&*system).is_none() {
        return Err(NOT_OFFERED.into());
    }
    let folder = system.big_folder().ok_or(NO_FOLDER)?;
    let total = missing(&*system, wanted);
    if total == 0 {
        return Err("It is here already.".into());
    }
    if any_going() {
        return Err("Another download is running. Wait for it, or stop it.".into());
    }
    room(&*system, &folder, total)?;
    models::begin(id, total, move |stop, tell| {
        install(&*system, wanted, stop, tell, &models::grab)
    })
}

pub fn stop(id: &str) {
    if ids().any(|one| one == id) {
        models::stop(id);
    }
}

/// Make one of our models the brain.
pub fn choose(system: &dyn System, id: &str) -> Result<Choice, String> {
    let model = model(id).ok_or("I do not know that model.")?;
    if !is_here(system, model) {
        return Err("Not downloaded yet.".into());
    }
    let choice = Choice::Local(model_folder(system, model).ok_or(NO_FOLDER)?);
    save(system, choice)
}

/// Make a model the user already has the brain. It stays where it is.
pub fn choose_own(system: &dyn System, path: &str) -> Result<Choice, String> {
    // "Copy as path" puts quotes around it.
    let path = path.trim().trim_matches(['"', '\'']).trim();
    if path.is_empty() || path.chars().any(char::is_control) {
        return Err("Paste the path of a .gguf file, or of the folder it is in.".into());
    }
    let path = Path::new(path);
    if !path.is_absolute() {
        return Err("Paste the whole path, from the disk on.".into());
    }
    let is_model = path
        .extension()
        .is_some_and(|end| end.eq_ignore_ascii_case("gguf"));
    if path.is_file() && !is_model {
        return Err("That is not a .gguf file. Other kinds of model do not work.".into());
    }
    local_model::find(path)?;
    save(system, Choice::Local(path.into()))
}

fn save(system: &dyn System, choice: Choice) -> Result<Choice, String> {
    local_model::llama(system)?;
    choice.save(system)?;
    Ok(choice)
}

/// The local model that is the brain now, if it is one.
fn in_use(system: &dyn System) -> Option<PathBuf> {
    match Choice::saved(system)? {
        Choice::Local(path) => Some(path),
        _ => None,
    }
}

/// Delete what Mikuda downloaded: only those files, by their names.
pub fn remove(system: &dyn System, id: &str) -> Result<(), String> {
    const FIRST: &str = "It is the brain now. Choose another brain first.";
    if any_going() {
        return Err("A download is running. Wait for it, or stop it.".into());
    }
    let (folder, files): (_, Vec<&str>) = if id == ENGINE {
        if in_use(system).is_some() {
            return Err("A local model is the brain now. Choose another brain first.".into());
        }
        if !engine_is_ours(system) {
            return Err("Mikuda did not download this engine, so it stays.".into());
        }
        let engine = engine(system).ok_or(NOT_OFFERED)?;
        (engine_folder(system), engine.files.to_vec())
    } else {
        let model = model(id).ok_or("I do not know that model.")?;
        let folder = model_folder(system, model);
        if let (Some(used), Some(folder)) = (in_use(system), &folder)
            && used.starts_with(folder)
        {
            return Err(FIRST.into());
        }
        (folder, model.files.iter().map(|file| file.name).collect())
    };
    let folder = folder.ok_or(NO_FOLDER)?;
    // The last one first: without the server or the model itself, the rest is
    // not taken for a whole one.
    for file in files.iter().rev() {
        match fs::remove_file(folder.join(file)) {
            Err(why) if why.kind() != std::io::ErrorKind::NotFound => {
                return Err("It may still be running. Quit Mikuda, open it and try again.".into());
            }
            _ => {}
        }
    }
    // Stays when the user put something of their own in it.
    let _ = fs::remove_dir(&folder);
    Ok(())
}

fn going(id: &str) -> Value {
    models::progress(id).map_or(
        Value::Null,
        |going| json!({"got": going.got, "total": going.total, "problem": going.problem}),
    )
}

/// Everything the Dependencies tab shows about local models.
pub fn view(system: &dyn System) -> Value {
    let found = local_model::llama(system).ok();
    let offered = engine(system);
    let used = in_use(system);
    let memory = system.memory();
    let mut ours = false;
    let list: Vec<Value> = MODELS
        .iter()
        .map(|model| {
            let folder = model_folder(system, model);
            let chosen =
                matches!((&used, &folder), (Some(used), Some(folder)) if used.starts_with(folder));
            ours |= chosen;
            let size = model.files.iter().map(|file| file.size).sum();
            json!({
                "id": model.id,
                "title": model.title,
                "about": model.about,
                "size": size_in_words(size),
                "memory": size_in_words(model.memory).replace(".0", ""),
                // A computer tells a little less than it was sold with.
                "slow": memory.is_some_and(|memory| memory / 10 < model.memory / 100 * 9),
                "here": is_here(system, model),
                "chosen": chosen,
                "download": going(model.id),
            })
        })
        .collect();
    json!({
        "engine": {
            "id": ENGINE,
            "program": program("llama-server"),
            "offered": offered.is_some(),
            "size": offered.map(|engine| size_in_words(engine.size)),
            "here": found.is_some(),
            "ours": engine_is_ours(system),
            "path": found.map(|path| path.display().to_string()),
            "download": going(ENGINE),
        },
        "models": list,
        "own": used.filter(|_| !ours).map(|path| path.display().to_string()),
        "busy": any_going(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pretend::Pretend, settings};
    use std::sync::Mutex;

    /// None where a llama.cpp of this computer's own would be found.
    fn desk(engine: LocalEngine) -> Option<(Pretend, tempfile::TempDir)> {
        let dir = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        {
            let mut world = desk.world();
            world.folder = Some(dir.path().to_owned());
            world.knows_voices = true;
            world.local_engine = Some(engine);
        }
        local_model::llama(&desk).is_err().then_some((desk, dir))
    }

    fn pretend_grab(
        url: &str,
        to: &Path,
        size: u64,
        _: &str,
        _: &AtomicBool,
        tell: &dyn Fn(u64),
    ) -> Result<(), String> {
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::write(to, url).unwrap();
        tell(size);
        Ok(())
    }

    fn get(desk: &Pretend, wanted: Option<&'static Model>) -> Result<(), String> {
        install(
            desk,
            wanted,
            &AtomicBool::new(false),
            &|_| {},
            &pretend_grab,
        )
    }

    /// The pretend desktop is Windows or a Mac, but the program's name is the
    /// one of the system the test runs on.
    fn this_engine() -> LocalEngine {
        if program("x") == "x" {
            LocalEngine::MacMetal
        } else {
            LocalEngine::WindowsVulkan
        }
    }

    #[test]
    fn one_click_on_a_model_brings_the_engine_too() {
        let Some((desk, dir)) = desk(this_engine()) else {
            return;
        };
        let small = model("local-small").unwrap();
        let total = missing(&desk, Some(small));
        assert_eq!(
            total,
            engine(&desk).unwrap().size + 445_053_216 + 1_107_409_952
        );
        assert!(choose(&desk, small.id).is_err(), "not downloaded yet");
        let seen = Mutex::new(0);
        let tell = |got| *seen.lock().unwrap() = got;
        let stop = AtomicBool::new(false);
        install(&desk, Some(small), &stop, &tell, &pretend_grab).unwrap();
        assert_eq!(*seen.lock().unwrap(), total);
        assert_eq!(missing(&desk, Some(small)), 0);
        assert!(engine_is_ours(&desk));
        assert!(!dir.path().join("llama.cpp").join("unpacking").exists());
        // A download never changes the brain; Use does.
        assert_eq!(Choice::saved(&desk), None);
        let folder = dir.path().join("models").join("qwen3-vl-2b");
        assert_eq!(here(&desk), std::slice::from_ref(&folder));
        let files = local_model::find(&folder).unwrap();
        assert!(files.sight.is_some(), "it can see");
        assert_eq!(choose(&desk, small.id), Ok(Choice::Local(folder.clone())));
        assert_eq!(Choice::saved(&desk), Some(Choice::Local(folder)));
        assert_eq!(view(&desk)["models"][0]["chosen"], true);
        // The next model needs no second engine.
        let medium = model("local-medium").unwrap();
        assert_eq!(missing(&desk, Some(medium)), 453_974_304 + 2_497_281_664);
    }

    #[test]
    fn a_half_finished_model_is_never_offered() {
        let Some((desk, dir)) = desk(this_engine()) else {
            return;
        };
        let small = model("local-small").unwrap();
        let fail: &Grab = &|url, to, size, sha, stop, tell| {
            if url.contains("/Qwen3VL-2B") {
                return Err("broke off".into());
            }
            pretend_grab(url, to, size, sha, stop, tell)
        };
        let stop = AtomicBool::new(false);
        assert!(install(&desk, Some(small), &stop, &|_| {}, fail).is_err());
        assert!(here(&desk).is_empty());
        let folder = dir.path().join("models").join(small.folder);
        assert!(local_model::find(&folder).is_err());
        // Only what is missing comes the next time.
        assert_eq!(missing(&desk, Some(small)), 1_107_409_952);
    }

    #[test]
    fn a_stopped_engine_leaves_nothing_behind() {
        let Some((desk, dir)) = desk(this_engine()) else {
            return;
        };
        let stop = AtomicBool::new(true);
        assert!(install(&desk, None, &stop, &|_| {}, &pretend_grab).is_err());
        assert!(local_model::llama(&desk).is_err());
        assert!(!dir.path().join("llama.cpp").join("unpacking").exists());
    }

    #[test]
    fn it_does_not_start_without_room_or_an_engine_for_this_computer() {
        let Some((desk, _dir)) = desk(this_engine()) else {
            return;
        };
        desk.world().free_space = Some(2 * GB);
        let desk = Arc::new(desk);
        let why = download(desk.clone(), "local-small").unwrap_err();
        assert!(why.contains("too full"), "{why}");
        assert!(download(desk.clone(), "nothing").is_err());
        desk.world().local_engine = None;
        assert_eq!(
            download(desk.clone(), "local-small"),
            Err(NOT_OFFERED.into())
        );
        assert_eq!(view(&*desk)["engine"]["offered"], false);
    }

    #[test]
    fn removing_takes_only_our_files_and_never_the_brain_in_use() {
        let Some((desk, dir)) = desk(this_engine()) else {
            return;
        };
        let small = model("local-small").unwrap();
        get(&desk, Some(small)).unwrap();
        choose(&desk, small.id).unwrap();
        assert!(remove(&desk, small.id).is_err());
        assert!(remove(&desk, ENGINE).is_err());
        Choice::Claude.save(&desk).unwrap();
        let folder = dir.path().join("models").join(small.folder);
        fs::write(folder.join("notes.txt"), "mine").unwrap();
        remove(&desk, small.id).unwrap();
        assert!(here(&desk).is_empty());
        assert!(folder.join("notes.txt").is_file(), "the user's own file");
        remove(&desk, ENGINE).unwrap();
        assert!(!dir.path().join("llama.cpp").exists());
        // An engine the user put there is not ours to delete.
        let own = dir.path().join("llama.cpp");
        fs::create_dir_all(&own).unwrap();
        fs::write(own.join(program("llama-server")), "own").unwrap();
        assert!(remove(&desk, ENGINE).is_err());
        assert!(own.join(program("llama-server")).is_file());
    }

    #[test]
    fn a_model_the_user_has_stays_where_it_is() {
        let Some((desk, dir)) = desk(this_engine()) else {
            return;
        };
        let file = dir.path().join("mine.gguf");
        fs::write(&file, "model").unwrap();
        let path = file.display().to_string();
        // Without the engine it cannot run.
        assert!(choose_own(&desk, &path).is_err());
        assert_eq!(settings::get(&desk, "brain"), None);
        get(&desk, None).unwrap();
        for wrong in ["", "mine.gguf", "/not/there.gguf"] {
            assert!(choose_own(&desk, wrong).is_err(), "{wrong}");
        }
        let text = dir.path().join("a.txt");
        fs::write(&text, "").unwrap();
        assert!(choose_own(&desk, &text.display().to_string()).is_err());
        assert_eq!(
            choose_own(&desk, &format!("\"{path}\"")),
            Ok(Choice::Local(file))
        );
        assert_eq!(view(&desk)["own"], path.as_str());
    }

    #[test]
    fn a_small_computer_is_told_that_a_big_model_is_slow() {
        let desk = Pretend::new();
        desk.world().memory = Some(8_589_934_592);
        let slow = |at: usize| view(&desk)["models"][at]["slow"].as_bool().unwrap();
        assert_eq!([slow(0), slow(1), slow(2)], [false, true, true]);
        desk.world().memory = Some(16_500_000_000);
        assert_eq!([slow(0), slow(1), slow(2)], [false, false, false]);
    }

    #[test]
    fn every_download_has_a_fixed_version_and_a_check() {
        for engine in [&WINDOWS, &MAC] {
            assert!(
                engine
                    .url
                    .starts_with("https://github.com/ggml-org/llama.cpp/")
            );
            assert_eq!(engine.sha256.len(), 64);
            assert!(engine.files.last().unwrap().starts_with("llama-server"));
        }
        for model in &MODELS {
            assert!(model.files[0].name.starts_with("mmproj"), "sight first");
            for file in &model.files {
                assert!(file.url.starts_with("https://huggingface.co/Qwen/"));
                assert!(file.url.ends_with(file.name) && !file.url.contains("/main/"));
                assert_eq!(file.sha256.len(), 64);
            }
        }
        assert_eq!(size_in_words(16 * GB), "16.0 GB");
    }

    /// The real archives, already in `MIKUDA_PACK_TEST`, hold every file we
    /// name. Both open with a Mac's tar, and the Mac one then starts.
    #[test]
    #[ignore = "needs the real archives"]
    fn the_real_engines_unpack() {
        let from = PathBuf::from(std::env::var_os("MIKUDA_PACK_TEST").unwrap());
        let grab =
            |url: &str, to: &Path, size, sha: &str, stop: &AtomicBool, tell: &dyn Fn(u64)| {
                let mut file = fs::File::open(from.join(url.rsplit('/').next().unwrap())).unwrap();
                models::save(&mut file, to, size, sha, stop, tell)
            };
        for kind in [LocalEngine::WindowsVulkan, LocalEngine::MacMetal] {
            let (desk, dir) = desk(kind).unwrap();
            desk.world().real_unpack = true;
            install(&desk, None, &AtomicBool::new(false), &|_| {}, &grab).unwrap();
            assert!(engine_is_ours(&desk), "{kind:?}");
            if kind == this_engine() {
                let server = dir.path().join("llama.cpp").join(program("llama-server"));
                let said = std::process::Command::new(server)
                    .arg("--version")
                    .output()
                    .unwrap();
                assert!(said.status.success());
            }
        }
    }

    /// The whole way on this computer: the real engine over the internet, then
    /// the small model, already in the folder `MIKUDA_MODEL_TEST`, answers.
    #[test]
    #[ignore = "downloads the engine and loads a real model"]
    fn the_real_small_model_answers() {
        use crate::brain::messages::{Got, ask};
        let from = PathBuf::from(std::env::var_os("MIKUDA_MODEL_TEST").unwrap());
        let (desk, _dir) = desk(this_engine()).unwrap();
        desk.world().real_unpack = true;
        let small = model("local-small").unwrap();
        let grab =
            |url: &str, to: &Path, size, sha: &str, stop: &AtomicBool, tell: &dyn Fn(u64)| {
                let file = from.join(url.rsplit('/').next().unwrap());
                if file.is_file() {
                    let mut file = fs::File::open(file).unwrap();
                    return models::save(&mut file, to, size, sha, stop, tell);
                }
                models::grab(url, to, size, sha, stop, tell)
            };
        install(&desk, Some(small), &AtomicBool::new(false), &|_| {}, &grab).unwrap();
        let Choice::Local(path) = choose(&desk, small.id).unwrap() else {
            panic!("a local model")
        };
        let mut llama = local_model::Llama::start(&desk, &path).unwrap();
        assert!(llama.sees);
        while !llama.ready().unwrap() {
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        let body = json!({"model": "local", "max_tokens": 50, "stream": true, "messages": [
            {"role": "user", "content": "What is 2 plus 2? Answer with one digit."}
        ]});
        let mut words = String::new();
        for got in ask(&llama.server, body) {
            match got {
                Got::Words(more) => words += &more,
                Got::End(end) => drop(end.unwrap()),
                Got::Call { .. } | Got::Used(..) => {}
            }
        }
        assert!(words.contains('4'), "{words}");
    }
}
