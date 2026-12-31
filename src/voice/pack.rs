//! The files hearing and speaking need, fetched with one click: Whisper's
//! program, the speech model, the voice and the Voice ID model. Each
//! comes from its own project's official page, and is used only when its size
//! and SHA-256 are right. Kokoro's archive also holds a GPL folder
//! (`espeak-ng-data`); it is never unpacked. See `docs/describe/voice.md`.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use super::{LIST, MAC_LIBRARY, MODEL, TOKENS, VOICES, WINDOWS_LIBRARY, models, who::WHO_MODEL};
use crate::{settings, system::System};

/// Its name among the downloads.
pub const PACK: &str = "voice-files";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Whisper,
    Voice,
}

#[derive(Debug)]
struct Part {
    url: &'static str,
    size: u64,
    sha256: &'static str,
    place: Place,
    /// The folder inside the archive. `None`: the download is the file itself.
    inside: Option<&'static str>,
    files: &'static [&'static str],
}

const PARTS: [Part; 5] = [
    Part {
        url: "https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-x64.zip",
        size: 9_168_428,
        sha256: "ecca07b277d943e9b9f4712856a144b857271a6b333104e511e1988e80db582b",
        place: Place::Whisper,
        inside: Some("Release"),
        files: &[
            "ggml.dll",
            "ggml-base.dll",
            "ggml-cpu-alderlake.dll",
            "ggml-cpu-cannonlake.dll",
            "ggml-cpu-cascadelake.dll",
            "ggml-cpu-haswell.dll",
            "ggml-cpu-icelake.dll",
            "ggml-cpu-sandybridge.dll",
            "ggml-cpu-skylakex.dll",
            "ggml-cpu-sse42.dll",
            "ggml-cpu-x64.dll",
            "whisper.dll",
            "whisper-server.exe",
        ],
    },
    Part {
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/v2.0.4/sherpa-onnx-v2.0.4-win-x64-shared-MD-Release.tar.bz2",
        size: 28_718_737,
        sha256: "5a1ad01f99cc4ccb4dfd2078d55bd96a3b22b369e9c55d293202f5851919a84a",
        place: Place::Voice,
        inside: Some("sherpa-onnx-v2.0.4-win-x64-shared-MD-Release/lib"),
        files: &[
            "onnxruntime.dll",
            "onnxruntime_providers_shared.dll",
            WINDOWS_LIBRARY,
        ],
    },
    // For Apple chips and Intel.
    Part {
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/v2.0.4/sherpa-onnx-v2.0.4-osx-universal2-shared-lib.tar.bz2",
        size: 20_618_611,
        sha256: "d8d86685fdc42ee5b335d7bf1192b17d07a40bb53171d4dd9422b121befabce5",
        place: Place::Voice,
        inside: Some("sherpa-onnx-v2.0.4-osx-universal2-shared-lib/lib"),
        files: &["libonnxruntime.dylib", MAC_LIBRARY],
    },
    Part {
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/kokoro-multi-lang-v1_0.tar.bz2",
        size: 349_886_476,
        sha256: "60703707bc05ccd48d60e1eb723f38b07d6e474795a0b6a588d7220400e0f7a4",
        place: Place::Voice,
        inside: Some("kokoro-multi-lang-v1_0"),
        files: &[MODEL, VOICES, TOKENS, LIST, "LICENSE"],
    },
    Part {
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-recongition-models/3dspeaker_speech_campplus_sv_zh_en_16k-common_advanced.onnx",
        size: 28_281_165,
        sha256: "53cab20ba8f2eb2f6e2d89ecc18e88ef3222169b61b4419cbc13666744a4574b",
        place: Place::Voice,
        inside: None,
        files: &[WHO_MODEL],
    },
];

fn folder(system: &dyn System, place: Place) -> Option<PathBuf> {
    match place {
        Place::Whisper => super::whisper_folder(system),
        Place::Voice => super::voice_folder(system),
    }
}

