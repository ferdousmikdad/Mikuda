//! Sure clicks: ten tasks on a pretend desktop that counts what its buttons
//! really got. Every change of the hands must pass all of them, and no click
//! may ever land on a wrong thing.

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use super::*;
use crate::{
    pretend::{self, Pretend, Screen, World, change, front, ms},
    sight::Layer,
    system::System,
};

type Does = Box<dyn FnMut(&mut World) + Send>;

struct Button_ {
    name: &'static str,
    area: Rect,
    does: Does,
}

/// What the buttons really got, in order.
type Got = Arc<Mutex<Vec<String>>>;

struct Rig {
    desk: Arc<Pretend>,
    screen: Arc<Screen>,
    ticket: Ticket,
    hands: Hands,
    got: Got,
}

const fn area(x: i32, y: i32, width: i32, height: i32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

fn button(
    name: &'static str,
    area: Rect,
    does: impl FnMut(&mut World) + Send + 'static,
) -> Button_ {
    Button_ {
        name,
        area,
        does: Box::new(does),
    }
}

/// A part of the window gets another colour.
fn shows(at: Rect) -> impl FnMut(&mut World) + Send + 'static {
    move |world| world.paint.push((at, [250, 250, 250]))
}

const RESULT: Rect = area(300, 400, 200, 60);

/// A window with these buttons. The app looks where its things are now, so a
/// button that moved is hit only at its new place.
fn rig(buttons: Vec<Button_>) -> Rig {
    let (desk, screen, guard, ticket) = pretend::working();
    let got = Got::default();
    {
        let mut world = desk.world();
        world.names = buttons
            .iter()
            .map(|button| (button.area, button.name.to_string()))
            .collect();
        let mut buttons = buttons;
        let got = got.clone();
        world.app = Some(Box::new(move |world, input| {
            if !matches!(input, crate::input::Input::ButtonUp(_)) {
                return;
            }
            let (x, y) = world.pointer;
            let hit = world.names.iter().position(|(area, _)| area.contains(x, y));
            let name = hit.map_or("nothing".to_string(), |i| world.names[i].1.clone());
            got.lock().unwrap().push(name.clone());
            // The first of a name is the first button of that name.
            let same = |i: usize| world.names[..i].iter().filter(|n| n.1 == name).count();
            if let Some(turn) = hit.map(same)
                && let Some(button) = buttons.iter_mut().filter(|b| b.name == name).nth(turn)
            {
                (button.does)(world);
            }
        }));
    }
    let hands = Hands::new(guard, screen.clone(), Some(256));
    Rig {
        desk,
        screen,
        ticket,
        hands,
        got,
    }
}

impl Rig {
    fn call(&self, tool: &str, parts: Value) -> Answer {
        self.hands.run(self.ticket, read(tool, &parts)).unwrap()
    }

    fn look(&self) -> Answer {
        self.call("look", json!({}))
    }

    /// Click a place on the screen, as decided on the newest picture.
    fn click(&self, name: &str, place: (i32, i32)) -> Answer {
        let id = self.hands.told.load(Ordering::Relaxed);
        let shot = self.hands.guard.shot(self.ticket, id).unwrap();
        let (x, y) = shot.point(place);
        self.call(
            "act",
            json!({"action": "click", "picture": id, "x": x, "y": y, "name": name}),
        )
    }

    fn by_name(&self, name: &str) -> Answer {
        self.call(
            "act",
            json!({"action": "steps", "steps": [{"action": "click", "name": name}]}),
        )
    }

    fn got(&self) -> Vec<String> {
        self.got.lock().unwrap().clone()
    }
}

const SAVE: Rect = area(200, 200, 80, 30);

#[test]
fn task_1_a_plain_button_is_pressed_and_seen_to_work() {
    let rig = rig(vec![button("Next", SAVE, shows(RESULT))]);
    rig.look();
    let answer = rig.click("Next", (240, 215));
    assert_eq!(answer.effect, Some(Effect::Changed));
    assert!(answer.text.contains("The window changed after it"));
    assert_eq!(rig.got(), ["Next"]);
}

