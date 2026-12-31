//! A small speech model in a process of its own, so a fault in it cannot take
//! Mikuda down: the fast Bangla one, or "Small and fast". Sound goes in and words come out; both stay in
//! memory. The other side is
//! `system::ear_process`, or `tiny`.

use std::{
    io::{BufReader, Read, Write},
    path::Path,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};

use super::who::give;
use crate::{system::System, ui::wording};

pub const ENCODER: &str = "encoder.onnx";
pub const DECODER: &str = "decoder.onnx";
pub const JOINER: &str = "joiner.onnx";
pub const WORD_PARTS: &str = "tokens.txt";

/// No sentence is longer, in bytes.
const LONGEST: usize = 1 << 16;

/// The running model. Dropping it ends the program.
pub struct Small {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Small {
    /// Start it, and wait until it can be used. About a second.
    pub fn start(
        system: &dyn System,
        us: &Path,
        library: &Path,
        model: &Path,
    ) -> Result<Self, String> {
        let mut command = Command::new(us);
        command.arg("ear-process").arg(library).arg(model);
        Self::run(system, command)
    }

    /// "Small and fast", for this language or for any it knows.
    pub fn start_tiny(
        system: &dyn System,
        us: &Path,
        model: &Path,
        language: &str,
    ) -> Result<Self, String> {
        let mut command = Command::new(us);
        command.arg("tiny-process").arg(model).arg(language);
        Self::run(system, command)
    }

    fn run(system: &dyn System, mut command: Command) -> Result<Self, String> {
        const FAILED: &str = "The small speech model could not be started.";
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| FAILED)?;
        system.keep_with_us(&child);
        let (input, output) = child.stdin.take().zip(child.stdout.take()).ok_or(FAILED)?;
        let mut small = Self {
            child,
            input,
            output: BufReader::new(output),
        };
        // An empty answer first means that it is ready.
        take_words(&mut small.output).map_err(|_| FAILED)?;
        Ok(small)
    }

    pub fn write(&mut self, sound: &[f32]) -> Result<String, &'static str> {
        give(&mut self.input, sound)
            .and_then(|()| take_words(&mut self.output))
            .map_err(|_| wording::NO_EARS)
    }
}

impl Drop for Small {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Words between the two processes: how many bytes, then the bytes.
pub fn give_words(out: &mut impl Write, words: &str) -> std::io::Result<()> {
    out.write_all(&(words.len() as u32).to_le_bytes())?;
    out.write_all(words.as_bytes())?;
    out.flush()
}

fn take_words(from: &mut impl Read) -> std::io::Result<String> {
    let bad = || std::io::Error::from(std::io::ErrorKind::InvalidData);
    let mut count = [0; 4];
    from.read_exact(&mut count)?;
    let count = u32::from_le_bytes(count) as usize;
    if count > LONGEST {
        return Err(bad());
    }
    let mut bytes = vec![0; count];
    from.read_exact(&mut bytes)?;
    String::from_utf8(bytes).map_err(|_| bad())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_go_between_the_processes_and_nonsense_does_not() {
        let mut pipe = Vec::new();
        give_words(&mut pipe, "").unwrap();
        give_words(&mut pipe, "ক্রোম খোলো").unwrap();
        let mut from = &pipe[..];
        assert_eq!(take_words(&mut from).unwrap(), "");
        assert_eq!(take_words(&mut from).unwrap(), "ক্রোম খোলো");
        // It ended.
        assert!(take_words(&mut from).is_err());
        assert!(take_words(&mut &u32::MAX.to_le_bytes()[..]).is_err());
        assert!(take_words(&mut &[1, 0, 0, 0, 0xff][..]).is_err());
    }

    /// With `MIKUDA_SMALL` (Mikuda itself), `MIKUDA_SMALL_LIBRARY` and
    /// `MIKUDA_SMALL_MODEL` (folders), and `MIKUDA_SMALL_SOUND`: a WAV, 16,000
    /// a second, 16-bit, one channel. Prints what it hears.
    #[test]
    #[ignore = "needs the real model and a recording"]
    fn the_real_small_model_hears() {
        let path = |name| std::path::PathBuf::from(std::env::var_os(name).unwrap());
        let file = std::fs::read(path("MIKUDA_SMALL_SOUND")).unwrap();
        let start = file.windows(4).position(|four| four == b"data").unwrap() + 8;
        let sound: Vec<f32> = file[start..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|two| f32::from(i16::from_le_bytes(*two)) / 32768.0)
            .collect();
        let system = crate::system::shared();
        let began = std::time::Instant::now();
        let mut small = Small::start(
            &*system,
            &path("MIKUDA_SMALL"),
            &path("MIKUDA_SMALL_LIBRARY"),
            &path("MIKUDA_SMALL_MODEL"),
        )
        .unwrap();
        println!("ready after {:?}", began.elapsed());
        for _ in 0..2 {
            let began = std::time::Instant::now();
            let words = small.write(&sound).unwrap();
            println!(
                "{:?} for {:.1} s: {words}",
                began.elapsed(),
                sound.len() as f32 / 16_000.0
            );
            assert!(!words.is_empty());
        }
        assert_eq!(small.write(&[0.0; 32_000]).unwrap(), "");
        assert_eq!(small.write(&[]).unwrap(), "");
    }
}