/// Whether this system can use a part at all.
fn fits(system: &dyn System, part: &Part) -> bool {
    let other = |library: &str| library != system.voice_library() && part.files.contains(&library);
    match part.place {
        Place::Whisper => system.ears().is_none(),
        Place::Voice => {
            system.speaks()
                && ![WINDOWS_LIBRARY, MAC_LIBRARY].into_iter().any(other)
                && (system.knows_voices() || !part.files.contains(&WHO_MODEL))
        }
    }
}

/// The parts that are not whole here.
fn gone(system: &dyn System) -> Vec<&'static Part> {
    PARTS
        .iter()
        .filter(|part| fits(system, part))
        .filter(|part| {
            folder(system, part.place)
                .is_some_and(|folder| part.files.iter().any(|file| !folder.join(file).is_file()))
        })
        .collect()
}

/// The library that runs the voice, and the small Bangla model.
fn engine(system: &dyn System) -> Option<&'static Part> {
    let library = system.voice_library();
    PARTS
        .iter()
        .find(|part| fits(system, part) && part.files.contains(&library))
}

/// Where that library is and its files, on a system that can use it.
pub fn engine_files(system: &dyn System) -> Option<Vec<PathBuf>> {
    let folder = folder(system, Place::Voice)?;
    let part = engine(system)?;
    Some(part.files.iter().map(|file| folder.join(file)).collect())
}

/// How much of it is still to be fetched.
pub fn engine_size(system: &dyn System) -> u64 {
    let missing = engine_files(system).is_some_and(|files| files.iter().any(|f| !f.is_file()));
    engine(system)
        .filter(|_| missing)
        .map_or(0, |part| part.size)
}

/// Fetch only that library, when it is not here.
pub(super) fn fetch_engine(
    system: &dyn System,
    stop: &AtomicBool,
    tell: &dyn Fn(u64),
    grab: &Grab,
) -> Result<(), String> {
    match engine(system).filter(|_| engine_size(system) > 0) {
        Some(part) => fetch(system, part, stop, tell, grab),
        None => Ok(()),
    }
}

/// The model that hears now, when it is one of the first two and not here.
fn model(system: &dyn System) -> Option<models::Model> {
    let model = models::chosen(system);
    let first = [models::TINY, models::FIRST].contains(&model.id.as_str());
    (first && models::problem(system, &model).is_some()).then_some(model)
}

/// Whether the voice files would bring this model too.
pub(super) fn brings(system: &dyn System, id: &str) -> bool {
    model(system).is_some_and(|model| model.id == id)
}

/// How many bytes are still to be fetched. 0 when all is there, or when
/// voice is not built on this system.
pub fn size(system: &dyn System) -> u64 {
    gone(system).iter().map(|part| part.size).sum::<u64>()
        + model(system).map_or(0, |model| model.size)
}

/// What is still to be fetched, in that order: for hearing or for the voice,
/// and its bytes.
pub fn pieces(system: &dyn System) -> Vec<(&'static str, u64)> {
    gone(system)
        .iter()
        .map(|part| match part.place {
            Place::Whisper => ("hearing", part.size),
            Place::Voice => ("voice", part.size),
        })
        .chain(model(system).map(|model| ("hearing", model.size)))
        .collect()
}

/// Fetches a file, checks it and puts it in its place.
pub(super) type Grab<'a> =
    dyn Fn(&str, &Path, u64, &str, &AtomicBool, &dyn Fn(u64)) -> Result<(), String> + 'a;

const NO_PLACE: &str = "I cannot write the folder for the voice files.";

/// One part, into its place.
fn fetch(
    system: &dyn System,
    part: &Part,
    stop: &AtomicBool,
    tell: &dyn Fn(u64),
    grab: &Grab,
) -> Result<(), String> {
    let into = folder(system, part.place).ok_or(NO_PLACE)?;
    fs::create_dir_all(&into).map_err(|_| NO_PLACE)?;
    let Some(inside) = part.inside else {
        let to = into.join(part.files[0]);
        return grab(part.url, &to, part.size, part.sha256, stop, tell);
    };
    let fresh = into.join("unpacking");
    let _ = fs::remove_dir_all(&fresh);
    fs::create_dir_all(&fresh).map_err(|_| NO_PLACE)?;
    let done = unpack(system, part, inside, &fresh, &into, stop, tell, grab);
    let _ = fs::remove_dir_all(&fresh);
    done
}