#[test]
fn task_2_a_button_that_moved_is_found_at_its_new_place() {
    let rig = rig(vec![button("Next", SAVE, shows(RESULT))]);
    rig.look();
    rig.desk.world().names[0].0 = area(500, 300, 80, 30);
    rig.by_name("Next");
    assert_eq!(rig.got(), ["Next"]);
    assert_eq!(rig.desk.world().pointer, (540, 315));
}

#[test]
fn task_3_of_two_with_one_name_none_is_guessed() {
    let other = area(500, 200, 80, 30);
    let rig = rig(vec![
        button("Next", SAVE, shows(RESULT)),
        button("Next", other, shows(RESULT)),
    ]);
    rig.look();
    let answer = rig.by_name("Next");
    assert!(answer.failed && answer.text.contains("2 things are named"));
    assert!(rig.got().is_empty());
    // By its place it is clear which one is meant.
    rig.click("Next", (540, 215));
    assert_eq!(rig.got(), ["Next"]);
    assert_eq!(rig.desk.world().pointer, (540, 215));
}

#[test]
fn task_4_a_box_that_jumps_in_front_gets_no_click() {
    let rig = rig(vec![button("Next", SAVE, shows(RESULT))]);
    rig.look();
    // While the pointer is on its way.
    rig.desk.after_inputs(
        3,
        change(|world| world.front = Some(front("box", "notepad"))),
    );
    let answer = rig.click("Next", (240, 215));
    assert!(answer.failed, "{}", answer.text);
    assert!(rig.got().is_empty());
}

#[test]
fn task_5_a_slow_page_gets_its_time() {
    let rig = rig(vec![button("Next", SAVE, |_| {})]);
    rig.look();
    rig.desk
        .later(ms(1000), change(|world| shows(RESULT)(world)));
    let answer = rig.click("Next", (240, 215));
    assert_eq!(answer.effect, Some(Effect::Changed));
    assert_eq!(rig.got(), ["Next"]);
}

#[test]
fn task_6_a_dead_button_is_told_and_pressed_at_most_twice() {
    let rig = rig(vec![
        button("Next", SAVE, |_| {}),
        button("Name", area(200, 300, 80, 30), shows(RESULT)),
    ]);
    rig.look();
    let answer = rig.click("Next", (240, 215));
    assert_eq!(answer.effect, Some(Effect::Nothing));
    assert!(answer.text.contains("nothing in the window changed"));
    assert_eq!(answer.pictures.len(), 1);
    let steps = rig.screen.steps.lock().unwrap().join("\n");
    assert!(
        steps.contains("✗ Clicked \"Next\", but nothing changed"),
        "{steps}"
    );
    // Not again without a new look, also a hair beside it.
    assert!(rig.click("Next", (243, 217)).failed);
    assert_eq!(rig.got().len(), 1);
    rig.look();
    rig.click("Next", (240, 215));
    rig.look();
    let answer = rig.click("Next", (240, 215));
    assert!(answer.failed && answer.text.contains("tell the user plainly"));
    assert_eq!(rig.got().len(), 2);
    // Something else changed the window: the button may work now.
    rig.click("Name", (240, 315));
    rig.click("Next", (240, 215));
    assert_eq!(rig.got(), ["Next", "Next", "Name", "Next"]);
}

#[test]
fn task_7_a_small_thing_missed_by_a_hair_is_still_hit() {
    let rig = rig(vec![button("Close", area(200, 200, 12, 12), shows(RESULT))]);
    rig.look();
    rig.click("Close", (190, 221));
    assert_eq!(rig.got(), ["Close"]);
    // Far away is not a hair beside.
    rig.look();
    rig.click("Close", (300, 300));
    assert_eq!(rig.got(), ["Close", "nothing"]);
}

#[test]
fn task_8_typing_with_no_field_is_told() {
    let rig = rig(vec![button("Next", SAVE, |_| {})]);
    rig.look();
    let answer = rig.call("act", json!({"action": "type", "text": "hello"}));
    assert_eq!(answer.effect, Some(Effect::Nothing));
    rig.desk.world().app = Some(Box::new(|world, input| {
        if matches!(input, crate::input::Input::Text(_)) {
            shows(RESULT)(world);
        }
    }));
    let answer = rig.call("act", json!({"action": "type", "text": "hello"}));
    assert_eq!(answer.effect, Some(Effect::Changed));
}

