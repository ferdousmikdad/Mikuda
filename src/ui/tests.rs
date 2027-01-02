//! Clicks and typing on the character and bar, on the pretend desktop.

use std::{
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use super::{layout::Button, *};
use crate::{
    guard::{Hand, Ticket, Trouble},
    life::marks::{self, Stage as At},
    pretend::{Pretend, ms, user},
    screen::{Picture, Rect},
    system::{
        Touch,
        point_key::{PointKey, Pointing},
    },
};

#[derive(Default)]
struct Record {
    shown: Vec<(Piece, (i32, i32))>,
    visible: Vec<Piece>,
    through: Vec<Piece>,
    typed: Vec<Typed>,
    no_keyboard: bool,
    /// The small box cannot be shown.
    no_pill: bool,
    has_keyboard: bool,
}

struct Paper(Arc<Mutex<Record>>);

impl Stage for Paper {
    fn show(&mut self, piece: Piece, at: (i32, i32), _: &Picture) -> bool {
        let mut record = self.0.lock().unwrap();
        if record.no_pill && piece == Piece::Pill {
            return false;
        }
        record.shown.push((piece, at));
        if !record.visible.contains(&piece) {
            record.visible.push(piece);
        }
        true
    }

    fn hide(&mut self, piece: Piece) {
        self.0.lock().unwrap().visible.retain(|p| *p != piece);
    }

    fn pass_through(&mut self, piece: Piece, on: bool) {
        let mut record = self.0.lock().unwrap();
        record.through.retain(|p| *p != piece);
        if on {
            record.through.push(piece);
        }
    }

    fn pump(&mut self) -> Vec<Typed> {
        std::mem::take(&mut self.0.lock().unwrap().typed)
    }

    fn take_keyboard(&mut self) -> bool {
        let mut record = self.0.lock().unwrap();
        record.has_keyboard = !record.no_keyboard;
        record.has_keyboard
    }

    fn give_keyboard_back(&mut self) {
        self.0.lock().unwrap().has_keyboard = false;
    }
}

struct Rig {
    desk: Arc<Pretend>,
    guard: Arc<Guard>,
    panel: Panel,
    record: Arc<Mutex<Record>>,
    ui: Ui,
}

fn rig() -> Rig {
    let desk = Arc::new(Pretend::new());
    // Time moves only when the test says so.
    desk.world().frozen = true;
    let panel = Panel::new(desk.clone());
    let guard = Arc::new(Guard::new(desk.clone(), Arc::new(panel.clone())));
    guard.start_watching().unwrap();
    let record = Arc::new(Mutex::new(Record::default()));
    let stage = Box::new(Paper(record.clone()));
    let mut ui = Ui::new(desk.clone(), guard.clone(), panel.clone(), stage, None);
    assert!(ui.frame());
    Rig {
        desk,
        guard,
        panel,
        record,
        ui,
    }
}

impl Rig {
    fn pass(&mut self, time: Duration) -> bool {
        self.desk.world().clock += time;
        self.ui.frame()
    }

    fn touch(&mut self, down: bool, at: (i32, i32), from: Whose) {
        let mut world = self.desk.world();
        world.pointer = at;
        world.touches.push(Touch {
            down,
            x: at.0,
            y: at.1,
            from,
        });
    }

    fn click_at(&mut self, at: (i32, i32), from: Whose) -> bool {
        self.touch(true, at, from);
        self.touch(false, at, from);
        self.pass(ms(1))
    }

    fn button(&self, button: Button) -> (i32, i32) {
        let (_, bar) = self.ui.drawn_bar.as_ref().expect("a bar");
        bar.buttons
            .iter()
            .find(|(b, _)| *b == button)
            .expect("that button")
            .1
            .middle()
    }

    fn cloud(&self) -> (i32, i32) {
        layout::room(self.ui.at, 1.0).middle()
    }

    fn work(&mut self) -> Ticket {
        let ticket = self.guard.begin(crate::guard::Source::User).unwrap();
        self.pass(ms(1));
        ticket
    }

    /// Ask a question beside the window, and wait until it is on the bar.
    fn ask(&mut self) -> thread::JoinHandle<Result<(), Trouble>> {
        let ticket = self.work();
        let guard = self.guard.clone();
        let asking = thread::spawn(move || guard.ask(ticket, "Delete 3 files"));
        while self.panel.lock().question.is_none() {
            thread::sleep(ms(1));
        }
        self.pass(ms(1));
        asking
    }

    fn typing(&self) -> String {
        self.ui.typed.clone()
    }

    fn send(&mut self, typed: Typed) {
        self.record.lock().unwrap().typed.push(typed);
        self.pass(ms(1));
    }
}

#[test]
fn a_real_click_on_confirm_says_yes_once() {
    let mut rig = rig();
    let asking = rig.ask();
    rig.pass(READ_FIRST);
    let confirm = rig.button(Button::Confirm);
    rig.click_at(confirm, Whose::User);
    assert_eq!(asking.join().unwrap(), Ok(()));
    assert_eq!(rig.guard.state(), State::Running);
    // The second click of a double click does nothing either.
    rig.click_at(confirm, Whose::User);
    assert_eq!(rig.guard.state(), State::Running);
}

#[test]
fn a_program_and_a_click_too_soon_cannot_confirm() {
    let mut rig = rig();
    let asking = rig.ask();
    let confirm = rig.button(Button::Confirm);
    rig.click_at(confirm, Whose::User);
    assert_eq!(rig.guard.state(), State::Asking, "too soon to have read it");
    rig.pass(READ_FIRST);
    rig.click_at(confirm, Whose::Program);
    assert_eq!(rig.guard.state(), State::Asking);
    // Pressed somewhere else, let go on Confirm.
    let stop = rig.button(Button::Stop);
    rig.touch(true, stop, Whose::User);
    rig.touch(false, confirm, Whose::User);
    rig.pass(ms(1));
    assert_eq!(rig.guard.state(), State::Asking);
    let cancel = rig.button(Button::Cancel);
    rig.click_at(cancel, Whose::User);
    assert_eq!(asking.join().unwrap(), Err(Trouble::Ended));
    assert_eq!(rig.guard.state(), State::Paused);
}

#[test]
fn stop_and_resume_work_from_the_bar() {
    let mut rig = rig();
    rig.work();
    rig.desk.now_happens(user(Hand::Key));
    rig.pass(ms(1));
    assert_eq!(rig.guard.state(), State::Paused);
    let resume = rig.button(Button::Resume);
    rig.click_at(resume, Whose::Program);
    assert_eq!(rig.guard.state(), State::Paused);
    rig.click_at(resume, Whose::User);
    assert_eq!(rig.guard.state(), State::Ready);

    rig.work();
    let stop = rig.button(Button::Stop);
    rig.click_at(stop, Whose::User);
    assert_eq!(rig.guard.state(), State::Stopped);
}

#[test]
fn typing_takes_whole_characters_and_only_a_real_enter_sends() {
    let mut rig = rig();
    let cloud = rig.cloud();
    rig.click_at(cloud, Whose::User);
    assert_eq!(rig.guard.state(), State::Typing);
    assert!(rig.record.lock().unwrap().has_keyboard);
    // A family is one character made of several parts.
    rig.send(Typed::Text("বাংলা 👨‍👩‍👧".into()));
    rig.send(Typed::Backspace);
    assert_eq!(rig.typing(), "বাংলা ");
    rig.send(Typed::Enter { real: false });
    assert_eq!(rig.guard.state(), State::Typing);
    rig.send(Typed::Enter { real: true });
    assert_eq!(rig.guard.state(), State::Ready);
    assert!(!rig.record.lock().unwrap().has_keyboard);
}

#[test]
fn typing_pauses_work_and_cancelling_leaves_it_paused() {
    for leave in [Typed::Escape, Typed::Left] {
        let mut rig = rig();
        let ticket = rig.work();
        let cloud = rig.cloud();
        rig.click_at(cloud, Whose::User);
        assert!(rig.guard.check(ticket).is_err());
        rig.send(leave);
        assert_eq!(rig.guard.state(), State::Paused);
    }
}

#[test]
fn esc_twice_ends_typing_too() {
    let mut rig = rig();
    let cloud = rig.cloud();
    rig.click_at(cloud, Whose::User);
    for _ in 0..2 {
        rig.desk.now_happens(user(Hand::EscDown));
        rig.desk.now_happens(user(Hand::EscUp));
        rig.pass(ms(50));
    }
    assert_eq!(rig.guard.state(), State::Stopped);
    assert!(!rig.record.lock().unwrap().has_keyboard);
}

#[test]
fn a_small_move_is_a_click_and_a_big_one_drags() {
    let mut rig = rig();
    let from = rig.ui.at;
    let cloud = rig.cloud();
    rig.touch(true, cloud, Whose::User);
    rig.pass(ms(1));
    rig.desk.world().pointer = (cloud.0 - 200, cloud.1 + 100);
    rig.pass(ms(1));
    rig.touch(false, (cloud.0 - 200, cloud.1 + 100), Whose::User);
    rig.pass(ms(1));
    assert_eq!(rig.ui.at, (from.0 - 200, from.1 + 100));
    assert_eq!(rig.guard.state(), State::Ready, "a drag is not a click");

    let cloud = rig.cloud();
    rig.touch(true, cloud, Whose::User);
    rig.touch(false, (cloud.0 + 3, cloud.1), Whose::User);
    rig.pass(ms(1));
    assert_eq!(rig.guard.state(), State::Typing);
}

#[test]
fn the_x_closes_and_the_character_never_moves_for_the_bar() {
    let mut rig = rig();
    let at = rig.ui.at;
    rig.work();
    let cloud = rig.cloud();
    rig.click_at(cloud, Whose::User);
    assert_eq!(rig.ui.at, at);
    for (piece, place) in &rig.record.lock().unwrap().shown {
        if *piece == Piece::Character {
            assert_eq!(*place, at);
        }
    }
    let close = layout::close(at, 1.0).middle();
    rig.desk.world().pointer = close;
    rig.pass(ms(1));
    assert!(!rig.click_at(close, Whose::User));
    assert_eq!(rig.guard.state(), State::Stopped);
}

#[test]
fn a_click_under_mikuda_goes_through_only_while_it_aims_there() {
    let mut rig = rig();
    let ticket = rig.work();
    let under = rig.cloud();
    // Aiming waits a moment for the window, so time must move.
    rig.desk.world().frozen = false;
    rig.guard.aim(ticket, &[under]).unwrap();
    rig.desk.world().frozen = true;
    rig.pass(ms(1));
    assert_eq!(rig.record.lock().unwrap().through, [Piece::Character]);
    rig.pass(AIM);
    assert!(rig.record.lock().unwrap().through.is_empty());
}

#[test]
fn a_tap_from_the_phone_goes_through_mikuda_too() {
    let mut rig = rig();
    let under = rig.cloud();
    let aims = |rig: &mut Rig| {
        rig.desk.world().frozen = false;
        rig.guard.phone_aims(under);
        rig.desk.world().frozen = true;
        rig.pass(ms(1));
        rig.record.lock().unwrap().through.clone()
    };
    let grip = rig.guard.phone_takes().unwrap();
    assert_eq!(aims(&mut rig), [Piece::Character]);
    rig.guard.phone_lets_go(grip);
    assert!(aims(&mut rig).is_empty());
}

#[test]
fn a_request_goes_out_once_and_the_answer_stays_to_be_read() {
    let mut rig = rig();
    rig.ui.answers = true;
    let cloud = rig.cloud();
    rig.click_at(cloud, Whose::User);
    rig.send(Typed::Text("  open Paint ".into()));
    rig.send(Typed::Enter { real: false });
    assert_eq!(rig.ui.take_request(), None, "a program cannot send");
    rig.send(Typed::Enter { real: true });
    assert_eq!(rig.ui.take_request(), Some("open Paint".into()));
    assert_eq!(rig.ui.take_request(), None);

    let ticket = rig.guard.begin_talking().unwrap();
    rig.panel.say("It is");
    rig.pass(ms(1));
    let bar = |rig: &Rig| {
        rig.ui
            .drawn_bar
            .as_ref()
            .map(|(w, _)| (w.kind, w.main.clone()))
    };
    assert_eq!(bar(&rig), Some((Kind::Reply, "It is".into())));
    rig.panel.say("It is open.");
    rig.guard.finish(ticket);
    rig.pass(REPLY);
    assert_eq!(bar(&rig), Some((Kind::Reply, "It is open.".into())));
    rig.pass(LETTER * 12);
    assert_eq!(bar(&rig), None);
}

#[test]
fn drawings_stay_a_while_after_the_work_but_not_after_a_stop() {
    let drawing = || Drawing {
        shape: crate::guard::Shape::Box,
        from: (10, 10),
        to: (90, 60),
        words: String::new(),
    };
    let shown = |rig: &Rig| rig.record.lock().unwrap().visible.contains(&Piece::Drawing);
    let mut rig = rig();
    let ticket = rig.work();
    assert!(rig.panel.draw(Some(drawing())));
    rig.pass(ms(1));
    assert!(shown(&rig));
    rig.guard.finish(ticket);
    rig.pass(DRAWN - ms(1));
    assert!(shown(&rig));
    rig.pass(ms(2));
    assert!(!shown(&rig));

    rig.work();
    rig.panel.draw(Some(drawing()));
    rig.pass(ms(1));
    rig.guard.stop();
    rig.pass(ms(1));
    assert!(!shown(&rig));
}

#[test]
fn the_cursor_shows_only_while_mikuda_works() {
    let mut rig = rig();
    let shown = |rig: &Rig| rig.record.lock().unwrap().visible.contains(&Piece::Cursor);
    assert!(!shown(&rig));
    let ticket = rig.work();
    assert!(!shown(&rig), "nothing has been done yet");
    rig.guard
        .send(ticket, crate::input::Input::MoveTo(200, 200))
        .unwrap();
    rig.pass(ms(1));
    assert!(shown(&rig));
    rig.guard.finish(ticket);
    rig.pass(DONE + ms(1));
    assert!(!shown(&rig));
}

#[test]
fn listening_shows_the_answer_until_the_user_speaks() {
    let mut rig = rig();
    let ticket = rig.guard.begin_words().unwrap();
    rig.panel.say("It is open.");
    rig.guard.finish(ticket);
    assert!(rig.guard.listen(true));
    rig.pass(ms(10));
    let shown = |rig: &Rig| {
        let (words, _) = rig.ui.drawn_bar.as_ref().expect("a bar");
        (words.mood, words.main.clone())
    };
    assert_eq!(shown(&rig), (Mood::Listening, "It is open.".into()));
    rig.panel.hearing(Some(60));
    rig.pass(ms(10));
    assert_eq!(shown(&rig), (Mood::Listening, wording::LISTENING.into()));
    // Stop is there too, and works.
    let stop = rig.button(Button::Stop);
    rig.click_at(stop, Whose::User);
    assert_eq!(rig.guard.state(), State::Stopped);
}

#[test]
fn a_note_is_shown_for_some_seconds() {
    let mut rig = rig();
    rig.panel.tell(wording::HEARD_NOTHING);
    rig.pass(ms(10));
    let (words, _) = rig.ui.drawn_bar.as_ref().expect("a bar");
    assert_eq!(words.main, wording::HEARD_NOTHING);
    rig.pass(NOTE);
    rig.pass(ms(10));
    assert!(rig.ui.drawn_bar.is_none());
}

#[test]
fn live_steps_are_shown_and_finished_ones_go_to_the_app_window() {
    use crate::guard::Display;
    let rig = rig();
    rig.panel.step("1/2 Clicking \"Export\"…");
    assert_eq!(
        rig.panel.now().2.as_deref(),
        Some("1/2 Clicking \"Export\"…")
    );
    rig.panel.step("✓ 1/2 Clicked \"Export\"");
    rig.panel.step("✗ 2/2 Did not see \"Saved\"");
    assert_eq!(
        rig.panel.now().2.as_deref(),
        Some("✗ 2/2 Did not see \"Saved\"")
    );
    let lines: Vec<String> = rig
        .panel
        .story()
        .since(0)
        .into_iter()
        .map(|line| line.text)
        .collect();
    assert_eq!(
        lines,
        ["✓ 1/2 Clicked \"Export\"", "✗ 2/2 Did not see \"Saved\""]
    );
}

#[test]
fn a_job_beside_the_chat_keeps_stop_in_reach() {
    let mut rig = rig();
    assert!(rig.ui.drawn_bar.is_none());
    rig.guard.set_beside(true);
    rig.pass(ms(1));
    let before = rig.guard.stops();
    let stop = rig.button(Button::Stop);
    rig.click_at(stop, Whose::User);
    assert_eq!(rig.guard.stops(), before + 1);
}

#[test]
fn the_designer_is_shown_while_it_works_and_then_mikuda_is_back() {
    let mut rig = rig();
    let ticket = rig.guard.begin_talking().unwrap();
    rig.panel.title("make one like this");
    rig.panel.agent("Photoshop Expert");
    rig.pass(ms(1));
    assert_eq!(rig.ui.head, Head::Own(crate::character::own::DESIGNER));
    rig.panel.say("The design is ready.");
    rig.guard.finish(ticket);
    rig.pass(ms(1));
    assert_eq!(
        rig.ui.head,
        Head::Own(crate::character::own::DESIGNER),
        "while its words are there"
    );
    rig.pass(Duration::from_secs(60));
    rig.pass(ms(1));
    assert_eq!(rig.ui.head, Head::Mikuda);
    assert_eq!(rig.panel.working_agent(), None);
}

#[test]
fn in_background_the_bar_names_the_site_and_gives_30_seconds() {
    let mut rig = rig();
    let ticket = rig.guard.begin_talking().unwrap();
    rig.guard.only_behind(ticket).unwrap();
    rig.panel.site("mail.example.com");
    rig.panel.step("Reading the page");
    rig.pass(ms(1));
    let words = rig.ui.drawn_bar.as_ref().expect("a bar").0.main.clone();
    assert!(words.contains("mail.example.com"), "{words}");
    rig.button(Button::Stop);
    let guard = rig.guard.clone();
    let asking = thread::spawn(move || guard.ask(ticket, "Click \"Send\" on mail.example.com"));
    while rig.panel.lock().question.is_none() {
        thread::sleep(ms(1));
    }
    // Hands at work elsewhere do not cancel it, also after 12 seconds.
    for _ in 0..25 {
        rig.desk.now_happens(user(Hand::Key));
        rig.pass(ms(1_000));
        assert_eq!(rig.guard.state(), State::Asking);
    }
    let confirm = rig.button(Button::Confirm);
    rig.click_at(confirm, Whose::User);
    assert_eq!(asking.join().unwrap(), Ok(()));
}

/// Ask about a place on the screen, and wait until it is shown.
fn ask_here(rig: &mut Rig, tab: bool) -> thread::JoinHandle<Result<(), Trouble>> {
    let ticket = rig.work();
    let target = Rect {
        x: 300,
        y: 300,
        width: 80,
        height: 30,
    };
    rig.panel.lock().aim = Some((rig.desk.now(), vec![(340, 315)], Some(target)));
    let guard = rig.guard.clone();
    let asking = thread::spawn(move || guard.ask_here(ticket, "Click \"Send\"", tab));
    while rig.panel.lock().question.is_none() {
        thread::sleep(ms(1));
    }
    rig.pass(ms(1));
    asking
}

#[test]
fn a_question_about_a_place_shows_beside_it_and_a_click_there_says_yes() {
    let mut rig = rig();
    let asking = ask_here(&mut rig, false);
    let pill = rig.ui.drawn_pill.clone().expect("a box");
    assert_eq!(pill.words, "Click here to send");
    assert!(!pill.area.contains(340, 315), "never over its target");
    // It takes clicks; the bar only says that it asks, and has Stop.
    assert!(!rig.record.lock().unwrap().through.contains(&Piece::Pill));
    let (words, bar) = rig.ui.drawn_bar.clone().expect("a bar");
    assert_eq!(words.kind, Kind::Busy);
    assert_eq!(bar.buttons.len(), 1);

    let on_it = pill.area.middle();
    rig.click_at(on_it, Whose::User);
    assert_eq!(rig.guard.state(), State::Asking, "too soon to have read it");
    rig.pass(READ_FIRST);
    rig.click_at(on_it, Whose::Program);
    assert_eq!(
        rig.guard.state(),
        State::Asking,
        "a program is not the user"
    );
    assert_eq!(rig.desk.world().tab, None, "only a click will do");
    rig.click_at(on_it, Whose::User);
    assert_eq!(asking.join().unwrap(), Ok(()));
    rig.click_at(on_it, Whose::User);
    assert_eq!(rig.guard.state(), State::Running, "a double click");
    rig.pass(DOUBLE_CLICK);
    assert!(rig.ui.drawn_pill.is_none());
    assert!(!rig.record.lock().unwrap().visible.contains(&Piece::Pill));
}

#[test]
fn tab_counts_from_when_the_box_was_really_shown() {
    let mut rig = rig();
    let asking = ask_here(&mut rig, true);
    assert_eq!(rig.ui.drawn_pill.as_ref().unwrap().words, "Tab to send");
    let shown = rig.desk.now();
    let (from, _) = rig.desk.world().tab.expect("Tab is watched");
    assert_eq!(from, shown + READ_FIRST);
    rig.pass(READ_FIRST);
    rig.desk.now_happens(user(Hand::Tab));
    rig.pass(ms(1));
    assert_eq!(asking.join().unwrap(), Ok(()));
    assert_eq!(rig.desk.world().tab, None, "Tab is the user's again");
}

#[test]
fn a_box_that_cannot_be_shown_puts_the_question_on_the_bar_without_tab() {
    let mut rig = rig();
    rig.record.lock().unwrap().no_pill = true;
    let asking = ask_here(&mut rig, true);
    rig.pass(ms(1));
    assert!(rig.ui.drawn_pill.is_none());
    assert_eq!(rig.desk.world().tab, None);
    let words = rig.ui.drawn_bar.as_ref().unwrap().0.main.clone();
    assert_eq!(words, "Click \"Send\"?");
    rig.pass(READ_FIRST);
    let confirm = rig.button(Button::Confirm);
    rig.click_at(confirm, Whose::User);
    assert_eq!(asking.join().unwrap(), Ok(()));
}

#[test]
fn a_question_without_a_place_never_points_at_the_last_one() {
    let mut rig = rig();
    rig.panel.lock().aim = Some((rig.desk.now(), vec![(340, 315)], None));
    let asking = rig.ask();
    assert!(rig.ui.drawn_pill.is_none());
    assert!(rig.ui.drawn_cursor.is_none());
    rig.button(Button::Confirm);
    rig.guard.stop();
    assert_eq!(asking.join().unwrap(), Err(Trouble::Ended));
}

#[test]
fn a_question_to_the_user_is_beside_our_cursor_and_the_bar_keeps_the_title() {
    use crate::guard::Display;
    let mut rig = rig();
    let ticket = rig.work();
    rig.panel
        .title("open excalidraw and draft the excalidraw sketch");
    rig.guard
        .send(ticket, crate::input::Input::MoveTo(300, 300))
        .unwrap();
    rig.panel.step("1/2 Clicking \"Text\"…");
    rig.pass(ms(1));
    let bar = |rig: &Rig| rig.ui.drawn_bar.as_ref().unwrap().0.main.clone();
    assert_eq!(bar(&rig), "Drafting the excalidraw sketch");
    assert!(rig.ui.drawn_pill.is_none());

    rig.panel.say("What comes after Design?");
    rig.guard.finish(ticket);
    rig.pass(DONE + ms(1));
    let pill = rig.ui.drawn_pill.clone().expect("a box");
    assert_eq!(pill.words, "What comes after Design?");
    assert_eq!(bar(&rig), "Drafting the excalidraw sketch");
    let record = rig.record.lock().unwrap();
    assert!(
        record.through.contains(&Piece::Pill),
        "it never takes a click"
    );
    assert!(record.visible.contains(&Piece::Cursor));
    drop(record);
    rig.pass(time_to_read("What comes after Design?"));
    assert!(rig.ui.drawn_pill.is_none());
    assert!(rig.ui.drawn_bar.is_none());
}

#[test]
fn a_plain_answer_and_background_stay_on_the_bar() {
    use crate::guard::Display;
    let mut rig = rig();
    let ticket = rig.guard.begin_words().unwrap();
    rig.panel.say("Shall I go on?");
    rig.guard.finish(ticket);
    rig.pass(ms(1));
    assert!(rig.ui.drawn_pill.is_none(), "there is no cursor of ours");
    assert_eq!(rig.ui.drawn_bar.as_ref().unwrap().0.main, "Shall I go on?");
}

#[test]
fn stop_does_not_slip_away_while_the_mouse_is_over_the_bar() {
    use crate::guard::Display;
    let mut rig = rig();
    rig.work();
    let stop = rig.button(Button::Stop);
    rig.panel.step("Clicking a button with a rather long name");
    rig.pass(ms(1));
    assert_ne!(rig.button(Button::Stop), stop, "nobody is there");

    let stop = rig.button(Button::Stop);
    rig.desk.world().pointer = stop;
    rig.pass(ms(1));
    for words in ["Looked", "Clicking something else that is long", "Ok"] {
        rig.panel.step(words);
        rig.pass(ms(1));
        assert_eq!(rig.button(Button::Stop), stop, "{words}");
    }
    rig.click_at(stop, Whose::User);
    assert_eq!(rig.guard.state(), State::Stopped);
}

#[test]
fn the_notch_stays_at_the_top_and_its_stop_and_face_work() {
    let mut rig = rig();
    let dir = tempfile::tempdir().unwrap();
    rig.desk.world().folder = Some(dir.path().to_owned());
    settings::set(&*rig.desk, &[("style", Some("notch".into()))]).unwrap();
    rig.ui.looked = None;
    rig.pass(ms(1));
    assert!(rig.ui.notch);
    {
        let record = rig.record.lock().unwrap();
        assert!(!record.visible.contains(&Piece::Character));
        assert!(record.visible.contains(&Piece::Bar), "the idle notch shows");
    }
    let free = rig.ui.free;
    let idle = rig.ui.home();
    assert_eq!(idle.y, free.y);
    assert!((idle.x + idle.width / 2 - (free.x + free.width / 2)).abs() <= 1);
    // With nothing to say it is only a thin line, with no face.
    assert!(rig.ui.notch_drawn.as_ref().unwrap().0.face.is_none());
    assert!(idle.height <= 16);

    // The mouse opens it, softly.
    rig.desk.world().pointer = idle.middle();
    rig.pass(ms(1));
    rig.pass(ms(16));
    let line = idle;
    let idle = rig.ui.home();
    assert!(rig.ui.notch_drawn.as_ref().unwrap().0.face.is_some());
    let ([_, _, _, now], _) = rig.ui.shell.unwrap();
    assert!(
        now > line.height as f32 && now < idle.height as f32,
        "{now}"
    );
    for _ in 0..60 {
        rig.pass(ms(16));
    }
    assert_eq!(rig.ui.shell.unwrap().0[3], idle.height as f32);
    // Away from it, it is a line again, but not at once.
    rig.desk.world().pointer = (5, 600);
    rig.pass(ms(100));
    assert_eq!(rig.ui.home(), idle);
    rig.pass(ms(100));
    rig.pass(Duration::from_secs(1));
    assert_eq!(rig.ui.home(), line);
    rig.desk.world().pointer = line.middle();
    rig.pass(ms(1));
    rig.pass(ms(1));

    // Dragging the face moves nothing.
    let face = rig
        .ui
        .notch_drawn
        .as_ref()
        .unwrap()
        .0
        .face
        .unwrap()
        .middle();
    rig.touch(true, face, Whose::User);
    rig.pass(ms(1));
    rig.desk.world().pointer = (face.0 - 200, face.1 + 100);
    rig.pass(ms(1));
    rig.touch(false, (face.0 - 200, face.1 + 100), Whose::User);
    rig.pass(ms(1));
    assert_eq!(rig.ui.home(), idle);
    assert_eq!(rig.guard.state(), State::Ready);

    // Clicking the face starts typing, in the notch.
    rig.desk.world().pointer = face;
    rig.pass(ms(1));
    rig.pass(ms(1));
    rig.click_at(face, Whose::User);
    assert_eq!(rig.guard.state(), State::Typing);
    assert_eq!(rig.ui.home().y, free.y);
    // It does not jump to something big.
    assert!(rig.ui.home().width < (330.0 * rig.ui.scale) as i32);
    rig.send(Typed::Escape);

    // Work shows Stop in the notch, and it stops.
    let _ticket = rig.work();
    let stop = rig.button(Button::Stop);
    assert!(rig.ui.home().contains(stop.0, stop.1));
    rig.click_at(stop, Whose::User);
    assert_eq!(rig.guard.state(), State::Stopped);

    // Back to floating: the cloud is there again.
    settings::set(&*rig.desk, &[("style", Some("floating".into()))]).unwrap();
    rig.ui.looked = None;
    rig.pass(ms(1));
    assert!(!rig.ui.notch);
    assert!(
        rig.record
            .lock()
            .unwrap()
            .visible
            .contains(&Piece::Character)
    );
}

#[test]
fn a_song_shows_on_the_bar_while_mikuda_dances_and_work_comes_first() {
    let mut rig = rig();
    {
        let mut world = rig.desk.world();
        world.others_playing = true;
        world.now_playing = Some(crate::system::Playing {
            only_name: false,
            title: "Paper Lanterns".into(),
            artist: "Band".into(),
            cover: None,
            paused: false,
            at: None,
        });
    }
    // The sound is looked at beside the window thread, every 2 s.
    let mut shown = None;
    for _ in 0..200 {
        rig.pass(Duration::from_secs(2));
        thread::sleep(ms(5));
        shown = rig.ui.drawn_bar.as_ref().map(|(words, _)| words.clone());
        if shown
            .as_ref()
            .is_some_and(|words| words.kind == Kind::Music)
        {
            break;
        }
    }
    let words = shown.expect("the song is on the bar");
    assert_eq!(words.kind, Kind::Music);
    assert_eq!(words.main, "Paper Lanterns");
    assert!(matches!(rig.ui.fun, Some(Fun::Music | Fun::Dance)));
    let (_, bar) = rig.ui.drawn_bar.as_ref().unwrap();
    assert!(bar.buttons.is_empty(), "a song has nothing to stop");

    // With the mouse on it, it opens into a player; pause goes to the app.
    let middle = bar.area.middle();
    rig.desk.world().pointer = middle;
    rig.pass(ms(1));
    rig.pass(ms(1));
    let (words, player) = rig.ui.drawn_bar.clone().unwrap();
    assert_eq!(words.kind, Kind::Player);
    let pause = player
        .buttons
        .iter()
        .find(|(button, _)| *button == Button::PlayPause)
        .unwrap()
        .1
        .middle();
    rig.click_at(pause, Whose::User);
    for _ in 0..200 {
        if !rig.desk.world().media_pressed.is_empty() {
            break;
        }
        thread::sleep(ms(5));
    }
    assert_eq!(
        rig.desk.world().media_pressed,
        [crate::system::Media::PlayPause]
    );
    // A click Mikuda sent does nothing.
    rig.click_at(pause, Whose::Mikuda);
    thread::sleep(ms(50));
    assert_eq!(rig.desk.world().media_pressed.len(), 1);

    // Work hides the song and the dance at once.
    let _ticket = rig.work();
    let (words, _) = rig.ui.drawn_bar.as_ref().unwrap();
    assert_ne!(words.kind, Kind::Music);
    assert_eq!(rig.ui.fun, None);
}

#[test]
fn timers_count_down_under_the_notch_and_x_cancels_one() {
    use crate::instant::timers::{Ask, Timers};
    let mut rig = rig();
    let dir = tempfile::tempdir().unwrap();
    rig.desk.world().folder = Some(dir.path().to_owned());
    let timers = Arc::new(Timers::new(rig.desk.clone()));
    rig.panel.timers_with(timers.clone());
    timers.handle(Ask::Set {
        after: Duration::from_secs(25 * 60),
        about: "call mom".into(),
    });
    timers.handle(Ask::Set {
        after: Duration::from_secs(90),
        about: String::new(),
    });
    // Floating: no lines.
    rig.pass(ms(1));
    assert!(rig.ui.lines_drawn.is_empty());

    settings::set(&*rig.desk, &[("style", Some("notch".into()))]).unwrap();
    rig.ui.looked = None;
    rig.pass(ms(1));
    let lines = rig.ui.lines_drawn.clone();
    assert_eq!(lines.len(), 2);
    assert_eq!(
        (lines[0].label.as_str(), lines[0].left.as_str()),
        ("Timer", "1:30")
    );
    assert_eq!(
        (lines[1].label.as_str(), lines[1].left.as_str()),
        ("call mom", "25:00")
    );
    assert!(
        rig.record
            .lock()
            .unwrap()
            .visible
            .contains(&Piece::Character)
    );
    let notch = rig.ui.home();
    assert!(lines.iter().all(|l| l.area.y > notch.y + notch.height));

    // A second later it says so.
    rig.desk.world().calendar += 1;
    rig.pass(ms(1));
    assert_eq!(rig.ui.lines_drawn[0].left, "1:29");

    // ✕ cancels that one only, and a program's click does nothing.
    let close = rig.ui.lines_drawn[0].close.middle();
    rig.click_at(close, Whose::Program);
    assert_eq!(timers.waiting().len(), 2);
    rig.click_at(close, Whose::User);
    rig.pass(ms(1));
    assert_eq!(timers.waiting().len(), 1);
    assert_eq!(rig.ui.lines_drawn.len(), 1);
    assert_eq!(rig.ui.lines_drawn[0].label, "call mom");
    rig.click_at(rig.ui.lines_drawn[0].close.middle(), Whose::User);
    rig.pass(ms(1));
    assert!(rig.ui.lines_drawn.is_empty());
    assert!(
        !rig.record
            .lock()
            .unwrap()
            .visible
            .contains(&Piece::Character)
    );
}

#[test]
fn in_the_notch_a_long_answer_opens_in_full_and_a_full_screen_app_hides_it_only_when_asked() {
    let mut rig = rig();
    let dir = tempfile::tempdir().unwrap();
    rig.desk.world().folder = Some(dir.path().to_owned());
    settings::set(&*rig.desk, &[("style", Some("notch".into()))]).unwrap();
    rig.ui.looked = None;
    rig.pass(ms(1));
    let kind = |rig: &Rig| rig.ui.drawn_bar.as_ref().map(|(words, _)| words.kind);

    let ticket = rig.guard.begin_talking().unwrap();
    rig.panel
        .say(&"The shop opens at nine and closes at six. ".repeat(6));
    rig.guard.finish(ticket);
    rig.pass(ms(1));
    assert_eq!(kind(&rig), Some(Kind::Reply));
    let one = rig.ui.home();

    // The mouse on it opens it in full, and keeps it there.
    rig.desk.world().pointer = one.middle();
    rig.pass(ms(1));
    rig.pass(ms(1));
    assert!(matches!(kind(&rig), Some(Kind::Full(lines)) if lines >= 2));
    let full = rig.ui.home();
    assert_eq!(full.y, one.y);
    assert!(full.height > one.height);
    rig.pass(Duration::from_secs(60));
    assert!(
        matches!(kind(&rig), Some(Kind::Full(_))),
        "kept while hovered"
    );

    // Two clicks open the quick panel; one only writes.
    let on = (full.x + full.width / 2, full.y + 10);
    rig.click_at(on, Whose::User);
    assert!(!rig.ui.take_quick());
    rig.click_at(on, Whose::User);
    assert!(rig.ui.take_quick());
    assert_ne!(rig.guard.state(), State::Typing);

    // Away from it, it goes.
    rig.desk.world().pointer = (5, 600);
    rig.pass(Duration::from_secs(60));
    rig.pass(ms(1));
    assert_eq!(kind(&rig), None);

    // A film fills the screen: the quiet notch keeps out of its way.
    let screen = rig.desk.world().monitors[0].area;
    rig.desk.world().front = Some(crate::system::Front {
        area: screen,
        ..crate::pretend::front("2", "player")
    });
    rig.ui.looked = None;
    rig.pass(ms(1));
    // It stays: work in full screen is work too.
    assert!(rig.ui.notch_drawn.is_some() && !rig.ui.side.hidden);
    // With the switch, it keeps out of the film's way.
    settings::set(&*rig.desk, &[(HIDE_FULL, Some("true".into()))]).unwrap();
    rig.ui.looked = None;
    rig.pass(ms(1));
    assert!(rig.ui.notch_drawn.is_none() && rig.ui.side.hidden);
    assert!(!rig.record.lock().unwrap().visible.contains(&Piece::Bar));

    // Something to say brings it back.
    let ticket = rig.guard.begin_talking().unwrap();
    rig.panel.say("Done.");
    rig.guard.finish(ticket);
    rig.pass(ms(1));
    assert!(rig.record.lock().unwrap().visible.contains(&Piece::Bar));
}

#[test]
fn the_notch_can_follow_the_mouse_to_another_screen() {
    let mut rig = rig();
    let dir = tempfile::tempdir().unwrap();
    {
        let mut world = rig.desk.world();
        world.folder = Some(dir.path().to_owned());
        world
            .monitors
            .push(crate::pretend::monitor("two", 1280, 0, 1920, 1080, 96));
        world.pointer = (2000, 500);
    }
    settings::set(&*rig.desk, &[("style", Some("notch".into()))]).unwrap();
    rig.ui.looked = None;
    rig.pass(ms(1));
    assert!(rig.ui.home().x < 1280, "the main screen first");

    settings::set(&*rig.desk, &[("notch_screen", Some("mouse".into()))]).unwrap();
    rig.ui.looked = None;
    rig.pass(ms(1));
    let home = rig.ui.home();
    assert!(home.x > 1280 && home.x + home.width < 1280 + 1920);
}

#[test]
fn sound_with_no_song_or_video_never_brings_the_music_face() {
    let mut rig = rig();
    rig.desk.world().others_playing = true;
    for _ in 0..30 {
        rig.pass(Duration::from_secs(2));
        thread::sleep(ms(5));
        assert!(
            !matches!(rig.ui.fun, Some(Fun::Music | Fun::Dance)),
            "a call or a game is not music"
        );
    }
}

#[test]
fn now_do_it_is_offered_beside_the_answer_and_only_a_real_hand_takes_it() {
    let mut rig = rig();
    rig.ui.answers = true;
    let ticket = rig.guard.begin_talking().unwrap();
    rig.panel.say("Now you know blur.");
    rig.guard.finish(ticket);
    rig.panel.offer(true);
    rig.pass(ms(1));
    let go = rig.button(Button::DoIt);
    rig.click_at(go, Whose::Program);
    assert_eq!(rig.ui.take_request(), None);
    rig.click_at(go, Whose::User);
    let asked = rig.ui.take_request();
    assert_eq!(asked.as_deref(), Some(crate::brain::teach::DO_MARK));
    // Once, and never by typing it.
    rig.pass(ms(1));
    let (_, bar) = rig.ui.drawn_bar.as_ref().unwrap();
    assert!(!bar.buttons.iter().any(|(b, _)| *b == Button::DoIt));
}

/// The bar at the right edge, with two helpers.
fn with_helpers() -> (Rig, Arc<crate::life::Life>, tempfile::TempDir) {
    let mut rig = rig();
    let dir = tempfile::tempdir().unwrap();
    rig.desk.world().folder = Some(dir.path().to_owned());
    let timers = Arc::new(crate::instant::timers::Timers::new(rig.desk.clone()));
    let life = Arc::new(crate::life::Life::new(rig.desk.clone(), timers));
    for name in ["Orla", "Finn"] {
        let helper = crate::life::team::Helper {
            name: name.into(),
            job: "Look at orders.".into(),
            ..Default::default()
        };
        life.team.add_helper(helper).unwrap();
    }
    rig.panel.side_with(life.clone());
    rig.pass(Duration::from_secs(2));
    (rig, life, dir)
}

/// Some time goes by, in small pieces.
fn passes(rig: &mut Rig, time: u64) {
    for _ in 0..time / 40 {
        rig.pass(ms(40));
    }
}

/// The middle of what does this at the right edge.
fn on_side(rig: &Rig, act: &side::Act) -> (i32, i32) {
    let side = &rig.ui.side;
    let areas: Vec<Rect> = side.areas().collect();
    let mut places = areas.iter().flat_map(|area| {
        (area.y..area.y + area.height)
            .step_by(4)
            .flat_map(move |y| {
                (area.x..area.x + area.width)
                    .step_by(4)
                    .map(move |x| (x, y))
            })
    });
    places
        .find(|(x, y)| side.spot(*x, *y).and_then(|at| side.act(at)) == Some(act))
        .unwrap_or_else(|| panic!("no place for {act:?}"))
}

fn press_on(rig: &mut Rig, act: &side::Act, from: Whose) {
    let at = on_side(rig, act);
    rig.click_at(at, from);
    passes(rig, 600);
}

#[test]
fn the_notch_at_the_edge_takes_clicks_only_where_it_is() {
    let (mut rig, _life, _dir) = with_helpers();
    let shown = |rig: &Rig| rig.record.lock().unwrap().visible.contains(&Piece::Side);
    let through = |rig: &Rig| rig.record.lock().unwrap().through.contains(&Piece::Side);
    rig.desk.world().pointer = (600, 360);
    passes(&mut rig, 200);
    assert!(shown(&rig) && through(&rig));
    let notch = rig.ui.side.areas().next().unwrap();
    assert_eq!(notch.x + notch.width, 1280);
    assert_eq!(notch.width, side::WIDTH as i32);
    // The mouse on it: a name comes, and beside the notch clicks go on.
    rig.desk.world().pointer = (1260, notch.y + 20);
    passes(&mut rig, 200);
    assert!(!through(&rig));
    rig.desk.world().pointer = (notch.x - 60, notch.y + 20);
    passes(&mut rig, 80);
    assert!(through(&rig));
    // Switched off, it is gone.
    settings::set(&*rig.desk, &[(side::SETTING, Some("off".into()))]).unwrap();
    passes(&mut rig, 2000);
    assert!(!shown(&rig) && rig.ui.side.areas().next().is_none());
}

#[test]
fn a_face_opens_its_own_chat_and_what_is_written_there_goes_to_it() {
    use side::Act;
    let (mut rig, life, _dir) = with_helpers();
    rig.ui.answers = true;
    let orla = life.team.helpers()[0].chat();
    let chat = Act::Chat(orla.clone());
    press_on(&mut rig, &chat, Whose::Program);
    assert_eq!(rig.ui.side.areas().count(), 1, "only a real hand");
    press_on(&mut rig, &chat, Whose::User);
    assert_eq!(rig.ui.side.areas().count(), 2);
    // To open it takes no keyboard, and pauses nothing.
    assert!(!rig.record.lock().unwrap().has_keyboard);
    press_on(&mut rig, &Act::Write, Whose::User);
    assert!(rig.record.lock().unwrap().has_keyboard);
    let types = |rig: &Rig, typed: Typed| rig.record.lock().unwrap().typed.push(typed);
    types(&rig, Typed::Text("look again at five".into()));
    passes(&mut rig, 80);
    // The words are in the bubble, and not also on the bar.
    assert!(rig.ui.drawn_bar.is_none());
    types(&rig, Typed::Enter { real: false });
    passes(&mut rig, 80);
    assert_eq!(rig.ui.take_request(), None);
    types(&rig, Typed::Enter { real: true });
    passes(&mut rig, 80);
    assert_eq!(
        rig.ui.take_request().as_deref(),
        Some("@Orla look again at five")
    );
    assert_eq!(rig.ui.side.areas().count(), 2, "the chat stays open");
    // With the button, and to Mikuda itself.
    press_on(&mut rig, &Act::Chat("mikuda".into()), Whose::User);
    press_on(&mut rig, &Act::Write, Whose::User);
    types(&rig, Typed::Text("what time is it".into()));
    passes(&mut rig, 80);
    press_on(&mut rig, &Act::Send, Whose::User);
    assert_eq!(rig.ui.take_request().as_deref(), Some("what time is it"));
    // The arrow leads to the same chat in the window, and closes this one.
    press_on(&mut rig, &chat, Whose::User);
    let place = format!("chat {orla}");
    press_on(&mut rig, &Act::Open(place.clone()), Whose::User);
    assert_eq!(rig.panel.story().opened().1, place);
    assert_eq!(rig.ui.side.areas().count(), 1);
    // Left alone, an open chat goes away.
    press_on(&mut rig, &chat, Whose::User);
    rig.desk.world().pointer = (300, 360);
    passes(&mut rig, 9000);
    assert_eq!(rig.ui.side.areas().count(), 2);
    passes(&mut rig, 2000);
    assert_eq!(rig.ui.side.areas().count(), 1);
}

#[test]
fn a_real_hand_stops_one_helper_at_the_edge_and_the_other_goes_on() {
    use side::Act;
    use std::sync::atomic::{AtomicU32, Ordering};
    let (mut rig, life, _dir) = with_helpers();
    let all = life.team.helpers();
    let stopped = [Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0))];
    let count = |at: usize| {
        let one = stopped[at].clone();
        move || {
            one.fetch_add(1, Ordering::Relaxed);
        }
    };
    let _orla = life.crew.begins(&all[0].id, "Orla", count(0));
    let finn = life.crew.begins(&all[1].id, "Finn", count(1));
    passes(&mut rig, 500);
    press_on(&mut rig, &Act::Chat(all[1].chat()), Whose::User);
    let stop = Act::Stop(finn.number());
    press_on(&mut rig, &stop, Whose::Program);
    assert_eq!(stopped[1].load(Ordering::Relaxed), 0, "only a real hand");
    press_on(&mut rig, &stop, Whose::User);
    assert_eq!(stopped[1].load(Ordering::Relaxed), 1);
    assert_eq!(stopped[0].load(Ordering::Relaxed), 0);
}

