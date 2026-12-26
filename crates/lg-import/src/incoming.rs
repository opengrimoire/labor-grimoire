//! From the draft of a CV to what a dossier receives. Each line of the file is in a fact, in a contact detail or in
//! "not placed".

use std::collections::BTreeSet;

use lg_core::date::PartialDate;
use lg_core::dossier::Detail;
use lg_core::incoming::{Incoming, IncomingDetail, IncomingEntry, IncomingFact, Passage};
use lg_core::language::Language;
use lg_core::profile::{End, FactKind, Level};
use lg_core::text::words;

use crate::dates;
use crate::draft::{Draft, DraftEntry, Item, Place, draft, is_separator};
use crate::rules::RULES;
use crate::sheet::Sheet;

/// The most words of the school or the authority of a certificate.
const LONGEST_SCHOOL: usize = 8;
/// The most letters of an abbreviation such as "Univ.".
const LONGEST_ABBREVIATION: usize = 4;

/// Reads a sheet as a CV.
#[must_use]
pub fn incoming(sheet: &Sheet) -> Incoming {
    let draft = draft(sheet);
    let language = draft.language.unwrap_or(Language::Es);
    let lines: Vec<String> = sheet
        .lines
        .iter()
        .map(|line| spaced(&line.text()))
        .collect();
    let details = details(&draft, &lines);
    finished(&draft, language, lines, details)
}

/// What a dossier receives from a draft. Each line that nothing has is in "not placed".
pub(crate) fn finished(
    draft: &Draft,
    language: Language,
    lines: Vec<String>,
    details: Vec<IncomingDetail>,
) -> Incoming {
    let mut unplaced = Vec::new();
    let mut entries = Vec::new();
    for entry in &draft.entries {
        entries.push(entry_of(entry, &mut unplaced));
    }
    let mut facts: Vec<IncomingFact> = draft
        .skills
        .iter()
        .map(|item| fact(item, FactKind::Skill))
        .collect();
    for item in &draft.languages {
        match RULES.spoken(&item.text) {
            Some(code) => {
                let level = level(&item.text);
                let kind = FactKind::Language {
                    language: code.to_owned(),
                    level,
                };
                let mut fact = fact(item, kind);
                fact.text = without_level(&fact.text, level).to_owned();
                facts.push(fact);
            }
            None => unplaced.push(passage(item)),
        }
    }
    facts.extend(
        draft
            .certificates
            .iter()
            .map(|item| certificate(item, language)),
    );
    let mut found = Incoming {
        language,
        lines,
        details,
        introductions: introduction(&draft.summary).into_iter().collect(),
        entries,
        facts,
        unplaced,
    };
    add_lines_without_place(&mut found, &draft.places);
    found
}

/// A text without the tabs between its columns.
fn spaced(text: &str) -> String {
    text.replace('\t', " ")
}

fn passage(item: &Item) -> Passage {
    Passage {
        text: spaced(&item.text),
        lines: item.lines.clone(),
    }
}

fn fact(item: &Item, kind: FactKind) -> IncomingFact {
    IncomingFact {
        kind,
        text: spaced(&item.text),
        lines: item.lines.clone(),
    }
}

/// The contact details with the lines that say them.
fn details(draft: &Draft, lines: &[String]) -> Vec<IncomingDetail> {
    let lines_of = |text: &str| -> Vec<usize> {
        let of_contact = |line: &usize| draft.places[*line] == Place::Contact;
        let has_all = |line: &usize| lines[*line].contains(text);
        let numbers = 0..lines.len();
        if let Some(line) = numbers.clone().filter(of_contact).find(has_all) {
            return vec![line];
        }
        // A large name can need two lines.
        let parts: Vec<usize> = numbers
            .clone()
            .filter(of_contact)
            .filter(|line| text.contains(lines[*line].as_str()))
            .collect();
        if parts.is_empty() {
            // The line has more than the detail, so the person decides about the rest of it.
            return numbers.clone().find(has_all).into_iter().collect();
        }
        parts
    };
    let single = [
        (Detail::Name, &draft.name),
        (Detail::Email, &draft.email),
        (Detail::Phone, &draft.phone),
        (Detail::Place, &draft.place),
    ];
    let links = draft.links.iter().map(|link| (Detail::Link, link));
    single
        .into_iter()
        .chain(links)
        .filter(|(_, text)| !text.is_empty())
        .map(|(detail, text)| {
            let text = spaced(text);
            IncomingDetail {
                detail,
                lines: lines_of(&text),
                text,
            }
        })
        .collect()
}

