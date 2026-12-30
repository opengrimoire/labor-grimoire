//! What a question of a form asks. The rules are data, in `kinds.toml`.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use lg_core::text::{Phrase, PhraseError, Word, words};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// How a field is answered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Input {
    /// One line of text.
    #[default]
    Text,
    /// Several lines of text.
    LongText,
    /// One of several options.
    Choice,
    /// Any number of several options.
    Choices,
    /// A box that is on or off.
    Checkbox,
    /// A date.
    Date,
    /// A file.
    File,
}

/// A question of a form, as the page shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Question {
    /// The title above the group of fields that it is in.
    pub section: String,
    /// The visible name of the field.
    pub label: String,
    /// The help text next to it.
    pub description: String,
    /// The texts of the options.
    pub options: Vec<String>,
    /// How it is answered.
    pub input: Input,
    /// Whether the form needs an answer. It does when the page does not say.
    pub is_required: bool,
    /// A text or the list of options was too long, so a part of it is not here.
    pub is_cut: bool,
}

impl Default for Question {
    fn default() -> Self {
        Self {
            section: String::new(),
            label: String::new(),
            description: String::new(),
            options: Vec::new(),
            input: Input::default(),
            is_required: true,
            is_cut: false,
        }
    }
}

/// What a question asks when only the person can answer it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Yours {
    /// A proof that a person fills the form.
    Captcha,
    /// A password, or the creation of an account.
    Password,
    /// A code that was sent to the person.
    Code,
    /// A permission that the person gives.
    Consent,
    /// Something that the person says is true or read.
    Declaration,
    /// A signature.
    Signature,
    /// Convictions, arrests and similar.
    Criminal,
    /// Military service.
    Veteran,
    /// Pregnancy and birth.
    Pregnancy,
    /// A disability, or the help that it needs.
    Disability,
    /// Any other matter of health.
    Health,
    /// The number of an official document.
    IdNumber,
    /// Accounts and debts.
    Bank,
    /// Marriage and partners.
    MaritalStatus,
    /// Children and other people who depend on the person.
    Children,
    /// Sexual orientation.
    Orientation,
    /// Gender, sex and pronouns.
    Gender,
    /// Race, ethnicity and origin.
    Race,
    /// Religion and beliefs.
    Religion,
    /// Unions and parties.
    Membership,
    /// The age or the date of birth. To be of legal age is a normal kind.
    Age,
}

/// What a question asks when the app can remember its answer.
///
/// Questions that rules confuse share one kind. "Are you authorized to work?" and "Do you need sponsorship?" have
/// opposite answers, so an answer to one is only a proposal for the other. See [`Kind::reuse`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[expect(
    missing_docs,
    reason = "the names say it, and `kinds.toml` has the phrases of each one"
)]
pub enum Kind {
    FirstName,
    LastName,
    SecondLastName,
    FullName,
    PreferredName,
    Email,
    Phone,
    StreetAddress,
    City,
    State,
    PostalCode,
    Country,
    Location,
    Linkedin,
    Website,
    CvFile,
    LetterFile,
    LegalAge,
    /// Authorization, sponsorship, work status and citizenship.
    WorkPermission,
    /// To live near, to relocate, and to work at the place of the employer.
    Workplace,
    Travel,
    Transport,
    Schedule,
    JobType,
    /// The first day, and the notice for the current employer.
    StartDate,
    ExpectedSalary,
    CurrentSalary,
    SalaryAccepted,
    LanguageLevel,
    Education,
    Experience,
    License,
    SecurityClearance,
    CurrentEmployer,
    CurrentTitle,
    /// Former work or applications at this employer, and relatives there.
    TiesHere,
    Referral,
    HeardFrom,
    NonCompete,
    OtherJob,
    /// Reasons for this job or a change, and a description of oneself.
    AboutYou,
}

impl Kind {
    /// What the app can do with an answer that the person gave to another question of this kind.
    #[must_use]
    pub fn reuse(self) -> Reuse {
        match self {
            Self::FirstName
            | Self::LastName
            | Self::SecondLastName
            | Self::FullName
            | Self::PreferredName
            | Self::Email
            | Self::Phone
            | Self::StreetAddress
            | Self::City
            | Self::State
            | Self::PostalCode
            | Self::Country
            | Self::Location
            | Self::Linkedin
            | Self::CvFile
            | Self::LetterFile => Reuse::Fills,
            // The answer depends on what the question names: a skill, a license, a place, a language or a company.
            Self::Experience
            | Self::License
            | Self::Education
            | Self::LanguageLevel
            | Self::Workplace
            | Self::AboutYou => Reuse::Nothing,
            Self::Website
            | Self::LegalAge
            | Self::WorkPermission
            | Self::Travel
            | Self::Transport
            | Self::Schedule
            | Self::JobType
            | Self::StartDate
            | Self::ExpectedSalary
            | Self::CurrentSalary
            | Self::SalaryAccepted
            | Self::SecurityClearance
            | Self::CurrentEmployer
            | Self::CurrentTitle
            | Self::TiesHere
            | Self::Referral
            | Self::HeardFrom
            | Self::NonCompete
            | Self::OtherJob => Reuse::Proposes,
        }
    }

