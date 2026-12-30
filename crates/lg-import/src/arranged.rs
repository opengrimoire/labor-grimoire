//! A file whose lines somebody else arranged, such as a model. The arrangement is only a claim: each text has to be in
//! its lines, the dates come from the lines, and what is left of a line goes to "not placed".

use std::ops::Range;

use lg_core::incoming::{ArrangedEntry, Arrangement, Incoming, Passage};
use lg_core::language::Language;
use lg_core::profile::End;
use lg_core::text::words;

use crate::dates::{self, Period};
use crate::draft::{Draft, DraftEntry, Item, Place};
use crate::incoming::finished;
use crate::rules::RULES;

/// The most words of a label before a colon, as in "Programs: Excel".
const LONGEST_LABEL: usize = 4;
/// A word of more letters than this says something, so it does not go away in silence.
const JOINING_LETTERS: usize = 2;

/// Reads a file again with an arrangement of its lines. The contact details stay as the first reading found them.
#[must_use]
pub fn arranged(first: &Incoming, arrangement: &Arrangement) -> Incoming {
    let mut file = File {
        lines: &first.lines,
        said: vec![Vec::new(); first.lines.len()],
    };
    for detail in &first.details {
        file.find(&detail.text, &detail.lines);
    }
    let entries = arrangement.entries.iter();
    let mut draft = Draft {
        language: Some(first.language),
        entries: entries
            .filter_map(|entry| file.entry(entry, first.language))
            .collect(),
        summary: file.items(&arrangement.introductions),
        skills: file.items(&arrangement.skills),
        languages: file.items(&arrangement.languages),
        certificates: file.items(&arrangement.certificates),
        ..Draft::default()
    };
    draft.places = (0..first.lines.len())
        .map(|line| file.place(line))
        .collect();
    finished(
        &draft,
        first.language,
        first.lines.clone(),
        first.details.clone(),
    )
}

/// The lines, and which bytes of each one are in something.
struct File<'a> {
    lines: &'a [String],
    said: Vec<Vec<Range<usize>>>,
}

impl File<'_> {
    /// The text as its lines have it, or nothing when they do not say it. Capitals, accents and signs can differ.
    fn find(&mut self, text: &str, lines: &[usize]) -> Option<String> {
        let lines: Vec<usize> = lines
            .iter()
            .copied()
            .filter(|line| *line < self.lines.len())
            .collect();
        let mut whole = String::new();
        let mut starts = Vec::new();
        for line in &lines {
            starts.push(whole.len());
            whole.push_str(&self.lines[*line]);
            whole.push(' ');
        }
        let wanted: Vec<String> = words(text).into_iter().map(|word| word.plain).collect();
        let all = words(&whole);
        let has_all =
            |window: &&[lg_core::text::Word]| window.iter().map(|word| &word.plain).eq(&wanted);
        let found = all.windows(wanted.len().max(1)).find(has_all)?;
        let place = with_signs(&whole, found.first()?.place.start..found.last()?.place.end);
        for (start, line) in starts.iter().zip(&lines) {
            let end = start + self.lines[*line].len();
            let (from, to) = (place.start.max(*start), place.end.min(end));
            if from < to {
                self.said[*line].push(from - start..to - start);
            }
        }
        Some(whole[place].trim().to_owned())
    }

    fn items(&mut self, items: &[Passage]) -> Vec<Item> {
        let found = items.iter().filter_map(|item| {
            Some(Item {
                text: self.find(&item.text, &item.lines)?,
                lines: item.lines.clone(),
            })
        });
        found.collect()
    }

    fn entry(&mut self, entry: &ArrangedEntry, language: Language) -> Option<DraftEntry> {
        let mut field = |text: &str| self.find(text, &entry.lines).unwrap_or_default();
        let (role, organization, place) = (
            field(&entry.role),
            field(&entry.organization),
            field(&entry.place),
        );
        let facts = self.items(&entry.facts);
        // Without a name there is nothing to hold the facts, so its lines wait for the person.
        if role.is_empty() && organization.is_empty() {
            for line in entry
                .lines
                .iter()
                .chain(facts.iter().flat_map(|fact| &fact.lines))
            {
                if let Some(said) = self.said.get_mut(*line) {
                    said.clear();
                }
            }
            return None;
        }
        let period = entry.lines.iter().find_map(|line| {
            let period = dates::find(self.lines.get(*line)?, language)?;
            self.said[*line].push(period.at.clone());
            Some(period)
        });
        let Period { start, end, .. } = period.unwrap_or(Period {
            start: None,
            end: End::Unknown,
            at: 0..0,
        });
        Some(DraftEntry {
            kind: entry.kind,
            organization,
            role,
            place,
            start,
            end,
            facts,
            header: entry.lines.clone(),
            rest: Vec::new(),
        })
    }

    /// Whether the person still has to see a line.
    fn place(&self, line: usize) -> Place {
        let text = &self.lines[line];
        if RULES.part_of(text).is_some() {
            return Place::Title;
        }
        let said = &self.said[line];
        let label = text
            .find(':')
            .filter(|end| words(&text[..*end]).len() <= LONGEST_LABEL);
        let is_said = |at: &Range<usize>| {
            said.iter()
                .any(|said| said.start <= at.start && at.end <= said.end)
                || (!said.is_empty() && label.is_some_and(|end| at.end <= end))
        };
        let left = words(text)
            .into_iter()
            .any(|word| word.plain.chars().count() > JOINING_LETTERS && !is_said(&word.place));
        if left { Place::Nowhere } else { Place::List }
    }
}

