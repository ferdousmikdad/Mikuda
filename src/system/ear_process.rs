//! The process of the small Bangla model, `mikuda ear-process`: sound in,
//! words out. Both stay in memory.
//!
//! The structs and calls follow `c-api.h` of sherpa-onnx 2.0.4.
use std::{
    ffi::{CStr, CString, c_char, c_void},
    mem::transmute,
    path::Path,
};

use super::voice_process::Find;
use crate::{
    system::HEAR_RATE,
    voice::{
        fast_bangla::{DECODER, ENCODER, JOINER, WORD_PARTS, give_words},
        who::take,
    },
};

/// More than this is not a sentence.
const LONGEST: usize = HEAR_RATE as usize * 60;
/// Quiet after the sound, or the last word is cut.
const QUIET: usize = HEAR_RATE as usize * 7 / 10;
const THREADS: i32 = 2;
/// Mikuda's name, as the model writes it, in the model's own pieces. Without
/// it the name often becomes another word, such as "music".
const NAMES: &CStr = c"\u{2581}মি ক ু ড া\n\u{2581}মি ক ু দ া";
/// How much the name is preferred. In tries, 1 to 2.5 made no other word wrong.
const NAMES_SCORE: f32 = 1.5;

type Text = *const c_char;

#[repr(C)]
struct Model {
    encoder: Text,
    decoder: Text,
    joiner: Text,
    paraformer: [Text; 2],
    zipformer2_ctc: Text,
    tokens: Text,
    num_threads: i32,
    provider: Text,
    debug: i32,
    model_type: Text,
    modeling_unit: Text,
    bpe_vocab: Text,
    tokens_buf: Text,
    tokens_buf_size: i32,
    nemo_ctc: Text,
    t_one_ctc: Text,
    kaldi: Text,
}

#[repr(C)]
struct Config {
    sample_rate: i32,
    feature_dim: i32,
    model: Model,
    decoding_method: Text,
    max_active_paths: i32,
    enable_endpoint: i32,
    rules: [f32; 3],
    hotwords_file: Text,
    hotwords_score: f32,
    fst_graph: Text,
    fst_max_active: i32,
    rule_fsts: Text,
    rule_fars: Text,
    blank_penalty: f32,
    hotwords_buf: Text,
    hotwords_buf_size: i32,
    homophones: [Text; 3],
}

/// The beginning of the result; only the text is read.
#[repr(C)]
struct Said {
    text: Text,
}

type Create = unsafe extern "C" fn(*const Config) -> *const c_void;
type NewStream = unsafe extern "C" fn(*const c_void) -> *const c_void;
type Accept = unsafe extern "C" fn(*const c_void, i32, *const f32, i32);
type OnStream = unsafe extern "C" fn(*const c_void);
type Ready = unsafe extern "C" fn(*const c_void, *const c_void) -> i32;
type Decode = unsafe extern "C" fn(*const c_void, *const c_void);
type Words = unsafe extern "C" fn(*const c_void, *const c_void) -> *const Said;
type Free = unsafe extern "C" fn(*const Said);

struct Engine {
    model: *const c_void,
    new_stream: NewStream,
    accept: Accept,
    finish: OnStream,
    end_stream: OnStream,
    ready: Ready,
    decode: Decode,
    words: Words,
    free: Free,
}

