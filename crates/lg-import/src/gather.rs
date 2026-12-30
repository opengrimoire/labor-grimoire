//! What a file with named fields says about a person. Each thing gets a line, so that the person can compare the draft
//! with the file as with a CV.

use std::collections::{HashMap, HashSet};

use lg_core::change::MOST_THINGS;
use lg_core::date::PartialDate;
use lg_core::dossier::Detail;
use lg_core::incoming::{Incoming, IncomingDetail, IncomingEntry, IncomingFact, Passage};
use lg_core::language::Language;
use lg_core::profile::{End, EntryKind, FactKind, Level};
use lg_core::text::{comparable, comparable_address, is_same, words};

use crate::dates;
use crate::incoming::level;
use crate::rules::RULES;
use crate::sheet::{Span, has_letters, take_bullet, tidy};
use crate::{ImportError, LETTERS};

/// The fields that name a job, a study or something similar.
pub(crate) struct Header<'a> {
    pub kind: EntryKind,
    pub organization: &'a str,
    pub role: &'a str,
    pub place: &'a str,
    /// The start as the file writes it.
    pub start: &'a str,
    /// The end as the file writes it.
    pub end: &'a str,
    /// What it means that there is a start and no end.
    pub without_end: End,
}

/// Collects the things of one file, without those that it repeats.
pub(crate) struct Gathering {
    found: Incoming,
    /// The place of each fact in its list, by the entry that has it and what it says.
    facts: HashMap<(Option<usize>, String), usize>,
    links: HashSet<String>,
    introductions: HashSet<String>,
}

impl Gathering {
    pub(crate) fn new(language: Language) -> Self {
        Self {
            found: Incoming {
                language,
                lines: Vec::new(),
                details: Vec::new(),
                introductions: Vec::new(),
                entries: Vec::new(),
                facts: Vec::new(),
                unplaced: Vec::new(),
            },
            facts: HashMap::new(),
            links: HashSet::new(),
            introductions: HashSet::new(),
        }
    }

    /// Ends the file.
    pub(crate) fn finish(self) -> Result<Incoming, ImportError> {
        let lines = &self.found.lines;
        if lines.is_empty() {
            return Err(ImportError::NoText);
        }
        let letters: usize = lines.iter().map(String::len).sum();
        if letters > LETTERS || lines.len() > MOST_THINGS {
            return Err(ImportError::TooLong);
        }
        Ok(self.found)
    }

    fn line(&mut self, text: String) -> Vec<usize> {
        self.found.lines.push(text);
        vec![self.found.lines.len() - 1]
    }

    /// Adds a contact detail. A person has one of each, except links, so another one waits as a text.
    pub(crate) fn detail(&mut self, detail: Detail, label: &str, text: &str) {
        let text = clean(text);
        if !has_letters(&text) {
            return;
        }
        let known = self
            .found
            .details
            .iter()
            .find(|known| known.detail == detail && detail != Detail::Link);
        if let Some(known) = known {
            if !is_same(&known.text, &text) {
                self.unplaced(label, &text);
            }
            return;
        }
        if detail == Detail::Link && !self.links.insert(comparable_address(&text)) {
            return;
        }
        let lines = self.line(labeled(label, &text));
        self.found.details.push(IncomingDetail {
            detail,
            text,
            lines,
        });
    }

    /// Adds a text that has no field in a profile, with the name that the file gives it.
    pub(crate) fn unplaced(&mut self, label: &str, text: &str) {
        let text = clean(text);
        if !has_letters(&text) {
            return;
        }
        let text = labeled(label, &text);
        let lines = self.line(text.clone());
        self.found.unplaced.push(Passage { text, lines });
    }

    /// Adds an introduction.
    pub(crate) fn introduction(&mut self, text: &str) {
        let text = clean(text);
        if !has_letters(&text) || !self.introductions.insert(comparable(&text)) {
            return;
        }
        let lines = self.line(text.clone());
        self.found.introductions.push(Passage { text, lines });
    }

    /// Adds a fact of the person, or of the entry with this number. The line is what the file says about it.
    pub(crate) fn fact(&mut self, entry: Option<usize>, kind: FactKind, text: &str, line: &str) {
        let text = clean(text);
        if !has_letters(&text) {
            return;
        }
        let key = match &kind {
            FactKind::Language { language, .. } => format!("language {language}"),
            other => format!("{other:?} {}", comparable(&text)),
        };
        let line = clean(line);
        let known = self.facts.get(&(entry, key.clone())).copied();
        if let Some(known) = known {
            let known = &self.list(entry)[known];
            // A person speaks a language once, and the file says two things about it.
            if known.kind != kind || !is_same(&known.text, &text) {
                self.unplaced("", &line);
            }
            return;
        }
        let lines = self.line(line);
        let list = self.list(entry);
        list.push(IncomingFact { kind, text, lines });
        let place = list.len() - 1;
        self.facts.insert((entry, key), place);
    }

    fn list(&mut self, entry: Option<usize>) -> &mut Vec<IncomingFact> {
        match entry {
            Some(entry) => &mut self.found.entries[entry].facts,
            None => &mut self.found.facts,
        }
    }

    /// Adds what the person did, one fact for each line of the text.
    pub(crate) fn statements(&mut self, entry: Option<usize>, text: &str) {
        for item in items(text) {
            self.fact(entry, FactKind::Statement, &item, &item);
        }
    }

    /// Adds a language that the person speaks. The fluency is in the words of the file.
    pub(crate) fn language(&mut self, name: &str, fluency: &str, level: Option<Level>) {
        match read_language(name, fluency, level) {
            Some((kind, text)) => {
                let line = joined(&[name, fluency, level.and_then(Level::code).unwrap_or("")]);
                self.fact(None, kind, &text, &line);
            }
            None => self.unplaced("", &joined(&[name, fluency])),
        }
    }

