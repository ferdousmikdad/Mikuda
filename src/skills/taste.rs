//! Taste by voice: "remember that my brand colour is #1E66F5" goes into the
//! design taste, one line each, which design skills send with a request. What
//! is about anything else stays in the memory. See `docs/describe/skills.md`.

use super::Skills;
use crate::memory::{self, clean, naming, private, words};

/// Longest line, as in the memory.
const LONG_AT_MOST: usize = memory::LONG_AT_MOST;

/// Whether a fact is about how the user's designs should look.
pub fn is_taste(fact: &str) -> bool {
    /// It is about designs.
    const DESIGN: [&str; 14] = [
        "brand", "branding", "design", "designs", "logo", "logos", "font", "fonts", "typeface",
        "palette", "banner", "banners", "poster", "posters",
    ];
    /// And about how they look.
    const LOOK: [&str; 32] = [
        "colour",
        "colours",
        "color",
        "colors",
        "font",
        "fonts",
        "typeface",
        "palette",
        "style",
        "styles",
        "spacing",
        "space",
        "corner",
        "corners",
        "shadow",
        "shadows",
        "look",
        "margin",
        "margins",
        "gradient",
        "gradients",
        "minimal",
        "clean",
        "calm",
        "bold",
        "simple",
        "colourful",
        "colorful",
        "rounded",
        "dark",
        "light",
        "modern",
    ];
    /// These are places and things, for the memory.
    const OTHER: [&str; 9] = [
        "folder", "folders", "file", "files", "app", "site", "website", "page", "client",
    ];
    let all = words(fact);
    let has = |list: &[&str]| all.iter().any(|word| list.contains(&word.as_str()));
    has(&DESIGN) && has(&LOOK) && !has(&OTHER) && !fact.contains(['\\', '/'])
}

/// What a line is about: "brand colour" in "My brand colour is blue". `None`
/// for a line such as "I like calm colours in designs".
fn subject(line: &str) -> Option<Vec<String>> {
    let line = line
        .trim()
        .trim_start_matches(['-', '*', ' '])
        .to_lowercase();
    let line = ["my ", "our ", "the "]
        .iter()
        .find_map(|start| line.strip_prefix(start))
        .unwrap_or(&line)
        .to_string();
    let end = [" is ", " are ", " should be ", ": "]
        .iter()
        .filter_map(|link| line.find(link))
        .min()?;
    let mut about: Vec<String> = naming(&line[..end])
        .into_iter()
        .map(|word| word.replace("color", "colour"))
        .collect();
    about.sort();
    (!about.is_empty() && about.len() <= 4 && is_taste(&line)).then_some(about)
}

/// "Forget my taste", as the whole of what to forget.
fn all_of_it(what: &str) -> bool {
    let what = words(what).join(" ");
    let what = what.strip_prefix("my ").unwrap_or(&what);
    ["taste", "design taste", "taste in designs"].contains(&what)
}

impl Skills {
    /// Keep a line of taste, in place of an older one about the same thing.
    /// The answer is what to tell the user.
    pub fn remember_taste(&self, fact: &str) -> Result<String, String> {
        let fact = clean(fact);
        let fact = fact.trim_end_matches(['.', '!']).trim();
        if private(fact) {
            return Err(memory::PRIVATE.into());
        }
        if fact.is_empty() || fact.chars().count() > LONG_AT_MOST {
            return Err("Say it in one short sentence.".into());
        }
        let mut letters = fact.chars();
        let fact: String = letters
            .next()
            .map(|first| first.to_uppercase().chain(letters).collect())
            .unwrap_or_default();
        let about = subject(&fact);
        let old = self.taste();
        let line = format!("- {fact}");
        let mut replaced = false;
        let mut lines: Vec<String> = Vec::new();
        for kept in old.lines() {
            let same = kept.trim().eq_ignore_ascii_case(&line)
                || (about.is_some() && subject(kept) == about);
            if !same {
                lines.push(kept.to_string());
            } else if !replaced {
                // At the same place, so the user's own order stays.
                lines.push(line.clone());
                replaced = true;
            }
        }
        if !replaced {
            lines.push(line);
        }
        self.write_taste(&lines.join("\n"))?;
        Ok(if replaced {
            format!("Changed, for your designs: {fact}")
        } else {
            format!("I will use it in your designs: {fact}")
        })
    }

