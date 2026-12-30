//! Which level belongs to which language or tool: in "Inglés avanzado, francés básico" nothing says that the French is
//! advanced.

use lg_core::text::Word;

use crate::lexicon::{Group, Kind, LEXICON};

/// How many words farther a thing seems when a comma or another sentence is between.
const APART: usize = 10;

/// The words that join two things of a list.
const JOINS: [&str; 6] = ["and", "but", "y", "e", "pero", "aunque"];

/// Something that a text names, and where.
struct Named {
    name: String,
    word: usize,
}

/// A level of a text, and where.
struct Rating {
    group: &'static str,
    word: usize,
}

/// The languages, the tools and the levels of a text.
pub(crate) struct Rated {
    subjects: Vec<Named>,
    levels: Vec<Rating>,
    /// The part of the text where each word is.
    parts: Vec<usize>,
}

impl Rated {
    /// Reads a text and its words.
    pub(crate) fn of(text: &str, list: &[Word]) -> Self {
        let mut part = 0;
        let mut last = 0;
        let mut parts = Vec::with_capacity(list.len());
        for word in list {
            if text[last..word.place.start].contains([',', ';', '.', '\n']) {
                part += 1;
            }
            last = word.place.end;
            parts.push(part);
        }
        let mut subjects = Vec::new();
        let mut levels = Vec::new();
        for group in &LEXICON.groups {
            let is_subject = group.kind == Kind::Name && !group.only_supports;
            if !is_subject && !group.is_of_subject {
                continue;
            }
            for place in group.any.iter().flat_map(|phrase| phrase.find_all(list)) {
                let word = place.start;
                if is_subject {
                    let name = group.name.clone();
                    subjects.push(Named { name, word });
                } else {
                    let group = group.name.as_str();
                    levels.push(Rating { group, word });
                }
            }
        }
        for (word, tool) in list.iter().enumerate() {
            if LEXICON.tools.contains(&tool.plain) || LEXICON.rated.contains(&tool.plain) {
                let name = tool.plain.clone();
                subjects.push(Named { name, word });
            }
        }
        // "Mastery of Word and elementary knowledge of Access" has two parts, "fluent in English and French" one.
        for join in (0..list.len()).filter(|&word| JOINS.contains(&list[word].plain.as_str())) {
            let part = parts[join];
            let is_whole = |side: &dyn Fn(usize) -> bool| {
                let is_here = |word: usize| parts[word] == part && side(word);
                levels.iter().any(|level| is_here(level.word))
                    && subjects.iter().any(|subject| is_here(subject.word))
            };
            if is_whole(&|word| word < join) && is_whole(&|word| word > join) {
                for later in &mut parts[join..] {
                    *later += 1;
                }
            }
        }
        Self {
            subjects,
            levels,
            parts,
        }
    }

    fn distance(&self, one: usize, other: usize) -> usize {
        let apart = usize::from(self.parts[one] != self.parts[other]) * APART;
        one.abs_diff(other) + apart
    }

    /// The distance between a level and the nearest thing that is not a certain one.
    fn nearest_other(&self, level: usize, name: &str) -> Option<usize> {
        self.subjects
            .iter()
            .filter(|subject| subject.name != name)
            .map(|subject| self.distance(level, subject.word))
            .min()
    }

    /// Whether a level at a place is about a thing at another place. "Fluent in English and French" is about both.
    fn is_about(&self, level: usize, subject: &Named) -> bool {
        let distance = self.distance(level, subject.word);
        let is_nearest = self
            .nearest_other(level, &subject.name)
            .is_none_or(|other| distance <= other);
        is_nearest
            || self
                .levels
                .iter()
                .all(|other| distance <= self.distance(other.word, subject.word))
    }

    /// The things that a level at a place is about.
    fn subjects_of(&self, level: usize) -> impl Iterator<Item = &str> {
        self.subjects
            .iter()
            .filter(move |subject| self.is_about(level, subject))
            .map(|subject| subject.name.as_str())
    }

    fn names(&self, name: &str) -> bool {
        self.subjects.iter().any(|subject| subject.name == name)
    }

    /// Whether the text says a level about a thing, or without anything that it could be about.
    fn says(&self, group: &Group, name: &str) -> bool {
        self.levels
            .iter()
            .filter(|level| {
                level.group == group.name || group.also.iter().any(|it| it == level.group)
            })
            .any(|level| {
                self.subjects.is_empty() || self.subjects_of(level.word).any(|it| it == name)
            })
    }

    /// Whether the sources give a level at a place of this text to another thing than this text does.
    pub(crate) fn is_moved(&self, group: &Group, level: usize, sources: &[Self]) -> bool {
        group.is_of_subject
            && self.subjects_of(level).any(|name| {
                sources.iter().any(|source| source.names(name))
                    && !sources.iter().any(|source| source.says(group, name))
            })
    }
}
