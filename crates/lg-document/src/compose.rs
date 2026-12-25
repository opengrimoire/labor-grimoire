//! Chosen facts of a profile to the model of a document. Only what the person confirmed can pass.

use std::cmp::Ordering;
use std::collections::HashMap;

use lg_core::language::{Language, Words};
use lg_core::profile::{End, Entry, EntryKind, Fact, FactKind, Id, Link, Profile, State};

use crate::model::{Block, Contact, Document, EntryBlock, Line, Paper, Section, clean};
use crate::names::{self, Part};

/// What a document has.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Content {
    /// The introduction at the start.
    pub introduction: Option<Id>,
    /// The facts, in the order that they have inside their job or section.
    pub facts: Vec<Id>,
}

impl Content {
    /// Everything in the profile.
    #[must_use]
    pub fn all(profile: &Profile) -> Self {
        Self {
            introduction: profile.introductions.first().map(|one| one.id.clone()),
            facts: profile
                .all_facts()
                .map(|(_, fact)| fact.id.clone())
                .collect(),
        }
    }
}

/// The kinds of entries in the order of a CV. A person without jobs begins with studies and projects.
const ENTRIES: [EntryKind; 5] = [
    EntryKind::Job,
    EntryKind::Study,
    EntryKind::Project,
    EntryKind::Course,
    EntryKind::Volunteer,
];

/// Builds a document. Each line is a wording of the profile, and it keeps the name of its fact.
#[must_use]
pub fn compose(profile: &Profile, content: &Content, language: Language) -> Document {
    let places: HashMap<&str, usize> = content
        .facts
        .iter()
        .enumerate()
        .map(|(place, id)| (id.as_str(), place))
        .collect();
    let chosen = Chosen { places, language };
    let mut sections = Vec::new();
    let mut add = |part: Part, blocks: Vec<Block>| {
        if !blocks.is_empty() {
            sections.push(Section {
                heading: names::heading(part, language).to_owned(),
                blocks,
            });
        }
    };

    let introduction = content.introduction.as_ref().and_then(|id| {
        profile
            .introductions
            .iter()
            .find(|one| one.id == *id && one.state == State::Confirmed)
            .and_then(|one| line(&one.id, &one.words, language))
    });
    add(
        Part::Introduction,
        introduction.into_iter().map(Block::Paragraph).collect(),
    );
    for kind in ENTRIES {
        let mut entries: Vec<&Entry> = profile
            .entries
            .iter()
            .filter(|entry| entry.kind == kind && entry.state == State::Confirmed)
            .collect();
        entries.sort_by(|one, other| newest_first(one, other));
        add(
            Part::Entries(kind),
            entries
                .into_iter()
                .map(|entry| Block::Entry(chosen.entry(entry)))
                .collect(),
        );
    }
    let skills = chosen.lines(&profile.facts, |fact| fact.kind == FactKind::Skill);
    add(Part::Skills, run(skills));
    let spoken = chosen.lines(&profile.facts, |fact| {
        matches!(fact.kind, FactKind::Language { .. })
    });
    add(Part::Languages, run(spoken));
    let certificates = chosen.lines(&profile.facts, |fact| {
        matches!(
            fact.kind,
            FactKind::Certificate { .. } | FactKind::License | FactKind::Statement
        )
    });
    add(
        Part::Certificates,
        if certificates.is_empty() {
            Vec::new()
        } else {
            vec![Block::List {
                lines: certificates,
            }]
        },
    );

    let name = clean(&profile.person.name);
    Document {
        language,
        country: profile.person.country.clone(),
        paper: Paper::of(&profile.person.country),
        title: format!("CV {name}").trim_end().to_owned(),
        name,
        contacts: contacts(profile),
        sections,
    }
}

/// The entry that has not ended comes first, and then the one that ended last.
fn newest_first(one: &Entry, other: &Entry) -> Ordering {
    let end = |entry: &Entry| match entry.end {
        End::Current => None,
        End::On(date) => Some(date),
        End::Unknown => entry.start,
    };
    let is_open = |entry: &Entry| entry.end == End::Current;
    let later = |one: Option<_>, other: Option<_>| match (one, other) {
        (Some(one), Some(other)) => lg_core::date::PartialDate::order(other, one),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    };
    is_open(other)
        .cmp(&is_open(one))
        .then_with(|| later(end(one), end(other)))
        .then_with(|| later(one.start, other.start))
}

struct Chosen<'a> {
    places: HashMap<&'a str, usize>,
    language: Language,
}

impl Chosen<'_> {
    /// The lines of the chosen facts, in the order of the choice.
    fn lines(&self, facts: &[Fact], is_wanted: impl Fn(&Fact) -> bool) -> Vec<Line> {
        let mut found: Vec<(usize, Line)> = facts
            .iter()
            .filter(|fact| fact.state == State::Confirmed && is_wanted(fact))
            .filter_map(|fact| {
                let place = *self.places.get(fact.id.as_str())?;
                Some((place, self.line(fact)?))
            })
            .collect();
        found.sort_by_key(|(place, _)| *place);
        found.into_iter().map(|(_, line)| line).collect()
    }

    fn line(&self, fact: &Fact) -> Option<Line> {
        let mut line = line(&fact.id, &fact.words, self.language)?;
        match &fact.kind {
            FactKind::Statement | FactKind::Skill | FactKind::License => {}
            FactKind::Language { level, .. } => {
                if let Some(level) = level.and_then(names::level)
                    && !line.text.contains(level)
                {
                    line.text = format!("{} ({level})", line.text);
                }
            }
            FactKind::Certificate { organization, date } => {
                let date = date.map(|date| names::date(date, self.language));
                line.text = joined(&[&line.text, &clean(organization), &date.unwrap_or_default()]);
            }
        }
        Some(line)
    }

    fn entry(&self, entry: &Entry) -> EntryBlock {
        let organization = clean(&entry.organization);
        let place = clean(&entry.place);
        let role = line(&entry.id, &entry.role, self.language);
        let (title, language, under) = match role {
            Some(role) => (role.text, role.language, joined(&[&organization, &place])),
            None => (organization, self.language, place),
        };
        EntryBlock {
            source: entry.id.clone(),
            title,
            language,
            dates: names::period(entry.start, entry.end, self.language),
            under,
            points: self.lines(&entry.facts, |_| true),
        }
    }
}