#[test]
fn the_notch_asks_too_and_a_real_click_there_says_yes() {
    let mut rig = rig();
    let dir = tempfile::tempdir().unwrap();
    rig.desk.world().folder = Some(dir.path().to_owned());
    settings::set(&*rig.desk, &[("style", Some("notch".into()))]).unwrap();
    rig.pass(Duration::from_secs(2));
    let asking = ask_here(&mut rig, false);
    let pill = rig.ui.drawn_pill.clone().expect("still a box beside it");
    let (words, bar) = rig.ui.drawn_bar.clone().unwrap();
    assert_eq!(words.kind, Kind::Asking);
    assert_eq!(words.main, "Click \"Send\"?");
    let apart = pill.area.y >= bar.area.y + bar.area.height
        || pill.area.x >= bar.area.x + bar.area.width
        || pill.area.x + pill.area.width <= bar.area.x;
    assert!(apart, "the two never lie on each other");
    let yes = rig.button(Button::Confirm);
    rig.click_at(yes, Whose::User);
    assert_eq!(rig.guard.state(), State::Asking, "too soon to have read it");
    rig.pass(READ_FIRST);
    rig.click_at(yes, Whose::Program);
    assert_eq!(
        rig.guard.state(),
        State::Asking,
        "a program is not the user"
    );
    rig.click_at(yes, Whose::User);
    assert_eq!(asking.join().unwrap(), Ok(()));
}

