//! From the lines of a CV to a draft. A line that the rules are not sure of is never lost and never guessed: it stays
//! in "not placed", and the person decides.

use std::collections::{HashMap, HashSet};

use lg_core::date::PartialDate;
use lg_core::language::Language;
use lg_core::profile::{End, EntryKind};
use lg_core::text::plain;

use crate::dates::{self, Period};
use crate::details::{is_detail, is_email, is_link, is_phone};
use crate::rules::{Field, Label, Part, RULES};
use crate::sheet::{Line, Sheet, has_letters};

/// The most words of a line that names a job.
const LONGEST_HEADER: usize = 16;

/// The most words before "since 2022" in a line that names a job. With more words, it is the end of a sentence.
const LONGEST_BEFORE_SINCE: usize = 7;
/// The fewest items of a line where "Excel, inventory control, scheduling" are three skills.
const ITEMS_OF_FLAT_LIST: usize = 4;
/// The most lines above the dates of a job.
const HEADER_LINES: usize = 3;
/// The most words of a name.
const LONGEST_NAME: usize = 6;
/// A skill longer than this many words is not split at its commas.
const LONGEST_ITEM: usize = 9;

/// Where a line of the file went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// It names a part of the CV.
    Title,
    /// It tells who the person is or how to reach them.
    Contact,
    /// It is part of the introduction.
    Summary,
    /// It belongs to the entry with this number.
    Entry(usize),
    /// It belongs to a list of skills, languages or certificates.
    List,
    /// Each page repeats it, as the number of the page.
    Furniture,
    /// The rules are not sure, and the person decides.
    Nowhere,
}

/// Something that the file says, with the lines that say it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// The text.
    pub text: String,
    /// The lines of the sheet that say it.
    pub lines: Vec<usize>,
}

/// A job, a study or something similar. An empty field is one that the rules are not sure of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraftEntry {
    /// What it is.
    pub kind: EntryKind,
    /// The employer or the school.
    pub organization: String,
    /// The position or the degree.
    pub role: String,
    /// City and state.
    pub place: String,
    /// When it began.
    pub start: Option<PartialDate>,
    /// When it ended.
    pub end: End,
    /// What the person did.
    pub facts: Vec<Item>,
    /// The lines that name it, as the file has them.
    pub header: Vec<usize>,
    /// Pieces of these lines that are in no field.
    pub rest: Vec<String>,
}

/// What a file says about a person, before the person confirms it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    /// The language of the file.
    pub language: Option<Language>,
    /// The whole name.
    pub name: String,
    /// Email address.
    pub email: String,
    /// Phone number.
    pub phone: String,
    /// City and state.
    pub place: String,
    /// Pages of the person.
    pub links: Vec<String>,
    /// Paragraphs of the introduction.
    pub summary: Vec<Item>,
    /// Jobs, studies and similar, in the order of the file.
    pub entries: Vec<DraftEntry>,
    /// What the person can do or use.
    pub skills: Vec<Item>,
    /// Languages with their level.
    pub languages: Vec<Item>,
    /// Courses without details, certificates and licenses.
    pub certificates: Vec<Item>,
    /// Where each line of the sheet went.
    pub places: Vec<Place>,
}

/// Reads a sheet as a CV.
#[must_use]
pub fn draft(sheet: &Sheet) -> Draft {
    let language = Language::of(sheet.lines.iter().map(Line::text));
    let mut parts = parts(sheet);
    let mut reading = Reading {
        lines: &sheet.lines,
        language,
        body: body_look(&sheet.lines),
        names_have_places: parts
            .iter()
            .filter(|part| !matches!(part.part, None | Some(Part::Contact)))
            .flat_map(|part| &part.lines)
            .map(|line| &sheet.lines[*line])
            .filter(|line| !line.bullet && word_count(&line.text()) <= LONGEST_HEADER)
            .any(|line| {
                pieces(line, None)
                    .iter()
                    .any(|piece| is_organization_with_place(piece))
            }),
        names_have_cities: false,
        draft: Draft {
            language: Some(language),
            places: sheet.lines.iter().map(first_place).collect(),
            ..Draft::default()
        },
        raw: Vec::new(),
    };
    for part in &parts {
        if let Some(title) = part.title {
            reading.draft.places[title] = Place::Title;
        }
    }
    let name = reading.name(&parts);
    if let Some(name) = name {
        join_head(&mut parts, name);
    }
    // Where the person lives tells what a city after the name of an employer is, and it can be in the last column.
    let (contacts, others): (Vec<&Section>, Vec<&Section>) = parts
        .iter()
        .partition(|part| matches!(part.part, None | Some(Part::Contact)));
    for part in contacts {
        reading.part(part);
    }
    reading.names_have_cities = reading.count_home_cities(&others) >= 2;
    for part in others {
        reading.part(part);
    }
    reading.repeated_lines();
    reading.name_fields();
    reading.draft
}

/// Where a line belongs before the rules read it.
fn first_place(line: &Line) -> Place {
    if line.furniture {
        Place::Furniture
    } else if RULES.document.are_in(&line.text()) {
        Place::Title
    } else {
        Place::Nowhere
    }
}

/// A file can have the name and the contact details in a box that the reader takes after a part of the CV. The lines
/// from the name to the next title are the head of the CV, wherever they are.
fn join_head(parts: &mut [Section], name: usize) {
    let Some((head, others)) = parts.split_first_mut() else {
        return;
    };
    for part in others {
        if let Some(at) = part.lines.iter().position(|line| *line == name) {
            head.lines.extend(part.lines.split_off(at));
            return;
        }
    }
}

/// Lines below one title. The first part has none.
struct Section {
    part: Option<Part>,
    title: Option<usize>,
    /// The text after the title in the same line, as in "Languages: English".
    inline: Option<Item>,
    lines: Vec<usize>,
}

/// How a line looks. Titles look the same in one file, and so do the names of the jobs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Look {
    /// The size in half points.
    size: u16,
    bold: bool,
    italic: bool,
    upper: bool,
    heading: bool,
}

fn look(line: &Line) -> Look {
    let text = line.text();
    let first = line.spans.iter().find(|span| has_letters(&span.text));
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a size of letters is small"
    )]
    let size = (line.size * 2.0).round().clamp(0.0, 1000.0) as u16;
    Look {
        size,
        bold: first.is_some_and(|span| span.bold),
        italic: first.is_some_and(|span| span.italic),
        upper: text.chars().any(char::is_alphabetic) && !text.chars().any(char::is_lowercase),
        heading: line.heading,
    }
}

fn body_look(lines: &[Line]) -> Option<Look> {
    let mut letters: HashMap<Look, usize> = HashMap::new();
    for line in lines {
        *letters.entry(look(line)).or_default() += line.text().chars().count();
    }
    letters
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(look, _)| look)
}

fn word_count(text: &str) -> usize {
    text.split_whitespace()
        .filter(|word| has_letters(word))
        .count()
}

/// Splits the sheet at its titles.
fn parts(sheet: &Sheet) -> Vec<Section> {
    let lines = &sheet.lines;
    let body = body_look(lines);
    let known: Vec<Option<Part>> = lines
        .iter()
        .map(|line| {
            let text = line.text();
            (!line.bullet && !line.furniture && !text.contains('\t'))
                .then(|| RULES.part_of(&text))
                .flatten()
        })
        .collect();
    // The look of most of the known titles tells the other ones. It has to differ from the text.
    let mut looks: HashMap<Look, usize> = HashMap::new();
    for (line, _) in lines.iter().zip(&known).filter(|(_, part)| part.is_some()) {
        *looks.entry(look(line)).or_default() += 1;
    }
    let usual_title = looks
        .into_iter()
        .filter(|(_, count)| *count >= 2)
        .max_by_key(|(_, count)| *count)
        .map(|(look, _)| look);
    let stands_out = |title: Look| {
        title.heading || title.upper || body.is_some_and(|body| title.size > body.size + 1)
    };
    let mut sections = vec![Section {
        part: None,
        title: None,
        inline: None,
        lines: Vec::new(),
    }];
    for (index, line) in lines.iter().enumerate() {
        if first_place(line) != Place::Nowhere {
            continue;
        }
        let text = line.text();
        // A word such as "Software" in a list of skills is not a title if the other titles look different.
        let part = known[index].filter(|_| {
            usual_title.is_none_or(|title| {
                look(line) == title || !stands_out(title) || stands_out(look(line))
            })
        });
        let unknown_title = || {
            usual_title.is_some_and(|title| stands_out(title) && look(line) == title)
                && !line.bullet
                && sections.len() > 1
                && word_count(&text) <= 5
                && !text.contains(|sign: char| {
                    sign.is_ascii_digit() || matches!(sign, '\t' | '|' | '@')
                })
        };
        if part.is_some() || unknown_title() {
            sections.push(Section {
                part: Some(part.unwrap_or_else(|| RULES.part_of_unknown(&text))),
                title: Some(index),
                inline: None,
                lines: Vec::new(),
            });
        } else if let Some((part, rest)) = inline_title(line, &text) {
            sections.push(Section {
                part: Some(part),
                title: None,
                inline: Some(Item {
                    text: rest,
                    lines: vec![index],
                }),
                lines: Vec::new(),
            });
        } else if let Some(section) = sections.last_mut() {
            // "Languages: English" can be one of the groups of the skills, and the next group goes on with them.
            if section.inline.is_some() && RULES.in_group(&text).is_some() {
                sections.push(Section {
                    part: Some(Part::Skill),
                    title: None,
                    inline: None,
                    lines: vec![index],
                });
                continue;
            }
            section.lines.push(index);
        }
    }
    sections
}

