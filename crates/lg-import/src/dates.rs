//! Dates of a CV, as people write them in English and Spanish.

use std::ops::Range;

use lg_core::date::PartialDate;
use lg_core::language::Language;
use lg_core::profile::End;
use lg_core::text::plain;

/// Two dates of a line, or one date alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Period {
    /// When it began. "Graduated 2017" tells only the end.
    pub start: Option<PartialDate>,
    /// When it ended. One date alone leaves it unknown.
    pub end: End,
    /// The bytes of the line that say it, with the brackets around them.
    pub at: Range<usize>,
}

impl Period {
    /// Whether the line says it as "since 2022", which can also be the end of a sentence.
    pub(crate) fn is_since(&self, line: &str) -> bool {
        let said = line.get(self.at.clone()).unwrap_or_default();
        let first = said.split_whitespace().next().unwrap_or_default();
        STILL.contains(&first.to_lowercase().as_str())
    }
}

/// Months without accents. A longer word that starts with one of these and is in [`MONTH_NAMES`] is the same month.
const MONTH_NAMES: [&[&str]; 12] = [
    &["january", "enero"],
    &["february", "febrero"],
    &["march", "marzo"],
    &["april", "abril"],
    &["may", "mayo"],
    &["june", "junio"],
    &["july", "julio"],
    &["august", "agosto"],
    &["september", "septiembre", "setiembre"],
    &["october", "octubre"],
    &["november", "noviembre"],
    &["december", "diciembre"],
];

/// Words that mean that something has not ended, the longest first.
const CURRENT: [&[&str]; 19] = [
    &["al", "dia", "de", "hoy"],
    &["hasta", "la", "fecha"],
    &["hasta", "la", "actualidad"],
    &["a", "la", "fecha"],
    &["a", "la", "actualidad"],
    &["la", "actualidad"],
    &["la", "fecha"],
    &["hasta", "hoy"],
    &["hasta", "ahora"],
    &["to", "date"],
    &["en", "curso"],
    &["actualidad"],
    &["actualmente"],
    &["actual"],
    &["presente"],
    &["present"],
    &["current"],
    &["now"],
    &["today"],
];

/// Words that join two dates.
const UNTIL: [&str; 7] = ["a", "al", "to", "hasta", "until", "through", "till"];

/// Words before a date that began something.
const SINCE: [&str; 4] = ["since", "desde", "from", "de"];

/// Those of [`SINCE`] that alone say that it has not ended.
const STILL: [&str; 2] = ["since", "desde"];

/// Words before a date that ended something, as in "Graduated 2017".
const FINISHED: [&str; 15] = [
    "graduated",
    "graduation",
    "completed",
    "finished",
    "awarded",
    "expected",
    "titulado",
    "titulada",
    "graduado",
    "graduada",
    "egresado",
    "egresada",
    "egreso",
    "titulacion",
    "graduacion",
];

#[derive(Clone, Debug, PartialEq, Eq)]
enum Token {
    /// Letters, without accents and in lower case.
    Word(String),
    /// Digits, with how many there are.
    Number(u32, usize),
    /// Any other sign.
    Sign(char),
}

struct Tokens {
    all: Vec<(Token, Range<usize>)>,
}

impl Tokens {
    fn of(text: &str) -> Self {
        let mut all: Vec<(Token, Range<usize>)> = Vec::new();
        let class = |sign: char| {
            if sign.is_ascii_digit() {
                0
            } else if sign.is_alphabetic() {
                1
            } else {
                2
            }
        };
        let mut signs = text.char_indices().peekable();
        while let Some((from, first)) = signs.next() {
            if first.is_whitespace() {
                continue;
            }
            let mut to = from + first.len_utf8();
            if class(first) != 2 {
                while let Some((at, next)) = signs.peek().copied() {
                    if class(next) != class(first) {
                        break;
                    }
                    to = at + next.len_utf8();
                    signs.next();
                }
            }
            let piece = &text[from..to];
            let token = match class(first) {
                0 => Token::Number(piece.parse().unwrap_or(u32::MAX), piece.len()),
                1 => Token::Word(plain(piece)),
                _ => Token::Sign(first),
            };
            all.push((token, from..to));
        }
        Self { all }
    }

    fn get(&self, at: usize) -> Option<&Token> {
        self.all.get(at).map(|(token, _)| token)
    }

    fn word(&self, at: usize) -> Option<&str> {
        match self.get(at) {
            Some(Token::Word(word)) => Some(word),
            _ => None,
        }
    }

    fn number(&self, at: usize) -> Option<(u32, usize)> {
        match self.get(at) {
            Some(Token::Number(value, length)) => Some((*value, *length)),
            _ => None,
        }
    }

