//! The profile: true facts of one person, each with its wordings and its origin.

use std::cmp::Reverse;
use std::ops::Deref;

use serde::{Deserialize, Serialize};

use crate::date::PartialDate;
use crate::language::{Language, Words};

/// Name of a fact, an entry or an introduction. It is unique in a profile.
pub type Id = String;

/// The person and how to reach them. A document shows only what is here.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Person {
    /// The whole name, as the person writes it.
    pub name: String,
    /// Email address.
    pub email: String,
    /// Phone number, as the person writes it.
    pub phone: String,
    /// City and state.
    pub place: String,
    /// Country as two letters of ISO 3166, or empty.
    pub country: String,
    /// Pages of the person.
    pub links: Vec<Link>,
}

/// A page that shows the work of the person.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    /// What the page is, for example "Portfolio".
    pub label: String,
    /// Address of the page.
    pub url: String,
}

/// The address that opens a page that a person wrote, as "example.com". Only pages have one, and never another kind of
/// address.
#[must_use]
pub fn page_address(url: &str) -> Option<String> {
    let url = url.trim();
    if url.starts_with("https://") || url.starts_with("http://") {
        return Some(url.to_owned());
    }
    (!url.is_empty() && !url.contains(':')).then(|| format!("https://{url}"))
}

/// Whether the person has looked at something that the app read from a file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// The app read it, and nobody looked at it yet. No document uses it.
    Draft,
    /// The person says that it is true.
    #[default]
    Confirmed,
}

/// Where something in the profile comes from.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "from", rename_all = "snake_case")]
pub enum Origin {
    /// The person typed it.
    #[default]
    Typed,
    /// It was read from a file.
    File {
        /// Name of the file.
        name: String,
        /// The words of the file that it comes from, so that the person can compare them.
        words: String,
    },
    /// The person accepted a proposal.
    Proposal,
}

/// A short summary for one direction, such as "administration".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Introduction {
    /// Name inside the profile.
    pub id: Id,
    /// The kind of work that it is for, in the words of the person.
    pub direction: String,
    /// The text.
    pub words: Words,
    /// Whether the person confirmed it.
    #[serde(default)]
    pub state: State,
    /// Where it comes from.
    #[serde(default)]
    pub origin: Origin,
}

/// What an entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    /// Paid work, also an internship or social service.
    Job,
    /// A study with a school.
    Study,
    /// Own or shared work without an employer.
    Project,
    /// A short training.
    Course,
    /// Work without pay.
    Volunteer,
}

/// The end of an entry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(into = "Option<String>", try_from = "Option<String>")]
pub enum End {
    /// The profile does not have it. The app shows this gap and never fills it.
    #[default]
    Unknown,
    /// It has not ended.
    Current,
    /// It ended then.
    On(PartialDate),
}

/// The word that means that an entry has not ended.
const CURRENT: &str = "current";

impl From<End> for Option<String> {
    fn from(end: End) -> Self {
        match end {
            End::Unknown => None,
            End::Current => Some(CURRENT.to_owned()),
            End::On(date) => Some(date.to_string()),
        }
    }
}

impl TryFrom<Option<String>> for End {
    type Error = crate::date::DateError;

    fn try_from(text: Option<String>) -> Result<Self, Self::Error> {
        match text.as_deref() {
            None => Ok(Self::Unknown),
            Some(CURRENT) => Ok(Self::Current),
            Some(date) => Ok(Self::On(date.parse()?)),
        }
    }
}

/// A job, a study or something similar, with what the person did there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// Name inside the profile.
    pub id: Id,
    /// What it is.
    pub kind: EntryKind,
    /// The employer, the school, or the name of a project.
    pub organization: String,
    /// The position, the degree or the title of the course.
    pub role: Words,
    /// City and state.
    #[serde(default)]
    pub place: String,
    /// When it began.
    #[serde(default)]
    pub start: Option<PartialDate>,
    /// When it ended.
    #[serde(default)]
    pub end: End,
    /// What the person did, in the order of the person.
    #[serde(default)]
    pub facts: Vec<Fact>,
    /// Whether the person confirmed the organization, the role and the dates.
    #[serde(default)]
    pub state: State,
    /// Where it comes from.
    #[serde(default)]
    pub origin: Origin,
}