/// Reads a title that has its list in the same line. Only a list can be so short.
fn inline_title(line: &Line, text: &str) -> Option<(Part, String)> {
    if line.bullet {
        return None;
    }
    let (title, rest) = text.split_once([':', '\t'])?;
    let part = RULES.part_of(title)?;
    let is_list = matches!(part, Part::Skill | Part::Language | Part::Certificate);
    (is_list && has_letters(rest)).then(|| (part, rest.trim().to_owned()))
}

/// The header of an entry, before its fields have a name.
struct RawEntry {
    entry: usize,
    part: Part,
    /// The pieces that can be an organization or a role.
    pieces: Vec<String>,
    /// It has fewer lines than the others above its dates, as the second role in the same company.
    is_short: bool,
    /// The organization and the role that a label names, as in "Employer: Hotel Mirador".
    named: [Option<String>; 2],
    /// The entry before it in the same part.
    before: Option<usize>,
    /// The words between the pieces say that the role is the first one.
    has_role_first: bool,
}

/// How many entries of a file have the organization first, and how many have the role first.
#[derive(Clone, Copy, Default)]
struct Votes {
    organization: usize,
    role: usize,
}

impl Votes {
    fn add(&mut self, raw: &RawEntry) {
        if let [first, second, ..] = raw.pieces.as_slice() {
            match cue(first).cmp(&cue(second)) {
                std::cmp::Ordering::Greater => self.organization += 1,
                std::cmp::Ordering::Less => self.role += 1,
                std::cmp::Ordering::Equal => {}
            }
        }
    }

    /// Whether the organization is first. Votes that are too even decide nothing.
    fn organization_first(self) -> Option<bool> {
        if self.organization > self.role * 2 {
            Some(true)
        } else if self.role > self.organization * 2 {
            Some(false)
        } else {
            None
        }
    }
}

struct Reading<'a> {
    lines: &'a [Line],
    language: Language,
    body: Option<Look>,
    /// The file writes "Organization, Region" in one piece.
    names_have_places: bool,
    /// The file writes "Organization, City" without a region.
    names_have_cities: bool,
    draft: Draft,
    raw: Vec<RawEntry>,
}