#[test]
fn the_notch_shows_the_faces_of_who_works() {
    let (mut rig, life, _dir) = with_helpers();
    settings::set(
        &*rig.desk,
        &[
            ("style", Some("notch".into())),
            // Also with the notch at the edge switched off.
            (side::SETTING, Some("off".into())),
        ],
    )
    .unwrap();
    passes(&mut rig, 2000);
    let _ticket = rig.work();
    passes(&mut rig, 500);
    let crew = |rig: &Rig| rig.ui.drawn_bar.clone().unwrap().0.crew;
    assert!(crew(&rig).is_empty());
    let all = life.team.helpers();
    let orla = life.crew.begins(&all[0].id, "Orla", || ());
    let finn = life.crew.begins(&all[1].id, "Finn", || ());
    passes(&mut rig, 500);
    assert_eq!(crew(&rig), [all[0].face, all[1].face]);
    drop(orla);
    passes(&mut rig, 500);
    assert_eq!(crew(&rig), [all[1].face]);
    drop(finn);
}

/// A rig where requests are answered and the pointing key works.
fn pointing() -> Rig {
    let mut rig = rig();
    rig.ui.answers = true;
    rig.panel.side_with(Life::for_test());
    rig.pass(ms(1));
    rig
}

fn hold(rig: &Rig) {
    let mut world = rig.desk.world();
    let since = world.clock;
    world.point_key.0 = Pointing::Held(PointKey::Option, since);
}

