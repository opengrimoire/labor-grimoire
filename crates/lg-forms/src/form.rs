//! The form of one application: its questions, and what the person answered there.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::ops::Range;

use lg_core::country;
use lg_core::language::Language;
use lg_core::profile::Id;
use lg_core::text::comparable;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::answer::Value;
use crate::kind::{Asks, Input, Question, read_form};

/// The most questions of a form.
pub const MOST_QUESTIONS: usize = 300;
/// The most options of a question. A list of countries has about 250.
const MOST_OPTIONS: usize = 1_000;
/// The most letters of a title, a label, a help text and an option.
const LONGEST_SECTION: usize = 300;
const LONGEST_LABEL: usize = 2_000;
const LONGEST_HELP: usize = 5_000;
const LONGEST_OPTION: usize = 500;
/// The most letters of the name of a page. An address can be long.
const LONGEST_NAME: usize = 2_000;
/// The bytes of a hash that name a question.
const KEY_BYTES: usize = 12;

/// Where the questions come from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// Nobody read the form yet, so these are the questions that most forms have.
    #[default]
    Usual,
    /// The public list of questions of Greenhouse.
    Greenhouse,
    /// The page of the form.
    Page,
}

/// What the person answered to one question of this form.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "from", rename_all = "snake_case", deny_unknown_fields)]
pub enum Given {
    /// An answer only for this application.
    Here {
        /// The answer.
        value: Value,
        /// The country that the question was about, when the answer depends on it and the country was known.
        #[serde(default)]
        country: Option<String>,
    },
    /// An answer of the library. When the person corrects it there, it changes here too.
    Library {
        /// Its name.
        id: Id,
    },
}

/// What the person said in the form of an application.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Answers {
    /// The country of the job. Two letters of ISO 3166.
    pub country: Option<String>,
    /// The answers, by the key of the question.
    pub given: BTreeMap<String, Given>,
}

/// The form of an application.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Form {
    /// Where the questions come from.
    pub source: Source,
    /// The questions of a service. The usual ones are not here, because the app has them.
    pub questions: Vec<Question>,
    /// The questions that pages show, in the order in which the person came to them.
    pub pages: Vec<Page>,
    /// What the person said.
    pub answers: Answers,
}

/// A page, a step or a frame of a form.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    /// Its address, or another name that the reader of the page gives.
    pub name: String,
    /// Its questions.
    pub questions: Vec<Question>,
}

/// A form cannot be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum FormError {
    /// It has more questions than the limit.
    #[error("the form has more than {MOST_QUESTIONS} questions")]
    TooMany,
    /// It is not the data of a form.
    #[error("the form cannot be read")]
    Unreadable,
}

/// A question of a form with what it asks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Asked {
    /// Its name in the form.
    pub key: String,
    /// The question.
    pub question: Question,
    /// What it asks.
    pub asks: Asks,
}

impl Form {
    /// Takes all questions that a service sends. They are hostile, so each text has a limit. The answers that the person
    /// gave stay, and each one goes to the same question of the new form.
    ///
    /// # Errors
    ///
    /// Fails if there are too many questions.
    pub fn replace(&mut self, source: Source, questions: Vec<Question>) -> Result<(), FormError> {
        if questions.len() > MOST_QUESTIONS {
            return Err(FormError::TooMany);
        }
        self.questions = questions.into_iter().map(limited).collect();
        self.pages.clear();
        self.source = source;
        Ok(())
    }

    /// Takes the questions of one page, with the same limits and care, and gives their places in the whole form. The
    /// other pages stay. The steps of a form can share one address, so a page takes the place of the last one with its
    /// name only when both have a question in common. When there are too many questions, the oldest pages go first.
    ///
    /// # Errors
    ///
    /// Fails if the page alone has too many questions. The form is as before.
    pub fn read_page(
        &mut self,
        name: &str,
        questions: Vec<Question>,
    ) -> Result<Range<usize>, FormError> {
        if questions.len() > MOST_QUESTIONS {
            return Err(FormError::TooMany);
        }
        if questions.is_empty() {
            return Ok(0..0);
        }
        let page = Page {
            name: name.chars().take(LONGEST_NAME).collect(),
            questions: questions.into_iter().map(limited).collect(),
        };
        let own: HashSet<String> = page.questions.iter().map(same_question).collect();
        let mut pages = self.pages.clone();
        let place = pages.iter().position(|other| {
            other.name == page.name
                && other
                    .questions
                    .iter()
                    .any(|question| own.contains(&same_question(question)))
        });
        let mut place = place.unwrap_or(pages.len());
        let end = pages.len().min(place + 1);
        pages.splice(place..end, [page]);
        let count =
            |pages: &[Page]| -> usize { pages.iter().map(|page| page.questions.len()).sum() };
        while count(&pages) > MOST_QUESTIONS {
            let oldest = usize::from(place == 0);
            pages.remove(oldest);
            place -= usize::from(oldest < place);
        }
        let start = count(&pages[..place]);
        let range = start..start + pages[place].questions.len();
        self.pages = pages;
        // The page is what the person fills, so it wins over what a service said.
        self.questions.clear();
        self.source = Source::Page;
        Ok(range)
    }

