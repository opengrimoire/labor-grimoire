//! Answers that the person gave, and how each one is written in a field.

use jiff::civil::Date;
use lg_core::language::Language;
use lg_core::letter::Paragraph;
use lg_core::profile::Id;
use lg_core::text::{comparable, is_same};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::form::same_question;
use crate::kind::{Input, Kind, Question};

/// The most letters of an answer.
pub const LONGEST_ANSWER: usize = 10_000;
/// The most answers that the library keeps.
const MOST_ANSWERS: usize = 5_000;
/// The most paragraphs that the library keeps.
const MOST_PARAGRAPHS: usize = 200;
/// The largest amount of a salary, in cents.
const MOST_MONEY: u64 = 1_000_000_000 * CENTS;
/// The cents of one unit of a currency.
const CENTS: u64 = 100;
/// The longest notice, in days.
const LONGEST_NOTICE: u16 = 366;

/// The time that a salary pays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[expect(missing_docs, reason = "the names say it")]
pub enum Period {
    Hour,
    Day,
    Week,
    /// Two weeks, or half a month.
    Fortnight,
    Month,
    Year,
}

/// Whether a salary includes the taxes that the person pays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    /// Before taxes.
    Gross,
    /// What the person receives.
    Net,
}

/// What the person answers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "snake_case", deny_unknown_fields)]
pub enum Value {
    /// A text.
    Text {
        /// The text.
        text: String,
    },
    /// The options that the person chose, as the form writes them.
    Options {
        /// Their texts.
        options: Vec<String>,
    },
    /// A box that is on or off.
    Checked {
        /// Whether it is on.
        checked: bool,
    },
    /// A salary. It is never converted to another period or currency.
    Salary {
        /// The amount in cents, because a wage for an hour can have them.
        cents: u64,
        /// The currency as three letters of ISO 4217.
        currency: String,
        /// The time that it pays.
        period: Period,
        /// Before or after taxes.
        basis: Basis,
    },
    /// A day.
    Day {
        /// The day.
        day: Date,
    },
    /// The time that the person needs before the first day.
    Notice {
        /// The days. None of them means now.
        days: u16,
    },
}

/// What goes in a field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "as", rename_all = "snake_case")]
pub enum Written {
    /// A text to write.
    Text {
        /// The text.
        text: String,
    },
    /// The options to choose, by their position.
    Options {
        /// The positions.
        options: Vec<usize>,
    },
    /// A box.
    Checked {
        /// Whether it is on.
        checked: bool,
    },
    /// The file with the CV of this application.
    Cv,
    /// The file with the letter of this application.
    Letter,
}

/// Why an answer cannot be kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum AnswerError {
    /// The answer has nothing.
    #[error("the answer is empty")]
    Empty,
    /// The answer is longer than the limit.
    #[error("the answer has more than {LONGEST_ANSWER} letters")]
    TooLong,
    /// The library is full.
    #[error("the library is full")]
    TooMany,
    /// The answer does not fit the question.
    #[error("the answer does not fit the question")]
    Unfit,
    /// Only the person answers this question, on the page.
    #[error("the app does not keep an answer to this question")]
    Yours,
}

const MONTHS_ES: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];
const MONTHS_EN: [&str; 12] = [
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

/// The words that say that a box is on or off, in both languages.
fn yes_or_no(yes: bool, language: Language) -> &'static str {
    match (yes, language) {
        (true, Language::Es) => "Sí",
        (true, Language::En) => "Yes",
        (false, _) => "No",
    }
}

fn day_text(day: Date, language: Language) -> String {
    let month = usize::try_from(day.month() - 1).unwrap_or_default();
    match language {
        Language::Es => format!("{} de {} de {}", day.day(), MONTHS_ES[month], day.year()),
        Language::En => format!("{} {}, {}", MONTHS_EN[month], day.day(), day.year()),
    }
}

fn notice_text(days: u16, language: Language) -> String {
    let (count, es, en) = match days {
        0 => {
            return match language {
                Language::Es => "De inmediato",
                Language::En => "Immediately",
            }
            .to_owned();
        }
        days if days % 7 == 0 => (days / 7, ["semana", "semanas"], ["week", "weeks"]),
        days => (days, ["día", "días"], ["day", "days"]),
    };
    let form = usize::from(count != 1);
    match language {
        Language::Es => format!("{count} {}", es[form]),
        Language::En => format!("{count} {}", en[form]),
    }
}