fn install(
    system: &dyn System,
    stop: &AtomicBool,
    tell: &dyn Fn(u64),
    grab: &Grab,
) -> Result<(), String> {
    let mut before = 0;
    for part in gone(system) {
        fetch(system, part, stop, &|got| tell(before + got), grab)?;
        before += part.size;
    }
    let so_far = |got| tell(before + got);
    match model(system) {
        Some(model) if model.kind == models::Kind::Tiny => {
            models::fetch_tiny(system, stop, &so_far, grab)
        }
        Some(model) => {
            let to = models::file(system, &model).ok_or(NO_PLACE)?;
            let models::Kind::Download { url, sha256, .. } = model.kind else {
                return Ok(());
            };
            grab(url, &to, model.size, sha256, stop, &so_far)
        }
        None => Ok(()),
    }
}

/// Only the files we name come out of the archive.
#[allow(clippy::too_many_arguments)]
fn unpack(
    system: &dyn System,
    part: &Part,
    inside: &str,
    fresh: &Path,
    into: &Path,
    stop: &AtomicBool,
    tell: &dyn Fn(u64),
    grab: &Grab,
) -> Result<(), String> {
    // Beside the folder that is made new each time, so that what came of it
    // before Mikuda was closed still counts.
    let archive = into.join(format!("{}.archive", &part.sha256[..12]));
    grab(part.url, &archive, part.size, part.sha256, stop, tell)?;
    let names: Vec<String> = part
        .files
        .iter()
        .map(|file| format!("{inside}/{file}"))
        .collect();
    let unpacked = system.unpack(&archive, &names, fresh);
    let _ = fs::remove_file(&archive);
    unpacked?;
    if stop.load(Ordering::Relaxed) {
        return Err("Download stopped.".into());
    }
    for (name, file) in names.iter().zip(part.files) {
        fs::rename(fresh.join(name), into.join(file))
            .map_err(|_| "I could not put the voice files in their place. Is the disk full?")?;
    }
    Ok(())
}

/// The other name of the same download. When only the model that hears is
/// missing, the voice files and that model are the same, shown in two places.
fn twin(system: &dyn System, id: &str) -> Option<&'static str> {
    if !gone(system).is_empty() {
        return None;
    }
    let missing = model(system)?.id;
    let ours = [models::TINY, models::FIRST]
        .into_iter()
        .find(|one| missing == *one)?;
    if id == PACK {
        Some(ours)
    } else {
        (id == ours).then_some(PACK)
    }
}

/// How a download goes, also when it was started under its other name.
pub fn progress(system: &dyn System, id: &str) -> Option<models::Progress> {
    let other = twin(system, id);
    if let Some(other) = other
        && models::is_going(other)
    {
        return models::progress(other);
    }
    models::progress(id).or_else(|| models::progress(other?))
}

/// Stop a download, also when it was started under its other name.
pub fn stop(system: &dyn System, id: &str) {
    models::stop(id);
    if let Some(other) = twin(system, id) {
        models::stop(other);
    }
}

/// The user began this download, and Mikuda had to start again in between:
/// it goes on by itself, unless they stopped it.
pub fn go_on(system: &Arc<dyn System>) {
    if still_wanted(&**system) {
        let _ = download(system.clone());
    }
}

fn still_wanted(system: &dyn System) -> bool {
    if settings::on(system, "setup_voice") != Some(true) {
        return false;
    }
    let missing = size(system) > 0;
    if !missing {
        let _ = settings::set(system, &[("setup_voice", None)]);
    }
    missing
}

/// Start fetching all that is missing, beside everything else.
pub fn download(system: Arc<dyn System>) -> Result<(), String> {
    let total = size(&*system);
    if total == 0 {
        return Err("The voice files are here already.".into());
    }
    if model(&*system).is_some_and(|model| models::is_going(&model.id)) {
        return Err("The speech model is downloading. Wait for it, or stop it.".into());
    }
    // Both would write the same library.
    if models::is_going(models::SMALL) && engine_size(&*system) > 0 {
        return Err("The small Bangla model is downloading. Wait for it, or stop it.".into());
    }
    models::begin(PACK, total, move |stop, tell| {
        install(&*system, stop, tell, &models::grab)
    })
}

