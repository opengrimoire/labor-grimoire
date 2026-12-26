//! A saved job: what its posting says, as the person corrected it, and the changes that they can ask for.
//!
//! The text of the posting never changes after it is saved, because each requirement is a place in it.

use std::collections::BTreeSet;
use std::ops::Range;

use jiff::civil::Date;
use lg_core::change::{ChangeError, check_ids};
use lg_core::language::Language;
use lg_core::profile::Id;
use lg_core::text::regular;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::address::address;
use crate::header::{Header, header};
use crate::plan::{Decision, Length, Plan, Side};
use crate::requirement::{
    LONGEST_POSTING, Requirement, Weight, condition_of, requirements, words_at,
};

/// The most requirements of a job. A posting with more is not one posting.
const MOST_REQUIREMENTS: usize = 500;
/// The most things that the person can name as the answer to one requirement.
const MOST_ANSWERS: usize = 100;
/// The most letters of a field, such as the title.
const LONGEST_FIELD: usize = 300;
/// The most letters of a requirement that the person selects.
const LONGEST_REQUIREMENT: usize = 600;
/// How many of the first lines the person can choose from.
const FIRST_LINES: usize = 6;
/// The most letters of one of them.
const LONGEST_LINE: usize = 80;

/// Why a text cannot be a posting.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PostingError {
    /// It has no words.
    #[error("the text has no words")]
    Empty,
    /// It is longer than [`LONGEST_POSTING`].
    #[error("the text is longer than a posting")]
    TooLong,
}

/// Something that the posting asks, with its name and what the person decided about it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    /// It is unique in the job, and stays when others come or go.
    pub id: Id,
    /// What the posting asks.
    #[serde(flatten)]
    pub requirement: Requirement,
    /// Whether it counts. The person can say that it does not.
    pub relevant: bool,
    /// The person looked at it: they marked it, or decided something about it. Until then it is a proposal.
    #[serde(default)]
    pub is_confirmed: bool,
    /// What the person says that answers it, by the names of the profile. An empty list says that nothing does. Without
    /// one, the app proposes.
    #[serde(default)]
    pub answers: Option<BTreeSet<Id>>,
}

/// The fields of a job. An empty text is unknown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct About {
    /// The name of the job.
    pub title: String,
    /// Who offers it.
    pub company: String,
    /// Where it is.
    pub place: String,
    /// The pay, with the words of the posting or of the person.
    pub salary: String,
    /// The kind of contract.
    pub contract: String,
    /// The day when it was published.
    pub posted: Option<Date>,
    /// Where the person applies, as [`address`](crate::address::address) writes it.
    #[serde(default)]
    pub address: String,
    /// The language of the posting, which is the first choice for the documents.
    pub language: Language,
}

/// What is known about a job.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Job {
    /// Its fields.
    pub about: About,
    /// What the posting asks, in the order of its text.
    pub requirements: Vec<Asked>,
    /// What the person decided about the CV.
    pub plan: Plan,
}

/// A field with words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Field {
    /// The name of the job.
    Title,
    /// Who offers it.
    Company,
    /// Where it is.
    Place,
    /// The pay.
    Salary,
    /// The kind of contract.
    Contract,
}

/// One change that the person asks for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "change", rename_all = "snake_case", deny_unknown_fields)]
pub enum JobChange {
    /// Writes a field.
    Write {
        /// Which one.
        field: Field,
        /// The new text. An empty one is unknown.
        text: String,
    },
    /// Writes where the person applies.
    WriteAddress {
        /// A page or an email address. An empty text is unknown.
        text: String,
    },
    /// Writes the day when it was published.
    WritePosted {
        /// The day, or nothing when it is unknown.
        date: Option<Date>,
    },
    /// Chooses the language of the posting.
    ChooseLanguage {
        /// The language.
        language: Language,
    },
    /// Adds the words that the person selected as a requirement.
    AddRequirement {
        /// Its new name.
        id: Id,
        /// Where the selection starts, in units of UTF-16 as an interface counts them.
        start: usize,
        /// Where it ends.
        end: usize,
    },
    /// Says how much the employer wants a requirement.
    Weigh {
        /// The requirement.
        id: Id,
        /// How much.
        weight: Weight,
    },
    /// Says whether a requirement counts.
    Count {
        /// The requirement.
        id: Id,
        /// Whether it counts.
        relevant: bool,
    },
    /// Says what answers a requirement.
    Answer {
        /// The requirement.
        id: Id,
        /// The facts and entries that answer it. An empty list says that nothing does, and without one the app proposes.
        answers: Option<BTreeSet<Id>>,
    },
    /// Adds something of the profile to what answers a requirement now, also when the app proposed the rest.
    AddAnswer {
        /// The requirement.
        id: Id,
        /// The fact or the entry.
        answer: Id,
    },
    /// Takes something away from what answers a requirement now, also when the app proposed it.
    DropAnswer {
        /// The requirement.
        id: Id,
        /// The fact or the entry.
        answer: Id,
    },
    /// Says whether a fact, an entry or an introduction is in the CV.
    Decide {
        /// Its name in the profile.
        id: Id,
        /// What the person wants.
        decision: Decision,
    },
    /// Moves a line of the CV by one place inside its job or section.
    Move {
        /// The line.
        id: Id,
        /// To which side.
        by: Side,
        /// All lines of that job or section, in the order that the person sees.
        among: Vec<Id>,
    },
    /// Chooses the language of the CV.
    ChooseCvLanguage {
        /// The language, or nothing for the one of the posting.
        language: Option<Language>,
    },
    /// Chooses how long the CV may be.
    ChooseLength {
        /// The most pages.
        length: Length,
    },
}