/// A profile has one introduction for each direction, and a CV has one direction.
fn introduction(summary: &[Item]) -> Option<Passage> {
    let texts: Vec<String> = summary.iter().map(|item| spaced(&item.text)).collect();
    (!texts.is_empty()).then(|| Passage {
        text: texts.join(" "),
        lines: summary
            .iter()
            .flat_map(|item| item.lines.iter().copied())
            .collect(),
    })
}

/// An entry of the file. The pieces of its header that have no field go to "not placed".
fn entry_of(entry: &DraftEntry, unplaced: &mut Vec<Passage>) -> IncomingEntry {
    let mut rest = entry.rest.iter();
    let unsure_names =
        entry.organization.is_empty() && entry.role.is_empty() && !entry.rest.is_empty();
    let (organization, role) = if unsure_names {
        // Most people write the position first. A name alone without a known word is more often an employer.
        match (rest.next(), rest.next()) {
            (Some(role), Some(organization)) => (organization.clone(), role.clone()),
            (only, _) => (only.cloned().unwrap_or_default(), String::new()),
        }
    } else {
        (entry.organization.clone(), entry.role.clone())
    };
    unplaced.extend(rest.map(|piece| Passage {
        text: spaced(piece),
        lines: entry.header.clone(),
    }));
    IncomingEntry {
        kind: entry.kind,
        organization,
        role,
        place: entry.place.clone(),
        start: entry.start,
        end: entry.end,
        facts: entry
            .facts
            .iter()
            .map(|item| fact(item, FactKind::Statement))
            .collect(),
        lines: entry.header.clone(),
        unsure_names,
    }
}

/// The level that a text names with its code, or as the first language. "Fluent" is not a level that others measure.
pub(crate) fn level(text: &str) -> Option<Level> {
    let mut found: Vec<Level> = words(text)
        .iter()
        .filter_map(|word| match word.plain.trim_end_matches('+') {
            "a1" => Some(Level::A1),
            "a2" => Some(Level::A2),
            "b1" => Some(Level::B1),
            "b2" => Some(Level::B2),
            "c1" => Some(Level::C1),
            "c2" => Some(Level::C2),
            _ => None,
        })
        .collect();
    if RULES.native.are_in(text) && !RULES.almost_native.are_in(text) {
        found.push(Level::Native);
    }
    found.dedup();
    match found[..] {
        [level] => Some(level),
        _ => None,
    }
}

/// Takes the code of the level in brackets from the end, as in "Inglés (B2)", because the document writes it again.
fn without_level(text: &str, known: Option<Level>) -> &str {
    let split = text
        .strip_suffix(')')
        .and_then(|text| text.rsplit_once('('));
    match split {
        Some((name, inside))
            if known.is_some()
                && known != Some(Level::Native)
                && words(inside).len() == 1
                && level(inside) == known
                && name.contains(char::is_alphabetic) =>
        {
            name.trim_end()
        }
        _ => text,
    }
}

/// A certificate or a license. The date and the school leave the text only when a sign separates them from it, because
/// the document writes them again beside it.
fn certificate(item: &Item, language: Language) -> IncomingFact {
    let text = item.text.trim();
    if RULES.license.are_in(text) && !RULES.course.are_in(text) {
        return fact(item, FactKind::License);
    }
    let (name, organization, date) = split_brackets(text, language).unwrap_or_else(|| {
        let (text, date) =
            split_date(text, language).map_or((text, None), |(text, date)| (text, Some(date)));
        let (name, organization) = split_school(text, date.is_some()).unwrap_or((text, ""));
        (name, organization, date)
    });
    IncomingFact {
        kind: FactKind::Certificate {
            organization: spaced(organization),
            date,
        },
        text: spaced(name),
        lines: item.lines.clone(),
    }
}

/// Whether a sign stands between the parts of a certificate.
fn is_edge(sign: char) -> bool {
    is_separator(sign) || matches!(sign, ' ' | ',' | ':' | '-' | '–' | '—')
}

