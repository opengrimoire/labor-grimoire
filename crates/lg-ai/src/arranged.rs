//! How a model arranges the lines of a file. The import compares each text with its lines before anything counts.

use lg_core::incoming::{ArrangedEntry, Arrangement, Passage};
use lg_core::profile::EntryKind;
use serde::Deserialize;

use crate::answer::{Unread, text};
use crate::request::Request;

/// The most things of one list.
const MOST_THINGS: usize = 500;

/// The object of the answer. Dates are not here: the reader of the import takes them from the lines.
#[derive(Deserialize)]
pub(crate) struct Object {
    #[serde(default)]
    introductions: Vec<Piece>,
    #[serde(default)]
    entries: Vec<EntryPiece>,
    #[serde(default)]
    skills: Vec<Piece>,
    #[serde(default)]
    languages: Vec<Piece>,
    #[serde(default)]
    certificates: Vec<Piece>,
}

#[derive(Deserialize)]
struct Piece {
    text: String,
    lines: Vec<usize>,
}

#[derive(Deserialize)]
struct EntryPiece {
    kind: EntryKind,
    #[serde(default)]
    role: Option<String>,
    #[serde(default)]
    organization: Option<String>,
    #[serde(default)]
    place: Option<String>,
    lines: Vec<usize>,
    #[serde(default)]
    facts: Vec<Piece>,
}

pub(crate) fn arranged(object: Object, request: &Request) -> Result<Arrangement, Unread> {
    let entries = object.entries.into_iter().take(MOST_THINGS).map(|entry| {
        let field = |field: Option<String>| {
            field
                .and_then(|field| text(&field, request))
                .unwrap_or_default()
        };
        Ok(ArrangedEntry {
            kind: entry.kind,
            role: field(entry.role),
            organization: field(entry.organization),
            place: field(entry.place),
            lines: lines(&entry.lines, request)?,
            facts: quoted(entry.facts, request)?,
        })
    });
    let arrangement = Arrangement {
        entries: entries.collect::<Result<_, Unread>>()?,
        introductions: quoted(object.introductions, request)?,
        skills: quoted(object.skills, request)?,
        languages: quoted(object.languages, request)?,
        certificates: quoted(object.certificates, request)?,
    };
    if arrangement == Arrangement::default() {
        Err(Unread::Nothing)
    } else {
        Ok(arrangement)
    }
}

fn quoted(pieces: Vec<Piece>, request: &Request) -> Result<Vec<Passage>, Unread> {
    let mut list = Vec::new();
    for piece in pieces.into_iter().take(MOST_THINGS) {
        let lines = lines(&piece.lines, request)?;
        if let Some(text) = text(&piece.text, request)
            && !lines.is_empty()
        {
            list.push(Passage { text, lines });
        }
    }
    Ok(list)
}

/// The lines from zero. A line that the file does not have means that the answer is not about it.
fn lines(numbers: &[usize], request: &Request) -> Result<Vec<usize>, Unread> {
    let mut lines = Vec::new();
    for number in numbers {
        let line = number
            .checked_sub(1)
            .filter(|line| *line < request.source().len());
        lines.push(line.ok_or(Unread::WrongForm)?);
    }
    lines.sort_unstable();
    lines.dedup();
    Ok(lines)
}