/// The place of some words with the signs that belong to them, as in "(B2)", "$5,000" and "C++".
fn with_signs(text: &str, place: Range<usize>) -> Range<usize> {
    let is_open = |sign: char| {
        matches!(
            sign,
            '(' | '[' | '$' | '€' | '¿' | '¡' | '"' | '«' | '“' | '.' | '+'
        )
    };
    let is_close = |sign: char| {
        matches!(
            sign,
            ')' | ']' | '%' | '+' | '#' | '?' | '!' | '"' | '»' | '”' | '.'
        )
    };
    let before: usize = text[..place.start]
        .chars()
        .rev()
        .take_while(|sign| is_open(*sign))
        .map(char::len_utf8)
        .sum();
    let after: usize = text[place.end..]
        .chars()
        .take_while(|sign| is_close(*sign))
        .map(char::len_utf8)
        .sum();
    place.start - before..place.end + after
}

#[cfg(test)]
mod tests {
    use lg_core::date::PartialDate;
    use lg_core::profile::{EntryKind, FactKind, Level};

    use super::*;

    const LINES: [&str; 8] = [
        "rosa@example.com",
        "Experiencia",
        "Tienda Sol Cajera marzo de 2019 a junio de 2021 Toluca",
        "Atendí la caja y cobré $5,000 al día. Capacité a 3 personas.",
        "Programas: Excel, C++",
        "Inglés (B2)",
        "Beca al mérito escolar",
        "Página 1",
    ];

    fn item(text: &str, lines: &[usize]) -> Passage {
        Passage {
            text: text.into(),
            lines: lines.to_vec(),
        }
    }

    fn first() -> Incoming {
        let first = crate::incoming::incoming(&crate::read_text(&LINES.join("\n")).unwrap());
        assert_eq!(first.lines, LINES);
        first
    }

    fn entry() -> ArrangedEntry {
        ArrangedEntry {
            kind: EntryKind::Job,
            role: "cajera".into(),
            organization: "Tienda Sol".into(),
            place: "Toluca".into(),
            lines: vec![2],
            facts: vec![
                item("Atendi la caja y cobré $5,000 al día", &[3]),
                item("Capacité a 3 personas", &[3]),
            ],
        }
    }

    fn unplaced(found: &Incoming) -> Vec<&str> {
        found
            .unplaced
            .iter()
            .map(|passage| passage.text.as_str())
            .collect()
    }

    #[test]
    fn an_arrangement_becomes_what_the_file_says() {
        let found = arranged(
            &first(),
            &Arrangement {
                entries: vec![entry()],
                skills: vec![item("Excel", &[4]), item("C++", &[4])],
                languages: vec![item("Inglés (B2)", &[5])],
                ..Arrangement::default()
            },
        );
        let job = &found.entries[0];
        assert_eq!(
            (
                job.role.as_str(),
                job.organization.as_str(),
                job.place.as_str()
            ),
            ("Cajera", "Tienda Sol", "Toluca")
        );
        assert_eq!(job.start, PartialDate::month_of(2019, 3));
        assert_eq!(job.end, End::On(PartialDate::month_of(2021, 6).unwrap()));
        assert_eq!(job.facts[0].text, "Atendí la caja y cobré $5,000 al día.");
        assert_eq!(job.facts[1].text, "Capacité a 3 personas.");
        assert_eq!(found.facts[1].text, "C++");
        let level = Some(Level::B2);
        assert_eq!(
            found.facts[2].kind,
            FactKind::Language {
                language: "en".into(),
                level
            }
        );
        assert_eq!(unplaced(&found), ["Beca al mérito escolar", "Página 1"]);
        assert_eq!(found.details, first().details);
    }

    #[test]
    fn what_the_lines_do_not_say_does_not_come_in() {
        let mut job = entry();
        job.organization = "Banco Luna".into();
        job.facts = vec![item("Dirigí a 3 personas", &[3]), item("Excel", &[3])];
        let found = arranged(
            &first(),
            &Arrangement {
                entries: vec![job],
                ..Arrangement::default()
            },
        );
        assert_eq!(found.entries[0].organization, "");
        assert!(found.entries[0].facts.is_empty());
        assert!(unplaced(&found).contains(&LINES[2]));
        assert!(unplaced(&found).contains(&LINES[3]));
    }

    #[test]
    fn an_entry_without_a_name_leaves_its_lines_to_the_person() {
        let mut job = entry();
        job.role = "Gerente".into();
        job.organization = String::new();
        let found = arranged(
            &first(),
            &Arrangement {
                entries: vec![job],
                ..Arrangement::default()
            },
        );
        assert!(found.entries.is_empty());
        assert!(unplaced(&found).contains(&LINES[2]));
        assert!(unplaced(&found).contains(&LINES[3]));
    }

    #[test]
    fn the_rest_of_a_line_is_not_lost() {
        let mut job = entry();
        job.facts.pop();
        let found = arranged(
            &first(),
            &Arrangement {
                entries: vec![job],
                ..Arrangement::default()
            },
        );
        assert!(unplaced(&found).contains(&LINES[3]));
        assert!(!unplaced(&found).contains(&LINES[2]));
    }
}
