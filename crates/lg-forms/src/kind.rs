//! What a question of a form asks. The rules are data, in `kinds.toml`.

use std::sync::LazyLock;

use lg_core::text::{Phrase, PhraseError, Word, words};
use serde::{Deserialize, Serialize};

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
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Question {
    /// The visible name of the field.
    pub label: String,
    /// The help text next to it.
    pub description: String,
    /// The texts of the options.
    pub options: Vec<String>,
    /// How it is answered.
    pub input: Input,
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
    WorkAuthorization,
    Sponsorship,
    WorkAuthorizationNoSponsorship,
    WorkStatus,
    Citizenship,
    LivesIn,
    Onsite,
    Relocation,
    Travel,
    Transport,
    Schedule,
    JobType,
    StartDate,
    NoticePeriod,
    ExpectedSalary,
    CurrentSalary,
    SalaryAccepted,
    LanguageLevel,
    EducationLevel,
    EducationHas,
    School,
    GraduationDate,
    YearsExperience,
    HasExperience,
    DescribeExperience,
    License,
    SecurityClearance,
    CurrentEmployer,
    CurrentTitle,
    WorkedHere,
    AppliedHere,
    RelativeHere,
    Referral,
    HeardFrom,
    NonCompete,
    OtherJob,
    WhyCompany,
    WhyChange,
    AboutYou,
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
    /// The app does not know what it asks.
    Unknown,
}

/// Reads what each question of a form asks. The order matters, because some questions only continue the one before.
#[must_use]
pub fn read_form(questions: &[Question]) -> Vec<Asks> {
    let mut before = Asks::Unknown;
    questions
        .iter()
        .map(|question| {
            let asks = match (RULES.read(question), before) {
                // "If yes, please explain" after a question about a disability is about the disability.
                (Asks::FollowUp, Asks::Yours(group)) => Asks::Yours(group),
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesFile {
    work: Vec<String>,
    yours: Vec<GroupFile>,
    follow_up: Vec<String>,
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
    input: Option<Input>,
}

struct Rule<T> {
    asks: T,
    any: Vec<Phrase>,
    pairs: Vec<(Phrase, Phrase)>,
    options: Vec<Phrase>,
    unless: Vec<Phrase>,
    input: Option<Input>,
    /// With more options than this, the help text does not decide.
    most_options: Option<usize>,
}

struct Rules {
    yours: Vec<Rule<Yours>>,
    follow_up: Vec<Phrase>,
    kinds: Vec<Rule<Kind>>,
}

fn phrases(texts: &[String]) -> Result<Vec<Phrase>, PhraseError> {
    texts.iter().map(|text| Phrase::parse(text)).collect()
}

fn matches(phrases: &[Phrase], words: &[Word]) -> bool {
    phrases.iter().any(|phrase| phrase.find(words).is_some())
}

impl Rules {
    fn read_data(text: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let file: RulesFile = toml::from_str(text)?;
        let work = phrases(&file.work)?;
        let yours = file
            .yours
            .into_iter()
            .map(|group| {
                let mut unless = phrases(&group.unless)?;
                if group.unless_work {
                    unless.extend(work.iter().cloned());
                }
                Ok(Rule {
                    asks: group.group,
                    any: phrases(&group.any)?,
                    pairs: Vec::new(),
                    options: phrases(&group.options)?,
                    unless,
                    input: None,
                    most_options: group.most_options,
                })
            })
            .collect::<Result<_, PhraseError>>()?;
        let kinds = file
            .kind
            .into_iter()
            .map(|kind| {
                Ok(Rule {
                    asks: kind.name,
                    any: phrases(&kind.any)?,
                    pairs: kind
                        .pairs
                        .iter()
                        .map(|(one, other)| Ok((Phrase::parse(one)?, Phrase::parse(other)?)))
                        .collect::<Result<_, PhraseError>>()?,
                    options: phrases(&kind.options)?,
                    unless: phrases(&kind.unless)?,
                    input: kind.input,
                    most_options: None,
                })
            })
            .collect::<Result<_, PhraseError>>()?;
        Ok(Self {
            yours,
            follow_up: phrases(&file.follow_up)?,
            kinds,
        })
    }

    fn read(&self, question: &Question) -> Asks {
        let label = words(&question.label);
        let description = words(&question.description);
        let options: Vec<Vec<Word>> = question
            .options
            .iter()
            .map(|option| words(option))
            .collect();
        let yours = self.yours.iter().find(|rule| {
            let reads_help = rule.most_options.is_none_or(|most| options.len() <= most);
            rule.matches(&label, &options, question.input)
                || (reads_help && rule.matches(&description, &[], question.input))
        });
        if let Some(rule) = yours {
            return Asks::Yours(rule.asks);
        }
        if matches(&self.follow_up, &label) {
            return Asks::FollowUp;
        }
        self.kinds
            .iter()
            .find(|rule| rule.matches(&label, &options, question.input))
            .map_or(Asks::Unknown, |rule| Asks::Known(rule.asks))
    }
}

impl<T> Rule<T> {
    fn matches(&self, text: &[Word], options: &[Vec<Word>], input: Input) -> bool {
        let is_named = matches(&self.any, text)
            || self
                .pairs
                .iter()
                .any(|(one, other)| one.find(text).is_some() && other.find(text).is_some());
        self.input.is_none_or(|expected| expected == input)
            && (is_named || options.iter().any(|option| matches(&self.options, option)))
            && !matches(&self.unless, text)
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
}
