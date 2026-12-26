//! What the apps say for the morning and the evening, by rules and with no
//! brain: today's calendar, how many mails need an answer, and follow-ups.

use super::{Apps, follow, google::Event, mail};
use crate::{
    life::when::{Moment, say_day, say_time},
    settings,
    system::System,
    tongue::own,
};

/// Minutes the user's clock is ahead of London.
pub fn ahead(now: Moment, calendar: u64) -> i64 {
    let here = now.day * 1440 + i64::from(now.minute());
    let there = calendar.cast_signed() / 60;
    // The two were read a moment apart; every place is at a quarter.
    ((here - there) as f64 / 15.0).round() as i64 * 15
}

pub fn event_said(event: &Event, today: i64) -> String {
    let day = say_day(event.day, today);
    match event.at {
        Some(at) => format!("{}, {day} at {}", own(&event.what), say_time(at)),
        None => format!("{}, {day}", own(&event.what)),
    }
}

pub fn days_said(all: &[Event], from: i64, to: i64, today: i64) -> String {
    let when = if from == to {
        say_day(from, today)
    } else {
        "this week".into()
    };
    if all.is_empty() {
        return format!("Your calendar is empty {when}.");
    }
    let list: Vec<String> = all
        .iter()
        .take(12)
        .map(|event| {
            if from != to {
                return event_said(event, today);
            }
            match event.at {
                Some(at) => format!("{} at {}", own(&event.what), say_time(at)),
                None => own(&event.what),
            }
        })
        .collect();
    format!("In your calendar {when}: {}.", list.join("; "))
}

impl Apps {
    /// Words to add to a talk. An app that does not answer is left out: the
    /// talk itself must always come. This waits for the internet.
    pub fn brief(&self, system: &dyn System, now: Moment, morning: bool) -> String {
        if settings::private(system) {
            return String::new();
        }
        let ahead = ahead(now, system.calendar());
        let mut said = Vec::new();
        if morning
            && self.connected("calendar")
            && let Ok(all) = self
                .google_for("calendar")
                .and_then(|google| google.events(now.day, now.day, ahead))
        {
            said.push(days_said(&all, now.day, now.day, now.day));
        }
        if self.connected("gmail")
            && let Ok(google) = self.google_for("gmail")
        {
            if morning && let Ok(mails) = google.mails("in:inbox is:unread newer_than:2d", 30) {
                said.push(format!("Mail: {}", mail::said(&mail::sort(mails, None))));
            }
            if settings::on(system, follow::ON) == Some(true) {
                if self.follow.due(now.day) {
                    let days = settings::get(system, follow::DAYS).and_then(|n| n.parse().ok());
                    let _ = self.follow.look(&google, now.day, ahead, days);
                }
                let all = self.follow.today(now.day);
                let all: Vec<String> = all.iter().map(|one| one.said(now.day)).collect();
                if !all.is_empty() {
                    said.push(format!("{}.", all.join("; ")));
                }
            }
        }
        said.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_place_of_the_user_is_found_from_the_two_clocks() {
        // 2026-12-27 22:00 in London, 04:00 of the 28th in Dhaka.
        let calendar = 20_814 * 86_400 + 22 * 3600;
        let now = Moment {
            day: 20_815,
            secs: 4 * 3600 + 59,
        };
        assert_eq!(ahead(now, calendar), 360);
        assert_eq!(
            ahead(
                Moment {
                    day: 20_814,
                    secs: 17 * 3600
                },
                calendar
            ),
            -300
        );
        let event = |what: &str, day, at| Event {
            what: what.into(),
            day,
            at,
        };
        let all = [event("Call", 5, Some(600)), event("Trip", 5, None)];
        let said = |from, to| crate::tongue::finish(&days_said(&all, from, to, 5), false);
        assert_eq!(
            said(5, 5),
            "In your calendar today: Call at 10:00 AM; Trip."
        );
        assert_eq!(
            said(5, 11),
            "In your calendar this week: Call, today at 10:00 AM; Trip, today."
        );
        assert_eq!(days_said(&[], 6, 6, 5), "Your calendar is empty tomorrow.");
    }
}