impl Reading<'_> {
    fn text(&self, line: usize) -> String {
        self.lines[line].text()
    }

    /// How many lines end in the city where the person lives, after something else.
    fn count_home_cities(&self, sections: &[&Section]) -> usize {
        sections
            .iter()
            .flat_map(|section| &section.lines)
            .filter(|line| !self.lines[**line].bullet && self.is_header(**line))
            .filter(|line| {
                pieces(&self.lines[**line], None).iter().any(|piece| {
                    piece
                        .rsplit_once(',')
                        .is_some_and(|(_, city)| is_city_of(city, &self.draft.place))
                })
            })
            .count()
    }

    /// Takes a city without its region from the end of a name such as "Hotel Mirador, Guadalajara".
    fn without_city(&self, name: &str) -> Option<(String, String)> {
        /// A longer text after the comma is not a city.
        const LONGEST: usize = 4;
        let (before, city) = name.rsplit_once(',')?;
        let (before, city) = (trimmed(before), trimmed(city));
        let is_name = city.starts_with(char::is_uppercase)
            && (1..=LONGEST).contains(&word_count(city))
            && cue(city) == 0;
        let repeats = plain(before).ends_with(&format!(" {}", plain(city)));
        let is_city = is_city_of(city, &self.draft.place)
            || (cue(before) > 0 && (repeats || self.names_have_cities));
        (is_name && is_city && has_letters(before)).then(|| (before.to_owned(), city.to_owned()))
    }

    /// Takes the name that a label tells, as in "Name: Rosa Tamez".
    fn labeled_name(&mut self, parts: &[Section]) -> Option<usize> {
        let (line, name) = parts
            .iter()
            .filter(|part| matches!(part.part, None | Some(Part::Contact)))
            .flat_map(|part| &part.lines)
            .find_map(|line| {
                let text = self.text(*line);
                let name = RULES.person_name(&text)?;
                (word_count(name) <= LONGEST_NAME && !name.contains('\t'))
                    .then(|| (*line, name.to_owned()))
            })?;
        self.draft.name = name;
        self.draft.places[line] = Place::Contact;
        Some(line)
    }

    /// Takes the largest line of the first page that is not a title, and tells which one it is.
    fn name(&mut self, parts: &[Section]) -> Option<usize> {
        if let Some(line) = self.labeled_name(parts) {
            return Some(line);
        }
        let is_name = |lines: &[Line], line: usize| {
            let text = lines[line].text();
            (1..=LONGEST_NAME).contains(&word_count(&text))
                && !text.contains(|sign: char| {
                    sign.is_ascii_digit() || matches!(sign, '@' | '|' | ':' | '\t')
                })
                && lines[line].page == 0
        };
        let head = parts
            .first()
            .map(|part| part.lines.as_slice())
            .unwrap_or_default();
        let largest = |lines: &mut dyn Iterator<Item = usize>| {
            lines.fold(None::<usize>, |best, line| match best {
                Some(best) if self.lines[best].size + 0.5 >= self.lines[line].size => Some(best),
                _ => Some(line),
            })
        };
        let of_titles = parts
            .iter()
            .filter_map(|part| part.title)
            .map(|title| self.lines[title].size)
            .fold(0.0, f32::max);
        let everywhere = parts
            .iter()
            .flat_map(|part| part.lines.iter().copied())
            .filter(|line| is_name(self.lines, *line));
        let found = largest(
            &mut head
                .iter()
                .copied()
                .filter(|line| is_name(self.lines, *line)),
        )
        .or_else(|| {
            // The name can be in a column that the reader takes later.
            largest(&mut everywhere.into_iter()).filter(|line| self.lines[*line].size > of_titles)
        });
        let line = found?;
        self.draft.name = self.text(line);
        self.draft.places[line] = Place::Contact;
        // A large name can need two lines.
        let next = line + 1;
        let is_large = self
            .body
            .is_some_and(|body| look(&self.lines[line]).size > body.size + 4);
        let goes_on = is_large
            && self
                .lines
                .get(next)
                .is_some_and(|other| look(other) == look(&self.lines[line]))
            && is_name(self.lines, next)
            && !parts.iter().any(|part| part.title == Some(next))
            && word_count(&self.draft.name) + word_count(&self.text(next)) <= LONGEST_NAME;
        if goes_on {
            self.draft.name = format!("{} {}", self.draft.name, self.text(next));
            self.draft.places[next] = Place::Contact;
        }
        Some(line)
    }

    fn part(&mut self, section: &Section) {
        // The email of a reference is not the one of the person.
        if !matches!(
            section.part,
            None | Some(Part::Contact | Part::Other | Part::Unknown)
        ) {
            self.stray_details(&section.lines);
        }
        match section.part {
            None | Some(Part::Contact) => {
                for line in &section.lines {
                    if self.draft.places[*line] == Place::Nowhere {
                        self.contact(*line, true);
                    }
                }
                if section.part.is_none() {
                    self.introduction(&section.lines);
                }
            }
            Some(Part::Summary) => {
                for line in &section.lines {
                    if self.draft.places[*line] == Place::Nowhere && !self.contact(*line, false) {
                        self.draft.places[*line] = Place::Summary;
                        self.draft.summary.push(self.item(*line));
                    }
                }
            }
            Some(Part::Skill) => {
                let items = self.items(section);
                self.draft.skills.extend(items);
            }
            Some(Part::Language) => {
                let items = self.items(section);
                self.draft.languages.extend(items);
            }
            Some(Part::Certificate) => self.certificates(section),
            Some(
                part @ (Part::Job | Part::Study | Part::Project | Part::Volunteer | Part::Activity),
            ) => {
                self.entries(part, &section.lines);
            }
            Some(Part::Unknown) => self.unknown(&section.lines),
            Some(Part::Other) => {}
        }
    }

    /// A part whose title says nothing can still show periods with a start and an end, as only jobs and studies do.
    fn unknown(&mut self, lines: &[usize]) {
        let is_study = lines
            .iter()
            .any(|line| self.is_header(*line) && RULES.degree.are_in(&self.text(*line)));
        // One date is enough for a study, but any other line can have a year.
        let has_periods = lines.iter().any(|line| {
            self.header_period(*line)
                .is_some_and(|period| is_study || period.end != End::Unknown)
        });
        if has_periods {
            self.entries(if is_study { Part::Study } else { Part::Job }, lines);
        }
    }

    fn item(&self, line: usize) -> Item {
        Item {
            text: self.text(line).replace('\t', " "),
            lines: vec![line],
        }
    }

    /// A long paragraph before the first title is the introduction.
    fn introduction(&mut self, lines: &[usize]) {
        for line in lines {
            if self.draft.places[*line] == Place::Nowhere
                && word_count(&self.text(*line)) > LONGEST_HEADER
            {
                self.draft.places[*line] = Place::Summary;
                self.draft.summary.push(self.item(*line));
            }
        }
    }

    /// Finds the contact details that a file has inside another part, as a column that begins with them. The lines beside
    /// an email or a phone can have the place.
    fn stray_details(&mut self, lines: &[usize]) {
        for (index, line) in lines.iter().enumerate() {
            let text = self.text(*line);
            let text = text.trim();
            // Two years have as many digits as a short phone.
            let is_reach =
                text.split_whitespace().any(is_email) || (is_phone(text) && is_detail(text));
            let is_free = self.draft.places[*line] == Place::Nowhere;
            if !is_reach || !is_free || self.lines[*line].bullet || !self.contact(*line, true) {
                continue;
            }
            let block = self.lines[*line].block;
            let above = lines[..index].iter().rev();
            let below = lines[index + 1..].iter();
            for side in [
                &mut above.copied() as &mut dyn Iterator<Item = usize>,
                &mut below.copied(),
            ] {
                for other in side {
                    let is_near = self.lines[other].block == block && !self.lines[other].bullet;
                    if !is_near || !self.contact(other, true) {
                        break;
                    }
                }
            }
        }
    }

    /// Reads the contact details that only the edges of the pages have.
    fn repeated_lines(&mut self) {
        let mut read = HashSet::new();
        for line in 0..self.lines.len() {
            if self.draft.places[line] == Place::Furniture && read.insert(self.text(line)) {
                self.contact(line, false);
            }
        }
    }

    /// Reads a line with ways to reach the person. A line that has more than that is taken and stays "not placed".
    fn contact(&mut self, line: usize, in_head: bool) -> bool {
        let text = self.text(line);
        let mut taken = false;
        let mut left = false;
        let mut label: Option<&str> = None;
        for piece in text
            .split(is_separator)
            .flat_map(|piece| piece.split(" * "))
            .flat_map(|piece| piece.split(" / "))
        {
            let piece = piece.trim().trim_start_matches(|sign: char| {
                !sign.is_alphanumeric() && !matches!(sign, '+' | '(' | '@')
            });
            if piece.is_empty() {
                continue;
            }
            // A table has the label in one cell and the value in the next one.
            if RULES
                .label(piece)
                .is_some_and(|(_, value)| value.is_empty())
            {
                left |= label.replace(piece).is_some();
                continue;
            }
            let piece = &label
                .take()
                .map_or_else(|| piece.to_owned(), |label| format!("{label} {piece}"));
            if self.contact_piece(piece, in_head) {
                taken = true;
                continue;
            }
            for piece in split_details(piece) {
                let is_known = self.contact_piece(&piece, in_head);
                taken |= is_known;
                left |= !is_known;
            }
        }
        let is_contact = taken && !left && label.is_none();
        if is_contact {
            self.draft.places[line] = Place::Contact;
        }
        is_contact
    }

    fn contact_piece(&mut self, piece: &str, in_head: bool) -> bool {
        let (label, value) = match RULES.label(piece) {
            Some((label, value)) => (Some(label), value),
            None => (None, piece),
        };
        if label == Some(Label::Personal) || value.is_empty() {
            return false;
        }
        let set = |field: &mut String| {
            let is_free = field.is_empty();
            if is_free {
                value.clone_into(field);
            }
            is_free
        };
        if is_email(value) {
            return set(&mut self.draft.email);
        }
        if is_phone(value) {
            return set(&mut self.draft.phone);
        }
        if is_link(value) {
            if self.draft.links.iter().all(|link| link != value) {
                self.draft.links.push(value.to_owned());
            }
            return true;
        }
        let is_place = label == Some(Label::Place) || (in_head && is_place(value, ""));
        is_place && set(&mut self.draft.place)
    }

    /// Splits a list into its items.
    fn items(&mut self, section: &Section) -> Vec<Item> {
        let mut items = Vec::new();
        let is_long_list = section.lines.len() > 2;
        let is_languages = section.part == Some(Part::Language);
        let mut add = |text: &str, lines: &[usize], has_title: bool| {
            let group = RULES.in_group(text).filter(|_| !is_languages);
            // After its name, one comma is enough to see a list.
            let least_commas = if has_title || group.is_some() || lines.len() > 1 {
                Some(1)
            } else {
                (!is_long_list).then_some(2)
            };
            for item in split_items(group.unwrap_or(text), is_languages, least_commas) {
                items.push(Item {
                    text: item,
                    lines: lines.to_vec(),
                });
            }
        };
        let mut placed = Vec::new();
        if let Some(inline) = &section.inline {
            for line in &inline.lines {
                add(&inline.text, &[*line], true);
                placed.push(*line);
            }
        }
        // A line that ends in a comma goes on in the next one.
        let mut open: Option<(String, Vec<usize>)> = None;
        for line in &section.lines {
            if self.draft.places[*line] != Place::Nowhere || self.contact(*line, false) {
                continue;
            }
            placed.push(*line);
            let text = self.text(*line);
            let (text, lines) = match open.take() {
                Some((before, mut lines)) if !self.lines[*line].bullet => {
                    lines.push(*line);
                    (format!("{before} {text}"), lines)
                }
                Some((before, lines)) => {
                    add(&before, &lines, false);
                    (text, vec![*line])
                }
                None => (text, vec![*line]),
            };
            if text.trim_end().ends_with(',') {
                open = Some((text, lines));
            } else {
                add(&text, &lines, false);
            }
        }
        if let Some((text, lines)) = open {
            add(&text, &lines, false);
        }
        for line in placed {
            self.draft.places[line] = Place::List;
        }
        items
    }

    /// Courses and certificates are usually one line each. If some have details below, they are entries.
    fn certificates(&mut self, section: &Section) {
        let lines = &section.lines;
        let has_items = lines
            .windows(2)
            .any(|pair| !self.lines[pair[0]].bullet && self.lines[pair[1]].bullet);
        let has_paragraph = lines
            .iter()
            .any(|line| word_count(&self.text(*line)) > LONGEST_HEADER);
        let mut periods = lines.iter().filter_map(|line| self.header_period(*line));
        let has_details = if has_items {
            periods.next().is_some()
        } else {
            has_paragraph && periods.any(|period| period.end != End::Unknown)
        };
        if has_details {
            self.entries(Part::Certificate, lines);
            return;
        }
        if let Some(inline) = &section.inline {
            for line in &inline.lines {
                self.draft.places[*line] = Place::List;
            }
            self.draft.certificates.push(inline.clone());
        }
        let mut before: Option<usize> = None;
        for line in lines {
            if self.draft.places[*line] != Place::Nowhere {
                before = None;
                continue;
            }
            self.draft.places[*line] = Place::List;
            // The gap between two columns stays, because it separates the school and the date.
            let item = Item {
                text: self.text(*line),
                lines: vec![*line],
            };
            let is_rest = before.is_some_and(|before| self.is_rest(before, *line));
            // The gap keeps the date apart from the school.
            let gap = if self.is_only_date(*line) { '\t' } else { ' ' };
            if is_rest && let Some(last) = self.draft.certificates.last_mut() {
                last.text = format!("{}{gap}{}", last.text, item.text);
                last.lines.extend(item.lines);
                before = None;
            } else {
                self.draft.certificates.push(item);
                before = Some(*line);
            }
        }
    }

    /// Whether a line has the school and the date of the course in the line before.
    fn is_rest(&self, before: usize, line: usize) -> bool {
        let (course, school) = (self.text(before), self.text(line));
        let has_date = |text: &str| dates::find(text, self.language).is_some();
        self.lines[before].block == self.lines[line].block
            && !self.lines[line].bullet
            && !has_date(&course)
            && has_date(&school)
            && (self.is_only_date(line)
                || (RULES.course.are_in(&course) && !RULES.course.are_in(&school)))
    }

    fn is_only_date(&self, line: usize) -> bool {
        let text = self.text(line);
        dates::find(&text, self.language).is_some_and(|period| {
            !has_letters(&text[..period.at.start]) && !has_letters(&text[period.at.end..])
        })
    }

    /// The dates of a line, if they are where a header has them and not inside a sentence.
    fn header_period(&self, line: usize) -> Option<Period> {
        let this = &self.lines[line];
        let text = this.text();
        if this.bullet {
            return None;
        }
        let period = dates::find(&text, self.language)?;
        let before = text[..period.at.start].trim_end();
        let after = text[period.at.end..].trim_start();
        let is_edge = |side: &str, end: bool| {
            let sign = if end {
                side.chars().next_back()
            } else {
                side.chars().next()
            };
            sign.is_none_or(|sign| !sign.is_alphanumeric())
        };
        let in_brackets = text[period.at.clone()].starts_with(['(', '[']);
        let has_gap =
            text[..period.at.start].ends_with('\t') || text[period.at.end..].starts_with('\t');
        let is_period = period.end != End::Unknown;
        let stands_alone = before.is_empty() || after.is_empty();
        let separated = is_edge(before, true) && is_edge(after, false);
        let is_short = word_count(before) + word_count(after) <= LONGEST_HEADER;
        // "I worked there in 2019." has a date at its end, and it is a sentence.
        // So is "Trained the new people on the scanners, with no accidents since 2022".
        let is_sentence = (text.ends_with('.') && word_count(before) > 5)
            || (period.is_since(&text)
                && !is_edge(before, true)
                && word_count(before) > LONGEST_BEFORE_SINCE);
        // "Graduated in 2015, with a license to practice" is something that the person tells.
        if period.start.is_none() && !(after.is_empty() && is_edge(before, true)) {
            return None;
        }
        let fits = in_brackets
            || has_gap
            || (separated && stands_alone)
            || (is_period && (separated || stands_alone));
        (is_short && !is_sentence && fits).then_some(period)
    }

    /// Whether a line can name a job, and is not something that the person did.
    fn is_header(&self, line: usize) -> bool {
        let this = &self.lines[line];
        let text = this.text();
        !this.bullet
            && word_count(&text) <= LONGEST_HEADER
            && (!text.trim_end().ends_with(['.', ';', ':']) || ends_in_abbreviation(&text))
    }

    fn entries(&mut self, part: Part, lines: &[usize]) {
        let lines: Vec<usize> = lines
            .iter()
            .copied()
            .filter(|line| self.draft.places[*line] == Place::Nowhere)
            .collect();
        let mut periods: Vec<Option<Period>> =
            lines.iter().map(|line| self.header_period(*line)).collect();
        // "Graduated in 2017" below a study that has its dates belongs to that study.
        for index in 1..lines.len() {
            let is_alone = periods[index]
                .as_ref()
                .is_some_and(|period| period.start.is_none() && period.at.start == 0);
            if is_alone
                && periods[..index].iter().any(Option::is_some)
                && !self.is_header_above(&lines, &periods, index)
            {
                periods[index] = None;
            }
        }
        let Some(first) = periods.iter().position(Option::is_some) else {
            return;
        };
        let has_bullets = lines.iter().any(|line| self.lines[*line].bullet);
        // Nothing can be above the first dates except the name of the first job.
        let above = (0..first)
            .rev()
            .take_while(|index| self.is_header(lines[*index]))
            .count()
            .min(HEADER_LINES);
        let first_looks: Vec<Look> = (1..=above)
            .map(|back| look(&self.lines[lines[first - back]]))
            .collect();
        let mut starts: Vec<(usize, Option<usize>)> = Vec::new();
        let mut free = 0;
        for (index, _) in periods
            .iter()
            .enumerate()
            .filter(|(_, period)| period.is_some())
        {
            let mut start = index;
            while start > free && index - start < above {
                let line = lines[start - 1];
                let wanted = first_looks[index - start];
                let looks_so = Some(wanted) == self.body || look(&self.lines[line]) == wanted;
                if periods[start - 1].is_some() || !self.is_header(line) || !looks_so {
                    break;
                }
                start -= 1;
            }
            starts.push((start, Some(index)));
            free = index + 1;
        }
        if has_bullets {
            self.undated(&lines, &periods, &mut starts);
        }
        let mut before = None;
        for (number, (start, dated)) in starts.iter().enumerate() {
            let end = starts.get(number + 1).map_or(lines.len(), |next| next.0);
            let period = dated.map(|index| (index - start, periods[index].clone()));
            let is_short = dated.is_some_and(|index| index - start < above);
            before = Some(self.entry(part, &lines[*start..end], period, is_short, before));
        }
    }

    /// Whether the line above has no dates and names a study.
    fn is_header_above(&self, lines: &[usize], periods: &[Option<Period>], index: usize) -> bool {
        let text = self.text(lines[index - 1]);
        // The second line of a header can be the school or the degree of the dates above it.
        let is_first = index < 2 || periods[index - 2].is_none();
        periods[index - 1].is_none()
            && is_first
            && self.is_header(lines[index - 1])
            && RULES.degree.are_in(&text)
    }

    /// Finds entries without dates between the others. Their first line looks as the first line of the others, and
    /// comes after an item of a list.
    fn undated(
        &self,
        lines: &[usize],
        periods: &[Option<Period>],
        starts: &mut Vec<(usize, Option<usize>)>,
    ) {
        let first = look(&self.lines[lines[starts[0].0]]);
        if Some(first) == self.body {
            return;
        }
        let mut more = Vec::new();
        for index in 1..lines.len() {
            let after_item = self.lines[lines[index - 1]].bullet;
            let inside = starts
                .iter()
                .any(|(start, dated)| (*start..=dated.unwrap_or(*start)).contains(&index));
            let is_first = look(&self.lines[lines[index]]) == first && self.is_header(lines[index]);
            if after_item && is_first && !inside && periods[index].is_none() {
                more.push((index, None));
            }
        }
        starts.extend(more);
        starts.sort_unstable();
    }

    /// Reads one entry. `dated` tells the line with the dates, counted from the first one.
    fn entry(
        &mut self,
        part: Part,
        lines: &[usize],
        dated: Option<(usize, Option<Period>)>,
        is_short: bool,
        before: Option<usize>,
    ) -> usize {
        let number = self.draft.entries.len();
        let (dated, period) = dated.unwrap_or((0, None));
        let has_bullets = lines.iter().any(|line| self.lines[*line].bullet);
        let mut units: Vec<Vec<String>> = Vec::new();
        let mut place = String::new();
        let mut header = Vec::new();
        let mut named = [None, None];
        for (index, line) in lines.iter().enumerate() {
            if index > dated && matches!(RULES.field(&self.text(*line)), Some((Field::Tasks, _))) {
                break;
            }
            let found = units.iter().map(Vec::len).sum::<usize>() + named.iter().flatten().count();
            let cut = period
                .as_ref()
                .filter(|_| index == dated)
                .map(|period| period.at.clone());
            let mut pieces = pieces(&self.lines[*line], cut);
            let labels = take_labels(&mut pieces);
            let is_alone = pieces.len() == 1;
            let (places, names): (Vec<String>, Vec<String>) =
                pieces.into_iter().partition(|piece| {
                    let has_name = is_organization_with_place(piece)
                        || (is_alone && self.names_have_places && piece.matches(',').count() == 1);
                    is_place(piece, &self.draft.place) && !has_name
                });
            if index > dated || (period.is_none() && index > 0) {
                let is_wanted = found < 2 || names.is_empty();
                // Without the signs of a list, the first thing that the person did looks as a name.
                let is_sure = has_bullets
                    || Some(look(&self.lines[*line])) != self.body
                    || names
                        .iter()
                        .all(|name| without_place(name).1.is_some() || reads_as_name(name));
                let is_name = self.is_header(*line)
                    && is_sure
                    && (has_bullets || is_wanted)
                    && (names.is_empty() || found < 3);
                if !is_name {
                    break;
                }
            }
            header.push(*line);
            for (field, value) in labels {
                let target = match field {
                    Field::Organization => named[0].get_or_insert_default(),
                    Field::Role => named[1].get_or_insert_default(),
                    _ => &mut place,
                };
                // A second value for the same field stays where the person decides.
                if target.is_empty() {
                    *target = value;
                } else {
                    units.push(vec![value]);
                }
            }
            if place.is_empty() {
                place = places.first().cloned().unwrap_or_default();
            }
            let mut unit = Vec::new();
            for name in names {
                let (name, its_place) = match without_place(&name) {
                    (name, None) => self
                        .without_city(&name)
                        .map_or((name, None), |(name, city)| (name, Some(city))),
                    found => found,
                };
                if let Some(its_place) = its_place.filter(|_| place.is_empty()) {
                    place = its_place;
                }
                unit.push(name);
            }
            if let ([name], Some([_, .., last])) =
                (unit.as_slice(), units.last_mut().map(Vec::as_mut_slice))
                && is_cut_name(last)
                && cue(name) >= 0
            {
                *last = format!("{last} {name}");
            } else if !unit.is_empty() {
                units.push(unit);
            }
        }
        for line in lines {
            self.draft.places[*line] = Place::Entry(number);
        }
        let facts = lines[header.len()..]
            .iter()
            .flat_map(|line| self.facts(*line))
            .collect();
        self.raw.push(RawEntry {
            entry: number,
            part,
            pieces: two_pieces(units),
            is_short,
            named,
            before,
            has_role_first: false,
        });
        self.draft.entries.push(DraftEntry {
            kind: EntryKind::Job,
            organization: String::new(),
            role: String::new(),
            place,
            start: period.as_ref().and_then(|period| period.start),
            end: period.map_or(End::Unknown, |period| period.end),
            facts,
            header,
            rest: Vec::new(),
        });
        number
    }

    /// An item of a list is one fact. A paragraph has one in each sentence, so that the person can confirm each one.
    fn facts(&self, line: usize) -> Vec<Item> {
        let item = self.item(line);
        if self.lines[line].bullet {
            return vec![item];
        }
        sentences(&item.text)
            .into_iter()
            .map(|text| Item {
                text,
                lines: vec![line],
            })
            .collect()
    }

    /// Decides once for the file which piece is the organization, because people write all entries the same way. A
    /// part with a clear order of its own keeps it.
    fn name_fields(&mut self) {
        split_single(&mut self.raw);
        let mut whole = Votes::default();
        let mut by_part: HashMap<Part, Votes> = HashMap::new();
        let unnamed = |raw: &&RawEntry| !raw.has_role_first && raw.named == [None, None];
        for raw in self.raw.iter().filter(unnamed) {
            whole.add(raw);
            by_part.entry(raw.part).or_default().add(raw);
        }
        for raw in std::mem::take(&mut self.raw) {
            let of_part = by_part.get(&raw.part).copied().unwrap_or_default();
            let is_clear = of_part.organization.abs_diff(of_part.role) >= 2;
            let organization_first = if raw.has_role_first {
                Some(false)
            } else {
                let own = of_part.organization_first();
                own.filter(|_| is_clear)
                    .or(whole.organization_first())
                    .or(own)
            };
            let mut pieces = raw.pieces.into_iter();
            let [organization, role] = raw.named;
            let (first, second) = match (&organization, &role) {
                (None, None) => (pieces.next(), pieces.next()),
                // One label tells the other field too.
                (Some(_), None) | (None, Some(_)) => (pieces.next(), None),
                (Some(_), Some(_)) => (None, None),
            };
            let (organization, role) = match (first, second) {
                (first, _) if organization.is_some() || role.is_some() => {
                    let first = first.unwrap_or_default();
                    (
                        organization.unwrap_or_else(|| first.clone()),
                        role.unwrap_or(first),
                    )
                }
                (Some(first), Some(second)) if organization_first == Some(true) => (first, second),
                (Some(first), Some(second)) if organization_first == Some(false) => (second, first),
                (Some(first), Some(second)) => {
                    // Nothing tells which one it is, and a wrong field is worse than an empty one.
                    self.draft.entries[raw.entry].rest = vec![first, second];
                    (String::new(), String::new())
                }
                (Some(only), None) => {
                    let cue = cue(&only);
                    if raw.is_short || cue < 0 {
                        let above = raw
                            .before
                            .filter(|_| raw.is_short)
                            .map(|before| self.draft.entries[before].organization.clone());
                        (above.unwrap_or_default(), only)
                    } else if cue > 0 || raw.part == Part::Project {
                        (only, String::new())
                    } else {
                        self.draft.entries[raw.entry].rest = vec![only];
                        (String::new(), String::new())
                    }
                }
                (None, _) => (String::new(), String::new()),
            };
            let entry = &mut self.draft.entries[raw.entry];
            entry.kind = kind(raw.part, &role);
            entry.organization = organization;
            entry.role = role;
            entry.rest.extend(pieces);
        }
    }
}