impl Engine {
    fn load(folder: &Path, find: &Find) -> Result<Self, String> {
        const BROKEN: &str = "The small Bangla model could not be loaded.";
        let tokens = std::fs::read(folder.join(WORD_PARTS)).map_err(|_| BROKEN)?;
        // The library ends the program when a file is missing.
        if [ENCODER, DECODER, JOINER]
            .iter()
            .any(|file| !folder.join(file).is_file())
        {
            return Err(BROKEN.into());
        }
        // Short names from inside the folder: its own path may have letters
        // that the library cannot read on Windows.
        std::env::set_current_dir(folder).map_err(|_| BROKEN)?;
        let size = i32::try_from(tokens.len()).map_err(|_| BROKEN)?;
        let text = |text: &str| CString::new(text).map_err(|_| BROKEN);
        let tokens = CString::new(tokens).map_err(|_| BROKEN)?;
        let (encoder, decoder, joiner) = (text(ENCODER)?, text(DECODER)?, text(JOINER)?);
        let empty = c"".as_ptr();
        let config = Config {
            sample_rate: HEAR_RATE as i32,
            feature_dim: 80,
            model: Model {
                encoder: encoder.as_ptr(),
                decoder: decoder.as_ptr(),
                joiner: joiner.as_ptr(),
                paraformer: [empty; 2],
                zipformer2_ctc: empty,
                tokens: empty,
                num_threads: THREADS,
                provider: c"cpu".as_ptr(),
                debug: 0,
                model_type: empty,
                modeling_unit: empty,
                bpe_vocab: empty,
                tokens_buf: tokens.as_ptr(),
                tokens_buf_size: size,
                nemo_ctc: empty,
                t_one_ctc: empty,
                kaldi: empty,
            },
            // Weighs several ways to write a sentence: fewer mistakes.
            decoding_method: c"modified_beam_search".as_ptr(),
            max_active_paths: 4,
            enable_endpoint: 0,
            rules: [0.0; 3],
            hotwords_file: empty,
            hotwords_score: NAMES_SCORE,
            fst_graph: empty,
            fst_max_active: 0,
            rule_fsts: empty,
            rule_fars: empty,
            blank_penalty: 0.0,
            hotwords_buf: NAMES.as_ptr(),
            hotwords_buf_size: NAMES.to_bytes().len() as i32,
            homophones: [empty; 3],
        };
        // SAFETY: each name is called with the signature in its C header, and
        // the config and its strings live through the call.
        unsafe {
            let create: Create = transmute(find(c"SherpaOnnxCreateOnlineRecognizer")?);
            let new_stream: NewStream = transmute(find(c"SherpaOnnxCreateOnlineStream")?);
            let accept: Accept = transmute(find(c"SherpaOnnxOnlineStreamAcceptWaveform")?);
            let finish: OnStream = transmute(find(c"SherpaOnnxOnlineStreamInputFinished")?);
            let end_stream: OnStream = transmute(find(c"SherpaOnnxDestroyOnlineStream")?);
            let ready: Ready = transmute(find(c"SherpaOnnxIsOnlineStreamReady")?);
            let decode: Decode = transmute(find(c"SherpaOnnxDecodeOnlineStream")?);
            let words: Words = transmute(find(c"SherpaOnnxGetOnlineStreamResult")?);
            let free: Free = transmute(find(c"SherpaOnnxDestroyOnlineRecognizerResult")?);
            let model = create(&config);
            if model.is_null() {
                return Err(BROKEN.into());
            }
            Ok(Self {
                model,
                new_stream,
                accept,
                finish,
                end_stream,
                ready,
                decode,
                words,
                free,
            })
        }
    }

    fn write(&self, mut sound: Vec<f32>) -> String {
        if sound.is_empty() {
            return String::new();
        }
        sound.resize(sound.len() + QUIET, 0.0);
        // SAFETY: the engine is loaded, the sound is about a minute at most,
        // and the words are copied before they are freed.
        unsafe {
            let stream = (self.new_stream)(self.model);
            if stream.is_null() {
                return String::new();
            }
            (self.accept)(stream, HEAR_RATE as i32, sound.as_ptr(), sound.len() as i32);
            (self.finish)(stream);
            while (self.ready)(self.model, stream) != 0 {
                (self.decode)(self.model, stream);
            }
            let mut text = String::new();
            let said = (self.words)(self.model, stream);
            if !said.is_null() {
                if !(*said).text.is_null() {
                    text = CStr::from_ptr((*said).text).to_string_lossy().into_owned();
                }
                (self.free)(said);
            }
            (self.end_stream)(stream);
            tidy(&text)
        }
    }
}

/// A sound it has no letter for is not a word.
fn tidy(text: &str) -> String {
    let text = text.replace("<unk>", " ");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `find` gives the library's functions by name.
pub fn serve(model: &Path, find: &Find) -> Result<(), String> {
    let engine = Engine::load(model, find)?;
    let mut out = std::io::stdout().lock();
    let mut sounds = std::io::stdin().lock();
    let gone = |e: std::io::Error| e.to_string();
    give_words(&mut out, "").map_err(gone)?;
    // Ends when Mikuda closes the pipe.
    while let Ok(sound) = take(&mut sounds, LONGEST) {
        give_words(&mut out, &engine.write(sound)).map_err(gone)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_tidy() {
        assert_eq!(tidy("  আমি <unk>  ভালো "), "আমি ভালো");
        assert_eq!(tidy("<unk>"), "");
    }
}
