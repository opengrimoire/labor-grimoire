//! The day to write to an employer again. The app only shows it. It sends nothing.

use jiff::ToSpan;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::life::{Life, Stage};

/// The most days that the app can wait before it reminds.
const LONGEST: u8 = 90;

/// How many days the app waits after a sending before it reminds, from 1 to 90.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "u8", try_from = "u8")]
pub struct Interval(u8);

/// A number of days that the app cannot wait.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[error("{0} days are not from 1 to {LONGEST}")]
pub struct IntervalError(u8);

impl Default for Interval {
    fn default() -> Self {
        Self(7)
    }
}

impl TryFrom<u8> for Interval {
    type Error = IntervalError;

    fn try_from(days: u8) -> Result<Self, Self::Error> {
        if (1..=LONGEST).contains(&days) {
            Ok(Self(days))
        } else {
            Err(IntervalError(days))
        }
    }
}

impl From<Interval> for u8 {
    fn from(interval: Interval) -> Self {
        interval.0
    }
}

impl Interval {
    /// The day that comes this many days after another one.
    #[must_use]
    pub fn after(self, day: Date) -> Date {
        day.saturating_add(i64::from(self.0).days())
    }
}

/// When the app reminds the person of an application.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "snake_case", deny_unknown_fields)]
pub enum Reminder {
    /// Some days after the sending, and only while the employer does not answer.
    #[default]
    Usual,
    /// On a day that the person chose.
    On {
        /// The day.
        day: Date,
    },
    /// Never.
    None,
}

impl Reminder {
    /// The day, if there is one. An application that was not sent, or that ended, has none.
    #[must_use]
    pub fn day(self, life: &Life, interval: Interval) -> Option<Date> {
        if life.closed.is_some() {
            return None;
        }
        match (self, &life.stage) {
            (Self::Usual, Stage::Sent(sending)) => Some(interval.after(sending.on)),
            (Self::On { day }, Stage::Sent(_) | Stage::Talking(_)) => Some(day),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::life::{Closed, Outcome, Sending};

    fn sending() -> Sending {
        Sending {
            on: date(2026, 3, 1),
            copy: "c1".to_owned(),
        }
    }

    fn life(stage: Stage) -> Life {
        Life {
            stage,
            closed: None,
        }
    }

    #[test]
    fn the_usual_day_counts_only_while_the_employer_does_not_answer() {
        let day = |life: &Life| Reminder::Usual.day(life, Interval::default());
        assert_eq!(
            day(&life(Stage::Sent(sending()))),
            Some(date(2026, 3, 8)),
            "seven days after the sending"
        );
        assert_eq!(day(&life(Stage::Talking(sending()))), None);
        assert_eq!(day(&life(Stage::Saved)), None);
        assert_eq!(day(&life(Stage::Prepared { failed: None })), None);
    }

    #[test]
    fn a_chosen_day_counts_until_the_end() {
        let on = Reminder::On {
            day: date(2026, 4, 2),
        };
        let day = |life: &Life| on.day(life, Interval::default());
        assert_eq!(
            day(&life(Stage::Talking(sending()))),
            Some(date(2026, 4, 2))
        );
        assert_eq!(day(&life(Stage::Saved)), None);
        let closed = Life {
            stage: Stage::Sent(sending()),
            closed: Some(Closed {
                outcome: Outcome::Rejected,
                on: date(2026, 3, 5),
            }),
        };
        assert_eq!(day(&closed), None);
        assert_eq!(
            Reminder::None.day(&life(Stage::Sent(sending())), Interval::default()),
            None
        );
    }

    #[test]
    fn an_interval_outside_its_limits_is_refused() {
        for days in [0, 91, 255] {
            assert!(serde_json::from_value::<Interval>(days.into()).is_err());
        }
        assert_eq!(
            serde_json::from_value::<Interval>(90.into())
                .map(u8::from)
                .ok(),
            Some(90)
        );
    }

    #[test]
    fn the_last_day_of_the_calendar_does_not_break_the_app() {
        assert_eq!(Interval::default().after(Date::MAX), Date::MAX);
    }
}