#[test]
fn task_9_a_blinking_cursor_or_a_name_tip_is_no_sign() {
    // Far from the click: some other field blinks.
    let blinks = area(600, 500, 2, 18);
    let rig = rig(vec![button("Next", SAVE, shows(blinks))]);
    rig.look();
    let answer = rig.click("Next", (240, 215));
    assert_eq!(answer.effect, Some(Effect::CannotTell));
    // Windows shows the name of the thing under the pointer.
    let tip = |world: &mut World| {
        let layers = world.layers.as_mut().unwrap();
        let tip = Layer {
            id: "tip".into(),
            title: String::new(),
            area: area(230, 230, 90, 20),
            part: true,
            ..layers[0].clone()
        };
        layers.insert(0, tip);
        shows(area(230, 230, 90, 20))(world);
    };
    let second = self::rig(vec![button("Next", SAVE, tip)]);
    let layers = second.desk.layers();
    second.desk.world().layers = layers;
    second.look();
    let answer = second.click("Next", (240, 215));
    assert_eq!(answer.effect, Some(Effect::CannotTell));
}

#[test]
fn task_10_a_click_in_a_closer_picture_hits_the_same_place() {
    let rig = rig(vec![
        button("Next", SAVE, shows(RESULT)),
        button("Far", area(700, 500, 80, 30), shows(RESULT)),
    ]);
    rig.look();
    let answer = rig.call("look", json!({"closer": "0.1 0.2 0.4 0.6"}));
    assert!(answer.text.contains("a closer look"), "{}", answer.text);
    assert_eq!(answer.pictures.len(), 1);
    // Only what this part shows is listed, at its places on it.
    assert!(answer.text.contains("Next") && !answer.text.contains("Far"));
    let answer = rig.click("Next", (240, 215));
    assert_eq!(answer.effect, Some(Effect::Changed));
    assert_eq!(rig.got(), ["Next"]);
    let at = rig.desk.world().pointer;
    assert!((at.0 - 240).abs() <= 1 && (at.1 - 215).abs() <= 1, "{at:?}");
}

#[test]
fn later_steps_on_a_closer_picture_keep_their_places() {
    let rig = rig(vec![
        button("Next", SAVE, shows(RESULT)),
        button(
            "Name",
            area(200, 300, 80, 30),
            shows(area(300, 500, 90, 30)),
        ),
    ]);
    rig.look();
    rig.call("look", json!({"closer": "0.1 0.2 0.4 0.6"}));
    let id = rig.hands.told.load(Ordering::Relaxed);
    let shot = rig.hands.guard.shot(rig.ticket, id).unwrap();
    let ((x, y), (x2, y2)) = (shot.point((240, 215)), shot.point((240, 315)));
    let answer = rig.call(
        "act",
        json!({"action": "steps", "picture": id, "steps": [
            {"action": "click", "x": x, "y": y, "name": "Next", "expect": "notepad"},
            {"action": "click", "x": x2, "y": y2, "name": "Name"},
        ]}),
    );
    assert!(!answer.failed, "{}", answer.text);
    assert_eq!(rig.got(), ["Next", "Name"]);
}

#[test]
fn a_closer_look_is_checked_and_a_small_part_grows() {
    for wrong in ["", "0.1 0.2 0.3", "0.5 0.2 0.1 0.4", "0 0 2 1", "a b c d"] {
        assert!(read("look", &json!({"closer": wrong})).is_err(), "{wrong}");
    }
    assert!(read("look", &json!({"closer": "0 0 1 1", "whole": true})).is_err());
    let rig = rig(Vec::new());
    // No picture yet: closer to what?
    assert!(rig.call("look", json!({"closer": "0 0 0.1 0.1"})).failed);
    rig.look();
    rig.call("look", json!({"closer": "0.99 0.99 1 1"}));
    let id = rig.hands.told.load(Ordering::Relaxed);
    let shot = rig.hands.guard.shot(rig.ticket, id).unwrap();
    assert_eq!(shot.part, Some(area(1280 - 256, 720 - 256, 256, 256)));
}

#[test]
fn a_copy_is_never_called_a_failure() {
    let rig = rig(vec![button("Copy link", SAVE, |_| {})]);
    rig.look();
    let answer = rig.click("Copy link", (240, 215));
    assert_eq!(answer.effect, Some(Effect::CannotTell));
}