    /// Whether an answer can serve another job. These are about one company, or about the salary of one job.
    #[must_use]
    pub const fn is_shared(self) -> bool {
        !matches!(
            self,
            Self::TiesHere | Self::Referral | Self::HeardFrom | Self::SalaryAccepted
        )
    }

    /// Whether the answer is for one country. A permission to work in Mexico is not one for the United States.
    #[must_use]
    pub const fn has_country(self) -> bool {
        matches!(self, Self::WorkPermission | Self::ExpectedSalary)
    }

    /// Whether the question says by itself what it is about, so the title above it changes nothing. "Phone" under
    /// "References" is not the phone of the person, and "Years of experience" under "Work experience" is.
    fn is_about_itself(self) -> bool {
        matches!(
            self,
            Self::CvFile
                | Self::LetterFile
                | Self::Experience
                | Self::Education
                | Self::License
                | Self::LanguageLevel
                | Self::AboutYou
        )
    }
}

/// How far a saved answer goes for another question of the same kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reuse {
    /// Every question of the kind asks the same thing, so the answer can go in the field.
    Fills,
    /// The app shows the answer, and it goes in the field only when the person accepts it.
    Proposes,
    /// The app proposes nothing, and the field stays open.
    Nothing,
}

/// What a question asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "is", content = "kind", rename_all = "snake_case")]
pub enum Asks {
    /// Only the person answers it.
    Yours(Yours),
    /// The app can remember the answer.
    Known(Kind),
    /// It continues the question before it.
    FollowUp,
    /// The app does not know what it asks. It can be a question that only the person answers, so the app treats it
    /// like one: it proposes nothing, sends it to no AI, and saves an answer only when the person asks for it.
    Unknown,
}

/// Reads what each question of a form asks. The order matters, because some questions only continue the one before.
#[must_use]
pub fn read_form(questions: &[Question]) -> Vec<Asks> {
    let mut before = Asks::Unknown;
    questions
        .iter()
        .map(|question| {
            let asks = match (READ.read(question), before) {
                // "If yes, please explain" after a question about a disability is about the disability.
                (Asks::FollowUp, Asks::Yours(group)) => Asks::Yours(group),
                // Nobody knows what it continues, so it can be private too.
                (Asks::FollowUp, Asks::Unknown) => Asks::Unknown,
                (asks, _) => asks,
            };
            if asks != Asks::FollowUp {
                before = asks;
            }
            asks
        })
        .collect()
}

static RULES: LazyLock<Rules> = LazyLock::new(|| {
    Rules::read_data(include_str!("kinds.toml")).expect("a test reads the same rules")
});

/// The most questions that the app remembers. An entry has less than 100 bytes.
const MOST_READ: usize = 20_000;

static READ: LazyLock<AlreadyRead> = LazyLock::new(AlreadyRead::default);

/// What each question asks, by the digest of its texts. The rules never change while the app runs, and the lists of jobs
/// read the same forms again and again.
#[derive(Default)]
struct AlreadyRead(Mutex<HashMap<[u8; 32], Asks>>);

impl AlreadyRead {
    fn read(&self, question: &Question) -> Asks {
        let name = digest(question);
        // The lock is free while the rules read, because a long question takes a moment.
        let known = self.known().get(&name).copied();
        known.unwrap_or_else(|| {
            let asks = RULES.read(question);
            let mut known = self.known();
            if known.len() >= MOST_READ {
                known.clear();
            }
            known.insert(name, asks);
            asks
        })
    }