fn round(rig: &mut Rig) {
    for i in 0..=40 {
        let turn = i as f32 / 40.0 * std::f32::consts::TAU;
        let at = (400.0 + 120.0 * turn.cos(), 300.0 + 60.0 * turn.sin());
        rig.desk.world().pointer = (at.0 as i32, at.1 as i32);
        rig.pass(ms(40));
    }
}

fn shows(rig: &Rig, piece: Piece) -> bool {
    rig.record.lock().unwrap().visible.contains(&piece)
}

fn stage_now(rig: &Rig) -> Option<At> {
    rig.panel.marks().unwrap().now().map(|mark| mark.stage)
}

#[test]
fn a_circle_with_the_key_held_is_a_mark_with_buttons() {
    let mut rig = pointing();
    rig.desk.world().pointer = (520, 300);
    // A short press is nothing.
    hold(&rig);
    rig.pass(ms(200));
    rig.desk.world().point_key.0 = Pointing::Up;
    rig.pass(ms(200));
    assert_eq!(stage_now(&rig), None);
    assert!(!shows(&rig, Piece::Cursor));
    hold(&rig);
    rig.pass(ms(400));
    assert!(shows(&rig, Piece::Cursor), "our cursor is there");
    round(&mut rig);
    assert!(shows(&rig, Piece::Drawing) && !shows(&rig, Piece::Mark));
    assert_eq!(rig.ui.take_request().as_deref(), Some(marks::SOON));
    rig.desk.world().point_key.0 = Pointing::Up;
    rig.pass(ms(20));
    assert_eq!(stage_now(&rig), Some(At::Choosing));
    assert!(shows(&rig, Piece::Mark) && !shows(&rig, Piece::Cursor));
    let mark = rig.panel.marks().unwrap().now().unwrap();
    assert!((mark.areas[0].width - 240).abs() < 6, "{:?}", mark.areas);
    // The user's own mouse was never moved and nothing was clicked.
    assert!(rig.desk.world().sent.is_empty());
    // A program cannot press the buttons; a hand can.
    let explain = rig.ui.marking.button(0);
    rig.click_at(explain, Whose::Program);
    assert_eq!(rig.ui.take_request(), None);
    rig.click_at(explain, Whose::User);
    let asked = rig.ui.take_request().unwrap();
    assert_eq!(asked, format!("{}Explain this", marks::MARK));
    // Esc takes it all away.
    rig.desk.world().point_key.1 = true;
    rig.pass(ms(20));
    rig.pass(ms(20));
    assert_eq!(stage_now(&rig), None);
    assert!(!shows(&rig, Piece::Mark) && !shows(&rig, Piece::Drawing));
}