fn salary_text(
    cents: u64,
    currency: &str,
    period: Period,
    basis: Basis,
    language: Language,
) -> String {
    let period = match (period, language) {
        (Period::Hour, Language::Es) => "por hora",
        (Period::Hour, Language::En) => "per hour",
        (Period::Day, Language::Es) => "por día",
        (Period::Day, Language::En) => "per day",
        (Period::Week, Language::Es) => "a la semana",
        (Period::Week, Language::En) => "per week",
        (Period::Fortnight, Language::Es) => "a la quincena",
        (Period::Fortnight, Language::En) => "every two weeks",
        (Period::Month, Language::Es) => "al mes",
        (Period::Month, Language::En) => "per month",
        (Period::Year, Language::Es) => "al año",
        (Period::Year, Language::En) => "per year",
    };
    let basis = match (basis, language) {
        (Basis::Gross, Language::Es) => "bruto",
        (Basis::Gross, Language::En) => "gross",
        (Basis::Net, Language::Es) => "neto",
        (Basis::Net, Language::En) => "net",
    };
    format!("{} {currency} {period}, {basis}", money(cents))
}

/// An amount with a comma for each thousand, as in Mexico and the United States, and with cents when it has them.
fn money(cents: u64) -> String {
    let whole = grouped(cents / CENTS);
    match cents % CENTS {
        0 => whole,
        rest => format!("{whole}.{rest:02}"),
    }
}

/// A number with a comma for each thousand, as in Mexico and the United States.
fn grouped(number: u64) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

impl Value {
    /// The answer as a text that a person reads.
    #[must_use]
    pub fn text(&self, language: Language) -> String {
        match self {
            Self::Text { text } => text.clone(),
            Self::Options { options } => options.join(", "),
            Self::Checked { checked } => yes_or_no(*checked, language).to_owned(),
            Self::Salary {
                cents,
                currency,
                period,
                basis,
            } => salary_text(*cents, currency, *period, *basis, language),
            Self::Day { day } => day_text(*day, language),
            Self::Notice { days } => notice_text(*days, language),
        }
    }

    /// Whether the answer says the same for a question with other words. A yes to one question can be a no to the next
    /// one of the same kind, and an option belongs to its own list.
    #[must_use]
    pub const fn stands_alone(&self) -> bool {
        match self {
            Self::Text { .. } | Self::Salary { .. } | Self::Day { .. } | Self::Notice { .. } => {
                true
            }
            Self::Options { .. } | Self::Checked { .. } => false,
        }
    }

    /// What the answer writes in a field, or nothing when it does not fit there.
    #[must_use]
    pub fn write(&self, question: &Question, language: Language) -> Option<Written> {
        match (question.input, self) {
            (Input::File, _) => None,
            (Input::Checkbox, Self::Checked { checked }) => {
                Some(Written::Checked { checked: *checked })
            }
            (Input::Checkbox, _) | (_, Self::Checked { .. }) => None,
            (Input::Date, Self::Day { day }) => Some(Written::Text {
                text: day.to_string(),
            }),
            (Input::Date, _) => None,
            (_, Self::Options { options }) => choose(options, question),
            _ => write_text(&self.text(language), question),
        }
    }

    /// Checks an answer that the interface or a page sends.
    ///
    /// # Errors
    ///
    /// Fails if it is empty, too long, or not possible.
    pub fn check(&self) -> Result<(), AnswerError> {
        let letters = match self {
            Self::Text { text } => {
                if text.trim().is_empty() {
                    return Err(AnswerError::Empty);
                }
                text.chars().count()
            }
            Self::Options { options } => {
                if options.is_empty() {
                    return Err(AnswerError::Empty);
                }
                options.iter().map(|option| option.chars().count()).sum()
            }
            Self::Salary {
                cents, currency, ..
            } => {
                let is_currency =
                    currency.len() == 3 && currency.bytes().all(|sign| sign.is_ascii_uppercase());
                if !is_currency || *cents == 0 || *cents > MOST_MONEY {
                    return Err(AnswerError::Unfit);
                }
                0
            }
            Self::Notice { days } if *days > LONGEST_NOTICE => return Err(AnswerError::Unfit),
            Self::Checked { .. } | Self::Day { .. } | Self::Notice { .. } => 0,
        };
        if letters > LONGEST_ANSWER {
            return Err(AnswerError::TooLong);
        }
        Ok(())
    }
}