    /// Forget the lines of taste that have all the naming words, or all of
    /// the taste. Gives what went.
    pub fn forget_taste(&self, what: &str) -> Result<Vec<String>, String> {
        let old = self.taste();
        let everything = all_of_it(what);
        let same = |word: &String| word.replace("color", "colour");
        let wanted: Vec<String> = naming(what).iter().map(same).collect();
        if !everything && (wanted.is_empty() || !is_taste(what)) {
            return Ok(Vec::new());
        }
        let goes = |line: &&str| {
            let there: Vec<String> = naming(line).iter().map(same).collect();
            !line.trim().is_empty()
                && (everything || wanted.iter().all(|word| there.contains(word)))
        };
        let gone: Vec<String> = old
            .lines()
            .filter(goes)
            .map(|line| line.trim_start_matches(['-', '*', ' ']).to_string())
            .collect();
        if !gone.is_empty() {
            let rest: Vec<&str> = old.lines().filter(|line| !goes(line)).collect();
            self.write_taste(&rest.join("\n"))?;
        }
        Ok(gone)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend::Pretend;

    fn rig() -> (tempfile::TempDir, Skills) {
        let dir = tempfile::tempdir().unwrap();
        let desk = Pretend::new();
        desk.world().folder = Some(dir.path().to_path_buf());
        (dir, Skills::new(&desk))
    }

    #[test]
    fn only_the_look_of_designs_is_taste() {
        for taste in [
            "my brand colour is #1E66F5",
            "our brand colors are blue and white",
            "I like calm colours in my designs",
            "my font is Inter",
            "my logo should have a lot of space",
        ] {
            assert!(is_taste(taste), "{taste}");
        }
        for fact in [
            "my favourite colour is blue",
            "my design folder is D:\\Design",
            "my brand files are in Downloads",
            "I like dark mode",
            "my brand is five years old",
            "my logo is at C:\\logo dark.png",
        ] {
            assert!(!is_taste(fact), "{fact}");
        }
    }

    #[test]
    fn a_new_line_takes_the_place_of_the_old_one_about_the_same() {
        let (_dir, skills) = rig();
        skills
            .write_taste("Calm and simple.\n- My font is Inter")
            .unwrap();
        skills.remember_taste("my brand colour is blue.").unwrap();
        skills.remember_taste("my font is Poppins").unwrap();
        let said = skills.remember_taste("Our brand color is #1E66F5").unwrap();
        assert!(said.starts_with("Changed"), "{said}");
        assert_eq!(
            skills.taste(),
            "Calm and simple.\n- My font is Poppins\n- Our brand color is #1E66F5"
        );
        // The same again changes nothing.
        skills.remember_taste("our brand color is #1E66F5").unwrap();
        assert_eq!(skills.taste().lines().count(), 3);
        assert!(
            skills
                .remember_taste("my brand font password is x")
                .is_err()
        );
    }

    #[test]
    fn it_is_forgotten_by_its_words_or_whole() {
        let (_dir, skills) = rig();
        skills
            .write_taste("Calm and simple.\n- My font is Inter\n- My brand colour is blue")
            .unwrap();
        assert!(skills.forget_taste("dark mode").unwrap().is_empty());
        assert_eq!(
            skills.forget_taste("my brand color").unwrap(),
            ["My brand colour is blue"]
        );
        assert_eq!(skills.taste(), "Calm and simple.\n- My font is Inter");
        assert_eq!(skills.forget_taste("my design taste").unwrap().len(), 2);
        assert_eq!(skills.taste(), "");
    }
}