/// Puts a small file where each one belongs, packed where it comes packed.
#[cfg(test)]
pub(super) fn pretend_grab(
    url: &str,
    to: &Path,
    size: u64,
    _: &str,
    _: &AtomicBool,
    tell: &dyn Fn(u64),
) -> Result<(), String> {
    use std::io::Write;
    fs::create_dir_all(to.parent().unwrap()).unwrap();
    let file = fs::File::create(to).unwrap();
    if url.ends_with(".gz") {
        let mut packed = flate2::write::GzEncoder::new(file, Default::default());
        packed.write_all(url.as_bytes()).unwrap();
        packed.finish().unwrap();
    } else {
        (&file).write_all(url.as_bytes()).unwrap();
    }
    tell(size);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;
    use std::sync::Mutex;

    fn desk() -> (Pretend, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(dir.path().to_owned());
        desk.world().knows_voices = true;
        (desk, dir)
    }

    #[test]
    fn everything_missing_is_fetched_once_and_then_voice_is_whole() {
        let (desk, dir) = desk();
        let total = size(&desk);
        assert_eq!(total, 491_104_980);
        assert!(super::super::missing(&desk).is_some());
        let seen = Mutex::new(0);
        let tell = |got| *seen.lock().unwrap() = got;
        let stop = AtomicBool::new(false);
        install(&desk, &stop, &tell, &pretend_grab).unwrap();
        assert_eq!(*seen.lock().unwrap(), total);
        assert_eq!(size(&desk), 0);
        assert_eq!(super::super::missing(&desk), None);
        for folder in ["voice", "whisper"] {
            assert!(!dir.path().join(folder).join("unpacking").exists());
        }
        // One file gone: only its part comes again.
        fs::remove_file(dir.path().join("voice").join(TOKENS)).unwrap();
        assert_eq!(size(&desk), 349_886_476);
    }

    #[test]
    fn a_wanted_voice_goes_on_after_a_restart_also_when_the_setup_is_done() {
        let (desk, _dir) = desk();
        settings::set(&desk, &[("setup", Some("done".into()))]).unwrap();
        assert!(!still_wanted(&desk), "nobody asked for it");
        settings::set(&desk, &[("setup_voice", Some("true".into()))]).unwrap();
        assert!(still_wanted(&desk));
        install(&desk, &AtomicBool::new(false), &|_| {}, &pretend_grab).unwrap();
        assert!(!still_wanted(&desk));
        assert_eq!(settings::get(&desk, "setup_voice"), None, "it is here");
    }

    #[test]
    fn a_broken_download_leaves_nothing_half_done() {
        let (desk, dir) = desk();
        let stop = AtomicBool::new(false);
        let fail: &Grab = &|_, _, _, _, _, _| Err("broke off".into());
        assert!(install(&desk, &stop, &|_| {}, fail).is_err());
        assert!(!dir.path().join("whisper").join("unpacking").exists());
        // Stopped while unpacking: nothing is put in place.
        stop.store(true, Ordering::Relaxed);
        assert!(install(&desk, &stop, &|_| {}, &pretend_grab).is_err());
        assert!(!dir.path().join("whisper").join("whisper.dll").exists());
    }

    #[test]
    fn nothing_to_fetch_where_voice_is_not_built() {
        let (desk, _dir) = desk();
        desk.world().knows_voices = false;
        assert_eq!(gone(&desk).len(), 0);
    }

    #[test]
    fn where_the_ears_come_with_mikuda_only_the_model_is_fetched() {
        let (desk, dir) = desk();
        let ears = dir.path().join("ears");
        fs::write(&ears, "").unwrap();
        desk.world().ears = Some(ears);
        assert!(gone(&desk).is_empty());
        assert_eq!(size(&desk), model(&desk).unwrap().size);
        let stop = AtomicBool::new(false);
        install(&desk, &stop, &|_| {}, &pretend_grab).unwrap();
        assert_eq!(super::super::missing(&desk), None);
    }

    #[test]
    fn the_first_model_has_two_names_only_when_it_is_all_that_is_missing() {
        let (desk, dir) = desk();
        // The rest is missing too: not the same download.
        assert_eq!(twin(&desk, PACK), None);
        let ears = dir.path().join("ears");
        fs::write(&ears, "").unwrap();
        desk.world().ears = Some(ears);
        assert_eq!(twin(&desk, PACK), Some(models::TINY));
        assert_eq!(twin(&desk, models::TINY), Some(PACK));
        assert_eq!(twin(&desk, "bangla"), None);
        assert!(brings(&desk, models::TINY) && !brings(&desk, models::FIRST));
    }

    #[test]
    fn a_mac_gets_its_own_library_and_the_voice() {
        let (desk, dir) = desk();
        let ears = dir.path().join("ears");
        fs::write(&ears, "").unwrap();
        desk.world().ears = Some(ears);
        desk.world().mac_voice = true;
        // It hears as soon as the model is there, before it can speak.
        for file in models::files(&desk, &models::chosen(&desk)) {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "").unwrap();
        }
        assert_eq!(super::super::cannot_hear(&desk), None);
        assert!(!super::super::can_say(&desk));
        assert_eq!(size(&desk), 20_618_611 + 349_886_476);
        install(&desk, &AtomicBool::new(false), &|_| {}, &pretend_grab).unwrap();
        assert!(super::super::can_say(&desk));
        assert!(dir.path().join("voice").join(MAC_LIBRARY).is_file());
        assert!(!dir.path().join("voice").join(WINDOWS_LIBRARY).exists());
        assert!(!dir.path().join("voice").join(WHO_MODEL).exists());
    }

    #[test]
    fn the_parts_are_checked_and_leave_the_gpl_folder_out() {
        for part in &PARTS {
            assert!(part.url.starts_with("https://github.com/"));
            assert_eq!(part.sha256.len(), 64);
            assert!(!part.files.iter().any(|file| file.contains("espeak")));
        }
    }

    /// The real archives, already downloaded into `MIKUDA_PACK_TEST`. Not part
    /// of the normal tests: it takes a minute and 700 MB in a new folder.
    #[test]
    #[ignore = "needs the real archives"]
    fn the_real_archives_unpack() {
        let from = PathBuf::from(std::env::var_os("MIKUDA_PACK_TEST").unwrap());
        let (desk, dir) = desk();
        desk.world().real_unpack = true;
        let grab =
            |url: &str, to: &Path, size, sha: &str, stop: &AtomicBool, tell: &dyn Fn(u64)| {
                let file = from.join(url.rsplit('/').next().unwrap());
                models::save(
                    &mut fs::File::open(file).unwrap(),
                    to,
                    size,
                    sha,
                    stop,
                    tell,
                )
            };
        install(&desk, &AtomicBool::new(false), &|_| {}, &grab).unwrap();
        assert_eq!(super::super::missing(&desk), None);
        assert!(!dir.path().join("voice").join("espeak-ng-data").exists());
    }

    /// The same for a Mac, on a Mac.
    #[test]
    #[ignore = "needs the real archives"]
    fn the_real_mac_archives_unpack() {
        let from = PathBuf::from(std::env::var_os("MIKUDA_PACK_TEST").unwrap());
        let (desk, dir) = desk();
        let ears = dir.path().join("ears");
        fs::write(&ears, "").unwrap();
        desk.world().ears = Some(ears);
        desk.world().mac_voice = true;
        desk.world().real_unpack = true;
        let grab =
            |url: &str, to: &Path, size, sha: &str, stop: &AtomicBool, tell: &dyn Fn(u64)| {
                let file = from.join(url.rsplit('/').next().unwrap());
                if !file.exists() {
                    // The speech model is not what this is about.
                    return pretend_grab(url, to, size, sha, stop, tell);
                }
                models::save(
                    &mut fs::File::open(file).unwrap(),
                    to,
                    size,
                    sha,
                    stop,
                    tell,
                )
            };
        install(&desk, &AtomicBool::new(false), &|_| {}, &grab).unwrap();
        assert!(super::super::can_say(&desk));
        assert!(!dir.path().join("voice").join("espeak-ng-data").exists());
    }
}
