//! Chosen facts of a profile to the model of a document. Only what the person confirmed can pass.

use std::collections::HashMap;

use lg_core::design::{Design, Paper};
use lg_core::language::{Language, Words};
use lg_core::profile::{
    Confirmed, Entry, EntryKind, Fact, FactKind, Id, Level, Link, page_address,
};

use crate::model::{Block, Contact, Document, EntryBlock, Kind, Line, Section, clean};
use crate::names::{self, Part};

/// What a document has.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Content {
    /// The introduction at the start.
    pub introduction: Option<Id>,
    /// The jobs, studies and other entries. A fact of an entry that is not here is not in the document.
    pub entries: Vec<Id>,
    /// The facts, in the order that they have inside their job or section.
    pub facts: Vec<Id>,
}

impl Content {
    /// Everything in the profile.
    #[must_use]
    pub fn all(profile: &Confirmed) -> Self {
        Self {
            introduction: profile.introductions.first().map(|one| one.id.clone()),
            entries: profile
                .entries
                .iter()
                .map(|entry| entry.id.clone())
                .collect(),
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
pub fn compose(profile: &Confirmed, content: &Content, language: Language) -> Document {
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
            .find(|one| one.id == *id)
            .and_then(|one| line(&one.id, &one.words, language))
    });
    add(
        Part::Introduction,
        introduction.into_iter().map(Block::Paragraph).collect(),
    );
    let newest_first = profile.newest_first();
    for kind in ENTRIES {
        let entries = newest_first
            .iter()
            .filter(|entry| entry.kind == kind && content.entries.contains(&entry.id));
        let blocks = entries.filter_map(|entry| chosen.entry(entry));
        add(Part::Entries(kind), blocks.map(Block::Entry).collect());
    }
    let skills = chosen.lines(&profile.facts, |fact| fact.kind == FactKind::Skill);
    add(Part::Skills, run(skills));
    let spoken = chosen.lines(&profile.facts, |fact| {
        matches!(fact.kind, FactKind::Language { .. })
    });
    add(Part::Languages, run(spoken));
    let certificates = chosen.lines(&profile.facts, |fact| {
        matches!(fact.kind, FactKind::Certificate { .. } | FactKind::License)
    });
    add(Part::Certificates, list(certificates));
    let others = chosen.lines(&profile.facts, |fact| fact.kind == FactKind::Statement);
    add(Part::Others, list(others));

    let name = clean(&profile.person.name);
    let kind = Kind::Cv;
    Document {
        kind,
        language,
        country: profile.person.country.clone(),
        design: Design::default(),
        paper: Paper::of(&profile.person.country),
        title: format!("{} {name}", kind.word(language))
            .trim_end()
            .to_owned(),
        name,
        contacts: contacts(profile),
        sections,
    }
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
            .filter(|fact| is_wanted(fact))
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
                if let Some(level) = level.and_then(Level::code)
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

    /// The entry, or nothing when the person has not written in it yet.
    fn entry(&self, entry: &Entry) -> Option<EntryBlock> {
        let organization = clean(&entry.organization);
        let place = clean(&entry.place);
        let role = line(&entry.id, &entry.role, self.language);
        let (title, language, under) = match role {
            Some(role) => (role.text, role.language, joined(&[&organization, &place])),
            None => (organization, self.language, place),
        };
        let points = self.lines(&entry.facts, |_| true);
        let has_text = !(title.is_empty() && under.is_empty() && points.is_empty());
        has_text.then(|| EntryBlock {
            source: entry.id.clone(),
            title,
            language,
            dates: names::period(entry.start, entry.end, self.language),
            under,
            points,
        })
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

fn list(lines: Vec<Line>) -> Vec<Block> {
    if lines.is_empty() {
        Vec::new()
    } else {
        vec![Block::List { lines }]
    }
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

pub(crate) fn contacts(profile: &Confirmed) -> Vec<Contact> {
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
    (text.trim_end_matches('/').to_owned(), page_address(&url))
}

#[cfg(test)]
mod tests {
    use lg_core::profile::{End, Profile, State};

    use super::*;

    fn profile() -> Profile {
        serde_json::from_str(include_str!("../../../fixtures/people/alicia-mendoza.json"))
            .expect("an invented person")
    }

    #[test]
    fn a_draft_never_reaches_a_document() {
        let mut profile = profile();
        let content = Content::all(&profile.confirmed());
        let removed = profile.entries[0].facts[0].id.clone();
        profile.entries[0].facts[0].state = State::Draft;
        let entry = profile.entries[1].id.clone();
        profile.entries[1].state = State::Draft;
        let document = compose(&profile.confirmed(), &content, Language::Es);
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
            entries: vec![profile.entries[0].id.clone()],
            facts: facts.clone(),
        };
        let document = compose(&profile.confirmed(), &content, Language::Es);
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
    fn the_plain_text_shows_where_each_job_begins() {
        let profile = profile().confirmed();
        let document = compose(&profile, &Content::all(&profile), Language::Es);
        let text = document.plain_text();
        let blocks: Vec<&str> = text.split("\n\n").collect();
        let entries = document
            .sections
            .iter()
            .flat_map(|section| &section.blocks)
            .filter_map(|block| match block {
                Block::Entry(entry) => Some(entry),
                _ => None,
            });
        for entry in entries {
            let title = format!("{} | {}\n{}", entry.title, entry.dates, entry.under);
            let block = blocks.iter().find(|block| block.contains(&title));
            let block = block.unwrap_or_else(|| panic!("{title} is not in {text}"));
            let items = block.lines().filter(|line| line.starts_with("- ")).count();
            assert_eq!(items, entry.points.len(), "{block}");
        }
    }

    #[test]
    fn a_line_without_a_wording_says_its_language() {
        let mut profile = profile();
        profile.entries[0].facts[0].words = Words::one(Language::Es, "Atendí a clientes");
        let content = Content::all(&profile.confirmed());
        let document = compose(&profile.confirmed(), &content, Language::En);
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
    fn entries_with_partial_dates_have_one_order() {
        let mut profile = profile();
        let model = profile.entries[0].clone();
        let dates = [
            "2019",
            "2024-05",
            "2024",
            "2024-02",
            "2021-11",
            "2021",
            "2024-05-20",
        ];
        profile.entries = (0..60)
            .map(|index| {
                let mut entry = model.clone();
                entry.id = Id::from(format!("job-{index}"));
                entry.start = None;
                entry.end = match dates.get(index % (dates.len() + 1)) {
                    Some(date) => End::On(date.parse().expect("a date")),
                    None => End::Current,
                };
                entry
            })
            .collect();
        let document = compose(
            &profile.confirmed(),
            &Content::all(&profile.confirmed()),
            Language::En,
        );
        let mut found: Vec<&str> = document
            .sections
            .iter()
            .flat_map(|section| &section.blocks)
            .filter_map(|block| match block {
                Block::Entry(entry) => Some(entry.dates.as_str()),
                _ => None,
            })
            .collect();
        found.dedup();
        assert_eq!(
            found,
            [
                "present", "May 2024", "Feb 2024", "2024", "Nov 2021", "2021", "2019"
            ]
        );
    }

    #[test]
    fn an_entry_without_text_is_not_in_the_document() {
        let mut profile = profile();
        profile.entries.truncate(1);
        let entry = &mut profile.entries[0];
        entry.organization.clear();
        entry.place.clear();
        entry.role = Words::default();
        entry.facts.clear();
        let document = compose(
            &profile.confirmed(),
            &Content::all(&profile.confirmed()),
            Language::En,
        );
        let mut blocks = document.sections.iter().flat_map(|section| &section.blocks);
        assert!(!blocks.any(|block| matches!(block, Block::Entry(_))));
    }

    #[test]
    fn a_fact_of_the_person_is_not_a_certificate() {
        let mut profile = profile();
        profile.entries.clear();
        profile.facts.truncate(1);
        profile.facts[0].kind = FactKind::Statement;
        profile.facts[0].words = Words::one(Language::Es, "Vivo en dos ciudades");
        let content = Content {
            introduction: None,
            entries: Vec::new(),
            facts: vec![profile.facts[0].id.clone()],
        };
        let document = compose(&profile.confirmed(), &content, Language::Es);
        let headings: Vec<&str> = document
            .sections
            .iter()
            .map(|section| section.heading.as_str())
            .collect();
        assert_eq!(headings, ["Más información"]);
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