#[test]
fn a_shortcut_or_the_switch_marks_nothing() {
    let mut rig = pointing();
    let folder = tempfile::tempdir().unwrap();
    rig.desk.world().folder = Some(folder.path().to_owned());
    rig.desk.world().pointer = (520, 300);
    hold(&rig);
    rig.pass(ms(400));
    round(&mut rig);
    rig.desk.world().point_key.0 = Pointing::Spoiled;
    rig.pass(ms(20));
    rig.pass(ms(20));
    assert_eq!(stage_now(&rig), None);
    assert!(!shows(&rig, Piece::Drawing) && !shows(&rig, Piece::Cursor));
    // Another key, or none.
    for (setting, points) in [("control", false), ("off", false), ("", true)] {
        let value = Some(setting.to_string()).filter(|set| !set.is_empty());
        settings::set(&*rig.desk, &[(marks::SETTING, value)]).unwrap();
        rig.desk.world().point_key.0 = Pointing::Up;
        rig.pass(ms(20));
        hold(&rig);
        rig.pass(ms(400));
        assert_eq!(stage_now(&rig).is_some(), points, "{setting}");
    }
}

#[test]
fn an_answer_stays_beside_the_mark_and_then_goes() {
    let mut rig = pointing();
    rig.desk.world().pointer = (520, 300);
    hold(&rig);
    rig.pass(ms(400));
    round(&mut rig);
    rig.desk.world().point_key.0 = Pointing::Up;
    rig.pass(ms(20));
    let marks = rig.panel.marks().unwrap().now().unwrap().number;
    let now = rig.desk.world().clock;
    let life = rig.panel.life.get().unwrap().clone();
    life.marks
        .answered(marks, "what", &Ok("A price list.".into()), now);
    // The mouse on it keeps it.
    rig.pass(ms(20));
    let first = rig.ui.marking.button(0);
    rig.desk.world().pointer = first;
    rig.pass(Duration::from_secs(300));
    assert!(shows(&rig, Piece::Mark));
    rig.desk.world().pointer = (5, 5);
    rig.pass(ms(20));
    rig.pass(ms(20));
    assert!(!shows(&rig, Piece::Mark) && !shows(&rig, Piece::Drawing));
}