/// Writes a text in a field. In a list of options it has to be one of them, and the nearest one is never chosen.
pub(crate) fn write_text(text: &str, question: &Question) -> Option<Written> {
    if question.options.is_empty() {
        return Some(Written::Text {
            text: text.to_owned(),
        });
    }
    choose(std::slice::from_ref(&text), question)
}

/// Finds each text in the options of a question. It gives nothing when one is missing or is there twice.
fn choose<T: AsRef<str>>(texts: &[T], question: &Question) -> Option<Written> {
    if question.input != Input::Choices && texts.len() != 1 {
        return None;
    }
    let options: Vec<String> = question.options.iter().map(|one| comparable(one)).collect();
    let options = texts
        .iter()
        .map(|text| {
            let text = comparable(text.as_ref());
            let mut same = options
                .iter()
                .enumerate()
                .filter(|(_, option)| **option == text)
                .map(|(index, _)| index);
            same.next().filter(|_| same.next().is_none())
        })
        .collect::<Option<Vec<usize>>>()?;
    Some(Written::Options { options })
}

/// An answer that the person can use again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Saved {
    /// Its name in the library.
    pub id: Id,
    /// What the question asks.
    pub kind: Kind,
    /// The only country that it is for, as two letters of ISO 3166.
    #[serde(default)]
    pub country: Option<String>,
    /// The question that it answered.
    pub question: Question,
    /// The answer.
    pub value: Value,
    /// The day of the answer.
    pub on: Date,
    /// The text of the profile that this is a part of, such as the whole name for a first name. When the profile says
    /// something else, the answer is old.
    #[serde(default)]
    pub part_of: Option<String>,
}

impl Saved {
    fn is_for(&self, kind: Kind, country: Option<&str>) -> bool {
        self.kind == kind && self.country.as_deref() == country
    }
}

/// What the person wrote once for many applications.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Library {
    /// The oldest one is first.
    pub answers: Vec<Saved>,
    /// The paragraphs for letters. The oldest one is first.
    pub paragraphs: Vec<Paragraph>,
}

