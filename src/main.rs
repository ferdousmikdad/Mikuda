mod act;
mod app;
mod apps;
mod backup;
mod blanks;
mod brain;
mod character;
mod cloud;
mod control_check;
mod craft;
mod doctor;
mod door;
mod figma;
mod finder;
mod guard;
mod hands;
mod history;
mod ideas;
mod input;
mod instant;
mod job;
mod jpeg;
mod keys;
mod learn;
mod life;
mod live;
mod mcp;
mod measure;
mod memory;
mod news;
mod notes;
mod photoshop;
mod private;
mod reach;
mod risk;
mod routines;
mod said;
mod screen;
mod setting_words;
mod settings;
mod sight;
mod skills;
mod small;
mod speed;
mod system;
mod tags;
mod tongue;
mod trail;
mod trial;
mod ui;
mod video;
mod voice;
mod web;
mod window;
mod writing;

#[cfg(test)]
mod pretend;
#[cfg(test)]
mod tests;

use std::process::ExitCode;

const HELP: &str = "Use: mikuda [--help | --version | app [--toggle] | start | do \"...\" | \
                    doctor [--json] | demo | pictures <folder> | watch | windows | \
                    brain [claude-code | codex | claude | gemini-live | local <folder>] | \
                    voice [wake on|off | speak on|off | girl | boy | key <keys>] | \
                    times [--since YYYY-MM-DD] | skill add <folder> | mcp [--print-config] | \
                    try notepad|long|drag|ask|background|brain|voice|instant|app|screen-text|sizes|speed]";

/// Add a skill from a folder. Doing this is how the user trusts its script.
fn add_skill(folder: &str) -> Result<(), String> {
    let system = system::current();
    let skills = skills::Skills::new(system);
    let name = skills::get::add_folder(system, &skills, std::path::Path::new(folder))?;
    println!("Added {name}. Turn it on in Settings, Skills.");
    Ok(())
}

fn main() -> ExitCode {
    system::current().find_programs();
    let words: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|word| word.to_string_lossy().into_owned())
        .collect();
    let done = match words.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        // From the app's icon: as from the Start menu on Windows.
        [] if system::current().opened_as_app() => app::run(app::Mode::App, false),
        ["watch"] => trial::watch(),
        ["windows"] => trial::windows(),
        ["start"] => app::run(app::Mode::Start, false),
        ["app"] => app::run(app::Mode::App, false),
        ["app", "--toggle"] => app::run(app::Mode::App, true),
        ["app", "--again"] => app::run_again(),
        ["do", text] => app::run(app::Mode::Do(text.into()), false),
        ["demo"] => app::run(app::Mode::Demo, false),
        ["pictures", folder] => ui::demo::pictures(system::current(), folder),
        ["brain", ref rest @ ..] => {
            brain::choose(system::current(), rest).map(|text| println!("{text}"))
        }
        ["skill", "add", folder] => add_skill(folder),
        ["doctor"] => doctor::run(&system::shared(), false),
        ["doctor", "--json"] => doctor::run(&system::shared(), true),
        ["voice", ref rest @ ..] => {
            voice::settings::choose(system::current(), rest).map(|text| println!("{text}"))
        }
        // Started by Chrome, for Mikuda's own add-on. It adds words of its own.
        [asker, ..] if asker.starts_with("chrome-extension://") => {
            web::line::help(system::current(), asker)
        }
        // Started by Mikuda itself.
        ["voice-process", folder] => system::current().voice_process(folder.as_ref()),
        ["who-process", folder] => system::current().who_process(folder.as_ref()),
        ["ear-process", library, model] => {
            system::current().ear_process(library.as_ref(), model.as_ref())
        }
        ["tiny-process", folder, language] => voice::tiny::serve(folder.as_ref(), language),
        ["mcp", "--print-config"] => mcp_config().map(|text| println!("{text}")),
        // Nothing but messages may be written to the output from here on.
        ["mcp"] => door::pass_through(system::current()).and_then(|found| {
            if found {
                Ok(())
            } else {
                app::run(app::Mode::Tools, false)
            }
        }),
        ["times", ref rest @ ..] => {
            speed::run(system::current(), rest).map(|text| println!("{text}"))
        }
        ["try", "screen-text"] => trial::screen_text(),
        ["try", "sight"] => trial::sight(None),
        ["try", "phone-pictures"] => cloud::screen::try_speed(&*system::shared()),
        ["try", "sight", folder] => trial::sight(Some(folder.as_ref())),
        ["try", "speed"] => speed::try_it(system::shared()).map(|text| println!("{text}")),
        ["try", "sizes"] => brain::sizes::run(system::current()),
        ["try", "voice"] => app::run(app::Mode::TryVoice, false),
        ["try", "brain"] => app::run(app::Mode::TryBrain, false),
        ["try", "app"] => app::run(app::Mode::TryApp, false),
        ["try", "instant"] => app::run(app::Mode::TryInstant, false),
        ["try", what] if trial::TASKS.contains(&what) => {
            app::run(app::Mode::Try(what.into()), false)
        }
        _ => answer(&words, system::current()).map(|text| println!("{text}")),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}

/// The settings another assistant needs to use Mikuda as a tool server.
fn mcp_config() -> Result<String, String> {
    let us = std::env::current_exe().map_err(|_| "I cannot find my own program file.")?;
    let config = serde_json::json!({
        "mcpServers": { "mikuda": { "command": us.display().to_string(), "args": ["mcp"] } }
    });
    serde_json::to_string_pretty(&config).map_err(|e| e.to_string())
}

/// What to say for these words. An error is one plain sentence.
fn answer(words: &[String], system: &dyn system::System) -> Result<String, String> {
    let version = env!("CARGO_PKG_VERSION");
    match words {
        [] => Ok(format!(
            "Mikuda {version} on {}. {}",
            system.name(),
            system.abilities().in_words()
        )),
        [word] if word == "--version" => Ok(format!("mikuda {version}")),
        [word] if word == "--help" => Ok(HELP.to_string()),
        _ => Err(format!("Mikuda does not know that command. {HELP}")),
    }
}

#[cfg(test)]
mod main_tests {
    use super::*;
    use pretend::Pretend;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn says_what_it_can_do_here() {
        let text = answer(&[], &Pretend::new()).unwrap();
        assert!(text.contains("a pretend desktop"), "{text}");
        assert!(text.contains("can see and control"), "{text}");
    }

    #[test]
    fn a_wrong_word_is_refused() {
        for line in ["dance", "--version now"] {
            assert!(answer(&words(line), &Pretend::new()).is_err(), "{line}");
        }
    }
}