/// Above zero for the name of an organization, and below zero for a role.
fn cue(text: &str) -> i32 {
    i32::from(RULES.organization.are_in(text)) - i32::from(RULES.role.are_in(text))
}

fn kind(part: Part, role: &str) -> EntryKind {
    match part {
        Part::Study if RULES.course.are_in(role) => EntryKind::Course,
        Part::Study => EntryKind::Study,
        Part::Certificate => EntryKind::Course,
        Part::Project => EntryKind::Project,
        Part::Volunteer | Part::Activity => EntryKind::Volunteer,
        _ if RULES.volunteer.are_in(role) => EntryKind::Volunteer,
        _ => EntryKind::Job,
    }
}

/// Signs around a piece that do not belong to it.
fn trimmed(text: &str) -> &str {
    text.trim_matches(|sign: char| {
        sign.is_whitespace()
            || matches!(
                sign,
                ',' | ';' | '|' | '·' | '•' | '–' | '—' | '-' | ':' | '/'
            )
    })
}

/// Splits a line of a header at its strong marks: a wide gap, a bar, a long dash, or a change of style at a comma.
fn pieces(line: &Line, cut: Option<std::ops::Range<usize>>) -> Vec<String> {
    let mut text = String::new();
    let mut breaks = Vec::new();
    for (index, span) in line.spans.iter().enumerate() {
        let is_mark = |sign: char| matches!(sign, ',' | '|' | '·' | '–' | '—' | '-' | '/' | '(');
        let starts =
            span.text.trim_start().starts_with(is_mark) || text.trim_end().ends_with(is_mark);
        if index > 0 && starts {
            breaks.push(text.len());
        }
        text.push_str(&span.text);
    }
    if let Some(cut) = cut {
        breaks.push(cut.start);
        breaks.push(cut.end);
        // The dates leave the text, and what they separated stays separated.
        text.replace_range(cut.clone(), &"\t".repeat(cut.len()));
    }
    for (index, sign) in text.char_indices() {
        let around = |sign: char| {
            text[..index].ends_with(' ') && text[index + sign.len_utf8()..].starts_with(' ')
        };
        // A form has the value in the next column, as in "Employer:    Hotel Mirador".
        let is_after_label = sign == '\t'
            && RULES
                .field(&text[..index])
                .is_some_and(|(_, value)| value.is_empty());
        if (matches!(sign, '\t' | '|' | '·' | '•' | '—') && !is_after_label)
            || (matches!(sign, '–' | '-' | '/') && around(sign))
        {
            breaks.push(index);
        }
    }
    breaks.push(0);
    breaks.push(text.len());
    breaks.sort_unstable();
    breaks.dedup();
    breaks
        .windows(2)
        .map(|pair| trimmed(&text[pair[0]..pair[1]]))
        .filter(|piece| has_letters(piece))
        .map(str::to_owned)
        .collect()
}