/// Writes a pasted text as it is saved.
///
/// # Errors
///
/// Fails if the text has no words, or if it is longer than a posting.
pub fn posting(text: &str) -> Result<String, PostingError> {
    let posting = regular(text);
    if posting.len() > LONGEST_POSTING {
        return Err(PostingError::TooLong);
    }
    if !posting.contains(char::is_alphanumeric) {
        return Err(PostingError::Empty);
    }
    Ok(posting)
}

/// The first lines of a posting that can be a title, a company or a place. A long one keeps its first words.
#[must_use]
pub fn first_lines(posting: &str) -> Vec<String> {
    posting
        .lines()
        .map(str::trim)
        .filter(|line| line.contains(char::is_alphanumeric))
        .take(FIRST_LINES)
        .map(first_words)
        .collect()
}

/// What a person can choose from the first lines for an empty field: each line, and then its parts when signs separate
/// them, as in "Northfield Cold Storage - Columbus, OH".
#[must_use]
pub fn offered(posting: &str) -> Vec<String> {
    let mut offers: Vec<String> = Vec::new();
    for line in first_lines(posting) {
        let parts: Vec<String> = parts_of(&line)
            .filter(|part| part.contains(char::is_alphanumeric))
            .map(str::to_owned)
            .collect();
        for offer in std::iter::once(line).chain(parts) {
            if !offers.contains(&offer) {
                offers.push(offer);
            }
        }
    }
    offers
}

/// A dash separates only with a space on both sides, because "Coca-Cola" is one name.
fn parts_of(line: &str) -> impl Iterator<Item = &str> {
    line.split(['|', '·', '•'])
        .flat_map(|part| part.split(" - "))
        .flat_map(|part| part.split(" – "))
        .flat_map(|part| part.split(" — "))
        .map(str::trim)
}

fn first_words(line: &str) -> String {
    let mut short = String::new();
    let mut letters = 0;
    for word in line.split_whitespace() {
        letters += word.chars().count() + 1;
        if letters > LONGEST_LINE + 1 && !short.is_empty() {
            break;
        }
        if !short.is_empty() {
            short.push(' ');
        }
        short.push_str(word);
    }
    short.chars().take(LONGEST_LINE).collect()
}

/// Gives each requirement its name.
#[must_use]
pub fn named(requirements: Vec<Requirement>) -> Vec<Asked> {
    let numbered = (1..).zip(requirements);
    numbered
        .map(|(number, requirement)| Asked {
            id: format!("q{number}"),
            requirement,
            relevant: true,
            is_confirmed: false,
            answers: None,
        })
        .collect()
}

impl Job {
    /// Reads a posting that [`posting`] wrote. It happens once, and later the person corrects the result.
    #[must_use]
    pub fn read(posting: &str, today: Date) -> Self {
        let Header {
            title,
            company,
            place,
            salary,
            contract,
            posted,
            language,
        } = header(posting, today);
        let mut requirements = requirements(posting);
        requirements.truncate(MOST_REQUIREMENTS);
        Self {
            about: About {
                title: title.unwrap_or_default(),
                company: company.unwrap_or_default(),
                place: place.unwrap_or_default(),
                salary: salary.unwrap_or_default(),
                contract: contract.unwrap_or_default(),
                posted,
                address: String::new(),
                language,
            },
            requirements: named(requirements),
            plan: Plan::default(),
        }
    }