    fn is_sign(&self, at: usize, signs: &[char]) -> bool {
        matches!(self.get(at), Some(Token::Sign(sign)) if signs.contains(sign))
    }

    /// Whether two neighbors touch each other.
    fn touch(&self, at: usize) -> bool {
        matches!((self.all.get(at), self.all.get(at + 1)), (Some(one), Some(next)) if one.1.end == next.1.start)
    }

    fn year(&self, at: usize) -> Option<i16> {
        let (value, length) = self.number(at)?;
        let year = i16::try_from(value).ok()?;
        (length == 4 && (1940..=2060).contains(&year)).then_some(year)
    }

    /// The month of a word. An abbreviation has three letters or more.
    fn month(&self, at: usize) -> Option<i8> {
        let word = self.word(at)?;
        let found = MONTH_NAMES.iter().position(|names| {
            names.iter().any(|name| {
                *name == word || ((3..=4).contains(&word.len()) && name.starts_with(word))
            })
        })?;
        i8::try_from(found + 1).ok()
    }

    /// Reads one date, and tells the token after it.
    fn date(&self, at: usize, language: Language) -> Option<(PartialDate, usize)> {
        if let Some(month) = self.month(at) {
            let mut next = at + 1;
            next += usize::from(self.is_sign(next, &['.']));
            // "March 5, 2021"
            if let Some((_, 1 | 2)) = self.number(next)
                && self.is_sign(next + 1, &[','])
                && self.year(next + 2).is_some()
            {
                next += 2;
            }
            next += usize::from(self.is_sign(next, &[',', '-', '/', '\'', '’']));
            next += usize::from(matches!(self.word(next), Some("de" | "del" | "of")));
            if let Some(year) = self.year(next) {
                return Some((PartialDate::month_of(year, month)?, next + 1));
            }
            // "Sep '21" and "ago-21"
            if let Some((year, 2)) = self.number(next)
                && self.is_sign(next - 1, &['-', '\'', '’', '/'])
            {
                let century = if year < 60 { 2000 } else { 1900 };
                let year = i16::try_from(year + century).ok()?;
                return Some((PartialDate::month_of(year, month)?, next + 1));
            }
            return None;
        }
        let (first, length) = self.number(at)?;
        if let Some(year) = self.year(at) {
            // "2021-08", and never the start of "2021-2024"
            if self.is_sign(at + 1, &['-', '/', '.'])
                && self.touch(at)
                && self.touch(at + 1)
                && let Some((month, 2)) = self.number(at + 2)
                && let Some(date) = PartialDate::month_of(year, i8::try_from(month).ok()?)
            {
                let day = self.is_sign(at + 3, &['-', '/', '.'])
                    && self.touch(at + 3)
                    && matches!(self.number(at + 4), Some((_, 2)));
                return Some((date, at + if day { 5 } else { 3 }));
            }
            return Some((PartialDate::year_only(year)?, at + 1));
        }
        if length > 2 {
            return None;
        }
        if self.is_sign(at + 1, &['/', '-', '.']) && self.touch(at) && self.touch(at + 1) {
            // "08/2021"
            if let Some(year) = self.year(at + 2) {
                return Some((
                    PartialDate::month_of(year, i8::try_from(first).ok()?)?,
                    at + 3,
                ));
            }
            // "15/08/2021", where only the language or a number above 12 tells the month
            let (second, 1 | 2) = self.number(at + 2)? else {
                return None;
            };
            if !self.is_sign(at + 3, &['/', '-', '.']) {
                return None;
            }
            let year = self.year(at + 4)?;
            let month = match (first > 12, second > 12) {
                (true, true) => return None,
                (true, false) => Some(second),
                (false, true) => Some(first),
                (false, false) if first == second => Some(first),
                (false, false) => (language == Language::Es).then_some(second),
            };
            let date = match month {
                Some(month) => PartialDate::month_of(year, i8::try_from(month).ok()?)?,
                None => PartialDate::year_only(year)?,
            };
            return Some((date, at + 5));
        }
        // "1 de agosto de 2021" and "1 August 2021"
        let next = at + 1 + usize::from(self.word(at + 1) == Some("de"));
        self.month(next)?;
        self.date(next, language)
    }

    /// Reads the words that mean "it has not ended", and tells the token after them.
    fn current(&self, at: usize) -> Option<usize> {
        CURRENT
            .iter()
            .find(|words| {
                words
                    .iter()
                    .enumerate()
                    .all(|(index, word)| self.word(at + index) == Some(word))
            })
            .map(|words| at + words.len())
    }