    /// Adds a certificate or a license. The words tell which one it is, unless the file says it.
    pub(crate) fn certificate(
        &mut self,
        name: &str,
        organization: &str,
        date: &str,
        is_license: Option<bool>,
    ) {
        let read = self.date(name, date);
        let kind = match is_license {
            Some(true) => FactKind::License,
            Some(false) => FactKind::Certificate {
                organization: clean(organization),
                date: read,
            },
            None => read_certificate(name, organization, read),
        };
        self.fact(None, kind, name, &joined(&[name, organization, date]));
    }

    /// Reads a date. One that nobody understands waits as a text, with the name of what it belongs to.
    fn date(&mut self, of: &str, text: &str) -> Option<PartialDate> {
        let date = dates::alone(text, self.found.language);
        if date.is_none() {
            self.unplaced(of, text);
        }
        date
    }

    /// Changes the end of an entry that has no date there, when the file says which of the two it is.
    pub(crate) fn open_end(&mut self, entry: usize, end: End) {
        let entry = &mut self.found.entries[entry];
        if !matches!(entry.end, End::On(_)) {
            entry.end = end;
        }
    }

    /// Adds a job, a study or something similar, and tells its number.
    pub(crate) fn entry(&mut self, header: &Header<'_>) -> usize {
        let (organization, role) = (clean(header.organization), clean(header.role));
        let place = clean(header.place);
        let name = if organization.is_empty() {
            &role
        } else {
            &organization
        };
        let dates = [header.start, header.end]
            .map(clean)
            .into_iter()
            .filter(|date| !date.is_empty())
            .collect::<Vec<_>>()
            .join(" - ");
        let lines = self.line(joined(&[&role, &organization, &place, &dates]));
        let start = self.date(name, header.start);
        let end = if header.end.trim().is_empty() {
            start.map_or(End::Unknown, |_| header.without_end)
        } else if dates::is_current(header.end) {
            End::Current
        } else {
            self.date(name, header.end).map_or(End::Unknown, End::On)
        };
        self.found.entries.push(IncomingEntry {
            kind: header.kind,
            organization,
            role,
            place,
            start,
            end,
            facts: Vec::new(),
            lines,
            unsure_names: false,
        });
        self.found.entries.len() - 1
    }
}

/// The kind of a part of an education, by the name of what the person studied.
pub(crate) fn study_or_course(role: &str) -> EntryKind {
    if RULES.course.are_in(role) {
        EntryKind::Course
    } else {
        EntryKind::Study
    }
}

/// One sentence for an award or a publication, and then what the file says about it.
pub(crate) fn achievement(title: &str, parts: &[&str], summary: &str) -> String {
    let fields: Vec<String> = std::iter::once(&title)
        .chain(parts)
        .map(|field| clean(field))
        .filter(|field| !field.is_empty())
        .collect();
    let (text, summary) = (fields.join(", "), clean(summary));
    if summary.is_empty() || text.is_empty() {
        text + &summary
    } else {
        format!("{}. {summary}", text.trim_end_matches('.'))
    }
}

/// What a file says when it names a language, or nothing if the app does not know the language.
pub(crate) fn read_language(
    name: &str,
    fluency: &str,
    known: Option<Level>,
) -> Option<(FactKind, String)> {
    let language = RULES.spoken(name)?.to_owned();
    let of_fluency = level(fluency);
    let is_code =
        of_fluency.is_some_and(|level| level.code().is_some()) && words(fluency).len() == 1;
    let text = if clean(fluency).is_empty() || is_code {
        name.to_owned()
    } else {
        // The document writes the code of a level, and only the words say anything else.
        format!("{name} ({fluency})")
    };
    let level = known.or(of_fluency).or_else(|| level(name));
    Some((FactKind::Language { language, level }, clean(&text)))
}

/// What a certificate is. A license has no field for who gave it or when, so it is one only without them.
pub(crate) fn read_certificate(
    name: &str,
    organization: &str,
    date: Option<PartialDate>,
) -> FactKind {
    let organization = clean(organization);
    let is_license = RULES.license.are_in(name) && !RULES.course.are_in(name);
    if is_license && organization.is_empty() && date.is_none() {
        FactKind::License
    } else {
        FactKind::Certificate { organization, date }
    }
}

/// A text in one line, without signs that nobody sees.
pub(crate) fn clean(text: &str) -> String {
    line_of(text).0
}

/// The lines of a text without the signs of a list.
fn items(text: &str) -> impl Iterator<Item = String> {
    text.lines().map(|line| {
        let (text, mut spans) = line_of(line);
        if take_bullet(&mut spans) {
            spans.into_iter().map(|span| span.text).collect()
        } else {
            text
        }
    })
}

fn line_of(text: &str) -> (String, Vec<Span>) {
    let mut spans = vec![Span {
        text: text.to_owned(),
        bold: false,
        italic: false,
    }];
    tidy(&mut spans);
    for span in &mut spans {
        span.text = span.text.replace('\t', " ");
    }
    (spans.iter().map(|span| span.text.as_str()).collect(), spans)
}

fn labeled(label: &str, text: &str) -> String {
    let label = clean(label);
    if label.is_empty() {
        text.to_owned()
    } else {
        format!("{label}: {text}")
    }
}

/// The fields of one thing in a line, without the empty ones.
pub(crate) fn joined(fields: &[&str]) -> String {
    let fields: Vec<String> = fields
        .iter()
        .map(|field| clean(field))
        .filter(|field| !field.is_empty())
        .collect();
    fields.join(" · ")
}