/// Takes the date from the start or the end of a text. At the end it needs a sign before it, because "Excel 2016" is
/// the name of a course.
fn split_date(text: &str, language: Language) -> Option<(&str, PartialDate)> {
    let mut period = dates::find(text, language)?;
    // The name can have a year too, and then the date is what follows the last sign.
    if let Some(sign) = text.rfind([',', '\t', '|'])
        && period.at.end <= sign
        && let Some(last) = dates::find(&text[sign + 1..], language)
    {
        let at = last.at.start + sign + 1..last.at.end + sign + 1;
        period = dates::Period { at, ..last };
    }
    let date = match (period.start, period.end) {
        (Some(date), End::Unknown) | (None, End::On(date)) => date,
        _ => return None,
    };
    let (before, after) = (&text[..period.at.start], &text[period.at.end..]);
    let name = if before.trim_matches(is_edge).is_empty() {
        after
    } else if after.trim_matches(is_edge).is_empty() {
        let before = before.trim_end_matches(' ');
        if let Some(sentence) = before.strip_suffix('.') {
            sentence
        } else if before.ends_with(is_edge) || text[period.at].starts_with(['(', '[']) {
            before
        } else {
            return None;
        }
    } else {
        return None;
    };
    let name = name.trim_matches(is_edge);
    (!name.is_empty()).then_some((name, date))
}

/// Reads "First aid (Red Cross, 2025)": the school and the date in one pair of brackets at the end.
fn split_brackets(text: &str, language: Language) -> Option<(&str, &str, Option<PartialDate>)> {
    let (name, inside) = text.strip_suffix(')')?.rsplit_once('(')?;
    let (school, date) = split_date(inside, language)?;
    let name = name.trim_matches(is_edge);
    let is_school = !name.is_empty() && school.starts_with(char::is_uppercase);
    is_school.then_some((name, school, Some(date)))
}

/// Whether a text reads as the name of an organization by its capital letters, as in "Amazon Web Services".
fn is_proper_name(text: &str) -> bool {
    /// Two capital letters are also in the name of many courses, as in "Power BI".
    const CAPITALS: usize = 3;
    let words: Vec<&str> = text.split_whitespace().collect();
    let is_list = text.contains('/') || words.iter().any(|word| matches!(*word, "y" | "e" | "and"));
    let capitals = words
        .iter()
        .filter(|word| word.starts_with(char::is_uppercase))
        .count();
    !is_list && capitals >= CAPITALS
}

/// Takes the school from the end of a certificate, if its words say that it is one. Before a date, the capital letters
/// of a name are enough.
fn split_school(text: &str, before_date: bool) -> Option<(&str, &str)> {
    let dashes = [" - ", " – ", " — "];
    let after_dash = dashes
        .iter()
        .filter_map(|dash| text.rfind(dash).map(|at| (at, at + dash.len())))
        .max();
    let after_sign = text
        .char_indices()
        .filter(|(_, sign)| is_separator(*sign) || *sign == ',')
        .map(|(at, sign)| (at, at + sign.len_utf8()))
        .next_back();
    // A short word before the point is an abbreviation, as in "St. Mary".
    let after_sentence = text
        .rmatch_indices(". ")
        .find(|(at, _)| {
            let last = text[..*at].split(' ').next_back().unwrap_or_default();
            last.chars().count() > LONGEST_ABBREVIATION
        })
        .map(|(at, point)| (at, at + point.len()));
    let (end, start) = after_dash.max(after_sign).max(after_sentence)?;
    let (name, school) = (text[..end].trim_matches(is_edge), text[start..].trim());
    // "Centro de Capacitación Los Arcos" is a school, and "Curso de Primeros Auxilios" after a name is the course.
    let first = school.split_whitespace().next().unwrap_or_default();
    let begins_as_course = RULES.course.are_in(first) && !RULES.course.are_in(name);
    let is_school = school.starts_with(char::is_uppercase)
        && words(school).len() <= LONGEST_SCHOOL
        && (RULES.organization.are_in(school) || (before_date && is_proper_name(school)))
        && !begins_as_course;
    (is_school && !name.is_empty()).then_some((name, school))
}

/// The most numbers of a page, as in "2 of 3". A phone can have more groups.
const PAGE_NUMBERS: usize = 2;

/// The words of a text, with one space between them.
fn plain_words(text: &str) -> Vec<String> {
    words(text).into_iter().map(|word| word.plain).collect()
}

