use super::*;
use crate::{
    act,
    guard::{Source, Trouble},
    pretend::{Pretend, front, ms, rig},
    system::OpenWindow,
};

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];

fn area(x: i32, y: i32, width: i32, height: i32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

fn layer(id: &str, program: u32, title: &str, area: Rect) -> Layer {
    Layer {
        id: id.into(),
        program,
        app: "notepad".into(),
        title: title.into(),
        area,
        part: false,
        owner: None,
    }
}

/// A desktop with the front window "1" at 100, 100, and these layers.
fn desk(layers: Vec<Layer>) -> Pretend {
    let desk = Pretend::new();
    desk.world().layers = Some(layers);
    desk
}

fn mine() -> Layer {
    layer("1", 1, "notes", area(100, 100, 800, 500))
}

fn look(desk: &Pretend, everything: bool) -> View {
    let monitor = desk.monitors().unwrap()[0].clone();
    let front = desk.front();
    see(desk, &Eyes::default(), &monitor, front.as_ref(), everything).unwrap()
}

fn at(view: &View, x: i32, y: i32) -> [u8; 3] {
    let i = ((y * view.picture.width + x) * 4) as usize;
    let pixel = &view.picture.pixels[i..i + 3];
    [pixel[2], pixel[1], pixel[0]]
}

const GREY: [u8; 3] = [COVER[2], COVER[1], COVER[0]];

#[test]
fn only_the_window_in_front_is_shown() {
    let desk = desk(vec![
        mine(),
        layer("2", 2, "My secrets", area(0, 0, 1280, 720)),
    ]);
    desk.world().paint = vec![
        (area(0, 0, 1280, 720), RED),
        (area(100, 100, 800, 500), GREEN),
    ];
    let view = look(&desk, false);
    assert!(view.hidden.is_none());
    for (x, y) in [(100, 100), (500, 300), (899, 599)] {
        assert_eq!(at(&view, x, y), GREEN);
    }
    for (x, y) in [
        (99, 100),
        (100, 99),
        (900, 599),
        (899, 600),
        (0, 0),
        (1279, 719),
    ] {
        assert_eq!(at(&view, x, y), GREY, "{x},{y}");
    }
}

#[test]
fn what_lies_over_the_window_is_not_shown() {
    let desk = desk(vec![
        layer("2", 2, "A chat", area(300, 200, 100, 100)),
        mine(),
    ]);
    desk.world().paint = vec![(area(300, 200, 100, 100), RED)];
    let view = look(&desk, false);
    assert_eq!(at(&view, 350, 250), GREY);
    assert_ne!(at(&view, 299, 250), GREY);
}

#[test]
fn its_own_menus_and_boxes_are_shown() {
    let menu = Layer {
        part: true,
        ..layer("9", 1, "", area(850, 90, 200, 300))
    };
    let other_menu = Layer {
        part: true,
        ..layer("8", 2, "", area(0, 0, 50, 50))
    };
    let view = look(&desk(vec![menu, other_menu, mine()]), false);
    assert_ne!(at(&view, 1000, 95), GREY);
    assert_eq!(at(&view, 10, 10), GREY);

    // A box that the front window was opened from another one of.
    let parent = layer("5", 1, "Document", area(0, 0, 600, 600));
    let boxed = Layer {
        owner: Some("5".into()),
        ..mine()
    };
    let view = look(&desk(vec![boxed, parent]), false);
    assert_ne!(at(&view, 10, 10), GREY);

    // A sheet with no title, on the window under it.
    let sheet = layer("1", 1, "", area(200, 100, 300, 200));
    let under = layer("5", 1, "Document", area(0, 0, 1000, 700));
    let view = look(&desk(vec![sheet, under]), false);
    assert_ne!(at(&view, 900, 600), GREY);
}

#[test]
fn another_window_of_the_same_program_is_not_shown() {
    let other = layer("2", 1, "Another document", area(0, 0, 1280, 720));
    let view = look(&desk(vec![mine(), other]), false);
    assert_eq!(at(&view, 10, 10), GREY);
}

#[test]
fn a_monitor_beside_shows_nothing() {
    let desk = desk(vec![mine()]);
    let beside = crate::pretend::monitor("two", 1280, 0, 1280, 720, 96);
    desk.world().monitors.push(beside.clone());
    let front = desk.front();
    let view = see(&desk, &Eyes::default(), &beside, front.as_ref(), false).unwrap();
    assert_eq!(view.hidden.as_deref(), Some(NOT_HERE));
    assert_eq!(at(&view, 5, 5), GREY);
}

#[test]
fn a_window_across_two_monitors_is_shown_on_both() {
    let desk = desk(vec![layer("1", 1, "notes", area(1000, 100, 600, 300))]);
    let left = desk.monitors().unwrap()[0].clone();
    let right = crate::pretend::monitor("two", 1280, 0, 1280, 720, 96);
    let front = desk.front();
    for (monitor, shown, grey) in [(&left, 1100, 900), (&right, 100, 400)] {
        let view = see(&desk, &Eyes::default(), monitor, front.as_ref(), false).unwrap();
        assert_ne!(at(&view, shown, 200), GREY);
        assert_eq!(at(&view, grey, 200), GREY);
    }
}

#[test]
fn not_sure_means_nothing() {
    // The system says nothing.
    let desk = desk(vec![mine()]);
    desk.world().no_layers = true;
    let view = look(&desk, false);
    assert_eq!(view.hidden.as_deref(), Some(UNSURE));
    assert!(
        view.picture
            .pixels
            .iter()
            .enumerate()
            .all(|(i, value)| *value == COVER[i % 4])
    );
    // Also when everything may be seen: a private one could be there.
    assert_eq!(look(&desk, true).hidden.as_deref(), Some(UNSURE));
    // The front window is not in the list.
    let lost = self::desk(vec![layer("7", 1, "x", area(0, 0, 9, 9))]);
    assert_eq!(look(&lost, false).hidden.as_deref(), Some(UNSURE));
    // No window at all.
    let empty = self::desk(Vec::new());
    empty.world().front = None;
    assert_eq!(look(&empty, false).hidden.as_deref(), Some(NO_WINDOW));
}

#[test]
fn a_window_that_moves_while_looking_is_looked_at_again() {
    let desk = desk(vec![mine(), layer("2", 2, "Behind", area(0, 0, 1280, 720))]);
    desk.world().during_capture = Some(Box::new(|world| {
        world.layers.as_mut().unwrap()[0].area.x = 300;
    }));
    let view = look(&desk, false);
    assert!(view.hidden.is_none());
    assert_eq!(at(&view, 150, 300), GREY);
    assert_ne!(at(&view, 1050, 300), GREY);
}

#[test]
fn a_private_window_is_never_shown_in_front_or_behind() {
    let mut bank = mine();
    bank.app = "1Password".into();
    let desk = desk(vec![bank.clone()]);
    desk.world().front = Some(front("1", "1Password"));
    for everything in [false, true] {
        let view = look(&desk, everything);
        assert!(view.hidden.unwrap().contains("password manager"));
    }

    // Behind, with the whole screen allowed: only it is grey, and its menu.
    let mut behind = layer("2", 2, "All items", area(0, 0, 90, 700));
    behind.app = "1Password".into();
    let menu = Layer {
        part: true,
        ..layer("3", 2, "", area(1000, 0, 50, 50))
    };
    let desk = self::desk(vec![mine(), menu, behind]);
    let view = look(&desk, true);
    assert!(view.hidden.is_none());
    assert_eq!(at(&view, 40, 300), GREY);
    assert_eq!(at(&view, 1010, 10), GREY);
    assert_ne!(at(&view, 500, 300), GREY);
    // The desktop itself may be seen now.
    assert_ne!(at(&view, 1200, 700), GREY);
}

#[test]
fn a_menu_without_a_name_over_a_private_window_is_private_too() {
    let sheet = layer("1", 1, "", area(200, 100, 300, 200));
    let mut under = layer("5", 1, "Cats - [InPrivate]", area(0, 0, 1000, 700));
    under.app = "msedge".into();
    let view = look(&desk(vec![sheet, under]), false);
    assert!(view.hidden.unwrap().contains("private browser window"));
}

#[test]
fn a_bank_is_known_by_its_address() {
    let mut page = mine();
    page.app = "chrome".into();
    page.title = "Welcome back".into();
    let desk = desk(vec![page]);
    {
        let mut world = desk.world();
        let mut window = front("1", "chrome");
        window.title = "Welcome back".into();
        world.front = Some(window);
        world.page = Some("https://www.citybank.com.bd/login".into());
    }
    assert!(look(&desk, false).hidden.unwrap().contains("bank"));
    // From then on its title alone is enough, as for the list of windows.
    let eyes = Eyes::default();
    let window = desk.front().unwrap();
    assert!(eyes.private_by_title(&desk, &window).is_none());
    assert!(eyes.private(&desk, &window).is_some());
    assert!(eyes.private_by_title(&desk, &window).is_some());
}

#[test]
fn nothing_is_done_in_a_private_window_but_leaving_it() {
    let (desk, _, guard) = rig();
    desk.world().front = Some(front("1", "Bitwarden"));
    let ticket = guard.begin(Source::User).unwrap();
    let seen = act::look(&guard, ticket).unwrap();
    assert!(seen.shot.hidden.is_some());
    let run = |action| {
        act::run_unseen(
            &guard,
            ticket,
            &act::Request {
                action,
                shot: seen.shot.id,
                reason: String::new(),
            },
        )
    };
    for action in [
        act::Action::Type("hello".into()),
        act::Action::Keys("Ctrl+C".into()),
        act::Action::Paste("x".into()),
        act::Action::Scroll {
            at: (0.5, 0.5),
            steps: 1,
        },
        act::Action::Click {
            at: (0.5, 0.5),
            button: crate::input::Button::Left,
            times: 1,
            name: "Copy password".into(),
            held: Vec::new(),
        },
    ] {
        match run(action) {
            Err(Trouble::Refused(why)) => assert!(why.contains("private"), "{why}"),
            other => panic!("{other:?}"),
        }
    }
    assert!(desk.world().inputs().is_empty());
    // Leaving it is fine.
    run(act::Action::Window {
        action: crate::system::WindowAction::Show,
        id: "2".into(),
    })
    .unwrap();
    run(act::Action::Keys("ctrl+right".into())).unwrap();
}

#[test]
fn typing_stops_when_the_page_becomes_private() {
    let (desk, _, guard) = rig();
    let mut window = front("1", "chrome");
    window.title = "Cats - Google Chrome".into();
    desk.world().front = Some(window);
    let ticket = guard.begin(Source::User).unwrap();
    let seen = act::look(&guard, ticket).unwrap();
    desk.after_inputs(
        3,
        crate::pretend::change(|world| {
            world.front.as_mut().unwrap().title = "Internet Banking - Google Chrome".into();
        }),
    );
    let done = act::run_unseen(
        &guard,
        ticket,
        &act::Request {
            action: act::Action::Type("a long text".into()),
            shot: seen.shot.id,
            reason: String::new(),
        },
    );
    assert!(matches!(done, Err(Trouble::Refused(_))));
    assert_eq!(desk.world().inputs().len(), 3);
}

#[test]
fn the_whole_screen_needs_a_real_click_and_ends_with_the_task() {
    let (desk, _, guard) = rig();
    let ticket = guard.begin(Source::User).unwrap();
    assert!(!guard.sees_everything());
    desk.later(
        ms(1500),
        crate::pretend::Happens::Click(crate::guard::Whose::User, crate::guard::Press::Confirm(1)),
    );
    guard.ask_everything(ticket).unwrap();
    assert!(guard.sees_everything());
    // Asked once.
    guard.ask_everything(ticket).unwrap();
    guard.finish(ticket);
    guard.begin(Source::User).unwrap();
    assert!(!guard.sees_everything());
}

#[test]
fn a_click_made_by_a_program_does_not_open_the_whole_screen() {
    let (desk, _, guard) = rig();
    let ticket = guard.begin(Source::User).unwrap();
    desk.later(
        ms(1500),
        crate::pretend::Happens::Click(
            crate::guard::Whose::Program,
            crate::guard::Press::Confirm(1),
        ),
    );
    assert!(guard.ask_everything(ticket).is_err());
    assert!(!guard.sees_everything());
}

#[test]
fn private_titles_are_not_in_the_list_of_windows() {
    let (desk, _, guard) = rig();
    let window = |id: &str, app: &str, title: &str| OpenWindow {
        id: id.into(),
        title: title.into(),
        app: app.into(),
        minimized: false,
        front: id == "1",
        elsewhere: false,
    };
    desk.world().open = vec![
        window("1", "notepad", "Shopping"),
        window("2", "KeePassXC", "Family passwords"),
        window("3", "msedge", "Doctor - [InPrivate]"),
    ];
    let text = crate::hands::open_windows(&guard);
    assert!(text.contains("Shopping"));
    assert!(!text.contains("Family") && !text.contains("Doctor"));
    assert!(text.contains("KeePassXC"));
}

#[test]
fn only_these_words_ask_for_the_whole_screen() {
    assert!(asks_for_everything(
        "Compare both windows, you may see everything"
    ));
    assert!(asks_for_everything("Look at the whole screen and tell me"));
    assert!(!asks_for_everything("Tell me everything about cats"));
}

#[test]
fn a_private_browser_window_is_known_by_what_the_browser_calls_it() {
    let mut page = mine();
    page.app = "Google Chrome".into();
    page.title = "Cats".into();
    let desk = desk(vec![page]);
    let mut window = front("1", "Google Chrome");
    window.title = "Cats".into();
    desk.world().front = Some(window);
    assert!(look(&desk, false).hidden.is_none());
    desk.world().own_title = Some("Cats - Google Chrome (Incognito)".into());
    let hidden = look(&desk, false).hidden.unwrap();
    assert!(hidden.contains("private browser window"));
}
