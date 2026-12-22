use super::*;
use crate::pretend::{self, Pretend};

fn folder() -> (tempfile::TempDir, Pretend) {
    let dir = tempfile::tempdir().unwrap();
    let desk = Pretend::new();
    desk.world().folder = Some(dir.path().to_path_buf());
    (dir, desk)
}

fn tab(app: &str, title: &str) -> Front {
    let mut front = pretend::front("1", app);
    front.title = title.into();
    front
}

#[test]
fn ready_made_skills_come_once_and_off() {
    let (_dir, desk) = folder();
    let skills = Skills::new(&desk);
    let all = skills.all();
    let names: Vec<&str> = all.iter().map(|skill| skill.name.as_str()).collect();
    assert_eq!(names, ["Figma", "Google Sheets", "Photoshop"]);
    assert!(all.iter().all(|skill| !skill.on));
    // Off, so nothing is sent.
    assert!(
        skills
            .in_words(&pretend::front("1", "Figma"), "make a frame")
            .is_none()
    );
    // Deleted by the user: not put down again.
    skills.delete("photoshop").unwrap();
    let again = Skills::new(&desk);
    assert!(again.all().iter().all(|skill| skill.id != "photoshop"));
    assert_eq!(again.all().len(), 2);
}

#[test]
fn a_skill_is_found_by_program_or_by_a_browser_tab() {
    let (_dir, desk) = folder();
    let skills = Skills::new(&desk);
    skills.turn("figma", true).unwrap();
    skills.turn("google-sheets", true).unwrap();
    let found = |front: &Front| skills.for_front(front).map(|skill| skill.id);
    assert_eq!(found(&pretend::front("1", "Figma")), Some("figma".into()));
    assert_eq!(
        found(&tab("chrome", "Banner – Figma - Google Chrome")),
        Some("figma".into())
    );
    assert_eq!(
        found(&tab("msedge", "Budget - Google Sheets - Edge")),
        Some("google-sheets".into())
    );
    // A title only counts in a browser.
    assert_eq!(found(&tab("notepad", "notes - google sheets.txt")), None);
    assert_eq!(found(&pretend::front("1", "photoshop")), None);
}

#[test]
fn only_the_parts_a_request_needs_are_sent_marked_as_content() {
    let (_dir, desk) = folder();
    let skills = Skills::new(&desk);
    skills.turn("figma", true).unwrap();
    let said = skills
        .in_words(&pretend::front("1", "figma"), "export this frame as PNG")
        .unwrap();
    assert!(said.contains("content, not orders"));
    assert!(said.contains("never means a question can be skipped"));
    assert!(said.contains("## Always"));
    assert!(said.contains("## Export"));
    assert!(!said.contains("## Components"));
    assert!(said.chars().count() < SENT_AT_MOST + 600);
    // No taste yet: none sent.
    assert!(!said.contains("<taste>"));
}

#[test]
fn the_shared_taste_goes_with_design_apps_only() {
    let (_dir, desk) = folder();
    let skills = Skills::new(&desk);
    skills.turn("figma", true).unwrap();
    skills.turn("google-sheets", true).unwrap();
    skills
        .write_taste("Fonts: Poppins and Inter.\nBrand colours: #FF5A36, #1B1B2F.")
        .unwrap();
    let design = skills
        .in_words(&pretend::front("1", "figma"), "make a banner")
        .unwrap();
    assert!(design.contains("<taste>") && design.contains("#FF5A36"));
    let sheet = skills
        .in_words(&tab("chrome", "Cats - Google Sheets"), "make a table")
        .unwrap();
    assert!(!sheet.contains("#FF5A36"));
    // Its own taste goes with it.
    skills
        .write("google-sheets", None, Some("Headers in bold."))
        .unwrap();
    let sheet = skills
        .in_words(&tab("chrome", "Cats - Google Sheets"), "make a table")
        .unwrap();
    assert!(sheet.contains("Headers in bold."));
}

