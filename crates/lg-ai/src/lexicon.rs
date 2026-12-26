//! The words of `claims.toml`.

use std::sync::LazyLock;

use lg_core::language::spoken_names;
use lg_core::text::{Phrase, PhraseError, Word, words};
use serde::{Deserialize, Serialize};

/// What a mark is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A number.
    Number,
    /// A date, or how often something happens.
    Date,
    /// A name of a person, a company, a place or a tool.
    Name,
    /// A job or a degree.
    Title,
    /// How well the person knows something.
    Level,
    /// The person says that they did more than the fact says.
    Stronger,
    /// Something that only the person says: a consent, a declaration, or their private life.
    Personal,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GroupFile {
    kind: Kind,
    name: String,
    #[serde(default)]
    any: Vec<String>,
    /// Words that do not support one another.
    #[serde(default)]
    each: Vec<String>,
    #[serde(default)]
    also: Vec<String>,
    #[serde(default)]
    is_open: bool,
    #[serde(default)]
    is_common: bool,
    #[serde(default)]
    only_supports: bool,
    #[serde(default)]
    is_of_subject: bool,
    #[serde(default)]
    needs_end: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ThingFile {
    name: String,
    any: Vec<String>,
    #[serde(default)]
    before: Vec<String>,
    #[serde(default)]
    also: Vec<String>,
    #[serde(default)]
    is_measure: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    capitals: Vec<String>,
    absent: Vec<String>,
    affirmed: Vec<String>,
    absent_after: Vec<String>,
    about_posting: Vec<String>,
    held: Vec<String>,
    usual: Vec<String>,
    turns: Vec<String>,
    wanted: Vec<String>,
    worked: Vec<String>,
    own: Vec<String>,
    pointed: Vec<String>,
    experience: Vec<String>,
    rated: Vec<String>,
    group: Vec<GroupFile>,
    counted: Vec<ThingFile>,
}

/// Words that mean the same.
pub(crate) struct Group {
    pub kind: Kind,
    pub name: String,
    pub any: Vec<Phrase>,
    pub also: Vec<String>,
    /// Whether a job that the person still has supports it.
    pub is_open: bool,
    /// Whether its words are also common ones, so that only a capital letter makes a name of them.
    pub is_common: bool,
    /// Whether it is only there to support other groups.
    pub only_supports: bool,
    /// Whether it says how well the person knows a language or a tool.
    pub is_of_subject: bool,
    /// Whether it names what a person is after a study, so a study that goes on does not support it.
    pub needs_end: bool,
}

impl Group {
    /// The longest place of the group that begins at a word.
    pub(crate) fn at(&self, words: &[Word], start: usize) -> Option<std::ops::Range<usize>> {
        let places = self.any.iter().filter_map(|phrase| phrase.at(words, start));
        places.max_by_key(|place| place.end)
    }

    /// Whether a text says it.
    pub(crate) fn is_in(&self, words: &[Word]) -> bool {
        self.any.iter().any(|phrase| phrase.find(words).is_some())
    }
}

/// What a number can count.
pub(crate) struct Thing {
    pub name: String,
    /// Its words, which come after the number.
    pub any: Vec<Phrase>,
    /// Phrases that end where the number begins.
    pub before: Vec<Phrase>,
    /// The things that it also is. A customer is also a person.
    pub also: Vec<String>,
    /// Whether it measures something, such as time or money.
    pub is_measure: bool,
}

/// Everything that `claims.toml` says.
pub(crate) struct Lexicon {
    pub capitals: Vec<String>,
    pub tools: Vec<String>,
    pub absent: Vec<Phrase>,
    pub affirmed: Vec<Phrase>,
    pub absent_after: Vec<Phrase>,
    pub about_posting: Vec<Phrase>,
    pub held: Vec<Phrase>,
    pub usual: Vec<Phrase>,
    pub turns: Vec<Phrase>,
    pub wanted: Vec<Phrase>,
    pub worked: Vec<Phrase>,
    pub own: Vec<Phrase>,
    pub pointed: Vec<Phrase>,
    pub experience: Vec<Phrase>,
    pub rated: Vec<String>,
    pub groups: Vec<Group>,
    pub things: Vec<Thing>,
}

impl Lexicon {
    /// A group by its name.
    pub(crate) fn group(&self, name: &str) -> Option<&Group> {
        self.groups.iter().find(|group| group.name == name)
    }
}

fn phrases(list: &[String]) -> Result<Vec<Phrase>, PhraseError> {
    list.iter().map(|phrase| Phrase::parse(phrase)).collect()
}

fn read() -> Result<Lexicon, Box<dyn std::error::Error>> {
    let file: File = toml::from_str(include_str!("claims.toml"))?;
    let mut tools = Vec::new();
    let mut groups = Vec::new();
    for group in file.group {
        tools.extend(group.each);
        if group.any.is_empty() {
            continue;
        }
        groups.push(Group {
            kind: group.kind,
            name: group.name,
            any: phrases(&group.any)?,
            also: group.also,
            is_open: group.is_open,
            is_common: group.is_common,
            only_supports: group.only_supports,
            is_of_subject: group.is_of_subject,
            needs_end: group.needs_end,
        });
    }
    // The languages that have no group of their own in the file.
    for (code, es, en) in spoken_names() {
        let (es, en) = (words(es), words(en));
        let has_group = groups
            .iter()
            .any(|group| group.kind == Kind::Name && (group.is_in(&es) || group.is_in(&en)));
        if has_group {
            continue;
        }
        let phrase = |list: &[Word]| {
            let plain: Vec<&str> = list.iter().map(|word| word.plain.as_str()).collect();
            Phrase::parse(&plain.join(" "))
        };
        groups.push(Group {
            kind: Kind::Name,
            name: format!("language {code}"),
            any: vec![phrase(&es)?, phrase(&en)?],
            also: Vec::new(),
            is_open: false,
            is_common: false,
            only_supports: false,
            is_of_subject: false,
            needs_end: false,
        });
    }
    let things = file.counted.into_iter().map(|thing| {
        Ok::<_, PhraseError>(Thing {
            name: thing.name,
            any: phrases(&thing.any)?,
            before: phrases(&thing.before)?,
            also: thing.also,
            is_measure: thing.is_measure,
        })
    });
    let things = things.collect::<Result<_, _>>()?;
    Ok(Lexicon {
        capitals: file.capitals,
        tools,
        absent: phrases(&file.absent)?,
        affirmed: phrases(&file.affirmed)?,
        absent_after: phrases(&file.absent_after)?,
        about_posting: phrases(&file.about_posting)?,
        held: phrases(&file.held)?,
        usual: phrases(&file.usual)?,
        turns: phrases(&file.turns)?,
        wanted: phrases(&file.wanted)?,
        worked: phrases(&file.worked)?,
        own: phrases(&file.own)?,
        pointed: phrases(&file.pointed)?,
        experience: phrases(&file.experience)?,
        rated: file.rated,
        groups,
        things,
    })
}

/// The words, read once. The file is a part of the program, and a test reads it.
pub(crate) static LEXICON: LazyLock<Lexicon> =
    LazyLock::new(|| read().expect("a test reads the same words"));
