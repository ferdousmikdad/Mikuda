//! The sound of the computer and its battery, by Apple's own small programs.
//! Only fixed words and one number go in.
use std::process::{Command, Stdio};

use crate::system::Volume;

fn run(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

pub fn volume(to: Volume) -> Option<u8> {
    // Some speakers, such as a screen's, have no level: then this is no number.
    let now = run(
        "/usr/bin/osascript",
        &["-e", "output volume of (get volume settings)"],
    )?
    .parse()
    .ok()?;
    let (level, silent) = to.from(now);
    let mut script = format!("set volume output volume {level}");
    if let Some(silent) = silent {
        script += if silent {
            "\nset volume with output muted"
        } else {
            "\nset volume without output muted"
        };
    }
    run("/usr/bin/osascript", &["-e", &script]).map(|_| level)
}

pub fn battery() -> Option<(u8, bool)> {
    read(&run("/usr/bin/pmset", &["-g", "batt"])?)
}

/// "-InternalBattery-0 (id=…) 87%; discharging; 3:10 remaining".
fn read(said: &str) -> Option<(u8, bool)> {
    let line = said.lines().find(|line| line.contains("InternalBattery"))?;
    let (before, after) = line.split_once('%')?;
    let level = before
        .rsplit(|c: char| !c.is_ascii_digit())
        .next()?
        .parse()
        .ok()?;
    let charging = after.trim_start_matches(';').trim().starts_with("charging");
    Some((level, charging))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_battery_is_read_from_the_answer() {
        let said = "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=22413411)\t87%; \
                    discharging; 3:10 remaining present: true";
        assert_eq!(read(said), Some((87, false)));
        let said = "Now drawing from 'AC Power'\n -InternalBattery-0 (id=1)\t9%; charging; \
                    1:10 remaining present: true";
        assert_eq!(read(said), Some((9, true)));
        assert_eq!(read("Now drawing from 'AC Power'"), None);
    }
}