    /// Reads the sign or word between two dates.
    fn until(&self, at: usize) -> Option<usize> {
        let mut next = at;
        while self.is_sign(next, &['-', '–', '—', '−', '‐', '‑', '―', '~', '→']) {
            next += 1;
        }
        // "Enero 2025 / A la fecha", and never the sign inside "05/2022"
        if next == at
            && at > 0
            && self.is_sign(at, &['/'])
            && !self.touch(at - 1)
            && !self.touch(at)
        {
            next += 1;
        }
        if next > at {
            return Some(next);
        }
        self.word(at)
            .is_some_and(|word| UNTIL.contains(&word))
            .then_some(at + 1)
    }

    /// Reads "Graduated 2017" and "Egresada en junio de 2017", which tell only the end.
    fn finished(&self, at: usize, language: Language) -> Option<(Option<PartialDate>, End, usize)> {
        self.word(at).filter(|word| FINISHED.contains(word))?;
        let mut next = at + 1;
        next += usize::from(self.is_sign(next, &[':']));
        next += usize::from(matches!(self.word(next), Some("in" | "en")));
        let (end, after) = self.date(next, language)?;
        let is_range = self.until(after).is_some() || self.current(after).is_some();
        (!is_range).then_some((None, End::On(end), after))
    }

    fn period(&self, at: usize, language: Language) -> Option<(Option<PartialDate>, End, usize)> {
        let since = self.word(at).filter(|word| SINCE.contains(word));
        let (start, after) = self.date(at + usize::from(since.is_some()), language)?;
        if let Some(next) = self.current(after) {
            return Some((Some(start), End::Current, next));
        }
        if let Some(second) = self.until(after) {
            if let Some(next) = self.current(second) {
                return Some((Some(start), End::Current, next));
            }
            if let Some((end, next)) = self.date(second, language) {
                return Some((Some(start), End::On(end), next));
            }
        }
        // "Aug - Dec 2025" has its year at the end, so the first month alone is not a date and is read below.
        let end = if since.is_some_and(|word| STILL.contains(&word)) {
            End::Current
        } else {
            End::Unknown
        };
        Some((Some(start), end, after))
    }

    /// Reads "Aug - Dec 2025", where the two months share one year.
    fn shared_year(
        &self,
        at: usize,
        language: Language,
    ) -> Option<(Option<PartialDate>, End, usize)> {
        let first = self.month(at)?;
        let after = at + 1 + usize::from(self.is_sign(at + 1, &['.']));
        let second = self.until(after)?;
        self.month(second)?;
        let (end, next) = self.date(second, language)?;
        Some((
            Some(PartialDate::month_of(end.year(), first)?),
            End::On(end),
            next,
        ))
    }
}

/// Finds the first period of a line. Two dates win over one date alone, wherever they are.
///
/// A number that only looks like a year, such as the one in "2,300 stars" or "NOM-035-2018", is not a date.
#[must_use]
pub fn find(line: &str, language: Language) -> Option<Period> {
    let tokens = Tokens::of(line);
    let mut alone = None;
    let mut at = 0;
    while at < tokens.all.len() {
        let joined = at > 0
            && tokens.touch(at - 1)
            && !tokens.is_sign(at - 1, &['(', '[', '|', ',', '·', '•', ':', '–', '—']);
        let found = (!joined)
            .then(|| {
                tokens
                    .shared_year(at, language)
                    .or_else(|| tokens.finished(at, language))
                    .or_else(|| tokens.period(at, language))
            })
            .flatten();
        let Some((start, end, next)) = found else {
            at += 1;
            continue;
        };
        let glued = tokens.touch(next - 1)
            && match tokens.get(next) {
                Some(Token::Sign(sign)) => matches!(sign, '%' | '$' | '-' | '/'),
                Some(_) => true,
                None => false,
            };
        let backwards =
            matches!((start, end), (Some(start), End::On(end)) if start.order(end).is_gt());
        if glued || backwards {
            at += 1;
            continue;
        }
        let mut from = tokens.all[at].1.start;
        let mut to = tokens.all[next - 1].1.end;
        if at > 0 && tokens.is_sign(at - 1, &['(', '[']) && tokens.is_sign(next, &[')', ']']) {
            from = tokens.all[at - 1].1.start;
            to = tokens.all[next].1.end;
        }
        let period = Period {
            start,
            end,
            at: from..to,
        };
        if period.start.is_some() && period.end != End::Unknown {
            return Some(period);
        }
        alone.get_or_insert(period);
        at = next;
    }
    alone
}

/// Reads a field that has only one date, as "2021-09", "Sep 2021" or "2021-09-05T00:00:00Z".
pub(crate) fn alone(text: &str, language: Language) -> Option<PartialDate> {
    let text = text.trim();
    let date = text.split_once('T').map_or(text, |(date, _)| date);
    if let Ok(date) = date.parse() {
        return Some(date);
    }
    let period = find(text, language)?;
    match (period.start, period.end) {
        (Some(date), End::Unknown) | (None, End::On(date)) if period.at == (0..text.len()) => {
            Some(date)
        }
        _ => None,
    }
}