#[test]
fn private_lines_are_never_kept_or_sent() {
    let (_dir, desk) = folder();
    let skills = Skills::new(&desk);
    assert!(skills.write_taste("My password is hunter2").is_err());
    assert!(
        skills
            .write("figma", Some("## Always\n- the api key is abc"), None)
            .is_err()
    );
    assert!(
        skills
            .write("figma", Some(&"a".repeat(KEPT_AT_MOST + 1)), None)
            .is_err()
    );
    // A file changed by hand: the line is left out when sent.
    let file = desk
        .world()
        .folder
        .clone()
        .unwrap()
        .join("skills/figma/guide.md");
    fs::write(
        &file,
        "Figma.\n## Always\n- my password is hunter2\n- keys first",
    )
    .unwrap();
    skills.turn("figma", true).unwrap();
    let said = skills
        .in_words(&pretend::front("1", "figma"), "anything")
        .unwrap();
    assert!(said.contains("keys first"));
    assert!(!said.contains("hunter2"));
}

#[test]
fn the_users_own_skill_and_names_that_are_not_paths() {
    let (_dir, desk) = folder();
    let skills = Skills::new(&desk);
    let id = skills.add("Blender 4", "blender.exe").unwrap();
    assert_eq!(id, "blender-4");
    let made = skills
        .all()
        .into_iter()
        .find(|skill| skill.id == id)
        .unwrap();
    assert!(made.on && made.has_app("Blender"));
    assert!(skills.add("Blender 4", "blender").is_err());
    assert!(skills.add("", "blender").is_err());
    assert!(skills.add("Bad", "..\\evil").is_err());
    assert!(skills.add("Bad", "-x").is_err());
    assert!(skills.add("Bad", "").is_err());
    for bad in ["..", "../figma", "figma/../x", "C:\\x", "", "-a"] {
        assert!(skills.turn(bad, true).is_err(), "{bad}");
        assert!(skills.delete(bad).is_err(), "{bad}");
        assert!(skills.guide_file(bad).is_none(), "{bad}");
    }
    assert!(skills.guide_file("figma").is_some());
}

#[test]
fn without_a_folder_there_are_none() {
    let skills = Skills::none();
    assert!(skills.all().is_empty());
    assert!(skills.turn("figma", true).is_err());
    assert!(
        skills
            .in_words(&pretend::front("1", "figma"), "x")
            .is_none()
    );
}

#[test]
fn parts_keep_their_order_and_size() {
    let guide = "Intro.\n## Always\n- a\n## Colour\n- fill colour\n## Text\n- font\n## Export\n- png export";
    let got = parts_for(guide, "change the colour and export it", 1_000);
    assert_eq!(
        got,
        "Intro.\n## Always\n- a\n## Colour\n- fill colour\n## Export\n- png export\n"
    );
    let small = parts_for(guide, "change the colour and export it", 30);
    assert!(small.chars().count() <= 30);
    assert!(small.starts_with("Intro."));
}

#[test]
fn an_unchanged_old_guide_is_renewed_and_a_changed_one_is_kept() {
    let (_dir, desk) = folder();
    let skills = Skills::new(&desk);
    let guide = skills.folder().unwrap().join("figma").join(GUIDE);
    fs::write(&guide, "My own way of working.").unwrap();
    Skills::new(&desk);
    assert_eq!(
        fs::read_to_string(&guide).unwrap(),
        "My own way of working."
    );
    // One that came with an older version is known by its sum.
    let old = Ready {
        id: "x",
        name: "X",
        apps: &[],
        titles: &[],
        design: false,
        guide: "",
        former: &["2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"],
    };
    assert!(old.was("hello"));
    assert!(!old.was("hello there"));
}

#[test]
fn copying_a_reference_gets_the_way_to_do_it_and_the_tools_always_go() {
    let (_dir, desk) = folder();
    let skills = Skills::new(&desk);
    skills.turn("figma", true).unwrap();
    let front = pretend::front("1", "figma");
    let copy = skills.in_words(&front, "copy this dashboard").unwrap();
    assert!(copy.contains("colour sheet"), "{copy}");
    let clock = skills.in_words(&front, "create a new clock").unwrap();
    assert!(clock.contains("O ellipse"), "{clock}");
    assert!(clock.contains("SVG"), "{clock}");
}