impl Library {
    /// The answer with a name.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&Saved> {
        self.answers.iter().find(|saved| saved.id == id)
    }

    /// The answer to exactly this question.
    #[must_use]
    pub fn same(&self, kind: Kind, country: Option<&str>, question: &Question) -> Option<&Saved> {
        let mut same = self
            .answers
            .iter()
            .filter(|saved| saved.is_for(kind, country));
        let key = same_question(question);
        same.rfind(|saved| same_question(&saved.question) == key)
    }

    /// The answers to other questions of the kind in the same country, the newest first.
    pub fn others(&self, kind: Kind, country: Option<&str>) -> impl Iterator<Item = &Saved> {
        self.answers
            .iter()
            .rev()
            .filter(move |saved| saved.is_for(kind, country))
    }

    /// Keeps an answer, and gives its name. A question has one answer in each country, so the new one takes the name of
    /// the old one, and every application that uses it gets the new one.
    ///
    /// # Errors
    ///
    /// Fails if the answer cannot be kept, or if the library is full.
    pub fn keep(&mut self, mut saved: Saved) -> Result<Id, AnswerError> {
        saved.value.check()?;
        let old = self
            .same(saved.kind, saved.country.as_deref(), &saved.question)
            .cloned();
        if let Some(old) = old {
            saved.id.clone_from(&old.id);
            if saved == old {
                return Ok(old.id);
            }
            self.answers.retain(|one| one.id != old.id);
        }
        if self.answers.len() >= MOST_ANSWERS {
            return Err(AnswerError::TooMany);
        }
        let id = saved.id.clone();
        self.answers.push(saved);
        Ok(id)
    }

    /// Forgets an answer or a paragraph. Gives whether it was there.
    pub fn forget(&mut self, id: &str) -> bool {
        let before = (self.answers.len(), self.paragraphs.len());
        self.answers.retain(|saved| saved.id != id);
        self.paragraphs.retain(|one| one.id != id);
        (self.answers.len(), self.paragraphs.len()) != before
    }

    /// The paragraph with a name.
    #[must_use]
    pub fn paragraph(&self, id: &str) -> Option<&Paragraph> {
        self.paragraphs.iter().find(|one| one.id == id)
    }

    /// Keeps a paragraph, and gives its name. One that is there already with the same words stays alone.
    ///
    /// # Errors
    ///
    /// Fails if it has no words, it does not belong to a place that keeps paragraphs, or the library is full.
    pub fn keep_paragraph(&mut self, new: Paragraph) -> Result<Id, AnswerError> {
        if !new.place.is_kept() {
            return Err(AnswerError::Unfit);
        }
        if new.words.is_empty() {
            return Err(AnswerError::Empty);
        }
        if let Some(old) = self.paragraphs.iter_mut().find(|one| one.id == new.id) {
            if old.words != new.words {
                *old = new.clone();
            }
            return Ok(new.id);
        }
        let is_same = |one: &&Paragraph| {
            one.place == new.place
                && new.words.iter().all(|(language, text)| {
                    let old = one.words.get(language);
                    old.is_some_and(|old| is_same(old, text))
                })
        };
        if let Some(same) = self.paragraphs.iter().find(is_same) {
            return Ok(same.id.clone());
        }
        if self.paragraphs.len() >= MOST_PARAGRAPHS {
            return Err(AnswerError::TooMany);
        }
        let id = new.id.clone();
        self.paragraphs.push(new);
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use lg_core::language::Words;
    use lg_core::letter::Place;

    use super::*;

    fn choice(options: &[&str]) -> Question {
        Question {
            label: "Status".to_owned(),
            options: options.iter().map(|&option| option.to_owned()).collect(),
            input: Input::Choice,
            ..Question::default()
        }
    }

    fn salary() -> Value {
        Value::Salary {
            cents: 2_500_000,
            currency: "MXN".to_owned(),
            period: Period::Month,
            basis: Basis::Net,
        }
    }

    #[test]
    fn a_salary_shows_its_cents_only_when_it_has_some() {
        let hourly = |cents| Value::Salary {
            cents,
            currency: "USD".to_owned(),
            period: Period::Hour,
            basis: Basis::Gross,
        };
        assert!(hourly(1750).text(Language::En).starts_with("17.50 USD"));
        assert!(hourly(1705).text(Language::En).starts_with("17.05 USD"));
        assert!(hourly(1700).text(Language::En).starts_with("17 USD"));
    }

    #[test]
    fn a_salary_always_says_its_currency_period_and_taxes() {
        let question = Question::default();
        assert_eq!(
            salary().write(&question, Language::Es),
            Some(Written::Text {
                text: "25,000 MXN al mes, neto".to_owned()
            })
        );
        assert_eq!(salary().text(Language::En), "25,000 MXN per month, net");
    }

    #[test]
    fn a_time_before_the_first_day_reads_well() {
        for (days, es, en) in [
            (0, "De inmediato", "Immediately"),
            (1, "1 día", "1 day"),
            (7, "1 semana", "1 week"),
            (14, "2 semanas", "2 weeks"),
            (30, "30 días", "30 days"),
        ] {
            let notice = Value::Notice { days };
            assert_eq!(notice.text(Language::Es), es);
            assert_eq!(notice.text(Language::En), en);
        }
        let day = Value::Day {
            day: Date::constant(2027, 1, 15),
        };
        assert_eq!(day.text(Language::Es), "15 de enero de 2027");
        assert_eq!(day.text(Language::En), "January 15, 2027");
    }

    #[test]
    fn only_an_option_with_the_same_words_is_chosen() {
        let answer = |text: &str| Value::Text {
            text: text.to_owned(),
        };
        let form = choice(&["Yes, I am authorized", "No", "México"]);
        let write = |value: &Value| value.write(&form, Language::En);
        assert_eq!(write(&answer("Yes")), None);
        assert_eq!(
            write(&answer("mexico")),
            Some(Written::Options { options: vec![2] })
        );
        let twice = choice(&["Other", "other"]);
        assert_eq!(answer("Other").write(&twice, Language::En), None);
        assert_eq!(salary().write(&form, Language::En), None);
    }

    #[test]
    fn a_field_with_one_option_does_not_take_two() {
        let answer = Value::Options {
            options: vec!["Morning".to_owned(), "Night".to_owned()],
        };
        let mut shifts = choice(&["Night", "Evening", "Morning"]);
        assert_eq!(answer.write(&shifts, Language::En), None);
        shifts.input = Input::Choices;
        assert_eq!(
            answer.write(&shifts, Language::En),
            Some(Written::Options {
                options: vec![2, 0]
            })
        );
    }

    #[test]
    fn a_new_answer_to_the_same_question_keeps_the_name_of_the_old_one() {
        let saved = |id: &str, label: &str, country: Option<&str>| Saved {
            id: id.to_owned(),
            kind: Kind::ExpectedSalary,
            country: country.map(str::to_owned),
            question: Question {
                label: label.to_owned(),
                ..Question::default()
            },
            value: salary(),
            on: Date::constant(2026, 1, 1),
            part_of: None,
        };
        let mut library = Library::default();
        let keep = |library: &mut Library, saved| library.keep(saved).unwrap();
        assert_eq!(
            keep(&mut library, saved("a", "Expected salary", Some("MX"))),
            "a"
        );
        assert_eq!(
            keep(&mut library, saved("b", "Expected salary", Some("US"))),
            "b"
        );
        assert_eq!(
            keep(&mut library, saved("c", "Desired salary", Some("MX"))),
            "c"
        );
        assert_eq!(
            keep(&mut library, saved("d", "expected  SALARY", Some("MX"))),
            "a"
        );
        assert_eq!(library.answers.len(), 3);
        assert!(library.forget("a"));
        assert!(!library.forget("a"));
    }

    #[test]
    fn a_paragraph_with_the_same_words_is_kept_once() {
        let paragraph = |id: &str, place, text: &str| Paragraph {
            id: id.to_owned(),
            place,
            words: Words::one(Language::En, text),
            on: Date::constant(2026, 1, 1),
        };
        let mut library = Library::default();
        let mut keep = |new| library.keep_paragraph(new);
        let first = paragraph("p1", Place::Opening, "I bake bread.");
        assert_eq!(keep(first), Ok("p1".to_owned()));
        let same = paragraph("p2", Place::Opening, "I bake  bread.");
        assert_eq!(keep(same), Ok("p1".to_owned()));
        let other_place = paragraph("p3", Place::Closing, "I bake bread.");
        assert_eq!(keep(other_place), Ok("p3".to_owned()));
        let corrected = paragraph("p1", Place::Opening, "I bake cakes.");
        assert_eq!(keep(corrected), Ok("p1".to_owned()));
        let empty = paragraph("p4", Place::Opening, " ");
        assert_eq!(keep(empty), Err(AnswerError::Empty));
        let reason = paragraph("p5", Place::Why, "I live near you.");
        assert_eq!(keep(reason), Err(AnswerError::Unfit));
        let words = |library: &Library, id| library.paragraph(id).map(|one| one.words.clone());
        assert_eq!(
            words(&library, "p1"),
            Some(Words::one(Language::En, "I bake cakes."))
        );
        assert!(library.forget("p1") && !library.forget("p1"));
        assert_eq!(library.paragraphs.len(), 1);
    }

    #[test]
    fn an_answer_that_is_not_possible_is_refused() {
        let money = |cents, currency: &str| Value::Salary {
            cents,
            currency: currency.to_owned(),
            period: Period::Month,
            basis: Basis::Gross,
        };
        let text = |text: String| Value::Text { text };
        assert_eq!(money(0, "MXN").check(), Err(AnswerError::Unfit));
        assert_eq!(money(9, "pesos").check(), Err(AnswerError::Unfit));
        assert_eq!(text(" ".to_owned()).check(), Err(AnswerError::Empty));
        assert_eq!(
            text("a".repeat(LONGEST_ANSWER + 1)).check(),
            Err(AnswerError::TooLong)
        );
        assert_eq!(
            Value::Options { options: vec![] }.check(),
            Err(AnswerError::Empty)
        );
        assert_eq!(salary().check(), Ok(()));
    }
}
