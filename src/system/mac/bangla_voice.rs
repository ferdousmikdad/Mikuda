//! The Mac's own Bangla voice, "Piya". It speaks on this Mac, with no
//! internet. Where the user removed it, there is none.

use std::{
    io::Write,
    process::{Command, Stdio},
};

const VOICE: &str = "Piya";
/// Longer is not a sentence.
const LONGEST: usize = 1000;

pub fn say(sentence: &str) -> Option<Vec<f32>> {
    let sentence: String = sentence.chars().take(LONGEST).collect();
    let file = std::env::temp_dir().join(format!("mikuda-say-{}.wav", std::process::id()));
    // The words go in by the pipe, so none of them can become an option.
    let mut child = Command::new("/usr/bin/say")
        .args([
            "-v",
            VOICE,
            "--file-format=WAVE",
            "--data-format=LEI16@24000",
        ])
        .arg("-o")
        .arg(&file)
        .args(["-f", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let sent = child
        .stdin
        .take()
        .is_some_and(|mut input| input.write_all(sentence.as_bytes()).is_ok());
    let done = child.wait().is_ok_and(|status| status.success());
    let bytes = std::fs::read(&file);
    let _ = std::fs::remove_file(&file);
    (sent && done).then_some(())?;
    samples(&bytes.ok()?)
}

/// The sound in a WAV file of 16-bit samples.
fn samples(wav: &[u8]) -> Option<Vec<f32>> {
    let mut at = 12;
    while let Some(head) = wav.get(at..at + 8) {
        let size = u32::from_le_bytes(head[4..].try_into().ok()?) as usize;
        let part = wav.get(at + 8..(at + 8 + size).min(wav.len()))?;
        if &head[..4] == b"data" {
            let sound: Vec<f32> = part
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| f32::from(i16::from_le_bytes(*pair)) / 32768.0)
                .collect();
            return (!sound.is_empty()).then_some(sound);
        }
        at += 8 + size + size % 2;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wav_file_is_read_past_its_other_parts() {
        let mut wav = b"RIFF\0\0\0\0WAVE".to_vec();
        wav.extend(b"FLLR\x03\0\0\0abc\0");
        wav.extend(b"data\x04\0\0\0\0\x40\0\xC0");
        assert_eq!(samples(&wav), Some(vec![0.5, -0.5]));
        assert_eq!(samples(b"RIFF"), None);
        assert_eq!(samples(b"RIFF\0\0\0\0WAVEdata\0\0\0\0"), None);
    }

    /// Makes sound into a file, and plays nothing.
    #[test]
    #[ignore = "uses the Mac's own voice"]
    fn the_real_voice_says_a_sentence() {
        let sound = say("শুভ সকাল। আজ তোমার দুইটি কাজ আছে।").expect("the voice Piya");
        let seconds = sound.len() as f32 / 24_000.0;
        assert!((1.0..12.0).contains(&seconds), "{seconds}");
        assert!(sound.iter().any(|one| one.abs() > 0.05));
        println!("{seconds:.1} seconds");
    }
}