/// Takes the pieces that a label names. The dates and the tasks need no label, so theirs is dropped.
fn take_labels(pieces: &mut Vec<String>) -> Vec<(Field, String)> {
    let mut taken = Vec::new();
    pieces.retain(|piece| {
        // The label of the dates stands alone after the dates left the text.
        let alone = format!("{piece}:");
        match RULES.field(piece).or_else(|| RULES.field(&alone)) {
            Some((Field::Dates, "")) => false,
            Some((field, value))
                if !value.is_empty() && !matches!(field, Field::Dates | Field::Tasks) =>
            {
                taken.push((field, value.to_owned()));
                false
            }
            _ => true,
        }
    });
    taken
}

/// Leaves two pieces first, if the header has them, and the rest after.
fn two_pieces(units: Vec<Vec<String>>) -> Vec<String> {
    let found: usize = units.iter().map(Vec::len).sum();
    if found != 1 {
        // With several lines, the first piece of each one is what matters.
        if units.len() > 1 && found > 2 {
            let (firsts, rest): (Vec<_>, Vec<_>) = units
                .into_iter()
                .flat_map(|unit| unit.into_iter().enumerate())
                .partition(|(index, _)| *index == 0);
            return firsts
                .into_iter()
                .chain(rest)
                .map(|(_, piece)| piece)
                .collect();
        }
    }
    units.into_iter().flatten().collect()
}

/// Splits the headers that have one piece. "Role en Organization" is trusted only if the whole file writes so, because
/// "Diplomado en Ventas" is a role alone.
fn split_single(raw: &mut [RawEntry]) {
    let splits: Vec<_> = raw
        .iter()
        .map(|raw| match raw.pieces.as_slice() {
            [only] if !raw.is_short => Some(split_at_join(only)),
            _ => None,
        })
        .collect();
    let sure = splits
        .iter()
        .flatten()
        .flatten()
        .filter(|(_, _, sure)| *sure)
        .count();
    let is_way = sure >= 2 && splits.iter().flatten().all(Option::is_some);
    for (raw, split) in raw.iter_mut().zip(splits) {
        if let Some((role, organization, _)) = split.flatten().filter(|_| is_way) {
            raw.pieces = vec![role, organization];
            raw.has_role_first = true;
        } else if let [only] = raw.pieces.as_slice()
            && let Some(pieces) = split_at_comma(only)
        {
            raw.pieces = pieces;
        }
    }
}

