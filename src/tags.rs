//! "Show me the names": a small tag on each thing in the window in front that
//! can be pressed. The tag has its real name, or a number where it has none
//! or shares it. Saying "press Export" or "press 2" presses it. No brain.

use crate::{
    instant::{bangla, words},
    screen::Rect,
    system::Thing,
};

/// More than this is a wall of tags, not a help.
const AT_MOST: usize = 200;
const NAME_AT_MOST: usize = 24;
/// What can be pressed.
const PRESSED: [&str; 11] = [
    "button",
    "link",
    "field",
    "choice",
    "check box",
    "option",
    "menu item",
    "tab",
    "list item",
    "tree item",
    "slider",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Tag {
    pub label: String,
    /// Its number, when it has no name of its own.
    pub number: Option<usize>,
    pub thing: Thing,
    pub at: Rect,
}

fn plain(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// The names to show for the things in a window, each beside its thing and
/// never over another tag. `dpi` is that of the screen.
pub fn place(things: &[Thing], window: Rect, dpi: u32) -> Vec<Tag> {
    let px = |points: f32| (points * dpi as f32 / 96.0) as i32;
    let fits = |thing: &&Thing| {
        let (x, y) = thing.area.middle();
        PRESSED.contains(&thing.kind)
            && thing.area.width > 0
            && thing.area.height > 0
            && window.contains(x, y)
    };
    let mut kept: Vec<&Thing> = Vec::new();
    for thing in things.iter().filter(fits) {
        // A link and the picture in it are one thing to press.
        let twice = kept.iter().any(|old| {
            old.area == thing.area
                || (plain(&old.name) == plain(&thing.name)
                    && !thing.name.trim().is_empty()
                    && old
                        .area
                        .contains(thing.area.middle().0, thing.area.middle().1))
        });
        if !twice && kept.len() < AT_MOST {
            kept.push(thing);
        }
    }
    let mut tags: Vec<Tag> = Vec::new();
    let mut number = 0;
    for thing in &kept {
        let name = plain(&thing.name);
        let alone = !name.is_empty()
            && kept
                .iter()
                .filter(|other| plain(&other.name) == name)
                .count()
                == 1;
        let (label, own) = if alone {
            let name = thing.name.split_whitespace().collect::<Vec<_>>().join(" ");
            let short: String = name.chars().take(NAME_AT_MOST).collect();
            let cut = short.len() < name.len();
            (if cut { format!("{short}…") } else { short }, None)
        } else {
            number += 1;
            (number.to_string(), Some(number))
        };
        let width = px(7.5 * label.chars().count() as f32 + 14.0);
        let height = px(20.0);
        let area = thing.area;
        let spots = [
            (area.x, area.y - height),
            (area.x, area.y + area.height),
            (area.x + area.width, area.y + (area.height - height) / 2),
            (area.x - width, area.y + (area.height - height) / 2),
        ];
        let free = spots
            .into_iter()
            .map(|(x, y)| Rect {
                x,
                y,
                width,
                height,
            })
            .find(|at| {
                at.y >= window.y
                    && at.x >= window.x
                    && at.x + at.width <= window.x + window.width
                    && at.y + at.height <= window.y + window.height
                    && !tags.iter().any(|tag| touching(tag.at, *at))
            });
        if let Some(at) = free {
            tags.push(Tag {
                label,
                number: own,
                thing: (*thing).clone(),
                at,
            });
        }
    }
    tags
}

fn touching(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

/// "Show me the names", as the whole request.
pub fn asked(request: &str) -> bool {
    if bangla::is_bangla(request) {
        let words = bangla::plain(request);
        return ["নাম দেখাও", "নামগুলো দেখাও", "সব নাম দেখাও", "আমাকে নাম দেখাও"]
            .iter()
            .any(|said| bangla::plain(said) == words);
    }
    matches!(
        words::words(request).as_str(),
        "show me the names"
            | "show the names"
            | "show names"
            | "show me names"
            | "show all names"
            | "show me all the names"
            | "name everything"
            | "what can i press"
            | "what can i click"
    )
}

/// What "press Export" or "press 2" names, when it is that.
pub fn pressed(request: &str) -> Option<String> {
    if bangla::is_bangla(request) {
        // The verb is last: "২ চাপো".
        let words = bangla::plain(request);
        return ["চাপো", "চাপ দাও", "টেপো", "ক্লিক করো", "ক্লিক কর"]
            .iter()
            .find_map(|verb| words.strip_suffix(bangla::plain(verb).as_str()))
            .map(|name| name.trim().to_string())
            .filter(|name| !name.is_empty());
    }
    let words = words::words(request);
    [
        "press ",
        "click on ",
        "click ",
        "tap ",
        "hit ",
        "choose ",
        "number ",
    ]
    .iter()
    .find_map(|verb| words.strip_prefix(verb))
    .map(|name| {
        let name = name.strip_prefix("the ").unwrap_or(name);
        name.strip_prefix("number ").unwrap_or(name).to_string()
    })
    .filter(|name| !name.is_empty())
}

/// A number, also as one of the first words for it.
fn as_number(name: &str) -> Option<usize> {
    const WORDS: [&str; 10] = [
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    ];
    name.parse()
        .ok()
        .or_else(|| WORDS.iter().position(|word| *word == name).map(|at| at + 1))
}

/// The tag that was meant: its number, its name, or the only one with these
/// words in its name.
pub fn meant<'a>(tags: &'a [Tag], name: &str) -> Option<&'a Tag> {
    if let Some(number) = as_number(name)
        && let Some(tag) = tags.iter().find(|tag| tag.number == Some(number))
    {
        return Some(tag);
    }
    let name = words::words(name);
    let theirs = |tag: &Tag| words::words(&tag.thing.name);
    let named = || tags.iter().filter(|tag| tag.number.is_none());
    if let Some(same) = named().find(|tag| theirs(tag) == name) {
        return Some(same);
    }
    let mut holds = named().filter(|tag| {
        let theirs = theirs(tag);
        let theirs: Vec<&str> = theirs.split(' ').collect();
        let wanted: Vec<&str> = name.split(' ').collect();
        theirs.windows(wanted.len()).any(|part| part == wanted)
    });
    let one = holds.next()?;
    holds.next().is_none().then_some(one)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Rect = Rect {
        x: 0,
        y: 0,
        width: 1000,
        height: 800,
    };

    fn thing(kind: &'static str, name: &str, x: i32, y: i32) -> Thing {
        Thing {
            kind,
            name: name.into(),
            address: None,
            keys: None,
            area: Rect {
                x,
                y,
                width: 80,
                height: 30,
            },
        }
    }

    #[test]
    fn a_name_where_there_is_one_and_a_number_where_not() {
        let things = [
            thing("button", "Export", 100, 100),
            thing("button", "More", 300, 100),
            thing("button", "More", 500, 100),
            thing("button", "", 700, 100),
            thing("text", "Hello", 100, 300),
            thing("button", "Outside", 2000, 100),
        ];
        let tags = place(&things, WINDOW, 96);
        let labels: Vec<&str> = tags.iter().map(|tag| tag.label.as_str()).collect();
        assert_eq!(labels, ["Export", "1", "2", "3"]);
        assert_eq!(meant(&tags, "export").unwrap().thing.name, "Export");
        assert_eq!(meant(&tags, "2").unwrap().thing.area.x, 500);
        assert_eq!(meant(&tags, "three").unwrap().thing.area.x, 700);
        // Two are called "More", so the name alone is not enough.
        assert!(meant(&tags, "more").is_none() && meant(&tags, "save").is_none());
    }

    #[test]
    fn two_hundred_tags_never_lie_over_each_other_or_leave_the_window() {
        let things: Vec<Thing> = (0..300)
            .map(|n| {
                thing(
                    "link",
                    &format!("Thing number {n}"),
                    n % 12 * 84,
                    n / 12 * 34,
                )
            })
            .collect();
        let tags = place(&things, WINDOW, 144);
        assert!(!tags.is_empty() && tags.len() <= AT_MOST);
        for (i, tag) in tags.iter().enumerate() {
            assert!(
                tags[i + 1..]
                    .iter()
                    .all(|other| !touching(tag.at, other.at))
            );
            assert!(tag.at.x >= 0 && tag.at.x + tag.at.width <= 1000);
        }
    }

    #[test]
    fn only_these_words_ask() {
        for yes in ["Show me the names.", "Mikuda, show names", "নাম দেখাও"] {
            assert!(asked(yes), "{yes}");
        }
        assert!(!asked("show me the names of the planets"));
        assert_eq!(pressed("Press Export").as_deref(), Some("export"));
        assert_eq!(pressed("click on number 2").as_deref(), Some("2"));
        assert_eq!(pressed("২ চাপো").as_deref(), Some("2"));
        assert!(pressed("export it").is_none() && pressed("press").is_none());
    }
}