    /// A thread that failed cannot leave half an entry, so its map is good.
    fn known(&self) -> MutexGuard<'_, HashMap<[u8; 32], Asks>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The digest of everything that the rules look at.
fn digest(question: &Question) -> [u8; 32] {
    let Question {
        section,
        label,
        description,
        options,
        input,
        is_required: _,
        is_cut,
    } = question;
    let mut hash = Sha256::new();
    for text in [section, label, description].into_iter().chain(options) {
        hash.update(text.len().to_le_bytes());
        hash.update(text);
    }
    hash.update(format!("{input:?} {is_cut}"));
    hash.finalize().into()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesFile {
    work: Vec<String>,
    follow_up: Vec<String>,
    somebody_else: Vec<String>,
    elsewhere: Vec<String>,
    fillers: Vec<String>,
    yours: Vec<GroupFile>,
    kind: Vec<KindFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GroupFile {
    group: Yours,
    any: Vec<String>,
    #[serde(default)]
    options: Vec<String>,
    #[serde(default)]
    unless: Vec<String>,
    #[serde(default)]
    unless_work: bool,
    #[serde(default)]
    most_options: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KindFile {
    name: Kind,
    #[serde(default)]
    any: Vec<String>,
    #[serde(default)]
    pairs: Vec<(String, String)>,
    #[serde(default)]
    options: Vec<String>,
    #[serde(default)]
    unless: Vec<String>,
    #[serde(default)]
    inputs: Vec<Input>,
}

/// The rules of a group of questions that only the person answers.
struct PrivateRule {
    group: Yours,
    any: Vec<Phrase>,
    options: Vec<Phrase>,
    unless: Vec<Phrase>,
    /// A question about work that the person did does not match.
    unless_work: bool,
    /// With more options than this, the help text does not decide.
    most_options: Option<usize>,
}

/// The rules of a kind of questions.
struct KindRule {
    kind: Kind,
    any: Vec<Phrase>,
    pairs: Vec<(Phrase, Phrase)>,
    options: Vec<Phrase>,
    unless: Vec<Phrase>,
    inputs: Vec<Input>,
}

struct Rules {
    work: Vec<Phrase>,
    follow_up: Vec<Phrase>,
    /// The field is about another person, such as an emergency contact.
    somebody_else: Vec<Phrase>,
    /// Titles above fields that are not about how to reach the person.
    elsewhere: Vec<Phrase>,
    /// Words that do not change what a field asks.
    fillers: Vec<Phrase>,
    private: Vec<PrivateRule>,
    kinds: Vec<KindRule>,
}

fn phrases(texts: &[String]) -> Result<Vec<Phrase>, PhraseError> {
    texts.iter().map(|text| Phrase::parse(text)).collect()
}

fn matches(phrases: &[Phrase], words: &[Word]) -> bool {
    phrases.iter().any(|phrase| phrase.find(words).is_some())
}

fn places<'a>(phrases: &'a [Phrase], words: &'a [Word]) -> impl Iterator<Item = Range<usize>> {
    phrases.iter().flat_map(|phrase| phrase.find_all(words))
}

/// The words of a question.
struct Read {
    label: Vec<Word>,
    description: Vec<Word>,
    options: Vec<Vec<Word>>,
    input: Input,
}

impl Read {
    fn of(question: &Question) -> Self {
        Self {
            label: words(&question.label),
            description: words(&question.description),
            options: question
                .options
                .iter()
                .map(|option| words(option))
                .collect(),
            input: question.input,
        }
    }
}

impl Rules {
    fn read_data(text: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let file: RulesFile = toml::from_str(text)?;
        let private = file
            .yours
            .into_iter()
            .map(|group| {
                Ok(PrivateRule {
                    group: group.group,
                    any: phrases(&group.any)?,
                    options: phrases(&group.options)?,
                    unless: phrases(&group.unless)?,
                    unless_work: group.unless_work,
                    most_options: group.most_options,
                })
            })
            .collect::<Result<_, PhraseError>>()?;
        let kinds = file
            .kind
            .into_iter()
            .map(|kind| {
                Ok(KindRule {
                    kind: kind.name,
                    any: phrases(&kind.any)?,
                    pairs: kind
                        .pairs
                        .iter()
                        .map(|(one, other)| Ok((Phrase::parse(one)?, Phrase::parse(other)?)))
                        .collect::<Result<_, PhraseError>>()?,
                    options: phrases(&kind.options)?,
                    unless: phrases(&kind.unless)?,
                    inputs: kind.inputs,
                })
            })
            .collect::<Result<_, PhraseError>>()?;
        Ok(Self {
            work: phrases(&file.work)?,
            follow_up: phrases(&file.follow_up)?,
            somebody_else: phrases(&file.somebody_else)?,
            elsewhere: phrases(&file.elsewhere)?,
            fillers: phrases(&file.fillers)?,
            private,
            kinds,
        })
    }

    fn read(&self, question: &Question) -> Asks {
        let read = Read::of(question);
        let is_work = matches(&self.work, &read.label);
        let mut is_delicate = false;
        for rule in self.private.iter().filter(|rule| rule.matches(&read)) {
            if !(is_work && rule.unless_work) {
                return Asks::Yours(rule.group);
            }
            is_delicate = true;
        }
        // It names a delicate topic and past work, and the rules cannot tell which one it asks.
        if is_delicate {
            return Asks::Unknown;
        }
        if matches(&self.follow_up, &read.label) {
            return Asks::FollowUp;
        }
        // Nobody read the part that is not here, and it can change what the question asks.
        if question.is_cut {
            return Asks::Unknown;
        }
        let is_elsewhere = matches(&self.elsewhere, &words(&question.section));
        self.kinds
            .iter()
            .filter(|rule| rule.matches(&read))
            .map(|rule| rule.kind)
            .next()
            .filter(|kind| !is_elsewhere || kind.is_about_itself())
            .filter(|kind| kind.reuse() != Reuse::Fills || self.is_only(*kind, &read))
            .map_or(Asks::Unknown, Asks::Known)
    }

    /// Whether the question asks for this fact of the person and nothing else. An answer that goes in the field alone
    /// needs it: "Phone of your last manager" also has the word "phone".
    fn is_only(&self, kind: Kind, read: &Read) -> bool {
        if matches(&self.somebody_else, &read.label)
            || matches(&self.somebody_else, &read.description)
        {
            return false;
        }
        // The name of a field for a file often lists formats and sizes.
        if read.input == Input::File {
            return true;
        }
        let mut is_read = vec![false; read.label.len()];
        let own = self
            .kinds
            .iter()
            .filter(|rule| rule.kind == kind)
            .flat_map(|rule| places(&rule.any, &read.label));
        for place in own.chain(places(&self.fillers, &read.label)) {
            is_read[place].fill(true);
        }
        is_read.into_iter().all(|is_read| is_read)
    }
}

impl PrivateRule {
    fn matches(&self, read: &Read) -> bool {
        let reads_help = self
            .most_options
            .is_none_or(|most| read.options.len() <= most);
        self.is_named(&read.label)
            || (reads_help && self.is_named(&read.description))
            || (!matches(&self.unless, &read.label)
                && read
                    .options
                    .iter()
                    .any(|option| matches(&self.options, option)))
    }

    /// Whether the text names the topic outside of an exception. An exception excuses only its own words, so "Phone
    /// number and bank account" is still about the bank.
    fn is_named(&self, text: &[Word]) -> bool {
        let exceptions: Vec<Range<usize>> = places(&self.unless, text).collect();
        places(&self.any, text).any(|place| {
            exceptions
                .iter()
                .all(|exception| place.end <= exception.start || exception.end <= place.start)
        })
    }
}

impl KindRule {
    fn matches(&self, read: &Read) -> bool {
        let is_named = matches(&self.any, &read.label)
            || self.pairs.iter().any(|(one, other)| {
                one.find(&read.label).is_some() && other.find(&read.label).is_some()
            });
        (self.inputs.is_empty() || self.inputs.contains(&read.input))
            && (is_named
                || read
                    .options
                    .iter()
                    .any(|option| matches(&self.options, option)))
            && !matches(&self.unless, &read.label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rules_can_be_read() {
        if let Err(error) = Rules::read_data(include_str!("kinds.toml")) {
            panic!("{error}");
        }
    }

    #[test]
    fn a_question_that_was_read_before_asks_the_same_again() {
        let read = AlreadyRead::default();
        let question = |label: &str, options: &[&str], is_cut| Question {
            label: label.into(),
            options: options.iter().map(|&option| option.into()).collect(),
            is_cut,
            ..Question::default()
        };
        let all = [
            question("Phone", &[], false),
            question("Phone", &[], true),
            question("Phone", &["Yes", "No"], false),
            question("Phone", &["YesNo"], false),
            question("What is your gender?", &[], false),
        ];
        for _ in 0..2 {
            for question in &all {
                assert_eq!(read.read(question), RULES.read(question), "{question:?}");
            }
        }
        assert_eq!(read.known().len(), all.len());
    }

    #[test]
    fn the_app_does_not_remember_questions_without_end() {
        let read = AlreadyRead::default();
        for number in 0..MOST_READ {
            read.known()
                .insert(Sha256::digest(number.to_le_bytes()).into(), Asks::Unknown);
        }
        let question = Question {
            label: "Phone".into(),
            ..Question::default()
        };
        read.read(&question);
        assert_eq!(read.known().len(), 1);
    }
}