    /// Takes out the pages with this name that have one of these questions. The answers of the person stay, and without
    /// any page the form has the usual questions again.
    pub fn forget_page(&mut self, name: &str, keys: &[String]) {
        let name: String = name.chars().take(LONGEST_NAME).collect();
        // The key of a question can also have the one before it or a number.
        let own: HashSet<&str> = keys.iter().flat_map(|key| key.split('-')).collect();
        self.pages.retain(|page| {
            page.name != name
                || !page
                    .questions
                    .iter()
                    .any(|question| own.contains(same_question(question).as_str()))
        });
        if self.pages.is_empty() && self.questions.is_empty() {
            self.source = Source::Usual;
        }
    }

    /// The questions with what each one asks. `abroad` is the country of the job when the person lives in another one,
    /// because then most forms ask for the permission to work there.
    #[must_use]
    pub fn asked(&self, language: Language, abroad: Option<&str>) -> Vec<Asked> {
        if self.source == Source::Usual {
            ask(usual(language, abroad))
        } else {
            let pages = self.pages.iter().flat_map(|page| &page.questions);
            ask(self.questions.iter().chain(pages).cloned().collect())
        }
    }
}

/// Reads what each question asks and gives it a key.
fn ask(questions: Vec<Question>) -> Vec<Asked> {
    let asks = read_form(&questions);
    let mut before = String::new();
    let mut times: HashMap<String, u32> = HashMap::new();
    questions
        .into_iter()
        .zip(asks)
        .map(|(question, asks)| {
            let own = same_question(&question);
            // Several questions of a form can say "If yes, please explain".
            let mut key = if asks == Asks::FollowUp {
                format!("{before}-{own}")
            } else {
                before.clone_from(&own);
                own
            };
            let times = times.entry(key.clone()).or_default();
            *times += 1;
            if *times > 1 {
                let _ = write!(key, "-{times}");
            }
            Asked {
                key,
                question,
                asks,
            }
        })
        .collect()
}

/// A name for everything that a question says. Two questions with the same one have the same answer. The help text and
/// the options are a part of it, because "Expected salary" can ask for a month in one form and for a year in another.
#[must_use]
pub fn same_question(question: &Question) -> String {
    let mut hash = Sha256::new();
    let texts = [&question.section, &question.label, &question.description];
    for text in texts.into_iter().chain(&question.options) {
        let text = comparable(text);
        hash.update(text.len().to_le_bytes());
        hash.update(text);
    }
    hash.update(format!("{:?}", question.input));
    hash.finalize()[..KEY_BYTES]
        .iter()
        .fold(String::new(), |mut key, byte| {
            let _ = write!(key, "{byte:02x}");
            key
        })
}

/// Cuts what is too long, and says so.
fn limited(question: Question) -> Question {
    let mut is_cut = question.is_cut || question.options.len() > MOST_OPTIONS;
    let mut cut = |text: String, most: usize| match text.char_indices().nth(most) {
        Some((end, _)) => {
            is_cut = true;
            text[..end].to_owned()
        }
        None => text,
    };
    Question {
        section: cut(question.section, LONGEST_SECTION),
        label: cut(question.label, LONGEST_LABEL),
        description: cut(question.description, LONGEST_HELP),
        options: question
            .options
            .into_iter()
            .take(MOST_OPTIONS)
            .map(|option| cut(option, LONGEST_OPTION))
            .collect(),
        input: question.input,
        is_required: question.is_required,
        is_cut,
    }
}