/// `cargo test pictures_of_a_mark -- --ignored` writes them to look at.
#[test]
#[ignore = "only to look at"]
fn pictures_of_a_mark() {
    let mut writer = Writer::new(crate::system::shared().font());
    let folder = std::env::temp_dir().join("mikuda-mark");
    std::fs::create_dir_all(&folder).unwrap();
    let s = 2.0;
    let save = |name: &str, pixels: tiny_skia::Pixmap| {
        pixels.save_png(folder.join(name)).unwrap();
    };
    for (name, mood) in [
        ("cursor", Mood::Working),
        ("paused", Mood::Paused),
        ("done", Mood::Done),
    ] {
        let arrow = Arrow {
            mood,
            trail: Vec::new(),
            ring: None,
            glow: 0.0,
            solid: 1.0,
        };
        save(&format!("{name}.png"), draw::cursor(&arrow, s).unwrap());
    }
    let line: Vec<(i32, i32)> = (0..=70)
        .map(|i| {
            let turn = i as f32 / 66.0 * std::f32::consts::TAU;
            let far = 1.0 + 0.04 * (turn * 3.0).sin();
            (
                (500.0 + 330.0 * far * turn.cos()) as i32,
                (300.0 + 130.0 * far * turn.sin()) as i32,
            )
        })
        .collect();
    save("line.png", draw::hand_line(&[line], true, s).unwrap().0);
    let buttons = |all: &[&str]| all.iter().map(|one| (*one).to_string()).collect();
    let choose = draw::Note {
        buttons: buttons(&["Explain", "Translate", "Copy text", "Ask…"]),
        lit: Some(0),
        ..Default::default()
    };
    save(
        "choose.png",
        draw::note(Some(&mut writer), &choose, s).unwrap().0,
    );
    let answer = draw::Note {
        words: "This is the price list of a feed shop. A 50 kg bag costs 2,450 taka, which is \
                150 more than last month.\nThe red line says the offer ends on Friday."
            .into(),
        buttons: buttons(&["Ask…", "Copy"]),
        ..Default::default()
    };
    save(
        "answer.png",
        draw::note(Some(&mut writer), &answer, s).unwrap().0,
    );
    let bangla = draw::Note {
        words: "এটা একটা খাবারের দোকানের দামের তালিকা। ৫০ কেজির বস্তা ২,৪৫০ টাকা।".into(),
        buttons: buttons(&["জিজ্ঞেস করো…", "কপি"]),
        ..Default::default()
    };
    save(
        "bangla.png",
        draw::note(Some(&mut writer), &bangla, s).unwrap().0,
    );
    println!("{}", folder.display());
}