/// The words of a line without the number of its page, as in "Rosa Tamez, page 2 of 3".
fn without_page_number(text: &str) -> String {
    let words = plain_words(text);
    let is_number =
        |word: &String| word.len() <= 3 && word.bytes().all(|sign| sign.is_ascii_digit());
    let is_page = |word: &String| {
        is_number(word) || matches!(word.as_str(), "page" | "pagina" | "pag" | "of" | "de")
    };
    let end = words
        .iter()
        .rposition(|word| !is_page(word))
        .map_or(0, |last| last + 1);
    let numbers = words[end..].iter().filter(|word| is_number(word)).count();
    let is_page_number = (1..=PAGE_NUMBERS).contains(&numbers);
    words[..if is_page_number { end } else { words.len() }].join(" ")
}

/// Whether a line that the pages repeat has something that no other line has. Its text is then known.
fn says_more(text: &str, known: &mut Vec<String>) -> bool {
    let is_new = text
        .split(is_separator)
        .map(without_page_number)
        .any(|piece| !piece.is_empty() && !known.iter().any(|line| line.contains(&piece)));
    if is_new {
        known.push(plain_words(text).join(" "));
    }
    is_new
}

/// Adds the lines that nothing else has, so that the person sees everything that the file says.
fn add_lines_without_place(found: &mut Incoming, places: &[Place]) {
    let mut placed: BTreeSet<usize> = BTreeSet::new();
    placed.extend(found.details.iter().flat_map(|detail| &detail.lines));
    placed.extend(found.introductions.iter().flat_map(|text| &text.lines));
    placed.extend(found.facts.iter().flat_map(|fact| &fact.lines));
    placed.extend(found.unplaced.iter().flat_map(|text| &text.lines));
    for entry in &found.entries {
        placed.extend(&entry.lines);
        placed.extend(entry.facts.iter().flat_map(|fact| &fact.lines));
    }
    let mut known: Vec<String> = places
        .iter()
        .zip(&found.lines)
        .filter(|(place, _)| **place != Place::Furniture)
        .map(|(_, text)| plain_words(text).join(" "))
        .collect();
    for (line, place) in places.iter().enumerate() {
        let is_missing = match place {
            Place::Title => false,
            Place::Furniture => {
                !placed.contains(&line) && says_more(&found.lines[line], &mut known)
            }
            // A line can have a detail and something else, and then the whole line waits.
            Place::Nowhere => true,
            Place::Contact | Place::Summary | Place::Entry(_) | Place::List => {
                !placed.contains(&line)
            }
        };
        let text = &found.lines[line];
        if is_missing && text.contains(char::is_alphanumeric) {
            found.unplaced.push(Passage {
                text: text.clone(),
                lines: vec![line],
            });
        }
    }
    found
        .unplaced
        .sort_by_key(|text| text.lines.first().copied());
}

#[cfg(test)]
mod tests {
    use lg_core::profile::EntryKind;

    use super::*;

    fn read(text: &str) -> Incoming {
        incoming(&crate::read_text(text).expect("a text"))
    }

    fn item(text: &str) -> Item {
        Item {
            text: text.to_owned(),
            lines: vec![0],
        }
    }

    #[test]
    fn each_line_of_a_cv_ends_somewhere() {
        let found = read(
            "Inés Robledo\n\
             ines@example.com | 33 5550 0118\n\
             Edad: 31\n\n\
             EXPERIENCIA\n\
             Cajera, Tienda Roble, 2018 - 2021\n\
             • Cobré a 200 clientes al día\n\n\
             IDIOMAS\n\
             Inglés B1\n\
             Lengua klingon\n\n\
             PASATIEMPOS\n\
             Ajedrez",
        );
        let texts: Vec<&str> = found
            .unplaced
            .iter()
            .map(|passage| passage.text.as_str())
            .collect();
        assert_eq!(texts, ["Edad: 31", "Lengua klingon", "Ajedrez"]);
        let lines: Vec<(Detail, &[usize])> = found
            .details
            .iter()
            .map(|detail| (detail.detail, detail.lines.as_slice()))
            .collect();
        assert_eq!(
            lines,
            [
                (Detail::Name, &[0][..]),
                (Detail::Email, &[1][..]),
                (Detail::Phone, &[1][..]),
            ]
        );
        assert_eq!(found.entries[0].kind, EntryKind::Job);
        assert_eq!(found.entries[0].facts[0].lines, [5]);
    }

    #[test]
    fn a_level_needs_its_code_or_the_first_language() {
        for (text, expected) in [
            ("Inglés (B2)", Some(Level::B2)),
            ("English, C1", Some(Level::C1)),
            ("Español nativo", Some(Level::Native)),
            ("Spanish: mother tongue", Some(Level::Native)),
            ("Inglés intermedio alto", None),
            ("Fluent English", None),
            ("English B1-B2", None),
            ("Near native English", None),
        ] {
            assert_eq!(level(text), expected, "{text}");
        }
    }