/// Splits "Front desk clerk, Hotel Mirador" at the comma that has an organization on one side and a role on the other.
fn split_at_comma(text: &str) -> Option<Vec<String>> {
    /// A longer text, in bytes, is not the header of a job. Each comma reads the whole text again.
    const LONGEST: usize = 240;
    if text.len() > LONGEST {
        return None;
    }
    let commas = text.match_indices([',', '(']).map(|(index, _)| index);
    let mut best: Option<(i32, usize)> = None;
    for comma in commas {
        let (left, right) = (&text[..comma], &text[comma + 1..]);
        // "Mover, weekends" is only a role.
        if !right.trim_start().starts_with(char::is_uppercase) {
            continue;
        }
        let points = (cue(left) - cue(right)).abs();
        if points > 0 && best.is_none_or(|(most, _)| points > most) {
            best = Some((points, comma));
        }
    }
    let (_, comma) = best?;
    let right = trimmed(&text[comma + 1..]).trim_end_matches(')');
    Some(vec![trimmed(&text[..comma]).to_owned(), right.to_owned()])
}

/// Whether a header ends in a short form with a point, as "Puebla, Pue." or "Lumbre, Inc.", and not in a sentence.
fn ends_in_abbreviation(text: &str) -> bool {
    /// The most letters of a short form without other points, as "Corp".
    const LONGEST: usize = 4;
    let text = text.trim_end();
    let Some(before) = text.strip_suffix('.') else {
        return false;
    };
    let at = before.rfind(char::is_whitespace).map_or(0, |at| at + 1);
    let (rest, word) = before.split_at(at);
    if !word.starts_with(char::is_uppercase) {
        return false;
    }
    let is_region = rest.trim_end().ends_with(',') && RULES.region.are_in(word);
    let is_company = word.chars().count() <= LONGEST && RULES.organization.are_in(word);
    // "S.A." and "C.V." have a point inside.
    is_region || is_company || word.contains('.')
}

/// Whether a piece is only the first word of a name, as "Escuela" at the end of a line and "Normal del Valle" below.
fn is_cut_name(piece: &str) -> bool {
    word_count(piece) == 1 && RULES.organization.are_in(piece)
}

/// Whether a city is the one where the person lives, which can have its region.
fn is_city_of(city: &str, home: &str) -> bool {
    let home = plain(home.split(',').next().unwrap_or_default().trim());
    !home.is_empty() && plain(city.trim()) == home
}

/// Whether a text is only a place. `home` is where the person lives.
pub(crate) fn is_place(text: &str, home: &str) -> bool {
    if RULES.remote.are_in(text) {
        return true;
    }
    if text.contains(|sign: char| sign.is_ascii_digit() || sign == '@') {
        return false;
    }
    let parts: Vec<&str> = text.split(',').map(str::trim).collect();
    let city = |place: &str| plain(place.split(',').next().unwrap_or_default().trim());
    let is_home = !home.is_empty() && city(text) == city(home);
    match parts.as_slice() {
        [_] => is_home || RULES.region.are_in(&text.replace('.', "")),
        [_, region] | [_, region, _] => is_home || RULES.region.are_in(&region.replace('.', "")),
        _ => false,
    }
}

/// Whether a text such as "Hotel Mirador, Jalisco" is an employer and its region, and not a city and its region.
fn is_organization_with_place(text: &str) -> bool {
    without_place(text).1.is_some() && cue(text.split(',').next().unwrap_or_default()) > 0
}

/// Whether a line reads as the name of a job or of an employer, and not as something that the person did.
fn reads_as_name(text: &str) -> bool {
    let words: Vec<&str> = text.split_whitespace().collect();
    let start = words.iter().take(2).copied().collect::<Vec<_>>().join(" ");
    let long: Vec<&&str> = words
        .iter()
        .filter(|word| word.chars().count() > 3)
        .collect();
    let large = long
        .iter()
        .filter(|word| word.starts_with(char::is_uppercase))
        .count();
    RULES.role.are_in(&start) || large * 2 > long.len()
}

/// The words between a role and its employer, as in "Clerk at Hotel Mirador".
const JOINS: [&str; 3] = [" en ", " at ", " @ "];

/// Splits "Role en Organization". It tells whether the second part has a word of an organization.
fn split_at_join(text: &str) -> Option<(String, String, bool)> {
    let mut found: Vec<(usize, usize)> = JOINS
        .iter()
        .flat_map(|join| {
            text.match_indices(join)
                .map(|(index, join)| (index, index + join.len()))
        })
        .filter(|(_, after)| text[*after..].starts_with(char::is_uppercase))
        .collect();
    found.sort_unstable();
    let sure = found
        .iter()
        .rev()
        .find(|(_, after)| RULES.organization.are_in(&text[*after..]));
    let (before, after) = *sure.or(found.last())?;
    Some((
        trimmed(&text[..before]).to_owned(),
        trimmed(&text[after..]).to_owned(),
        sure.is_some(),
    ))
}

/// Takes the place from the end of a text such as "Clerk, Toluca, Estado de México".
fn without_place(text: &str) -> (String, Option<String>) {
    let commas: Vec<usize> = text.match_indices(',').map(|(index, _)| index).collect();
    let is_region = |from: usize| RULES.region.are_in(&text[from..].replace(['.', ','], ""));
    match commas.as_slice() {
        [only] if is_region(*only) => (
            trimmed(&text[..*only]).to_owned(),
            Some(trimmed(&text[*only..]).to_owned()),
        ),
        [.., city, region] if is_region(*region) => (
            trimmed(&text[..*city]).to_owned(),
            Some(trimmed(&text[*city..]).to_owned()),
        ),
        [.., last] if RULES.remote.are_in(&text[*last..]) => (
            trimmed(&text[..*last]).to_owned(),
            Some(trimmed(&text[*last..]).to_owned()),
        ),
        _ => (text.to_owned(), None),
    }
}

/// Splits contact details that have only spaces, dashes or commas between them. The email, the links and the phone tell
/// where each one ends, and what is left between them stays whole.
fn split_details(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut open = String::new();
    for part in text
        .split([',', '–', '—'])
        .flat_map(|part| part.split(" - "))
    {
        let part = part.trim();
        if is_phone(part) || is_email(part) || is_link(part) {
            found.push(std::mem::take(&mut open));
            found.push(part.to_owned());
            continue;
        }
        for (index, word) in part.split_whitespace().enumerate() {
            if is_email(word) || is_link(word) {
                found.push(std::mem::take(&mut open));
                found.push(word.to_owned());
                continue;
            }
            if !open.is_empty() {
                open.push_str(if index == 0 { ", " } else { " " });
            }
            open.push_str(word);
        }
    }
    found.push(open);
    found.retain(|piece| !piece.is_empty());
    found
}

/// Whether a sign stands between two contact details: a bar, a dot, or a picture of a phone or a letter.
pub(crate) fn is_separator(sign: char) -> bool {
    matches!(
        sign,
        '|' | '·' | '•' | '\t' | '\u{2190}'..='\u{2bff}' | '\u{e000}'..='\u{f8ff}' | '\u{1f000}'..='\u{1faff}'
    )
}

/// Splits a line of a list. Commas split only a line that holds the whole list, because "Excel: filters, charts" is
/// one skill. `least_commas` tells how many commas make a list, if the line can be one.
fn split_items(text: &str, is_languages: bool, least_commas: Option<usize>) -> Vec<String> {
    let strong = [';', '|', '·', '•', '\t'];
    let mut items: Vec<&str> = text
        .split(strong)
        .flat_map(|item| item.split(" / "))
        .collect();
    if items.len() == 1 {
        let commas = outer_commas(text);
        let mut parts = split_at(text, &commas);
        let is_list = if is_languages {
            if let [only] = parts.as_slice() {
                parts = only
                    .split(" y ")
                    .flat_map(|part| part.split(" and "))
                    .collect();
            }
            parts.iter().all(|part| RULES.tongue.are_in(part))
        } else {
            least_commas.is_some_and(|least| commas.len() >= least)
                && parts.iter().all(|part| word_count(part) <= LONGEST_ITEM)
        };
        if is_list {
            items = parts;
        }
    }
    items
        .into_iter()
        .map(|item| trimmed(item).trim_end_matches('.').to_owned())
        .filter(|item| has_letters(item))
        .collect()
}

