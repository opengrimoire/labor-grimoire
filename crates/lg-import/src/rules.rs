//! The words of a CV that tell its parts. They are data, in `phrases.toml`.

use std::sync::LazyLock;

use lg_core::text::{Phrase, Word, words};
use serde::Deserialize;

/// The most words of a title.
const LONGEST_TITLE: usize = 7;

/// What a part of a CV holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Part {
    Contact,
    Summary,
    Job,
    Study,
    Project,
    Volunteer,
    /// Something that the person did, and the title does not say what.
    Activity,
    Certificate,
    Skill,
    Language,
    /// Interests, references and similar, which the app does not place.
    Other,
    /// A title that the rules do not know.
    Unknown,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesFile {
    heading: Vec<HeadingFile>,
    title_word: Vec<HeadingFile>,
    document: AnyFile,
    field: FieldFile,
    label: LabelFile,
    organization: AnyFile,
    role: AnyFile,
    degree: AnyFile,
    course: AnyFile,
    group: AnyFile,
    volunteer: AnyFile,
    tongue: AnyFile,
    spoken: Vec<SpokenFile>,
    native: AnyFile,
    almost_native: AnyFile,
    license: AnyFile,
    remote: AnyFile,
    region: AnyFile,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HeadingFile {
    part: Part,
    any: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AnyFile {
    any: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SpokenFile {
    code: String,
    any: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FieldFile {
    organization: Vec<String>,
    role: Vec<String>,
    place: Vec<String>,
    dates: Vec<String>,
    tasks: Vec<String>,
}

/// The field of an entry that a word before a colon names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Field {
    Organization,
    Role,
    Place,
    Dates,
    /// What the person did there.
    Tasks,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LabelFile {
    name: Vec<String>,
    email: Vec<String>,
    phone: Vec<String>,
    place: Vec<String>,
    link: Vec<String>,
    personal: Vec<String>,
}

/// The words before a value of the contact details.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Label {
    Email,
    Phone,
    Place,
    Link,
    /// Something that the app never asks for.
    Personal,
}

/// Several phrases, where any of them is enough.
pub(crate) struct Phrases(Vec<Phrase>);

impl Phrases {
    #[expect(clippy::panic, reason = "a test reads the same phrases")]
    fn new(phrases: &[String]) -> Self {
        let read =
            |phrase: &String| Phrase::parse(phrase).unwrap_or_else(|error| panic!("{error}"));
        Self(phrases.iter().map(read).collect())
    }

    fn whole(phrases: &[String]) -> Self {
        let phrases: Vec<String> = phrases
            .iter()
            .map(|phrase| format!("^ {phrase} $"))
            .collect();
        Self::new(&phrases)
    }

    pub(crate) fn are_in(&self, text: &str) -> bool {
        self.match_words(&words(text))
    }

    fn match_words(&self, words: &[Word]) -> bool {
        self.0.iter().any(|phrase| phrase.find(words).is_some())
    }

    /// The byte after the phrase, if the text begins with one.
    fn end_at_start(&self, text: &str) -> Option<usize> {
        let words = words(text);
        self.0
            .iter()
            .filter_map(|phrase| phrase.find(&words))
            .filter(|found| found.start == 0)
            .map(|found| words[found.end - 1].place.end)
            .max()
    }
}

pub(crate) struct Rules {
    headings: Vec<(Part, Phrases)>,
    title_words: Vec<(Part, Phrases)>,
    labels: Vec<(Label, Phrases)>,
    fields: Vec<(Field, Phrases)>,
    pub document: Phrases,
    pub organization: Phrases,
    pub role: Phrases,
    pub degree: Phrases,
    pub course: Phrases,
    pub group: Phrases,
    person_name: Phrases,
    pub volunteer: Phrases,
    pub tongue: Phrases,
    pub native: Phrases,
    pub almost_native: Phrases,
    pub license: Phrases,
    spoken: Vec<(String, Phrases)>,
    pub remote: Phrases,
    pub region: Phrases,
}

/// The rules of the app.
#[expect(clippy::expect_used, reason = "a test reads the same data")]
pub(crate) static RULES: LazyLock<Rules> = LazyLock::new(|| {
    let file: RulesFile =
        toml::from_str(include_str!("phrases.toml")).expect("a test reads the same data");
    Rules {
        headings: file
            .heading
            .iter()
            .map(|heading| (heading.part, Phrases::whole(&heading.any)))
            .collect(),
        title_words: file
            .title_word
            .iter()
            .map(|word| (word.part, Phrases::new(&word.any)))
            .collect(),
        labels: vec![
            (Label::Personal, Phrases::new(&file.label.personal)),
            (Label::Email, Phrases::new(&file.label.email)),
            (Label::Phone, Phrases::new(&file.label.phone)),
            (Label::Place, Phrases::new(&file.label.place)),
            (Label::Link, Phrases::new(&file.label.link)),
        ],
        fields: vec![
            (Field::Organization, Phrases::new(&file.field.organization)),
            (Field::Role, Phrases::new(&file.field.role)),
            (Field::Place, Phrases::new(&file.field.place)),
            (Field::Dates, Phrases::new(&file.field.dates)),
            (Field::Tasks, Phrases::new(&file.field.tasks)),
        ],
        document: Phrases::new(&file.document.any),
        organization: Phrases::new(&file.organization.any),
        role: Phrases::new(&file.role.any),
        degree: Phrases::new(&file.degree.any),
        course: Phrases::new(&file.course.any),
        group: Phrases::new(&file.group.any),
        person_name: Phrases::new(&file.label.name),
        volunteer: Phrases::new(&file.volunteer.any),
        tongue: Phrases::new(&file.tongue.any),
        native: Phrases::new(&file.native.any),
        almost_native: Phrases::new(&file.almost_native.any),
        license: Phrases::new(&file.license.any),
        spoken: file
            .spoken
            .iter()
            .map(|language| (language.code.clone(), Phrases::new(&language.any)))
            .collect(),
        remote: Phrases::new(&file.remote.any),
        region: Phrases::new(&file.region.any),
    }
});

impl Rules {
    /// The part that a title begins.
    pub(crate) fn part_of(&self, title: &str) -> Option<Part> {
        let title = join_letters(title);
        let words = words(&title);
        if words.is_empty() || words.len() > LONGEST_TITLE {
            return None;
        }
        // A phrase never crosses a sentence, and a title is only one.
        let words: Vec<Word> = words
            .into_iter()
            .map(|word| Word {
                starts_sentence: false,
                ..word
            })
            .collect();
        self.headings
            .iter()
            .find(|(_, phrases)| phrases.match_words(&words))
            .map(|(part, _)| *part)
    }

    /// The part that a line begins, when it looks as a title and no heading is the same.
    pub(crate) fn part_of_unknown(&self, title: &str) -> Part {
        self.title_words
            .iter()
            .find(|(_, phrases)| phrases.are_in(title))
            .map_or(Part::Unknown, |(part, _)| *part)
    }

    /// The code of the language that a text names. A text with two languages has none.
    pub(crate) fn spoken(&self, text: &str) -> Option<&str> {
        let words = words(text);
        let mut found = self
            .spoken
            .iter()
            .filter(|(_, phrases)| phrases.match_words(&words));
        let (code, _) = found.next()?;
        found.next().is_none().then_some(code)
    }

    /// The field that a text such as "Employer: Hotel Mirador" names, and its value.
    pub(crate) fn field<'a>(&self, text: &'a str) -> Option<(Field, &'a str)> {
        let (label, value) = text.split_once(':')?;
        self.fields
            .iter()
            .find(|(_, phrases)| phrases.are_in(label))
            .map(|(field, _)| (*field, value.trim()))
    }

    /// The name of the person in a text such as "Name: Rosa Tamez".
    pub(crate) fn person_name<'a>(&self, text: &'a str) -> Option<&'a str> {
        let (label, value) = text.split_once(':')?;
        let value = value.trim();
        (!value.is_empty() && self.person_name.are_in(label)).then_some(value)
    }

    /// The items of a text such as "Tools: Excel, SAP", without the name of the group.
    pub(crate) fn in_group<'a>(&self, text: &'a str) -> Option<&'a str> {
        let (group, items) = text.split_once(':')?;
        let is_group = !words(group).is_empty() && self.group.are_in(group);
        (is_group && !items.trim().is_empty()).then(|| items.trim())
    }

    /// The label at the start of a text, and the text after it.
    pub(crate) fn label<'a>(&self, text: &'a str) -> Option<(Label, &'a str)> {
        self.labels.iter().find_map(|(label, phrases)| {
            let end = phrases.end_at_start(text)?;
            let rest = text[end..].trim_start_matches(|sign: char| {
                sign.is_whitespace() || matches!(sign, ':' | '.' | '-' | '–')
            });
            Some((*label, rest))
        })
    }
}