/// Level of a language, as the Common European Framework names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Level {
    /// Beginner.
    A1,
    /// Elementary.
    A2,
    /// Intermediate.
    B1,
    /// Upper intermediate.
    B2,
    /// Advanced.
    C1,
    /// Proficient.
    C2,
    /// First language.
    #[serde(rename = "native")]
    Native,
}

impl Level {
    /// The code of the framework. The first language has none, and the person says it in words.
    #[must_use]
    pub const fn code(self) -> Option<&'static str> {
        match self {
            Self::A1 => Some("A1"),
            Self::A2 => Some("A2"),
            Self::B1 => Some("B1"),
            Self::B2 => Some("B2"),
            Self::C1 => Some("C1"),
            Self::C2 => Some("C2"),
            Self::Native => None,
        }
    }
}

/// What a fact says.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", try_from = "KindFields")]
pub enum FactKind {
    /// Something that the person did.
    #[default]
    Statement,
    /// Something that the person can do or use.
    Skill,
    /// A language that the person speaks.
    Language {
        /// Code of ISO 639: two letters, or three for a language without two, as `nah`.
        language: String,
        /// The level, if the person knows it.
        #[serde(default)]
        level: Option<Level>,
    },
    /// A certificate with its date.
    Certificate {
        /// Who gave it.
        #[serde(default)]
        organization: String,
        /// When it was given.
        #[serde(default)]
        date: Option<PartialDate>,
    },
    /// A permission to do something, such as driving.
    License,
}

/// The fields of every kind of fact, as a file has them next to the other fields of the fact.
#[derive(Default, Deserialize)]
#[serde(default)]
struct KindFields {
    kind: KindName,
    language: Option<String>,
    level: Option<Level>,
    organization: String,
    date: Option<PartialDate>,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum KindName {
    #[default]
    Statement,
    Skill,
    Language,
    Certificate,
    License,
}

impl TryFrom<KindFields> for FactKind {
    type Error = &'static str;

    fn try_from(fields: KindFields) -> Result<Self, Self::Error> {
        Ok(match fields.kind {
            KindName::Statement => Self::Statement,
            KindName::Skill => Self::Skill,
            KindName::Language => Self::Language {
                language: fields.language.ok_or("a language needs its code")?,
                level: fields.level,
            },
            KindName::Certificate => Self::Certificate {
                organization: fields.organization,
                date: fields.date,
            },
            KindName::License => Self::License,
        })
    }
}

/// One true statement. It has one or more wordings, and a document uses one of them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fact {
    /// Name inside the profile.
    pub id: Id,
    /// What it says.
    #[serde(flatten)]
    pub kind: FactKind,
    /// The text.
    pub words: Words,
    /// The person marked it as important.
    #[serde(default)]
    pub starred: bool,
    /// Whether the person confirmed it.
    #[serde(default)]
    pub state: State,
    /// Where it comes from.
    #[serde(default)]
    pub origin: Origin,
}

/// Everything that the app knows about one person.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Profile {
    /// Name of the profile.
    pub id: Id,
    /// Contact details.
    pub person: Person,
    /// Languages of the documents of this person, the usual one first.
    pub languages: Vec<Language>,
    /// Summaries, one for each direction.
    pub introductions: Vec<Introduction>,
    /// Jobs, studies and similar, in the order of the person.
    pub entries: Vec<Entry>,
    /// Facts that belong to the person and not to an entry.
    pub facts: Vec<Fact>,
}

impl Entry {
    /// Orders entries by their last day. What goes on is after everything, and what has no date is before.
    ///
    /// A month that nobody knows counts as the start of its year. Sorting needs a rule that is the same for every
    /// pair, and [`PartialDate::order`] has none for it.
    fn last_time(&self) -> impl Ord + use<> {
        let parts = |date: PartialDate| (date.year(), date.month(), date.day());
        let end = match self.end {
            End::Current => None,
            End::On(date) => Some(date),
            End::Unknown => self.start,
        };
        (
            self.end == End::Current,
            end.map(parts),
            self.start.map(parts),
        )
    }
}

impl Profile {
    /// Every fact, with the entry that it belongs to.
    pub fn all_facts(&self) -> impl Iterator<Item = (Option<&Entry>, &Fact)> {
        self.entries
            .iter()
            .flat_map(|entry| entry.facts.iter().map(move |fact| (Some(entry), fact)))
            .chain(self.facts.iter().map(|fact| (None, fact)))
    }

