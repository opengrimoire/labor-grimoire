//! Dates with the precision that a person knows.

use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Years outside this range are a mistake in a CV.
const YEARS: std::ops::RangeInclusive<i16> = 1900..=2100;

/// A year, a month of a year, or a day.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub enum PartialDate {
    /// Only the year is known.
    Year(i16),
    /// The year and the month, from 1 to 12.
    Month(i16, i8),
    /// The whole date.
    Day(Date),
}

/// A text is not a date of the form `YYYY`, `YYYY-MM` or `YYYY-MM-DD`.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[error("`{0}` is not a year, a month or a day")]
pub struct DateError(String);

impl PartialDate {
    /// A month of a year, if both exist.
    #[must_use]
    pub fn month_of(year: i16, month: i8) -> Option<Self> {
        (YEARS.contains(&year) && (1..=12).contains(&month)).then_some(Self::Month(year, month))
    }

    /// The year alone, if it is a plausible one.
    #[must_use]
    pub fn year_only(year: i16) -> Option<Self> {
        YEARS.contains(&year).then_some(Self::Year(year))
    }

    /// The year.
    #[must_use]
    pub fn year(self) -> i16 {
        match self {
            Self::Year(year) | Self::Month(year, _) => year,
            Self::Day(date) => date.year(),
        }
    }

    /// The month, if it is known.
    #[must_use]
    pub fn month(self) -> Option<i8> {
        match self {
            Self::Year(_) => None,
            Self::Month(_, month) => Some(month),
            Self::Day(date) => Some(date.month()),
        }
    }

    /// The day of the month, if it is known.
    #[must_use]
    pub fn day(self) -> Option<i8> {
        match self {
            Self::Day(date) => Some(date.day()),
            Self::Year(_) | Self::Month(..) => None,
        }
    }

    /// Orders two dates. A part that only one of them knows does not count, so `2024` and `2024-05` are equal.
    #[must_use]
    pub fn order(self, other: Self) -> Ordering {
        let both = |one: Option<i8>, other: Option<i8>| match (one, other) {
            (Some(one), Some(other)) => one.cmp(&other),
            _ => Ordering::Equal,
        };
        self.year()
            .cmp(&other.year())
            .then_with(|| both(self.month(), other.month()))
            .then_with(|| both(self.day(), other.day()))
    }
}

impl fmt::Display for PartialDate {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Year(year) => write!(formatter, "{year:04}"),
            Self::Month(year, month) => write!(formatter, "{year:04}-{month:02}"),
            Self::Day(date) => write!(formatter, "{date}"),
        }
    }
}

impl From<PartialDate> for String {
    fn from(date: PartialDate) -> Self {
        date.to_string()
    }
}

impl TryFrom<String> for PartialDate {
    type Error = DateError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl FromStr for PartialDate {
    type Err = DateError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let error = || DateError(text.to_owned());
        let digits = |part: &str, length: usize| {
            (part.len() == length && part.bytes().all(|byte| byte.is_ascii_digit()))
                .then(|| part.parse::<i16>().ok())
                .flatten()
                .ok_or_else(error)
        };
        let parts: Vec<&str> = text.split('-').collect();
        let small = |part: &str| digits(part, 2)?.try_into().map_err(|_| error());
        match *parts.as_slice() {
            [year] => Self::year_only(digits(year, 4)?),
            [year, month] => Self::month_of(digits(year, 4)?, small(month)?),
            [year, month, day] => Date::new(digits(year, 4)?, small(month)?, small(day)?)
                .ok()
                .filter(|date| YEARS.contains(&date.year()))
                .map(Self::Day),
            _ => None,
        }
        .ok_or_else(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(text: &str) -> PartialDate {
        text.parse().expect("a valid date")
    }

    #[test]
    fn a_date_keeps_the_precision_that_was_written() {
        for text in ["2024", "2024-05", "2024-05-09"] {
            assert_eq!(date(text).to_string(), text);
        }
        assert_eq!(date("2024").month(), None);
    }

    #[test]
    fn a_text_that_is_not_a_date_is_refused() {
        for text in [
            "",
            "24",
            "2024-13",
            "2024-5",
            "2024-02-30",
            "1024",
            "+024",
            "2024-05-09-01",
            "ene 2024",
        ] {
            assert!(text.parse::<PartialDate>().is_err(), "{text}");
        }
    }

    #[test]
    fn an_unknown_part_does_not_decide_the_order() {
        assert_eq!(date("2024").order(date("2024-05")), Ordering::Equal);
        assert_eq!(date("2024-06").order(date("2024-05-30")), Ordering::Greater);
        assert_eq!(date("2023-12-31").order(date("2024")), Ordering::Less);
    }
}