    /// The requirements that count.
    pub fn relevant(&self) -> impl Iterator<Item = &Asked> {
        self.requirements.iter().filter(|asked| asked.relevant)
    }

    /// The job after a list of changes. This one stays as it is, so a change that fails has no effect.
    ///
    /// `answers` gives what answers a requirement of a job, with the proposals of the app. The person adds to that and
    /// takes from it.
    ///
    /// # Errors
    ///
    /// Fails if one of the changes cannot happen.
    pub fn changed(
        &self,
        posting: &str,
        changes: &[JobChange],
        answers: impl Fn(&Self, &Id) -> BTreeSet<Id>,
    ) -> Result<Self, ChangeError> {
        let mut next = self.clone();
        for change in changes {
            next.apply(posting, change, &answers)?;
        }
        check_ids(next.requirements.iter().map(|asked| &asked.id))?;
        next.plan.check()?;
        Ok(next)
    }

    fn apply(
        &mut self,
        posting: &str,
        change: &JobChange,
        answers_now: impl Fn(&Self, &Id) -> BTreeSet<Id>,
    ) -> Result<(), ChangeError> {
        match change {
            JobChange::Write { field, text } => *self.field(*field) = one_line(text)?,
            JobChange::WriteAddress { text } if text.trim().is_empty() => {
                self.about.address.clear();
            }
            JobChange::WriteAddress { text } => {
                self.about.address = address(text).ok_or(ChangeError::Unfit)?;
            }
            JobChange::WritePosted { date } => self.about.posted = *date,
            JobChange::ChooseLanguage { language } => self.about.language = *language,
            JobChange::AddRequirement { id, start, end } => {
                self.add(posting, id, *start..*end)?;
            }
            JobChange::Weigh { id, weight } => self.decided(id)?.requirement.weight = *weight,
            JobChange::Count { id, relevant } => self.decided(id)?.relevant = *relevant,
            JobChange::Answer { id, answers } => self.answered(id, answers.clone())?,
            JobChange::AddAnswer { id, answer } => {
                let mut answers = answers_now(self, id);
                answers.insert(answer.clone());
                self.answered(id, Some(answers))?;
            }
            JobChange::DropAnswer { id, answer } => {
                let mut answers = answers_now(self, id);
                answers.remove(answer);
                self.answered(id, Some(answers))?;
            }
            JobChange::Decide { id, decision } => self.plan.decide(id, *decision),
            JobChange::Move { id, by, among } => self.plan.shift(id, *by, among)?,
            JobChange::ChooseCvLanguage { language } => self.plan.language = *language,
            JobChange::ChooseLength { length } => self.plan.length = *length,
        }
        Ok(())
    }

    fn field(&mut self, field: Field) -> &mut String {
        match field {
            Field::Title => &mut self.about.title,
            Field::Company => &mut self.about.company,
            Field::Place => &mut self.about.place,
            Field::Salary => &mut self.about.salary,
            Field::Contract => &mut self.about.contract,
        }
    }

    /// A requirement that the person decides about now.
    fn decided(&mut self, id: &Id) -> Result<&mut Asked, ChangeError> {
        let asked = self
            .requirements
            .iter_mut()
            .find(|asked| asked.id == *id)
            .ok_or_else(|| ChangeError::Unknown(id.clone()))?;
        asked.is_confirmed = true;
        Ok(asked)
    }

    fn answered(&mut self, id: &Id, answers: Option<BTreeSet<Id>>) -> Result<(), ChangeError> {
        let names = answers.iter().flatten();
        if names.clone().count() > MOST_ANSWERS {
            return Err(ChangeError::TooMany);
        }
        check_ids(names)?;
        self.decided(id)?.answers = answers;
        Ok(())
    }

    /// Adds the whole words of a selection. A place that is already a requirement counts again.
    fn add(&mut self, posting: &str, id: &Id, selection: Range<usize>) -> Result<(), ChangeError> {
        let place = whole_words(posting, in_bytes(posting, &selection)?)?;
        if posting[place.clone()].chars().count() > LONGEST_REQUIREMENT {
            return Err(ChangeError::TooLong);
        }
        let known = self
            .requirements
            .iter_mut()
            .find(|asked| asked.requirement.place == place);
        if let Some(asked) = known {
            asked.relevant = true;
            asked.is_confirmed = true;
            return Ok(());
        }
        if self.requirements.len() >= MOST_REQUIREMENTS {
            return Err(ChangeError::TooMany);
        }
        let at = self
            .requirements
            .partition_point(|asked| asked.requirement.place.start <= place.start);
        self.requirements.insert(
            at,
            Asked {
                id: id.clone(),
                requirement: Requirement {
                    condition: condition_of(&posting[place.clone()]),
                    place,
                    weight: Weight::Required,
                },
                relevant: true,
                is_confirmed: true,
                answers: None,
            },
        );
        Ok(())
    }
}