/// The questions that most forms have. They go through the same rules as the ones of a page.
#[must_use]
pub fn usual(language: Language, abroad: Option<&str>) -> Vec<Question> {
    let texts = match language {
        Language::Es => [
            "Nombre completo",
            "Correo electrónico",
            "Teléfono",
            "Lugar de residencia",
            "Currículum",
            "Pretensión salarial",
            "¿Cuándo puedes empezar?",
        ],
        Language::En => [
            "Full name",
            "Email",
            "Phone",
            "Current location",
            "Resume",
            "Expected salary",
            "When can you start?",
        ],
    };
    let mut questions: Vec<Question> = texts
        .into_iter()
        .enumerate()
        .map(|(index, label)| Question {
            label: label.to_owned(),
            input: if index == 4 { Input::File } else { Input::Text },
            ..Question::default()
        })
        .collect();
    questions.push(Question {
        label: "LinkedIn".to_owned(),
        is_required: false,
        ..Question::default()
    });
    if let Some(name) = abroad.and_then(|code| country::name(code, language)) {
        let (label, yes) = match language {
            Language::Es => (format!("¿Tienes permiso para trabajar en {name}?"), "Sí"),
            Language::En => (format!("Are you authorized to work in {name}?"), "Yes"),
        };
        questions.push(Question {
            label,
            options: vec![yes.to_owned(), "No".to_owned()],
            input: Input::Choice,
            ..Question::default()
        });
    }
    questions
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kind::Kind;

    fn question(label: &str) -> Question {
        Question {
            label: label.to_owned(),
            ..Question::default()
        }
    }

    #[test]
    fn the_rules_know_every_usual_question() {
        for language in Language::ALL {
            let kinds: Vec<Asks> = Form::default()
                .asked(language, Some("US"))
                .into_iter()
                .map(|asked| asked.asks)
                .collect();
            let expected = [
                Kind::FullName,
                Kind::Email,
                Kind::Phone,
                Kind::Location,
                Kind::CvFile,
                Kind::ExpectedSalary,
                Kind::StartDate,
                Kind::Linkedin,
                Kind::WorkPermission,
            ];
            assert_eq!(kinds, expected.map(Asks::Known), "{language:?}");
        }
    }

    #[test]
    fn the_key_has_everything_that_changes_the_answer() {
        let base = question("Expected salary");
        let same = question("EXPECTED  salary:");
        assert_eq!(same_question(&base), same_question(&same));
        let with = |change: fn(&mut Question)| {
            let mut other = base.clone();
            change(&mut other);
            same_question(&other)
        };
        for other in [
            with(|question| question.section = "Expectations".to_owned()),
            with(|question| question.description = "Per year, in USD".to_owned()),
            with(|question| question.options = vec!["Under 20,000".to_owned()]),
            with(|question| question.input = Input::LongText),
        ] {
            assert_ne!(other, same_question(&base));
        }
        assert_eq!(
            with(|question| question.is_required = false),
            same_question(&base)
        );
    }

    #[test]
    fn equal_questions_of_a_form_have_different_keys() {
        let mut form = Form::default();
        let follow_up = "If yes, please explain";
        let labels = [
            "Are you willing to travel?",
            follow_up,
            "Do you have your own car?",
            follow_up,
            "Do you have your own car?",
        ];
        form.read_page("", labels.map(question).to_vec()).unwrap();
        let keys: std::collections::BTreeSet<String> = form
            .asked(Language::En, None)
            .into_iter()
            .map(|asked| asked.key)
            .collect();
        assert_eq!(keys.len(), 5);
    }

    #[test]
    fn a_text_without_its_end_is_not_recognized() {
        let mut form = Form::default();
        let phone = question("Phone");
        let long = Question {
            description: format!("{} bank account", "a ".repeat(LONGEST_HELP)),
            ..phone.clone()
        };
        form.read_page("", vec![phone.clone(), long]).unwrap();
        let asked = form.asked(Language::En, None);
        assert_eq!(asked[0].asks, Asks::Known(Kind::Phone));
        assert_eq!(asked[1].asks, Asks::Unknown);
        let many = vec![phone; MOST_QUESTIONS + 1];
        let too_many = FormError::TooMany;
        assert_eq!(
            form.replace(Source::Greenhouse, many.clone()),
            Err(too_many)
        );
        assert_eq!(form.read_page("", many), Err(too_many));
    }

    #[test]
    fn the_pages_of_a_form_join() {
        let mut form = Form::default();
        form.replace(Source::Greenhouse, vec![question("Phone")])
            .unwrap();
        let mut read = |name, labels: &[&'static str]| {
            let questions = labels.iter().map(|label| question(label)).collect();
            let places = form.read_page(name, questions).unwrap();
            let asked = form.asked(Language::En, None);
            let labels: Vec<_> = asked.into_iter().map(|one| one.question.label).collect();
            (places, labels.join(", "))
        };
        let all = |places, labels: &str| (places, labels.to_owned());
        assert_eq!(read("a", &["Email", "City"]), all(0..2, "Email, City"));
        // The next step has the same address.
        assert_eq!(read("a", &["Salary"]), all(2..3, "Email, City, Salary"));
        assert_eq!(
            read("b", &["Email"]),
            all(3..4, "Email, City, Salary, Email")
        );
        // A question that appears after an answer.
        assert_eq!(
            read("a", &["Email", "Visa"]),
            all(0..2, "Email, Visa, Salary, Email")
        );
        assert_eq!(read("b", &[]), all(0..0, "Email, Visa, Salary, Email"));
    }

    #[test]
    fn a_page_goes_away_and_the_oldest_one_makes_room() {
        let mut form = Form::default();
        let page = |label: &'static str, count: usize| vec![question(label); count];
        form.read_page("a", page("Email", 1)).unwrap();
        form.read_page("a", page("Salary", 1)).unwrap();
        let places = form.read_page("b", page("Phone", MOST_QUESTIONS - 1));
        assert_eq!(places, Ok(1..MOST_QUESTIONS));
        // The first page is the one that is read again, so the other one goes.
        assert_eq!(form.read_page("a", page("Salary", 2)), Ok(0..2));
        assert_eq!(form.pages.len(), 1);

        let key = format!("{}-2", same_question(&question("Salary")));
        let before = form.clone();
        form.forget_page("b", std::slice::from_ref(&key));
        form.forget_page("a", &[same_question(&question("Email"))]);
        assert_eq!(form, before);
        form.forget_page("a", &[key]);
        assert_eq!(form, Form::default());
    }
}