fn line(source: &Id, words: &Words, language: Language) -> Option<Line> {
    let (language, text) = words.best(language)?;
    let text = clean(text);
    (!text.is_empty()).then(|| Line {
        text,
        source: source.clone(),
        language,
    })
}

fn joined(texts: &[&str]) -> String {
    let texts: Vec<&str> = texts
        .iter()
        .copied()
        .filter(|text| !text.is_empty())
        .collect();
    texts.join(", ")
}

/// Short things in one paragraph. A comma separates them, unless one of them has a comma inside.
fn run(lines: Vec<Line>) -> Vec<Block> {
    if lines.is_empty() {
        return Vec::new();
    }
    let separator = if lines.iter().any(|line| line.text.contains([',', ';'])) {
        "; "
    } else {
        ", "
    };
    vec![Block::Run { lines, separator }]
}

fn contacts(profile: &Profile) -> Vec<Contact> {
    let person = &profile.person;
    let mut contacts = Vec::new();
    let mut add = |text: String, address: Option<String>| {
        if !text.is_empty() {
            contacts.push(Contact { text, address });
        }
    };
    add(clean(&person.place), None);
    add(clean(&person.phone), None);
    let email = clean(&person.email);
    let address = (!email.is_empty()).then(|| format!("mailto:{email}"));
    add(email, address);
    for link in &person.links {
        let (text, address) = web_address(link);
        add(text, address);
    }
    contacts
}

/// The address as people write it, and the one that opens. Only pages open, and never another kind of address.
fn web_address(link: &Link) -> (String, Option<String>) {
    let url = clean(&link.url);
    let bare = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"));
    let text = bare.unwrap_or(&url);
    let text = text.strip_prefix("www.").unwrap_or(text);
    let text = text.trim_end_matches('/').to_owned();
    let address = match bare {
        Some(_) => Some(url),
        None if url.contains(':') || url.is_empty() => None,
        None => Some(format!("https://{url}")),
    };
    (text, address)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> Profile {
        serde_json::from_str(include_str!("../../../fixtures/people/alicia-mendoza.json"))
            .expect("an invented person")
    }

    #[test]
    fn a_draft_never_reaches_a_document() {
        let mut profile = profile();
        let content = Content::all(&profile);
        let removed = profile.entries[0].facts[0].id.clone();
        profile.entries[0].facts[0].state = State::Draft;
        let entry = profile.entries[1].id.clone();
        profile.entries[1].state = State::Draft;
        let document = compose(&profile, &content, Language::Es);
        for section in &document.sections {
            for block in &section.blocks {
                if let Block::Entry(block) = block {
                    assert_ne!(block.source, entry);
                    assert!(block.points.iter().all(|line| line.source != removed));
                }
            }
        }
    }

    #[test]
    fn facts_follow_the_order_of_the_choice() {
        let profile = profile();
        let facts: Vec<Id> = profile.entries[0]
            .facts
            .iter()
            .rev()
            .map(|fact| fact.id.clone())
            .collect();
        let content = Content {
            introduction: None,
            facts: facts.clone(),
        };
        let document = compose(&profile, &content, Language::Es);
        let found = document
            .sections
            .iter()
            .flat_map(|section| &section.blocks)
            .find_map(|block| match block {
                Block::Entry(entry) if entry.source == profile.entries[0].id => Some(entry),
                _ => None,
            })
            .expect("the first entry");
        let found: Vec<&Id> = found.points.iter().map(|line| &line.source).collect();
        assert_eq!(found, facts.iter().collect::<Vec<_>>());
    }

    #[test]
    fn a_line_without_a_wording_says_its_language() {
        let mut profile = profile();
        profile.entries[0].facts[0].words = Words::one(Language::Es, "Atendí a clientes");
        let content = Content::all(&profile);
        let document = compose(&profile, &content, Language::En);
        let other = document
            .sections
            .iter()
            .flat_map(|section| &section.blocks)
            .filter_map(|block| match block {
                Block::Entry(entry) => Some(&entry.points),
                _ => None,
            })
            .flatten()
            .find(|line| line.text == "Atendí a clientes")
            .expect("the line");
        assert_eq!(other.language, Language::Es);
    }

    #[test]
    fn only_pages_open_from_a_link() {
        let link = |url: &str| {
            web_address(&Link {
                label: String::new(),
                url: url.to_owned(),
            })
        };
        assert_eq!(
            link("https://www.example.org/ana/"),
            (
                "example.org/ana".to_owned(),
                Some("https://www.example.org/ana/".to_owned())
            )
        );
        assert_eq!(link("javascript:alert(1)").1, None);
        assert_eq!(
            link("example.org/ana").1,
            Some("https://example.org/ana".to_owned())
        );
    }
}