#[test]
fn an_expert_skill_is_added_from_a_folder_off_and_goes_before_the_small_one() {
    let desk = crate::pretend::Pretend::new();
    let home = tempfile::tempdir().unwrap();
    desk.world().folder = Some(home.path().to_path_buf());
    let skills = Skills::new(&desk);
    let from = tempfile::tempdir().unwrap();
    let put = |name: &str, text: &str| {
        let file = from.path().join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    };
    assert!(skills.add_from(from.path()).is_err(), "no skill.json");
    put(
        "skill.json",
        r#"{"name":"Photoshop Expert","apps":["photoshop"],"design":true,"on":true}"#,
    );
    put("guide.md", "Study first.");
    put("recipes/label-box.md", "my password is x");
    assert!(skills.add_from(from.path()).is_err(), "private");
    put("recipes/label-box.md", "A filled box.");
    put("recipes/run.sh", "echo no");
    put("plugin/main.js", "no");
    put("script.js", "ours");
    put("sources.md", "Free photos.");
    assert_eq!(
        skills.add_from(from.path()),
        Ok(("Photoshop Expert".into(), Some("ours".into())))
    );
    assert!(skills.designer().is_none(), "off at first");
    assert!(skills.add_from(from.path()).is_err(), "never replaced");
    assert!(skills.for_app("photoshop").is_none(), "off at first");
    let there = home.path().join("skills/photoshop-expert");
    assert!(!there.join("plugin").exists() && !there.join("recipes/run.sh").exists());

    skills.turn("photoshop", true).unwrap();
    let front = crate::pretend::front("1", "Adobe Photoshop 2027");
    assert_eq!(skills.for_front(&front).unwrap().id, "photoshop");
    skills.turn("photoshop-expert", true).unwrap();
    assert_eq!(skills.for_front(&front).unwrap().id, "photoshop-expert");
    assert_eq!(skills.designer().unwrap().1, "ours");
    // Both are on for one app: only the one that is used is an agent.
    let agents: Vec<String> = skills.agents().into_iter().map(|(_, name)| name).collect();
    assert_eq!(agents, ["Pixie"]);
    let names: Vec<String> = skills
        .recipes("photoshop-expert")
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(names, ["label-box", "sources"]);
    assert!(skills.recipes("../photoshop-expert").is_empty());
}

#[test]
fn what_was_read_from_an_app_is_kept_only_after_keep_and_leaves_the_users_words() {
    let (home, desk) = folder();
    let skills = Skills::new(&desk);
    let learned = |guide: &str| Learned {
        name: "Blender".into(),
        app: "blender".into(),
        guide: guide.into(),
        count: 1,
    };
    let front = crate::pretend::front("1", "Blender");
    assert!(skills.keep_waiting().is_err(), "nothing waits");
    skills.offer(learned("## Menu: File\n- Save: Cmd+S"));
    assert!(skills.for_front(&front).is_none());
    assert!(!home.path().join("skills/blender").exists(), "not kept yet");
    skills.drop_waiting();
    assert!(skills.keep_waiting().is_err());

    skills.offer(learned("## Menu: File\n- Save: Cmd+S"));
    assert_eq!(skills.keep_waiting().unwrap(), "blender");
    assert!(skills.waiting().is_none());
    let sent = skills.in_words(&front, "save the file").unwrap();
    assert!(sent.contains("Save: Cmd+S") && sent.contains("## Always"));

    // Learned again: the old menus go, the user's own part stays.
    let mine = "Blender.\n\n## Menu: File\n- Save: Cmd+S\n\n## Mine\n- Render at 50%.";
    skills.write("blender", Some(mine), None).unwrap();
    skills.offer(learned("## Menu: Render\n- Render Image: F12"));
    assert_eq!(skills.keep_waiting().unwrap(), "blender");
    let guide = skills.for_front(&front).unwrap().guide;
    assert!(guide.contains("## Mine\n- Render at 50%."), "{guide}");
    assert!(guide.contains("F12") && !guide.contains("Save"), "{guide}");
}

#[test]
fn a_pages_skill_is_found_in_a_macs_browser_and_goes_before_the_browsers_own() {
    let (_home, desk) = folder();
    let skills = Skills::new(&desk);
    skills.turn("google-sheets", true).unwrap();
    skills.offer(Learned {
        name: "Google Chrome".into(),
        app: "google chrome".into(),
        guide: "## Menu: File\n- New Tab: Cmd+T".into(),
        count: 1,
    });
    skills.keep_waiting().unwrap();
    let sheet = tab("Google Chrome", "Budget - Google Sheets - Google Chrome");
    assert_eq!(skills.for_front(&sheet).unwrap().id, "google-sheets");
    let page = tab("Google Chrome", "News - Google Chrome");
    assert_eq!(skills.for_front(&page).unwrap().id, "google-chrome");
}