/// The commas that separate the items of a list. Those inside parentheses do not, and those of "Excel: filters, charts"
/// do not either, because what follows begins with a small letter. In a list where most items begin with a capital
/// letter, a small letter after a comma goes on with the item, as in "Medium voltage, only as support". Two small ones
/// in a row in a long line are items of their own.
fn outer_commas(text: &str) -> Vec<usize> {
    let mut depth = 0_i32;
    let mut has_colon = false;
    let mut commas = Vec::new();
    let small: Vec<bool> = text
        .split(',')
        .map(|item| item.trim_start().starts_with(char::is_lowercase))
        .collect();
    let is_large = small.iter().filter(|is_small| **is_small).count() * 2 < small.len();
    let has_run = small.windows(2).any(|pair| pair == [true, true]);
    let is_flat = has_run && small.len() >= ITEMS_OF_FLAT_LIST;
    for (index, sign) in text.char_indices() {
        match sign {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            ':' => has_colon = true,
            ',' if depth <= 0 => {
                let is_detail = (has_colon || (is_large && !is_flat))
                    && text[index + 1..]
                        .trim_start()
                        .starts_with(char::is_lowercase);
                if !is_detail {
                    commas.push(index);
                    has_colon = false;
                }
            }
            _ => {}
        }
    }
    commas
}

fn split_at<'a>(text: &'a str, places: &[usize]) -> Vec<&'a str> {
    let mut parts = Vec::with_capacity(places.len() + 1);
    let mut start = 0;
    for place in places {
        parts.push(&text[start..*place]);
        start = place + 1;
    }
    parts.push(&text[start..]);
    parts
}