#[test]
fn the_bar_says_it_while_another_device_reads_files_here() {
    let mut rig = rig();
    let life = Life::for_test();
    rig.panel.side_with(life.clone());
    rig.pass(ms(10));
    assert!(rig.ui.drawn_bar.is_none());
    life.cloud.files.pretend_looks(rig.desk.now());
    rig.pass(ms(10));
    let said = |rig: &Rig| rig.ui.drawn_bar.as_ref().expect("a bar").0.main.clone();
    assert_eq!(
        said(&rig),
        format!("{}{}", wording::FILES, wording::FILES_SEEN)
    );
    let ticket = rig.guard.begin_talking().unwrap();
    rig.pass(ms(10));
    assert!(said(&rig).starts_with(wording::FILES), "{}", said(&rig));
    rig.guard.finish(ticket);
    rig.pass(Duration::from_secs(60));
    assert!(rig.ui.drawn_bar.is_none(), "nobody reads any more");
}

#[test]
fn the_bar_says_all_the_time_that_the_phone_sees_this_screen() {
    let mut rig = rig();
    let life = Life::for_test();
    rig.panel.side_with(life.clone());
    rig.pass(ms(10));
    assert!(rig.ui.drawn_bar.is_none());
    life.cloud.pretend_seen(true);
    rig.pass(ms(10));
    let said = |rig: &Rig| rig.ui.drawn_bar.as_ref().expect("a bar").0.main.clone();
    assert!(said(&rig).contains(wording::PHONE_SEES));
    // A sleepy word may come meanwhile. The sign stands before it too.
    rig.pass(Duration::from_secs(600));
    assert!(said(&rig).starts_with(wording::PHONE), "{}", said(&rig));
    rig.pass(Duration::from_secs(10));
    assert!(said(&rig).contains(wording::PHONE_SEES), "{}", said(&rig));
    // At work it stands before the other words.
    let ticket = rig.guard.begin_talking().unwrap();
    rig.pass(ms(10));
    assert!(said(&rig).starts_with(wording::PHONE), "{}", said(&rig));
    rig.guard.finish(ticket);
    rig.pass(Duration::from_secs(60));
    // Stop is beside it, and is heard.
    let stops = rig.guard.stops();
    let stop = rig.button(Button::Stop);
    rig.click_at(stop, Whose::User);
    assert_eq!(rig.guard.stops(), stops + 1);
}

#[test]
fn the_bar_says_all_the_time_that_the_phone_controls_this_computer() {
    let mut rig = rig();
    let life = Life::for_test();
    rig.panel.side_with(life.clone());
    life.cloud.pretend_seen(true);
    let grip = rig.guard.phone_takes().unwrap();
    rig.pass(ms(10));
    let said = |rig: &Rig| rig.ui.drawn_bar.as_ref().expect("a bar").0.main.clone();
    let sign = format!("{}{}", wording::PHONE, wording::PHONE_CONTROLS);
    assert_eq!(said(&rig), sign);
    // Whatever else it says, that comes first.
    let ticket = rig.guard.begin_talking().unwrap();
    rig.pass(ms(10));
    assert!(said(&rig).starts_with(&sign), "{}", said(&rig));
    rig.guard.finish(ticket);
    rig.pass(Duration::from_secs(60));
    assert!(rig.guard.phone_has(grip).is_ok());
    // Stop is beside it, and takes it away.
    let stop = rig.button(Button::Stop);
    rig.click_at(stop, Whose::User);
    assert!(rig.guard.phone_has(grip).is_err());
    rig.pass(ms(10));
    assert!(!said(&rig).contains(wording::PHONE_CONTROLS));
}