/// Whether a field says only that something has not ended.
pub(crate) fn is_current(text: &str) -> bool {
    let tokens = Tokens::of(text);
    tokens.current(0) == Some(tokens.all.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(line: &str, language: Language) -> Option<(String, Option<String>, &str)> {
        find(line, language).map(|period| {
            (
                period
                    .start
                    .map_or_else(String::new, |date| date.to_string()),
                Option::<String>::from(period.end),
                &line[period.at],
            )
        })
    }

    #[test]
    fn a_period_is_read_in_the_forms_that_people_use() {
        use Language::{En, Es};
        for (line, language, start, end) in [
            ("Sep 2023 - Present", En, "2023-09", Some("current")),
            (
                "Oct. 2020 – Aug. 2023 | Remote",
                En,
                "2020-10",
                Some("2023-08"),
            ),
            ("nov. 2022 — actual", Es, "2022-11", Some("current")),
            (
                "noviembre 2022 – actualidad",
                Es,
                "2022-11",
                Some("current"),
            ),
            (
                "Agosto de 2021 a Julio de 2026",
                Es,
                "2021-08",
                Some("2026-07"),
            ),
            ("2019 a la fecha", Es, "2019", Some("current")),
            ("08/2023 a la fecha", Es, "2023-08", Some("current")),
            ("08/2021 - 07/2026", Es, "2021-08", Some("2026-07")),
            ("(Ago 2023 - Presente)", Es, "2023-08", Some("current")),
            ("2019-2021", En, "2019", Some("2021")),
            ("2019-03 - 2021-04", En, "2019-03", Some("2021-04")),
            ("Since 2022", En, "2022", Some("current")),
            ("Desde marzo de 2020", Es, "2020-03", Some("current")),
            ("Desde 2015 hasta 2018", Es, "2015", Some("2018")),
            ("From May 2017 to June 2018", En, "2017-05", Some("2018-06")),
            ("Aug - Dec 2025", En, "2025-08", Some("2025-12")),
            ("Sep '21 – Nov '22", En, "2021-09", Some("2022-11")),
            (
                "1 de agosto de 2021 al 15 de mayo de 2022",
                Es,
                "2021-08",
                Some("2022-05"),
            ),
            ("15/08/2021 - 03/04/2022", Es, "2021-08", Some("2022-04")),
            (
                "March 5, 2021 to April 2, 2022",
                En,
                "2021-03",
                Some("2022-04"),
            ),
            ("Enero 2025 / A la fecha", Es, "2025-01", Some("current")),
            ("2013 / 2017", Es, "2013", Some("2017")),
            ("(2024)", Es, "2024", None),
            ("Graduated 2017", En, "", Some("2017")),
            ("Expected graduation: May 2027", En, "", Some("2027-05")),
            ("Egresada en junio de 2017", Es, "", Some("2017-06")),
            ("Titulada en 2015, 2010 - 2014", Es, "2010", Some("2014")),
        ] {
            let found = read(line, language).unwrap_or_else(|| panic!("no date in {line}"));
            assert_eq!(
                (found.0.as_str(), found.1.as_deref()),
                (start, end),
                "{line}"
            );
        }
    }

    #[test]
    fn a_day_that_can_be_a_month_leaves_only_the_year() {
        let found = read("03/04/2022 - 15/08/2023", Language::En).expect("a period");
        assert_eq!(
            (found.0.as_str(), found.1.as_deref()),
            ("2022", Some("2023-08"))
        );
    }

    #[test]
    fn the_words_around_a_period_stay_outside() {
        let line = "Senior engineer, Larkfield (Sep 2023 - Present), Austin";
        let found = read(line, Language::En).expect("a period");
        assert_eq!(found.2, "(Sep 2023 - Present)");
    }

    #[test]
    fn a_number_that_is_not_a_date_is_left_alone() {
        for line in [
            "Command line tool with 2,300 stars",
            "Cumplí la NOM-035-2018 en 3 plantas",
            "+52 722 555 2019x",
            "Subió 2019% en ventas",
            "Reduced claims from 14% to 5%",
            "Mayo Clinic",
            "mar y sol",
        ] {
            assert_eq!(read(line, Language::Es), None, "{line}");
        }
    }

    #[test]
    fn an_end_before_the_start_is_not_a_period() {
        assert_eq!(
            read("2021 - 2019", Language::En).map(|found| found.1),
            Some(None)
        );
    }
}