/// Splits a paragraph into its sentences.
fn sentences(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut start = 0;
    for (index, _) in text.match_indices(". ") {
        let next = &text[index + 2..];
        let word = text[start..index].rsplit(' ').next().unwrap_or_default();
        // "Ing. Rosa" and "J. Pérez" are not the end of a sentence.
        let is_short = word.chars().count() <= 3 && word.starts_with(char::is_uppercase);
        if next.starts_with(|letter: char| letter.is_uppercase() || letter == '¿') && !is_short {
            found.push(text[start..=index].trim().to_owned());
            start = index + 2;
        }
    }
    found.push(text[start..].trim().to_owned());
    found.retain(|sentence| has_letters(sentence));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Draft {
        draft(&crate::read_text(text).expect("a text"))
    }

    fn named(entry: &DraftEntry) -> (&str, &str, String) {
        let start = entry.start.map(|date| date.to_string()).unwrap_or_default();
        (&entry.organization, &entry.role, start)
    }

    #[test]
    fn a_header_with_a_comma_has_a_role_and_an_organization() {
        assert_eq!(
            split_at_comma("Front desk clerk, Hotel Mirador"),
            Some(vec![
                "Front desk clerk".to_owned(),
                "Hotel Mirador".to_owned()
            ])
        );
        assert_eq!(split_at_comma("Mover, weekends"), None);
        // Each comma reads the whole text, so a long line with many commas is not a header.
        assert_eq!(split_at_comma(&"Clerk, Hotel, ".repeat(50)), None);
    }

    #[test]
    fn a_pasted_cv_becomes_entries_with_their_facts() {
        let draft = read(
            "Rosa Tamez\nrosa.tamez@example.com | 81 5555 0100 | Monterrey, Nuevo León\n\n\
             EXPERIENCIA LABORAL\n\
             Hotel Mirador    2020 - 2022\nRecepcionista\n- Atendí a 40 huéspedes al día\n- Cerré la caja\n\
             Papelería El Compás    2018 - 2020\nCajera\n- Hice cortes de caja\n\n\
             IDIOMAS\nEspañol nativo, inglés básico",
        );
        assert_eq!(draft.name, "Rosa Tamez");
        assert_eq!(draft.email, "rosa.tamez@example.com");
        assert_eq!(draft.phone, "81 5555 0100");
        assert_eq!(draft.place, "Monterrey, Nuevo León");
        let entries: Vec<_> = draft.entries.iter().map(named).collect();
        assert_eq!(
            entries,
            [
                ("Hotel Mirador", "Recepcionista", "2020".to_owned()),
                ("Papelería El Compás", "Cajera", "2018".to_owned()),
            ]
        );
        assert_eq!(draft.entries[0].facts.len(), 2);
        let languages: Vec<&str> = draft
            .languages
            .iter()
            .map(|item| item.text.as_str())
            .collect();
        assert_eq!(languages, ["Español nativo", "inglés básico"]);
    }

    #[test]
    fn names_that_nothing_explains_stay_without_a_field() {
        let draft = read("Work experience\nLumbre    2020 - 2022\nVarela\n- Closed the desk");
        assert_eq!(named(&draft.entries[0]), ("", "", "2020".to_owned()));
        assert_eq!(draft.entries[0].rest, ["Lumbre", "Varela"]);
    }

    #[test]
    fn a_sentence_below_the_header_is_not_an_employer() {
        let draft = read(
            "Work experience\n2020 - 2022\nNight clerk\nClosed the desk every night and counted the cash with care\n\
             2018 - 2020\nWaiter\nServed twenty tables on weekends without help from anyone",
        );
        for entry in &draft.entries {
            assert_eq!(entry.organization, "", "{:?}", entry.role);
        }
        assert_eq!(draft.entries.len(), 2);
    }

    #[test]
    fn a_role_and_its_employer_can_be_in_one_sentence_of_the_header() {
        let draft = read(
            "Experiencia laboral\nRecepcionista en Hotel Mirador (2020 – 2022)\n- Cerré la caja\n\
             Cajera en Papelería El Compás (2018 – 2020)\n- Hice cortes de caja",
        );
        let entries: Vec<_> = draft
            .entries
            .iter()
            .map(|entry| (entry.role.as_str(), entry.organization.as_str()))
            .collect();
        assert_eq!(
            entries,
            [
                ("Recepcionista", "Hotel Mirador"),
                ("Cajera", "Papelería El Compás")
            ]
        );
    }

    #[test]
    fn one_study_with_that_word_keeps_its_whole_name() {
        assert_eq!(
            split_at_join("Diplomado en Ventas"),
            Some(("Diplomado".to_owned(), "Ventas".to_owned(), false))
        );
        let draft = read("Educación\nDiplomado en Ventas (2018 – 2020)\n- Hice un plan de ventas");
        let entry = &draft.entries[0];
        assert!(
            entry.role == "Diplomado en Ventas" || entry.rest == ["Diplomado en Ventas"],
            "{entry:?}"
        );
    }

    #[test]
    fn a_form_has_its_values_in_the_next_column() {
        let draft = read(
            "Nombre:    Rosa Tamez\nCorreo:    rosa@example.com\n\nExperiencia laboral\n\
             Empresa:    Hotel Mirador\nPuesto:    Recepcionista\nPeriodo:    2020 - 2022\n- Cerré la caja",
        );
        assert_eq!(draft.name, "Rosa Tamez");
        assert_eq!(
            named(&draft.entries[0]),
            ("Hotel Mirador", "Recepcionista", "2020".to_owned())
        );
    }

    #[test]
    fn a_city_after_an_employer_is_its_place_when_the_file_writes_so() {
        let draft = read(
            "Rosa Tamez\nMonterrey, Nuevo León\n\nExperiencia laboral\n\
             Recepcionista\nHotel Mirador, Monterrey    2020 - 2022\n- Cerré la caja\n\
             Cajera\nPapelería El Compás, Monterrey    2018 - 2020\n- Hice cortes de caja\n\
             Mesera\nHotel Dos Ríos, Allende    2016 - 2018\n- Atendí mesas",
        );
        let places: Vec<_> = draft
            .entries
            .iter()
            .map(|entry| (entry.organization.as_str(), entry.place.as_str()))
            .collect();
        assert_eq!(
            places,
            [
                ("Hotel Mirador", "Monterrey"),
                ("Papelería El Compás", "Monterrey"),
                ("Hotel Dos Ríos", "Allende")
            ]
        );
    }

    #[test]
    fn a_header_can_end_in_a_short_form_but_not_in_a_sentence() {
        for (text, expected) in [
            ("Hotel Mirador\tPuebla, Pue.", true),
            ("Hotel Mirador, S.A.", true),
            ("Closed the desk every night.", false),
            ("Trabajé en Puebla.", false),
        ] {
            assert_eq!(ends_in_abbreviation(text), expected, "{text}");
        }
    }

    #[test]
    fn groups_of_skills_and_languages_can_share_a_part() {
        let draft = read(
            "Rosa Tamez\n\nHabilidades e idiomas\nHerramientas: Excel, SAP\n\
             Idiomas: Español (nativo), Inglés (básico)\nOtras: trato con el cliente y ventas, archivo",
        );
        let texts = |items: &[Item]| -> Vec<String> {
            items.iter().map(|item| item.text.clone()).collect()
        };
        assert_eq!(
            texts(&draft.skills),
            ["Excel", "SAP", "trato con el cliente y ventas", "archivo"]
        );
        assert_eq!(
            texts(&draft.languages),
            ["Español (nativo)", "Inglés (básico)"]
        );
    }

    #[test]
    fn a_list_that_goes_on_in_the_next_line_is_one_list() {
        let draft = read(
            "Marcus Webb\n\nSkills\nManhattan WMS, RF scanners, Excel, inventory control,\n\
             scheduling, Spanish (conversational)",
        );
        let skills: Vec<&str> = draft.skills.iter().map(|item| item.text.as_str()).collect();
        assert_eq!(
            skills,
            [
                "Manhattan WMS",
                "RF scanners",
                "Excel",
                "inventory control",
                "scheduling",
                "Spanish (conversational)"
            ]
        );
    }

    #[test]
    fn a_small_letter_after_a_comma_goes_on_with_a_skill_in_a_short_line() {
        let draft = read("Rosa Tamez\n\nHabilidades\nPower BI, tableros sencillos\nExcel");
        assert_eq!(draft.skills[0].text, "Power BI, tableros sencillos");
    }

    #[test]
    fn since_at_the_end_of_a_sentence_is_not_the_start_of_a_job() {
        let draft = read(
            "Marcus Webb\n\nExperience\nShift Lead, Harlow Distribution\nMarch 2021 to Present\n\
             Lead a team of 11 associates on second shift\n\
             Train new hires on scanners and forklift safety; no lost-time accidents since 2022",
        );
        assert_eq!(draft.entries.len(), 1);
        let draft = read(
            "Rosa Tamez\n\nExperiencia\nAuxiliar de cocina en Restaurante El Fogón desde 2019\n\
             Preparo los guisos del día",
        );
        assert_eq!(draft.entries.len(), 1);
        assert_eq!(draft.entries[0].start, PartialDate::year_only(2019));
    }

    #[test]
    fn a_date_below_a_certificate_belongs_to_it() {
        let draft =
            read("Rosa Tamez\n\nCertificaciones\nPrimeros auxilios, Academia Digital Bahía\n2023");
        assert_eq!(draft.certificates.len(), 1);
        assert_eq!(draft.certificates[0].lines.len(), 2);
    }

    #[test]
    fn an_employer_with_its_region_is_not_a_place() {
        assert!(is_organization_with_place("Hotel Mirador, Jalisco"));
        assert!(!is_organization_with_place("Zapopan, Jalisco"));
    }

    #[test]
    fn details_with_dashes_or_commas_between_them_are_apart() {
        for line in [
            "Toluca, Estado de México – rosa@example.com – 722 555 0100",
            "Toluca, Estado de México, rosa@example.com, 722 555 0100",
        ] {
            assert_eq!(
                split_details(line),
                [
                    "Toluca, Estado de México",
                    "rosa@example.com",
                    "722 555 0100"
                ],
                "{line}"
            );
        }
    }

    #[test]
    fn a_small_letter_goes_on_with_the_item_before() {
        assert_eq!(
            split_items(
                "Baja tensión, Media tensión, solo como apoyo, Tableros",
                false,
                Some(2)
            ),
            ["Baja tensión", "Media tensión, solo como apoyo", "Tableros"]
        );
    }

    #[test]
    fn languages_in_one_sentence_are_apart() {
        assert_eq!(
            split_items("Español nativo y inglés básico", true, Some(2)),
            ["Español nativo", "inglés básico"]
        );
    }

    #[test]
    fn a_second_role_belongs_to_the_company_above() {
        let draft = read(
            "Work experience\nMirador Hotel\nManager    2020 - 2022\n- Led a team of 4\n\
             Receptionist    2018 - 2020\n- Closed the desk\nLumbre Cafe\nWaiter    2016 - 2018\n- Served 20 tables",
        );
        let entries: Vec<_> = draft
            .entries
            .iter()
            .map(|entry| (entry.organization.as_str(), entry.role.as_str()))
            .collect();
        assert_eq!(
            entries,
            [
                ("Mirador Hotel", "Manager"),
                ("Mirador Hotel", "Receptionist"),
                ("Lumbre Cafe", "Waiter"),
            ]
        );
    }

    #[test]
    fn contact_details_can_have_pictures_or_only_spaces_between_them() {
        for line in [
            "✉ rosa@example.com ☎ 81 5555 0100",
            "rosa@example.com 81 5555 0100",
        ] {
            let draft = read(&format!("Rosa Tamez\n{line}"));
            assert_eq!(
                (draft.email.as_str(), draft.phone.as_str()),
                ("rosa@example.com", "81 5555 0100")
            );
            assert_eq!(draft.places[1], Place::Contact, "{line}");
        }
    }

    #[test]
    fn a_list_in_one_line_keeps_the_details_of_an_item() {
        assert_eq!(
            split_items(
                "Opera PMS, Excel: filters, charts and sums, Invoices (CFDI, others)",
                false,
                Some(2)
            ),
            [
                "Opera PMS",
                "Excel: filters, charts and sums",
                "Invoices (CFDI, others)"
            ]
        );
    }

    #[test]
    fn age_and_marital_status_are_not_placed() {
        let draft = read("Rosa Tamez\nEdad: 29 años\nEstado civil: Casada\nTeléfono: 81 5555 0100");
        assert_eq!(
            draft.places,
            [
                Place::Contact,
                Place::Nowhere,
                Place::Nowhere,
                Place::Contact
            ]
        );
    }

    #[test]
    fn labels_tell_the_fields_of_an_entry() {
        let draft = read(
            "Currículum vitae\nRosa Tamez\nCorreo electrónico: rosa.tamez@example.org\nExperiencia laboral\n\
             Empresa: Varela\nPuesto: Lumbre\nPeriodo: 2020 - 2022\n- Cerré la caja cada noche",
        );
        assert_eq!(draft.name, "Rosa Tamez");
        assert_eq!(draft.places[0], Place::Title);
        assert_eq!(draft.places[2], Place::Contact);
        assert_eq!(draft.entries.len(), 1);
        assert_eq!(
            named(&draft.entries[0]),
            ("Varela", "Lumbre", "2020".to_owned())
        );
        assert_eq!(draft.entries[0].facts.len(), 1);
    }

    #[test]
    fn a_name_after_the_last_part_still_names_the_person() {
        let mut sheet = crate::read_text(
            "Work experience\nHotel Mirador, Night clerk    2020 - 2022\n- Closed the desk\n\
             Rosa Tamez\nrosa.tamez@example.org | 81 5555 0100",
        )
        .expect("a text");
        // Only a name that is larger than the titles can be in another part.
        sheet.lines[3].size = 24.0;
        let draft = draft(&sheet);
        assert_eq!(draft.name, "Rosa Tamez");
        assert_eq!(draft.places[3..], [Place::Contact, Place::Contact]);
        assert_eq!(draft.entries[0].facts.len(), 1);
    }

    #[test]
    fn contact_details_inside_another_part_are_found() {
        let draft = read(
            "Rosa Tamez\nWork experience\nHotel Mirador, Night clerk    2020 - 2022\n- Closed the desk\n\
             rosa.tamez@example.org\n81 5555 0100",
        );
        assert_eq!(draft.places[4..], [Place::Contact, Place::Contact]);
        assert_eq!(draft.entries.len(), 1);
        assert_eq!(draft.entries[0].facts.len(), 1);
    }

    #[test]
    fn a_study_under_an_unknown_title_needs_only_one_date() {
        let draft = read(
            "Rosa Tamez\nrosa.tamez@example.org\nSKILLS\nCash desk\nLANGUAGES\nSpanish\nQUALIFICATIONS\nBachelor in Accounting\nUniversidad del Valle | Graduated 2017",
        );
        assert_eq!(draft.entries.len(), 1);
        assert_eq!(draft.entries[0].kind, EntryKind::Study);
        assert_eq!(draft.entries[0].start, None);
        assert_eq!(draft.entries[0].end, End::On(PartialDate::Year(2017)));
    }

    #[test]
    fn a_course_goes_on_in_the_line_with_its_school_and_date() {
        let draft = read(
            "Rosa Tamez\n\nCourses\nCourse on safe work at heights\nInstituto Lumbre, 2024\nCourse on first aid\nCruz del Valle, 2023",
        );
        let courses: Vec<&str> = draft
            .certificates
            .iter()
            .map(|item| item.text.as_str())
            .collect();
        assert_eq!(
            courses,
            [
                "Course on safe work at heights Instituto Lumbre, 2024",
                "Course on first aid Cruz del Valle, 2023"
            ]
        );
        assert_eq!(draft.certificates[0].lines.len(), 2);
    }

    #[test]
    fn a_paragraph_gives_one_fact_for_each_sentence() {
        assert_eq!(
            sentences("Atendí a la Ing. Rosa Tamez. Cerré la caja. Hice 3.5 cortes al día"),
            [
                "Atendí a la Ing. Rosa Tamez.",
                "Cerré la caja.",
                "Hice 3.5 cortes al día"
            ]
        );
    }
}
