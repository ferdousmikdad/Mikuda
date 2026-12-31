use super::*;
use crate::pretend::{Pretend, monitor};

const SIZE: (i32, i32) = (320, 180);

fn screen() -> Monitor {
    monitor("one", 0, 0, SIZE.0, SIZE.1, 96)
}

/// A plain screen with these flat areas on it.
fn view(shade: u8, areas: &[(Rect, u8)]) -> View {
    let desk = Pretend::new();
    {
        let mut world = desk.world();
        world.monitors = vec![screen()];
        world.shade = shade;
        world.paint = areas
            .iter()
            .map(|(area, shade)| (*area, [*shade; 3]))
            .collect();
    }
    sight::see_small(
        &desk,
        &Eyes::default(),
        &screen(),
        desk.front().as_ref(),
        1440,
    )
    .unwrap()
}

fn area(x: i32, y: i32, width: i32, height: i32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

/// Something like a word: bars with gaps.
fn word(x: i32, y: i32, ink: u8) -> Vec<(Rect, u8)> {
    (0..8).map(|i| (area(x + i * 5, y, 2, 10), ink)).collect()
}

fn sent(first: View) -> Frames {
    let mut frames = Frames::default();
    assert_eq!(frames.news(&first, &screen(), Duration::ZERO), News::Whole);
    frames.sent(1, first, &screen(), Some("1"), true);
    frames
}

fn same(frames: &Frames, now: &View, at: (i32, i32)) -> bool {
    let frame = frames.on(1).unwrap();
    frames.same_at(frame, now, at, Duration::ZERO).is_ok()
}

#[test]
fn changes_come_as_a_few_areas_or_as_all_of_it() {
    let mut frames = sent(view(100, &[]));
    let mut news =
        |areas: &[(Rect, u8)], shade| frames.news(&view(shade, areas), &screen(), Duration::ZERO);
    assert_eq!(news(&[], 100), News::Nothing);
    assert_eq!(news(&[], 105), News::Nothing, "too little to see");
    let two = [(area(5, 5, 4, 4), 200), (area(300, 170, 4, 4), 200)];
    assert_eq!(
        news(&two, 100),
        News::Parts(vec![area(0, 0, 32, 32), area(288, 160, 32, 20)])
    );
    // Near ones are one.
    let near = [(area(5, 5, 4, 4), 200), (area(40, 5, 4, 4), 200)];
    assert_eq!(news(&near, 100), News::Parts(vec![area(0, 0, 64, 32)]));
    assert_eq!(news(&[], 200), News::Whole);
    // Another screen, or another size.
    let other = monitor("two", 0, 0, SIZE.0, SIZE.1, 96);
    let now = frames.news(&view(100, &[]), &other, Duration::ZERO);
    assert_eq!(now, News::Whole);
}

#[test]
fn the_same_word_in_another_colour_is_the_same_and_another_word_is_not() {
    let at = (160, 90);
    let button = |back: u8, ink: u8, moved: i32| {
        let mut all = vec![(area(120, 74, 80, 32), back)];
        all.extend(word(140 + moved, 85, ink));
        view(100, &all)
    };
    let frames = sent(button(120, 240, 0));
    assert!(same(&frames, &button(120, 240, 0), at));
    // The pointer lights it up, or it is chosen.
    assert!(same(&frames, &button(150, 250, 0), at));
    assert!(same(&frames, &button(120, 10, 0), at));
    assert!(!same(&frames, &button(120, 240, 2), at), "other letters");
    assert!(!same(&frames, &view(100, &[]), at));
    // A cursor that blinks beside it.
    let mut cursor = vec![(area(120, 74, 80, 32), 120)];
    cursor.extend(word(140, 85, 240));
    cursor.push((area(186, 84, 1, 12), 0));
    assert!(same(&frames, &view(100, &cursor), at));
    // Flat colour says nothing about what it is.
    assert!(!same(&sent(view(100, &[])), &view(200, &[]), at));
    // At the very edge nothing breaks.
    for at in [(0, 0), (319, 179)] {
        assert!(same(&frames, &button(120, 240, 0), at));
    }
}

#[test]
fn a_video_may_be_tapped_and_a_page_that_just_moved_may_not() {
    let time = |i: u64| Duration::from_millis(i * 100);
    let film = |i: u64| view(100, &[(area(100, 60, 120, 60), (i % 2 * 100) as u8 + 50)]);
    let mut frames = sent(film(0));
    let may = |frames: &Frames, i: u64, at| {
        let frame = frames.all.back().unwrap();
        frames.same_at(frame, &film(i), at, time(i)).is_ok()
    };
    for i in 1..30 {
        frames.news(&film(i), &screen(), time(i));
        frames.sent(i + 1, film(i), &screen(), None, true);
        assert_eq!(may(&frames, i + 1, (160, 90)), i >= 20, "{i}");
    }
    assert!(frames.all.len() <= KEPT);
    assert!(frames.on(1).is_err(), "too long ago");
    // It stands still once, and must prove itself again.
    frames.news(&film(29), &screen(), time(31));
    assert!(!may(&frames, 32, (160, 90)));
}
