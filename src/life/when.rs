//! Days and times as people say them, in English and Bangla.

use crate::{
    instant::{bangla, timers},
    system::System,
};

const DAY: i64 = 86_400;
pub const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
/// Monday first. More than one way to say or write some.
const DAYS_BN: [&[&str]; 7] = [
    &["সোমবার"],
    &["মঙ্গলবার"],
    &["বুধবার"],
    &["বৃহস্পতিবার", "বৃহঃবার"],
    &["শুক্রবার"],
    &["শনিবার"],
    &["রবিবার", "রোববার"],
];

/// A moment on the user's own clock and calendar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    /// Days since 1 January 1970.
    pub day: i64,
    /// Seconds since midnight.
    pub secs: u32,
}

impl Moment {
    /// Now. `None` where the system does not tell the local time.
    pub fn now(system: &dyn System) -> Option<Self> {
        Some(Self::from(system.calendar(), system.local_time()?))
    }

    /// From the seconds since 1970 and the local seconds since midnight. The
    /// place is somewhere from 11 hours behind to 13 hours ahead.
    pub fn from(calendar: u64, secs: u32) -> Self {
        let calendar = calendar.cast_signed();
        let mut ahead = i64::from(secs) - calendar.rem_euclid(DAY);
        if ahead > 13 * 3600 {
            ahead -= DAY;
        } else if ahead < -11 * 3600 {
            ahead += DAY;
        }
        Self {
            day: (calendar + ahead).div_euclid(DAY),
            secs,
        }
    }

    pub fn minute(self) -> u32 {
        self.secs / 60
    }
}

/// 0 is Monday.
pub fn weekday(day: i64) -> usize {
    // 1 January 1970 was a Thursday.
    (day + 3).rem_euclid(7) as usize
}

/// Year, month from 1, and day of the month.
pub fn date(day: i64) -> (i64, u32, u32) {
    let mut left = day;
    let mut year = 1970;
    while left < 0 {
        year -= 1;
        left += year_long(year);
    }
    while left >= year_long(year) {
        left -= year_long(year);
        year += 1;
    }
    let mut month = 1;
    while left >= month_long(year, month) {
        left -= month_long(year, month);
        month += 1;
    }
    (year, month, left as u32 + 1)
}