    /// The entries in the order of a CV. The one that has not ended comes first, and then the one that ended last.
    /// Entries without a date go to the end, and equal ones keep their order.
    #[must_use]
    pub fn newest_first(&self) -> Vec<&Entry> {
        let mut entries: Vec<&Entry> = self.entries.iter().collect();
        entries.sort_by_key(|entry| Reverse(entry.last_time()));
        entries
    }

    /// Finds a fact by its name.
    #[must_use]
    pub fn fact(&self, id: &str) -> Option<&Fact> {
        self.all_facts()
            .map(|(_, fact)| fact)
            .find(|fact| fact.id == id)
    }

    /// The part that the person confirmed. A draft entry disappears with all its facts.
    #[must_use]
    pub fn confirmed(&self) -> Confirmed {
        let is_confirmed = |fact: &&Fact| fact.state == State::Confirmed;
        let kept = |facts: &[Fact]| facts.iter().filter(is_confirmed).cloned().collect();
        Confirmed(Self {
            id: self.id.clone(),
            person: self.person.clone(),
            languages: self.languages.clone(),
            introductions: self
                .introductions
                .iter()
                .filter(|introduction| introduction.state == State::Confirmed)
                .cloned()
                .collect(),
            entries: self
                .entries
                .iter()
                .filter(|entry| entry.state == State::Confirmed)
                .map(|entry| Entry {
                    facts: kept(&entry.facts),
                    ..entry.clone()
                })
                .collect(),
            facts: kept(&self.facts),
        })
    }
}

/// A profile without drafts. Documents, answers and comparisons take this type, so a draft cannot reach them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Confirmed(Profile);

impl Deref for Confirmed {
    type Target = Profile;

    fn deref(&self) -> &Profile {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_is_not_confirmed_and_hides_its_facts() {
        let profile: Profile = serde_json::from_str(
            r#"{
              "introductions": [{ "id": "i1", "direction": "", "words": { "es": "Hola" }, "state": "draft" }],
              "entries": [
                { "id": "e1", "kind": "job", "organization": "Hotel Sol", "role": {}, "state": "draft",
                  "facts": [{ "id": "f1", "words": { "es": "Atendí" } }] },
                { "id": "e2", "kind": "job", "organization": "Hotel Luna", "role": {},
                  "facts": [{ "id": "f2", "words": { "es": "Cobré" } },
                            { "id": "f3", "words": { "es": "Vendí" }, "state": "draft" }] }
              ],
              "facts": [{ "id": "s1", "kind": "skill", "words": { "es": "Excel" }, "state": "draft" }]
            }"#,
        )
        .expect("a profile");
        let confirmed = profile.confirmed();
        let facts: Vec<&str> = confirmed
            .all_facts()
            .map(|(_, fact)| fact.id.as_str())
            .collect();
        assert_eq!(facts, ["f2"]);
        assert_eq!(confirmed.entries.len(), 1);
        assert!(confirmed.introductions.is_empty());
    }

    #[test]
    fn the_end_of_an_entry_tells_unknown_from_current() {
        let read = |text: &str| serde_json::from_str::<End>(text).expect("a valid end");
        assert_eq!(read("null"), End::Unknown);
        assert_eq!(read("\"current\""), End::Current);
        assert_eq!(read("\"2025\""), End::On(PartialDate::Year(2025)));
        assert!(serde_json::from_str::<End>("\"now\"").is_err());
        assert_eq!(
            serde_json::to_string(&End::Current).expect("a text"),
            "\"current\""
        );
    }

    #[test]
    fn a_fact_without_a_kind_is_a_confirmed_statement() {
        let fact: Fact =
            serde_json::from_str(r#"{"id":"f1","words":{"es":"Capacité a 3 personas"}}"#)
                .expect("a fact");
        assert_eq!(fact.kind, FactKind::Statement);
        assert_eq!(fact.state, State::Confirmed);
        let language: Fact = serde_json::from_str(
            r#"{"id":"l1","kind":"language","language":"en","level":"B2","words":{"en":"English"}}"#,
        )
        .expect("a language");
        assert_eq!(
            language.kind,
            FactKind::Language {
                language: "en".to_owned(),
                level: Some(Level::B2)
            }
        );
        let wrong = r#"{"id":"x1","kind":"skil","words":{"en":"Excel"}}"#;
        assert!(serde_json::from_str::<Fact>(wrong).is_err());
    }
}