/// Joins the letters of a title such as "S K I L L S".
fn join_letters(title: &str) -> String {
    let letters: Vec<&str> = title.split(' ').collect();
    if letters.len() > 3 && letters.iter().all(|letter| letter.chars().count() <= 1) {
        letters.concat()
    } else {
        title.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_in_two_languages_tell_their_part() {
        for (title, part) in [
            ("WORK EXPERIENCE", Some(Part::Job)),
            ("Experiencia laboral:", Some(Part::Job)),
            ("Skills & Tools", Some(Part::Skill)),
            ("FORMACIÓN ACADÉMICA", Some(Part::Study)),
            ("S K I L L S", Some(Part::Skill)),
            ("Voluntariado", Some(Part::Volunteer)),
            ("Cursos y certificaciones", Some(Part::Certificate)),
            ("Referencias", Some(Part::Other)),
            ("Experience with Python and Kafka", None),
            ("Hotel Mirador", None),
        ] {
            assert_eq!(RULES.part_of(title), part, "{title}");
        }
    }

    #[test]
    fn a_label_leaves_its_value() {
        assert_eq!(
            RULES.label("Teléfono: 33 555 0118"),
            Some((Label::Phone, "33 555 0118"))
        );
        assert_eq!(
            RULES.label("Estado civil: Casado"),
            Some((Label::Personal, "Casado"))
        );
        assert_eq!(RULES.label("33 555 0118"), None);
    }
}