fn leap(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn year_long(year: i64) -> i64 {
    if leap(year) { 366 } else { 365 }
}

fn month_long(year: i64, month: u32) -> i64 {
    match month {
        2 if leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// The day of this date, if there is one.
pub fn day_of(year: i64, month: u32, date: u32) -> Option<i64> {
    if !(1..=12).contains(&month) || date == 0 || i64::from(date) > month_long(year, month) {
        return None;
    }
    let years: i64 = (1970..year).map(year_long).sum();
    let months: i64 = (1..month).map(|month| month_long(year, month)).sum();
    Some(years + months + i64::from(date) - 1)
}

/// "today", "tomorrow", "Friday", "Friday 2 January".
pub fn say_day(day: i64, today: i64) -> String {
    let (_, month, number) = date(day);
    match day - today {
        -1 => "yesterday".into(),
        0 => "today".into(),
        1 => "tomorrow".into(),
        2..=6 => DAYS[weekday(day)].into(),
        _ => format!(
            "{} {number} {}",
            DAYS[weekday(day)],
            MONTHS[month as usize - 1]
        ),
    }
}

/// "Friday, 25 December 2026".
pub fn say_date(day: i64) -> String {
    let (year, month, number) = date(day);
    format!(
        "{}, {number} {} {year}",
        DAYS[weekday(day)],
        MONTHS[month as usize - 1]
    )
}

/// What `say_date` said, in Bangla.
pub fn date_in_bangla(said: &str) -> Option<String> {
    const MONTHS_BN: [&str; 12] = [
        "জানুয়ারি",
        "ফেব্রুয়ারি",
        "মার্চ",
        "এপ্রিল",
        "মে",
        "জুন",
        "জুলাই",
        "আগস্ট",
        "সেপ্টেম্বর",
        "অক্টোবর",
        "নভেম্বর",
        "ডিসেম্বর",
    ];
    let (day, rest) = said.split_once(", ")?;
    let day = DAYS.iter().position(|name| *name == day)?;
    let [number, month, year] = rest.split(' ').collect::<Vec<_>>()[..] else {
        return None;
    };
    let month = MONTHS.iter().position(|name| *name == month)?;
    Some(format!(
        "আজ {}, {number} {} {year}।",
        DAYS_BN[day][0], MONTHS_BN[month]
    ))
}

/// "9:30 AM", from minutes since midnight.
pub fn say_time(minute: u32) -> String {
    let hour = minute / 60 % 24;
    format!(
        "{}:{:02} {}",
        (hour + 11) % 12 + 1,
        minute % 60,
        if hour < 12 { "AM" } else { "PM" }
    )
}

/// The words of a request as said, and the same made plain, one for one.
#[derive(Clone, Debug)]
pub struct Words {
    pub said: Vec<String>,
    pub plain: Vec<String>,
}

impl Words {
    pub fn new(text: &str) -> Self {
        let said: Vec<String> = text.split_whitespace().map(str::to_owned).collect();
        let plain = said
            .iter()
            .map(|word| {
                let word = bangla::plain(word);
                word.trim_matches([',', '.', '!', '?', ';', ':', '"'])
                    .to_owned()
            })
            .collect();
        Self { said, plain }
    }

    /// The words from `from` to `to` as said, with no comma left at an end.
    pub fn text(&self, from: usize, to: usize) -> String {
        self.said[from..to]
            .join(" ")
            .trim_matches([',', '.', '!', ';', ':', ' ', '\u{0964}'])
            .to_owned()
    }

    pub fn as_strs(&self) -> Vec<&str> {
        self.plain.iter().map(String::as_str).collect()
    }
}

/// One of these, in either way of writing Bangla letters.
pub fn is(word: &str, any: &[&str]) -> bool {
    any.iter().any(|one| bangla::plain(one) == word)
}

/// The weekday a word names: 0 is Monday.
pub fn a_weekday(word: &str) -> Option<usize> {
    let short = word.strip_suffix('s').unwrap_or(word);
    let english = DAYS.iter().position(|day| {
        let day = day.to_lowercase();
        day == short || day == word
    });
    english.or_else(|| {
        DAYS_BN.iter().position(|names| {
            names.iter().any(|name| {
                let name = bangla::plain(name);
                // "সোমবারে", "সোমবারের".
                word.strip_prefix(name.as_str())
                    .is_some_and(|end| is(end, &["", "ে", "ের", "েও"]))
            })
        })
    })
}

fn a_month(word: &str) -> Option<u32> {
    MONTHS
        .iter()
        .position(|month| {
            let month = month.to_lowercase();
            month == word || (word.len() == 3 && month.starts_with(word))
        })
        .map(|at| at as u32 + 1)
}

/// "5", "5th", "21st".
fn a_date(word: &str) -> Option<u32> {
    let digits = word.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let end = &word[digits.len()..];
    if !matches!(end, "" | "st" | "nd" | "rd" | "th") {
        return None;
    }
    digits.parse().ok().filter(|date| (1..=31).contains(date))
}

/// The day these words name, all of them.
pub fn day(words: &[&str], today: i64) -> Option<i64> {
    let next = |wanted: usize, from: i64| {
        (from..from + 7)
            .find(|day| weekday(*day) == wanted)
            .unwrap_or(from)
    };
    match words {
        ["today" | "tonight"] => Some(today),
        ["tomorrow"] => Some(today + 1),
        ["the", "day", "after", "tomorrow"] | ["day", "after", "tomorrow"] => Some(today + 2),
        ["next", "week"] => Some(next(0, today + 1)),
        ["the", "weekend"] | ["this", "weekend"] => Some(next(5, today)),
        ["in", count, "days" | "day"] => Some(today + small(count)?),
        ["in", count, "weeks" | "week"] => Some(today + 7 * small(count)?),
        ["next", one] => Some(next(a_weekday(one)?, today + 1)),
        ["this", one] => Some(next(a_weekday(one)?, today)),
        [one] if is(one, &["আজ", "আজকে", "আজকের", "আজই"]) => {
            Some(today)
        }
        [one] if is(one, &["কাল", "কালকে", "কালকের", "আগামীকাল", "আগামীকালের"]) => {
            Some(today + 1)
        }
        [one] if is(one, &["পরশু", "পরশুর"]) => Some(today + 2),
        [one] => Some(next(a_weekday(one)?, today)),
        ["the", rest @ ..] => day_and_month(rest, today),
        _ => day_and_month(words, today),
    }
}

/// "5 january", "january 5", "5th of january".
fn day_and_month(words: &[&str], today: i64) -> Option<i64> {
    let (number, month) = match words {
        [number, "of", month] | [number, month] if a_date(number).is_some() => (number, month),
        [month, number] => (number, month),
        _ => return None,
    };
    let (number, month) = (a_date(number)?, a_month(month)?);
    let (year, ..) = date(today);
    // One that is over this year is next year's.
    (year..=year + 4)
        .filter_map(|year| day_of(year, month, number))
        .find(|day| *day >= today)
}

fn small(word: &str) -> Option<i64> {
    timers::number(word)
        .and_then(|n| i64::try_from(n).ok())
        .filter(|n| (1..=366).contains(n))
}

/// The minutes since midnight these words name, all of them. "at 10" is in
/// the morning and "at 3" in the afternoon, as people mean it by day.
pub fn time(words: &[&str]) -> Option<u32> {
    if words.iter().any(|word| bangla::is_bangla(word)) {
        return time_bn(words);
    }
    let words = words.strip_prefix(&["at"]).unwrap_or(words);
    let (words, part) = match words {
        [
            rest @ ..,
            "in",
            "the",
            part @ ("morning" | "afternoon" | "evening"),
        ] => (rest, *part),
        [rest @ .., "at", "night"] => (rest, "night"),
        _ => (words, ""),
    };
    let (hour, minute, pm) = timers::clock_parts(&words.join(" "))?;
    by_part(hour, minute, pm, part)
}

fn by_part(hour: u32, minute: u32, pm: Option<bool>, part: &str) -> Option<u32> {
    let hour = match (pm, part) {
        (Some(pm), _) => hour % 12 + if pm { 12 } else { 0 },
        (None, _) if hour == 0 || hour > 12 => hour,
        (None, "morning") => hour % 12,
        // "12 at night" is midnight, "3 at night" is before the morning.
        (None, "night") if hour == 12 || hour < 5 => hour % 12,
        (None, "afternoon" | "evening" | "night") => hour % 12 + 12,
        (None, _) if (7..12).contains(&hour) => hour,
        (None, _) => hour % 12 + 12,
    };
    (hour < 24 && minute < 60).then_some(hour * 60 + minute)
}

/// "সকাল ১০টায়", "রাত সাড়ে ৯টায়", "১০টা ৩০ মিনিটে".
fn time_bn(words: &[&str]) -> Option<u32> {
    const PARTS: [(&[&str], &str); 7] = [
        (&["সকাল", "সকালে"], "morning"),
        (&["ভোর", "ভোরে"], "morning"),
        (&["দুপুর", "দুপুরে"], "afternoon"),
        (&["বিকাল", "বিকেল", "বিকালে", "বিকেলে"], "afternoon"),
        (&["সন্ধ্যা", "সন্ধ্যায়"], "evening"),
        (&["রাত", "রাতে"], "night"),
        (&["মধ্যরাত"], "night"),
    ];
    let (part, words) = match PARTS.iter().find(|(names, _)| is(words[0], names)) {
        Some((_, part)) => (*part, &words[1..]),
        None => ("", words),
    };
    let (half, words) = match words.split_first() {
        Some((first, rest)) if is(first, &["সাড়ে"]) => (Some(30), rest),
        Some((first, rest)) if is(first, &["সোয়া"]) => (Some(15), rest),
        _ => (None, words),
    };
    let (hour, rest) = words.split_first()?;
    let ends = ["টার", "টায়", "টা", "টে"];
    let bare = ends
        .iter()
        .find_map(|end| hour.strip_suffix(bangla::plain(end).as_str()));
    let (hour, minute) = match (bare?.split_once(':'), rest) {
        (Some((hour, minute)), []) => (hour.parse().ok()?, minute.parse().ok()?),
        (None, []) => (number_bn(bare?)?, half.unwrap_or(0)),
        (None, [minute]) if half.is_none() => (number_bn(bare?)?, number_bn(minute)?),
        (None, [minute, word]) if half.is_none() && is(word, &["মিনিট", "মিনিটে"]) => {
            (number_bn(bare?)?, number_bn(minute)?)
        }
        _ => return None,
    };
    // At noon "দুপুর ১২টা" is 12, and "দুপুর ১টা" is 13.
    if part == "afternoon" && hour == 12 {
        return Some(12 * 60 + minute);
    }
    by_part(hour, minute, None, part)
}

fn number_bn(word: &str) -> Option<u32> {
    const WORDS: [&str; 12] = [
        "এক",
        "দুই",
        "তিন",
        "চার",
        "পাঁচ",
        "ছয়",
        "সাত",
        "আট",
        "নয়",
        "দশ",
        "এগারো",
        "বারো",
    ];
    word.parse().ok().or_else(|| {
        WORDS
            .iter()
            .position(|one| bangla::plain(one) == word)
            .map(|at| at as u32 + 1)
    })
}

/// A day, a time or both, all of these words: "by friday at 5 pm".
pub fn day_and_time(words: &[&str], today: i64) -> Option<(Option<i64>, Option<u32>)> {
    let words = match words {
        ["by" | "on" | "before" | "for" | "until", rest @ ..] => rest,
        // "শুক্রবারের মধ্যে", "শুক্রবারের আগে".
        [rest @ .., end] if is(end, &["মধ্যে", "আগে", "জন্য"]) => rest,
        _ => words,
    };
    if words.is_empty() {
        return None;
    }
    if let Some(day) = day(words, today) {
        return Some((Some(day), (words == ["tonight"]).then_some(20 * 60)));
    }
    // "at 5", never only "5": that may be any number.
    let clear = |part: &[&str]| {
        part[0] == "at"
            || bangla::is_bangla(part[0])
            || part.iter().any(|word| {
                word.ends_with("am")
                    || word.ends_with("pm")
                    || word.contains(':')
                    || *word == "noon"
            })
    };
    if clear(words)
        && let Some(time) = time(words)
    {
        return Some((None, Some(time)));
    }
    (1..words.len()).find_map(|cut| {
        let (first, second) = words.split_at(cut);
        if let (Some(day), Some(time)) = (day(first, today), time(second)) {
            return Some((Some(day), Some(time)));
        }
        match (time(first), day(second, today)) {
            (Some(time), Some(day)) if clear(first) => Some((Some(day), Some(time))),
            _ => None,
        }
    })
}

/// How long until a time an AI wrote: "in 20 minutes", "20:00",
/// "tomorrow 09:00", "friday 17:00" or "2027-01-05 09:00". The clock has 24
/// hours, so "06:30" is the morning. With the day and the minute it will be.
pub fn until(text: &str, now: Moment) -> Result<(std::time::Duration, i64, u32), String> {
    const HOW: &str = "Write the time like \"in 20 minutes\", \"20:00\", \"tomorrow 09:00\", \
                       \"friday 17:00\" or \"2027-01-05 09:00\".";
    let text = text.trim().to_lowercase();
    let from_now = |secs: i64| {
        let at = i64::from(now.secs) + secs;
        let minute = u32::try_from(at % DAY / 60).unwrap_or(0);
        let after = std::time::Duration::from_secs(secs.unsigned_abs());
        (after, now.day + at / DAY, minute)
    };
    if let Some(after) = text.strip_prefix("in ").and_then(timers::length) {
        return Ok(from_now(after.as_secs().cast_signed()));
    }
    let words: Vec<&str> = text.split_whitespace().filter(|w| *w != "at").collect();
    let (time, days) = words.split_last().ok_or(HOW)?;
    let minute = time
        .split_once(':')
        .filter(|(_, minute)| minute.len() == 2)
        .and_then(|(hour, minute)| Some((hour.parse::<u32>().ok()?, minute.parse::<u32>().ok()?)))
        .filter(|(hour, minute)| *hour < 24 && *minute < 60)
        .map(|(hour, minute)| hour * 60 + minute)
        .ok_or(HOW)?;
    let secs = i64::from(minute) * 60 - i64::from(now.secs);
    let written = |date: &str| {
        let mut parts = date.splitn(3, '-');
        let year = parts.next()?.parse().ok()?;
        let month = parts.next()?.parse().ok()?;
        day_of(year, month, parts.next()?.parse().ok()?)
    };
    let day = match days {
        // The next such time.
        [] => now.day + i64::from(secs <= 0),
        [date] if date.contains('-') => written(date).ok_or(HOW)?,
        days => day(days, now.day).ok_or(HOW)?,
    };
    if day > now.day + 366 {
        return Err("That is more than a year from now.".into());
    }
    let secs = (day - now.day) * DAY + secs;
    if secs <= 0 {
        return Err("That time is over already.".into());
    }
    Ok(from_now(secs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_an_ai_wrote_is_read_strictly() {
        // Day 0 was a Thursday. It is 10:00.
        let now = Moment {
            day: 0,
            secs: 10 * 3600,
        };
        for (text, day, minute, after) in [
            ("in 20 minutes", 0, 620, 1200),
            ("20:00", 0, 1200, 36_000),
            ("06:30", 1, 390, 73_800),
            ("today at 20:00", 0, 1200, 36_000),
            ("Tomorrow 09:00", 1, 540, 82_800),
            ("saturday 17:00", 2, 1020, 2 * 86_400 + 7 * 3600),
            ("1970-01-03 17:00", 2, 1020, 2 * 86_400 + 7 * 3600),
        ] {
            let wanted = (std::time::Duration::from_secs(after), day, minute);
            assert_eq!(until(text, now), Ok(wanted), "{text}");
        }
        for no in [
            "",
            "soon",
            "8",
            "25:00",
            "today 09:00",
            "1970-13-01 09:00",
            "1975-01-01 09:00",
            "tomorrow",
            "blue 09:00",
        ] {
            assert!(until(no, now).is_err(), "{no}");
        }
    }

    /// 2026-12-23, a Wednesday.
    const TODAY: i64 = 20_810;

    #[test]
    fn days_are_the_right_dates() {
        assert_eq!(date(TODAY), (2026, 12, 23));
        assert_eq!(DAYS[weekday(TODAY)], "Wednesday");
        assert_eq!(date(0), (1970, 1, 1));
        assert_eq!(date(day_of(2028, 2, 29).unwrap()), (2028, 2, 29));
        assert_eq!(day_of(2027, 2, 29), None);
        assert_eq!(say_day(TODAY + 2, TODAY), "Friday");
        assert_eq!(say_day(TODAY + 9, TODAY), "Friday 1 January");
    }

    #[test]
    fn the_local_day_is_right_on_both_sides_of_the_world() {
        // 2026-12-23 20:00 in London.
        let calendar = (TODAY * DAY + 20 * 3600) as u64;
        // Dhaka is 6 hours ahead: already the 24th, 2:00.
        let dhaka = Moment::from(calendar, 2 * 3600);
        assert_eq!((dhaka.day, dhaka.minute()), (TODAY + 1, 120));
        // New York is 5 hours behind.
        assert_eq!(Moment::from(calendar, 15 * 3600).day, TODAY);
        assert_eq!(Moment::from(calendar, 20 * 3600).day, TODAY);
    }

    #[test]
    fn days_and_times_are_read_in_both_languages() {
        let read = |text: &str| {
            let words = Words::new(text);
            day_and_time(&words.as_strs(), TODAY)
        };
        let day = |after: i64| Some(TODAY + after);
        for (said, wanted) in [
            ("today", (day(0), None)),
            ("by Friday", (day(2), None)),
            ("on Wednesday", (day(0), None)),
            ("next Wednesday", (day(7), None)),
            ("tomorrow at 5 pm", (day(1), Some(17 * 60))),
            ("at 9:30 tomorrow", (day(1), Some(9 * 60 + 30))),
            ("at 3", (None, Some(15 * 60))),
            ("on 5 January", (day(13), None)),
            ("by January 5th at noon", (day(13), Some(12 * 60))),
            ("in 3 days", (day(3), None)),
            ("tonight", (day(0), Some(20 * 60))),
            ("শুক্রবারের মধ্যে", (day(2), None)),
            ("আগামীকাল সকাল ১০টায়", (day(1), Some(10 * 60))),
            ("আজকে রাত সাড়ে ৯টায়", (day(0), Some(21 * 60 + 30))),
            ("বিকাল ৫টায়", (None, Some(17 * 60))),
            ("দুপুর ১২টায়", (None, Some(12 * 60))),
        ] {
            assert_eq!(read(said), Some(wanted), "{said}");
        }
        for no in ["5", "the banner", "by hand", "on the table", "for 3 people"] {
            assert_eq!(read(no), None, "{no}");
        }
        assert_eq!(time(&["at", "12", "at", "night"]), Some(0));
        assert_eq!(time(&["8", "in", "the", "evening"]), Some(20 * 60));
    }
}