/// A field is one line within the limit.
fn one_line(text: &str) -> Result<String, ChangeError> {
    let text = regular(text)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if text.chars().count() > LONGEST_FIELD {
        return Err(ChangeError::TooLong);
    }
    Ok(text)
}

/// Turns a range of UTF-16 units into one of bytes. It fails outside of the text or in the middle of a sign.
fn in_bytes(text: &str, range: &Range<usize>) -> Result<Range<usize>, ChangeError> {
    let mut units = 0;
    let mut ends = [None, None];
    for (place, letter) in text
        .char_indices()
        .map(|(place, letter)| (place, Some(letter)))
        .chain([(text.len(), None)])
    {
        for (end, wanted) in ends.iter_mut().zip([range.start, range.end]) {
            if units == wanted {
                *end = Some(place);
            }
        }
        units += letter.map_or(0, char::len_utf16);
    }
    match ends {
        [Some(start), Some(end)] if start <= end => Ok(start..end),
        _ => Err(ChangeError::Unfit),
    }
}

/// The words that a range touches, complete. People often start or end a selection inside a word.
fn whole_words(text: &str, range: Range<usize>) -> Result<Range<usize>, ChangeError> {
    let from = text[..range.start].rfind('\n').map_or(0, |line| line + 1);
    let to = text[range.end..]
        .find('\n')
        .map_or(text.len(), |line| range.end + line);
    let words: Vec<_> = words_at(text, from..to)
        .into_iter()
        .filter(|word| word.place.start < range.end && word.place.end > range.start)
        .collect();
    match (words.first(), words.last()) {
        (Some(first), Some(last)) => Ok(first.place.start..last.place.end),
        _ => Err(ChangeError::Empty),
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    const POSTING: &str = "Cocinero de línea 👩‍🍳\nGrupo Nube\nPuebla\n\nRequisitos:\n- 2 años de experiencia en cocina\n- Manejo de cuchillos\n";

    impl Job {
        /// The job after changes that need nothing of the profile.
        fn after(&self, posting: &str, changes: &[JobChange]) -> Result<Self, ChangeError> {
            self.changed(posting, changes, |_, _| BTreeSet::new())
        }
    }

    fn shift(id: &str, by: Side, among: &[&str]) -> JobChange {
        JobChange::Move {
            id: id.to_owned(),
            by,
            among: among.iter().map(|id| (*id).to_owned()).collect(),
        }
    }

    fn read() -> (String, Job) {
        let text = posting(POSTING).expect("a posting");
        let job = Job::read(&text, date(2026, 5, 4));
        (text, job)
    }

    fn words(text: &str, job: &Job) -> Vec<(String, String)> {
        job.requirements
            .iter()
            .map(|asked| (asked.id.clone(), asked.requirement.words(text).to_owned()))
            .collect()
    }

    #[test]
    fn the_address_is_a_page_or_an_email_address() {
        let (text, job) = read();
        let write = |text: &str| JobChange::WriteAddress {
            text: text.to_owned(),
        };
        let known = job
            .after(&text, &[write(" rh@tienda.example ")])
            .expect("an address");
        assert_eq!(known.about.address, "mailto:rh@tienda.example");
        for refused in ["Puebla", "javascript:alert(1)"] {
            assert_eq!(
                known.after(&text, &[write(refused)]),
                Err(ChangeError::Unfit)
            );
        }
        assert_eq!(known.after(&text, &[write(" ")]).as_ref(), Ok(&job));
        // Stored data can have no address.
        let mut stored = serde_json::to_value(&job).expect("JSON");
        let about = stored["about"].as_object_mut().expect("the fields");
        assert!(about.remove("address").is_some());
        assert_eq!(serde_json::from_value::<Job>(stored).expect("a job"), job);
    }

    /// The selection of some words, as an interface counts it.
    fn select(text: &str, id: &str, words: &str) -> JobChange {
        let place = text.find(words).expect("words of the text");
        let start = text[..place].encode_utf16().count();
        JobChange::AddRequirement {
            id: id.to_owned(),
            start,
            end: start + words.encode_utf16().count(),
        }
    }

    #[test]
    fn a_posting_becomes_a_job_with_names_for_its_requirements() {
        let (text, job) = read();
        assert_eq!(job.about.title, "Cocinero de línea");
        assert_eq!(job.about.company, "Grupo Nube");
        assert_eq!(job.about.salary, "");
        assert_eq!(
            words(&text, &job),
            [
                (
                    "q1".to_owned(),
                    "2 años de experiencia en cocina".to_owned()
                ),
                ("q2".to_owned(), "Manejo de cuchillos".to_owned()),
            ]
        );
    }

    #[test]
    fn a_text_that_cannot_be_a_posting_is_refused() {
        assert_eq!(posting(" \n\u{200b}--"), Err(PostingError::Empty));
        let long = "a ".repeat(LONGEST_POSTING);
        assert_eq!(posting(&long), Err(PostingError::TooLong));
    }

    #[test]
    fn a_selection_after_an_emoji_takes_the_right_whole_words() {
        let (text, job) = read();
        // The ends are inside of two words.
        let next = job
            .after(&text, &[select(&text, "n1", "nea 👩")])
            .expect("a requirement");
        assert_eq!(
            words(&text, &next)[0],
            ("n1".to_owned(), "línea".to_owned())
        );
        let next = next
            .after(&text, &[select(&text, "n2", "ejo de cuchi")])
            .expect("a known requirement");
        assert_eq!(next.requirements.len(), 3);
    }

    #[test]
    fn a_selection_that_makes_no_sense_changes_nothing() {
        let (text, job) = read();
        let units = text.encode_utf16().count();
        let emoji = text[..text.find('👩').expect("the emoji")]
            .encode_utf16()
            .count();
        for (start, end, error) in [
            (0, units + 1, ChangeError::Unfit),
            (5, 2, ChangeError::Unfit),
            // Inside of the emoji.
            (0, emoji + 1, ChangeError::Unfit),
            (emoji, emoji + 2, ChangeError::Empty),
        ] {
            let change = JobChange::AddRequirement {
                id: "n1".to_owned(),
                start,
                end,
            };
            assert_eq!(job.after(&text, &[change]), Err(error), "{start}..{end}");
        }
    }

    #[test]
    fn a_requirement_that_does_not_count_stays_and_can_come_back() {
        let (text, job) = read();
        let count = |relevant| JobChange::Count {
            id: "q2".to_owned(),
            relevant,
        };
        let without = job.after(&text, &[count(false)]).expect("a mark");
        assert_eq!(without.requirements.len(), 2);
        assert_eq!(without.relevant().count(), 1);
        let back = without.after(&text, &[count(true)]).expect("no mark");
        assert_eq!(back.relevant().count(), 2);
        // The person looked at it.
        assert!(back.requirements[1].is_confirmed && !job.requirements[1].is_confirmed);
        let again = without
            .after(&text, &[select(&text, "n1", "Manejo de cuchillos")])
            .expect("the same words");
        assert_eq!(again.relevant().count(), 2);
    }

    #[test]
    fn a_field_is_one_line_and_can_be_empty() {
        let (text, job) = read();
        let write = |text: &str| JobChange::Write {
            field: Field::Company,
            text: text.to_owned(),
        };
        let next = job
            .after(&text, &[write(" Casa\n  Nube Norte ")])
            .expect("a name");
        assert_eq!(next.about.company, "Casa Nube Norte");
        assert_eq!(
            job.after(&text, &[write("")])
                .expect("nothing")
                .about
                .company,
            ""
        );
        assert_eq!(
            job.after(&text, &[write(&"a".repeat(301))]),
            Err(ChangeError::TooLong)
        );
    }

    #[test]
    fn the_last_decision_about_a_line_wins() {
        let (text, job) = read();
        let decide = |decision| JobChange::Decide {
            id: "f1".to_owned(),
            decision,
        };
        let kept = job
            .after(&text, &[decide(Decision::LeaveOut), decide(Decision::Keep)])
            .expect("a decision");
        assert!(kept.plan.keep.contains("f1") && kept.plan.leave_out.is_empty());
        assert_eq!(kept.after(&text, &[decide(Decision::Automatic)]), Ok(job));
    }

    #[test]
    fn a_job_of_the_last_version_opens() {
        let old = r#"{ "id": "q1", "place": { "start": 0, "end": 8 }, "condition": null, "weight": "required", "relevant": true }"#;
        let asked: Asked = serde_json::from_str(old).expect("a requirement");
        assert_eq!((asked.is_confirmed, asked.answers), (false, None));
    }

    #[test]
    fn a_line_with_the_company_and_its_place_offers_both() {
        let offers = offered(
            "Receiving Supervisor\nNorthfield Cold Storage - Columbus, OH\nCoca-Cola | Puebla\n",
        );
        assert_eq!(
            offers,
            [
                "Receiving Supervisor",
                "Northfield Cold Storage - Columbus, OH",
                "Northfield Cold Storage",
                "Columbus, OH",
                "Coca-Cola | Puebla",
                "Coca-Cola",
                "Puebla"
            ]
        );
    }

    #[test]
    fn lines_of_another_section_keep_their_order() {
        let (text, job) = read();
        let next = job
            .after(
                &text,
                &[
                    shift("b", Side::Up, &["a", "b"]),
                    shift("c", Side::Down, &["c", "d"]),
                ],
            )
            .expect("an order");
        assert_eq!(next.plan.order, ["b", "a", "d", "c"]);
        assert!(
            job.after(&text, &[shift("a", Side::Down, &["a", "a"])])
                .is_err()
        );
        assert_eq!(
            job.after(&text, &[shift("z", Side::Down, &["a", "b"])]),
            Err(ChangeError::Unknown("z".to_owned()))
        );
        assert_eq!(
            job.after(&text, &[shift("a", Side::Up, &["a", "not a name"])]),
            Err(ChangeError::Name("not a name".to_owned()))
        );
    }

    #[test]
    fn two_fast_moves_of_a_line_are_two_places() {
        let (text, job) = read();
        // The second one comes before the page shows the first one.
        let down = shift("a", Side::Down, &["a", "b", "c", "d"]);
        let next = job
            .after(&text, &[down.clone(), down.clone()])
            .expect("an order");
        assert_eq!(next.plan.order, ["b", "c", "a", "d"]);
        let end = next
            .after(&text, &[down.clone(), down.clone(), down])
            .expect("the same order");
        assert_eq!(end.plan.order, ["b", "c", "d", "a"]);
        let same = job.after(&text, &[shift("a", Side::Up, &["a", "b"])]);
        assert_eq!(same, Ok(job));
    }

    #[test]
    fn an_answer_joins_the_ones_that_are_there_now() {
        let (text, job) = read();
        let proposed = |job: &Job, id: &Id| {
            let asked = job.requirements.iter().find(|asked| asked.id == *id);
            asked
                .and_then(|asked| asked.answers.clone())
                .unwrap_or_else(|| ["p1".to_owned(), "p2".to_owned()].into())
        };
        let add = |answer: &str| JobChange::AddAnswer {
            id: "q1".to_owned(),
            answer: answer.to_owned(),
        };
        let drop = |answer: &str| JobChange::DropAnswer {
            id: "q1".to_owned(),
            answer: answer.to_owned(),
        };
        let answers = |changes: &[JobChange]| {
            let next = job
                .changed(&text, changes, proposed)
                .expect("the answers of the person");
            next.requirements[0].answers.clone().expect("own answers")
        };
        assert_eq!(
            answers(&[drop("p1"), drop("p2"), add("f1"), add("f2")]),
            ["f1".to_owned(), "f2".to_owned()].into()
        );
        // Without any answer, the person says that nothing answers it.
        assert!(answers(&[drop("p1"), drop("p2")]).is_empty());
        assert_eq!(
            job.changed(
                &text,
                &[JobChange::AddAnswer {
                    id: "q9".to_owned(),
                    answer: "f1".to_owned(),
                }],
                proposed
            ),
            Err(ChangeError::Unknown("q9".to_owned()))
        );
    }

    #[test]
    fn a_hostile_posting_is_read_in_little_time() {
        // Each word can start a salary, or each line can be a field.
        for shape in ["9, ", "a\n"] {
            let text = shape.repeat(LONGEST_POSTING / shape.len());
            let start = std::time::Instant::now();
            let job = Job::read(&text, date(2026, 5, 4));
            assert!(job.requirements.len() <= MOST_REQUIREMENTS);
            let time = start.elapsed();
            // A program without optimization takes a few seconds, and the rest is for a computer that does something else.
            assert!(time.as_secs() < 20, "{shape:?} took {time:?}");
        }
    }
}