    #[test]
    fn a_level_in_brackets_leaves_the_words_of_a_language() {
        for (text, expected) in [
            ("Inglés intermedio alto (B2)", "Inglés intermedio alto"),
            ("English C1", "English C1"),
            ("Español (nativo)", "Español (nativo)"),
            ("Inglés (B2 First)", "Inglés (B2 First)"),
        ] {
            assert_eq!(without_level(text, level(text)), expected);
        }
    }

    #[test]
    fn a_language_without_two_letters_has_its_own_code() {
        assert_eq!(RULES.spoken("Náhuatl, lengua materna"), Some("nah"));
        assert_eq!(RULES.spoken("Lengua de señas mexicana"), Some("mfs"));
        assert_eq!(RULES.spoken("Inglés y francés"), None);
    }

    #[test]
    fn a_certificate_gives_its_school_and_date_only_when_they_are_apart() {
        let read = |text: &str| {
            let fact = certificate(&item(text), Language::Es);
            let (organization, date) = match fact.kind {
                FactKind::Certificate { organization, date } => (organization, date),
                other => panic!("{text} is {other:?}"),
            };
            (
                fact.text,
                organization,
                date.map(|date| date.to_string()).unwrap_or_default(),
            )
        };
        let expected = |text: &str, organization: &str, date: &str| {
            (text.to_owned(), organization.to_owned(), date.to_owned())
        };
        assert_eq!(
            read("Curso de PLC básico, 40 horas, Centro Automata Querétaro, noviembre 2018"),
            expected(
                "Curso de PLC básico, 40 horas",
                "Centro Automata Querétaro",
                "2018-11"
            )
        );
        assert_eq!(
            read("Soporte vital básico (BLS)\t2025"),
            expected("Soporte vital básico (BLS)", "", "2025")
        );
        for text in [
            "Primeros auxilios. Academia Digital Bahía. 05/2025",
            "Primeros auxilios (Academia Digital Bahía, 05/2025)",
            "Mayo 2025: Primeros auxilios, Academia Digital Bahía",
            "05/2025 Primeros auxilios – Academia Digital Bahía",
        ] {
            assert_eq!(
                read(text),
                expected("Primeros auxilios", "Academia Digital Bahía", "2025-05"),
                "{text}"
            );
        }
        for (text, name, school) in [
            (
                "Primeros auxilios y RCP, Centro de Capacitación Los Arcos, 2023",
                "Primeros auxilios y RCP",
                "Centro de Capacitación Los Arcos",
            ),
            (
                "Developer, Associate (expired in 2024), Amazon Web Services, 2023",
                "Developer, Associate (expired in 2024)",
                "Amazon Web Services",
            ),
            (
                "Taller de soldadura, Capacitación Industrial Regia Norte, 2023",
                "Taller de soldadura",
                "Capacitación Industrial Regia Norte",
            ),
            (
                "Cruz Roja Mexicana, Curso de Primeros Auxilios Básicos, 2023",
                "Cruz Roja Mexicana, Curso de Primeros Auxilios Básicos",
                "",
            ),
            ("Excel, Word y Power BI, 2023", "Excel, Word y Power BI", ""),
        ] {
            assert_eq!(read(text), expected(name, school, "2023"), "{text}");
        }
        for whole in [
            "Curso de Excel 2016",
            "AWS Certified Developer, Associate (expired in 2024)",
            "Power BI, Microsoft",
            "Taller, St. Univ. Hospitalario",
        ] {
            assert_eq!(read(whole), expected(whole, "", ""));
        }
    }

    #[test]
    fn a_license_keeps_its_whole_text() {
        let text = "Licencia de conducir, vigente hasta 2028";
        let fact = certificate(&item(text), Language::Es);
        assert_eq!(fact.kind, FactKind::License);
        assert_eq!(fact.text, text);
    }

    #[test]
    fn names_that_nothing_proves_are_in_a_field_and_marked() {
        let found = read("Work experience\nLumbre    2020 - 2022\nVarela\n- Closed the desk");
        let entry = &found.entries[0];
        assert!(entry.unsure_names);
        assert_eq!(
            (entry.role.as_str(), entry.organization.as_str()),
            ("Lumbre", "Varela")
        );
        assert!(found.unplaced.is_empty());
    }
}
