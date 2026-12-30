//! What a file says about a person, and how it comes into a dossier. Every reader of files ends in [`Incoming`], so a
//! CV, a JSON Resume and an archive follow the same rules: a file never overwrites the profile and never repeats it.

use std::cmp::{Ordering, Reverse};
use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::change::{ChangeError, LONGEST_TEXT, MOST_THINGS, fitting, short};
use crate::date::PartialDate;
use crate::dossier::{Detail, Difference, Dossier, Matter, OpenMatter, Review};
use crate::language::{Language, Words, spoken_name};
use crate::profile::{
    End, Entry, EntryKind, Fact, FactKind, Id, Introduction, Origin, Person, Profile, State,
};
use crate::text::{comparable_address, is_same, plain};

/// A contact detail of a file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IncomingDetail {
    /// Which one.
    pub detail: Detail,
    /// What the file says.
    pub text: String,
    /// Lines that say it.
    pub lines: Vec<usize>,
}

/// A text of a file, as an introduction or something without a place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Passage {
    /// The text.
    pub text: String,
    /// Lines that say it.
    pub lines: Vec<usize>,
}

/// A fact of a file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IncomingFact {
    /// What it says.
    pub kind: FactKind,
    /// The text.
    pub text: String,
    /// Lines that say it.
    pub lines: Vec<usize>,
}

/// A job, a study or something similar of a file. An empty field is one that the reader is not sure of.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IncomingEntry {
    /// What it is.
    pub kind: EntryKind,
    /// The employer, the school or the name of the project.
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
    pub facts: Vec<IncomingFact>,
    /// Lines that name it.
    pub lines: Vec<usize>,
    /// Nothing in the file proves which name is the organization and which is the role.
    pub unsure_names: bool,
}

/// Everything that a file says about a person.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Incoming {
    /// Language of the file.
    pub language: Language,
    /// The text of the file, line by line.
    pub lines: Vec<String>,
    /// How to reach the person.
    pub details: Vec<IncomingDetail>,
    /// Paragraphs about the person.
    pub introductions: Vec<Passage>,
    /// Jobs, studies and similar, in the order of the file.
    pub entries: Vec<IncomingEntry>,
    /// Facts that belong to the person.
    pub facts: Vec<IncomingFact>,
    /// Texts that the reader could not place.
    pub unplaced: Vec<Passage>,
}

/// A job, a study or something similar in an [`Arrangement`]. An empty text is unknown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArrangedEntry {
    /// What it is.
    pub kind: EntryKind,
    /// The position or the degree.
    pub role: String,
    /// The employer or the school.
    pub organization: String,
    /// City and state.
    pub place: String,
    /// The lines that name it and say its dates.
    pub lines: Vec<usize>,
    /// What the person did.
    pub facts: Vec<Passage>,
}

/// Where the lines of a file belong, as somebody else says, such as a model. It is only a claim: the import compares
/// each text with its lines.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Arrangement {
    /// Paragraphs about the person.
    pub introductions: Vec<Passage>,
    /// Jobs, studies and similar.
    pub entries: Vec<ArrangedEntry>,
    /// What the person can do or use.
    pub skills: Vec<Passage>,
    /// Languages, with their level.
    pub languages: Vec<Passage>,
    /// Certificates.
    pub certificates: Vec<Passage>,
}

impl Incoming {
    /// Whether each thing points at lines that exist.
    fn has_its_lines(&self) -> bool {
        let of_entries = self.entries.iter().flat_map(|entry| {
            let of_facts = entry.facts.iter().map(|fact| &fact.lines);
            of_facts.chain([&entry.lines])
        });
        self.details
            .iter()
            .map(|detail| &detail.lines)
            .chain(self.introductions.iter().map(|passage| &passage.lines))
            .chain(self.facts.iter().map(|fact| &fact.lines))
            .chain(self.unplaced.iter().map(|passage| &passage.lines))
            .chain(of_entries)
            .flatten()
            .all(|line| *line < self.lines.len())
    }
}

impl Dossier {
    /// The dossier after a file comes in, or nothing when the profile already has all that the file says.
    ///
    /// New things are drafts. A contact detail, and anything that the profile says in another way, waits in the review
    /// for the person.
    ///
    /// # Errors
    ///
    /// Fails if the file has more things than a dossier can have, or if it points at lines that it does not have.
    pub fn received(
        &self,
        review: &str,
        name: &str,
        incoming: &Incoming,
    ) -> Result<Option<Self>, ChangeError> {
        if !incoming.has_its_lines() {
            return Err(ChangeError::Unfit);
        }
        let mut next = self.clone();
        let mut arrival = Arrival {
            name: short(name)?,
            incoming,
            before: &self.profile,
            count: 0,
            is_new: false,
            waiting: self
                .reviews
                .iter()
                .flat_map(|review| &review.open)
                .map(|open| &open.matter)
                .collect(),
            review: Review {
                id: review.to_owned(),
                name: short(name)?,
                language: incoming.language,
                lines: incoming.lines.clone(),
                sources: BTreeMap::new(),
                unsure_names: Vec::new(),
                open: Vec::new(),
            },
        };
        arrival.details();
        arrival.introductions(&mut next.profile);
        arrival.entries(&mut next.profile);
        for fact in &incoming.facts {
            arrival.fact(fact, &self.profile.facts, &mut next.profile.facts);
        }
        for passage in &incoming.unplaced {
            arrival.unplaced(&passage.text, &passage.lines);
        }
        if arrival.review.open.len() > MOST_THINGS {
            return Err(ChangeError::TooMany);
        }
        if !arrival.is_new && arrival.review.open.is_empty() {
            return Ok(None);
        }
        let review = arrival.review;
        // A person with a CV in a language writes documents in it.
        if !next.profile.languages.contains(&review.language) {
            next.profile.languages.push(review.language);
        }
        next.reviews.push(review);
        next.check_names()?;
        Ok(Some(next))
    }

    /// The dossier after somebody read the lines of a review in a better way. What the person already confirmed stays.
    /// The other drafts of the review go away, and the ones of the new reading take their place under a review with a new
    /// name. The questions about contact details stay as they are, because `incoming` says nothing about them here.
    ///
    /// # Errors
    ///
    /// Fails if the review does not exist, if `incoming` is not about its lines, or as [`received`](Self::received).
    pub fn rearranged(
        &self,
        review: &str,
        new: &str,
        incoming: &Incoming,
    ) -> Result<Self, ChangeError> {
        let mut before = self.clone();
        let at = before.reviews.iter().position(|one| one.id == review);
        let at = at.ok_or_else(|| ChangeError::Unknown(review.to_owned()))?;
        let old = before.reviews.remove(at);
        if old.lines != incoming.lines {
            return Err(ChangeError::Unfit);
        }
        // A draft that another file also says is not only of this one.
        let others = &before.reviews;
        let goes = |id: &Id, state: State| {
            state == State::Draft
                && old.sources.contains_key(id)
                && !others.iter().any(|other| other.sources.contains_key(id))
        };
        let profile = &mut before.profile;
        profile
            .introductions
            .retain(|one| !goes(&one.id, one.state));
        profile.facts.retain(|fact| !goes(&fact.id, fact.state));
        for entry in &mut profile.entries {
            entry.facts.retain(|fact| !goes(&fact.id, fact.state));
        }
        profile
            .entries
            .retain(|entry| !entry.facts.is_empty() || !goes(&entry.id, entry.state));

        let details: Vec<OpenMatter> = old
            .open
            .into_iter()
            .filter(|open| matches!(open.matter, Matter::Detail { .. }))
            .collect();
        let incoming = Incoming {
            details: Vec::new(),
            ..incoming.clone()
        };
        let next = before.received(new, &old.name, &incoming)?;
        let mut next = next.unwrap_or(before);
        if !details.is_empty() {
            if next.reviews.iter().all(|one| one.id != new) {
                next.reviews.push(Review {
                    id: new.to_owned(),
                    open: Vec::new(),
                    ..old
                });
            }
            for one in next.reviews.iter_mut().filter(|one| one.id == new) {
                one.open.splice(0..0, details.iter().cloned());
            }
        }
        next.check_names()?;
        Ok(next)
    }
}

/// One file on its way into a profile.
struct Arrival<'a> {
    name: String,
    incoming: &'a Incoming,
    /// The profile without the file.
    before: &'a Profile,
    /// How many names the arrival gave.
    count: usize,
    /// Whether the profile has a new draft.
    is_new: bool,
    /// What other files already ask the person.
    waiting: Vec<&'a Matter>,
    review: Review,
}

impl Arrival<'_> {
    fn new_id(&mut self) -> Id {
        self.count += 1;
        format!("{}-{}", self.review.id, self.count)
    }

    /// Gives a name to a new draft and keeps where it comes from.
    fn draft(&mut self, lines: &[usize]) -> Id {
        let id = self.new_id();
        self.is_new = true;
        self.keep_lines(&id, lines);
        id
    }

    /// Keeps where the file says a thing. The file can say it twice.
    fn keep_lines(&mut self, id: &str, lines: &[usize]) {
        let kept = self.review.sources.entry(id.to_owned()).or_default();
        kept.extend(lines);
        kept.sort_unstable();
        kept.dedup();
    }

    fn origin(&self, words: &str) -> Origin {
        Origin::File {
            name: self.name.clone(),
            words: words.to_owned(),
        }
    }

    /// Asks the person, unless another file already asks the same.
    fn ask(&mut self, matter: Matter, lines: &[usize]) {
        if self.waiting.contains(&&matter) {
            return;
        }
        let id = self.new_id();
        self.review.open.push(OpenMatter {
            id,
            matter,
            lines: lines.to_vec(),
        });
    }

    /// Keeps a text that has no place. A text longer than a fact can be is several.
    fn unplaced(&mut self, text: &str, lines: &[usize]) {
        for text in within_limit(text) {
            // The person already placed it after an earlier import.
            let is_known = self
                .before
                .all_facts()
                .any(|(_, fact)| says(&fact.words, &fact.origin, text));
            if is_known {
                continue;
            }
            self.ask(
                Matter::Unplaced {
                    text: text.to_owned(),
                },
                lines,
            );
        }
    }

    fn details(&mut self) {
        for found in &self.incoming.details {
            let text = found.text.trim();
            if text.is_empty() || has_detail(&self.before.person, found.detail, text) {
                continue;
            }
            if text.chars().count() > LONGEST_TEXT {
                self.unplaced(text, &found.lines);
                continue;
            }
            self.ask(
                Matter::Detail {
                    detail: found.detail,
                    text: text.to_owned(),
                },
                &found.lines,
            );
        }
    }

    fn introductions(&mut self, profile: &mut Profile) {
        let known = &self.before.introductions;
        for passage in &self.incoming.introductions {
            let Some(text) = fact_text(&passage.text) else {
                self.unplaced(&passage.text, &passage.lines);
                continue;
            };
            let same = known
                .iter()
                .find(|found| says(&found.words, &found.origin, text));
            if let Some(same) = same {
                self.keep_lines(&same.id, &passage.lines);
                continue;
            }
            let id = self.draft(&passage.lines);
            profile.introductions.push(Introduction {
                id,
                direction: String::new(),
                words: Words::one(self.incoming.language, text),
                state: State::Draft,
                origin: self.origin(text),
            });
        }
    }

    /// Adds a fact, unless one of the known ones already says it.
    fn fact(&mut self, fact: &IncomingFact, known: &[Fact], target: &mut Vec<Fact>) {
        let (Some(text), Ok(kind)) = (fact_text(&fact.text), fitting(&fact.kind)) else {
            self.unplaced(&fact.text, &fact.lines);
            return;
        };
        let has_other_kind =
            |known: &&Fact| std::mem::discriminant(&known.kind) != std::mem::discriminant(&kind);
        let same = known
            .iter()
            .filter(|known| is_same_fact(known, fact, text))
            .min_by_key(has_other_kind);
        if let Some(same) = same {
            self.keep_lines(&same.id, &fact.lines);
            self.language(same, fact, text);
            self.certificate(same, fact);
            return;
        }
        let id = self.draft(&fact.lines);
        let words = match &kind {
            FactKind::Language { language, .. } => {
                spoken_name(language, self.incoming.language, text)
            }
            _ => Words::one(self.incoming.language, text),
        };
        target.push(Fact {
            id,
            kind,
            words,
            starred: false,
            state: State::Draft,
            origin: self.origin(text),
        });
    }

    /// A person speaks each language once, so another level or wording is a question and not a second fact.
    fn language(&mut self, known: &Fact, fact: &IncomingFact, text: &str) {
        let (FactKind::Language { level: old, .. }, FactKind::Language { level: new, .. }) =
            (&known.kind, &fact.kind)
        else {
            return;
        };
        let differs = |difference| Matter::Differs {
            of: known.id.clone(),
            difference,
        };
        if let Some(level) = new.filter(|level| Some(*level) != *old) {
            self.ask(differs(Difference::Level { level }), &fact.lines);
        }
        let language = self.incoming.language;
        if known.words.get(language).is_none() && !says(&known.words, &known.origin, text) {
            let text = text.to_owned();
            self.ask(differs(Difference::Words { language, text }), &fact.lines);
        }
    }

    /// Asks about who gave a certificate and when, if the profile does not have it or has something else.
    fn certificate(&mut self, known: &Fact, fact: &IncomingFact) {
        let FactKind::Certificate { organization, date } = &fact.kind else {
            return;
        };
        let (old, old_date) = match &known.kind {
            FactKind::Certificate { organization, date } => (organization.as_str(), *date),
            FactKind::Language { .. } => return,
            FactKind::Statement | FactKind::Skill | FactKind::License => ("", None),
        };
        let organization = short(organization).unwrap_or_default();
        let is_known = plain(old).contains(&plain(&organization));
        let date = date.filter(|new| old_date.is_none_or(|old| !is_within(*new, old)));
        if is_known && date.is_none() {
            return;
        }
        let matter = Matter::Differs {
            of: known.id.clone(),
            difference: Difference::Certificate {
                organization: if is_known {
                    String::new()
                } else {
                    organization
                },
                date,
            },
        };
        self.ask(matter, &fact.lines);
    }

    fn entries(&mut self, profile: &mut Profile) {
        let incoming = self.incoming;
        let before = self.before;
        let names: Vec<Names> = incoming
            .entries
            .iter()
            .map(|entry| Names {
                organization: short(&entry.organization).unwrap_or_default(),
                role: short(&entry.role).unwrap_or_default(),
                words: self.header_words(entry),
            })
            .collect();
        let matches = self.matches(&before.entries, &names);
        // A new entry goes after the one that the file has before it, so a new job is above the older ones.
        let mut at = 0;
        for ((entry, names), found) in incoming.entries.iter().zip(names).zip(matches) {
            for text in [&entry.organization, &entry.role, &entry.place] {
                if short(text).is_err() {
                    self.unplaced(text, &entry.lines);
                }
            }
            if let Some(found) = found {
                let known = &before.entries[found.known];
                self.keep_lines(&known.id, &entry.lines);
                if !found.is_same_text {
                    self.differences(known, entry, &names, found.is_swapped);
                }
                let place = profile
                    .entries
                    .iter()
                    .position(|entry| entry.id == known.id);
                if let Some(place) = place {
                    let target = &mut profile.entries[place].facts;
                    for fact in &entry.facts {
                        self.fact(fact, &known.facts, target);
                    }
                    at = place + 1;
                }
                continue;
            }
            let id = self.draft(&entry.lines);
            if entry.unsure_names {
                self.review.unsure_names.push(id.clone());
            }
            let mut facts = Vec::new();
            for fact in &entry.facts {
                self.fact(fact, &[], &mut facts);
            }
            let entry = Entry {
                id,
                kind: entry.kind,
                organization: names.organization,
                role: Words::one(incoming.language, names.role),
                place: short(&entry.place).unwrap_or_default(),
                start: entry.start,
                end: entry.end,
                facts,
                state: State::Draft,
                origin: self.origin(&names.words),
            };
            profile.entries.insert(at, entry);
            at += 1;
        }
    }

    /// The words of the file that name an entry. An archive without lines has only the names.
    fn header_words(&self, entry: &IncomingEntry) -> String {
        let lines: Vec<&str> = entry
            .lines
            .iter()
            .map(|line| self.incoming.lines[*line].as_str())
            .collect();
        let words = if lines.is_empty() {
            format!("{}\n{}", entry.role, entry.organization)
        } else {
            lines.join("\n")
        };
        within_limit(&words).next().unwrap_or_default().to_owned()
    }

    /// Finds for each entry of the file the one that the profile already has. The surest pairs come first, and each
    /// entry is in one pair.
    fn matches(&self, known: &[Entry], names: &[Names]) -> Vec<Option<Match>> {
        let mut pairs: Vec<(Likeness, usize, usize)> = Vec::new();
        for (index, (entry, names)) in self.incoming.entries.iter().zip(names).enumerate() {
            for (place, known) in known.iter().enumerate() {
                if let Some(likeness) = self.likeness(known, entry, names) {
                    pairs.push((likeness, index, place));
                }
            }
        }
        pairs.sort_by_key(|(likeness, index, place)| (Reverse(likeness.points), *index, *place));
        let mut found: Vec<Option<Match>> = names.iter().map(|_| None).collect();
        let mut taken = HashSet::new();
        for (likeness, index, place) in pairs {
            if found[index].is_none() && taken.insert(place) {
                found[index] = Some(Match {
                    known: place,
                    is_same_text: likeness.points == SAME_TEXT,
                    is_swapped: likeness.is_swapped,
                });
            }
        }
        found
    }

    /// Whether an entry of the profile and one of the file are the same job or study, and how sure that is.
    fn likeness(&self, known: &Entry, entry: &IncomingEntry, names: &Names) -> Option<Likeness> {
        if matches!(&known.origin, Origin::File { words, .. } if is_same(words, &names.words)) {
            return Some(Likeness {
                points: SAME_TEXT,
                is_swapped: false,
            });
        }
        if is_learning(known.kind) != is_learning(entry.kind) {
            return None;
        }
        let points = |organization: &str, role: &str| {
            if !is_same(&known.organization, organization) {
                return None;
            }
            let role = self.compare_roles(known, role);
            let start = compare_dates(known.start, entry.start);
            let end = compare_ends(known.end, entry.end);
            // Without an organization, only the same position from the same date is proof.
            if organization.is_empty() && (role, start) != (Role::Same, Known::Same) {
                return None;
            }
            match (role, start) {
                (Role::Same, Known::Same) => Some(5),
                // The same position twice in one place is two jobs when their times are apart.
                (Role::Same, Known::Other) => {
                    (end == Known::Same || overlap(known, entry)).then_some(3)
                }
                (Role::Same, Known::Missing) => (end != Known::Other).then_some(3),
                (Role::Unknown, Known::Same) => (end != Known::Other).then_some(2),
                (Role::Unknown, Known::Missing) => (end == Known::Same).then_some(2),
                // Two courses of a school can have the same year. Two positions with the same dates are one job.
                (Role::Other, Known::Same) => {
                    (end == Known::Same && known.kind == EntryKind::Job).then_some(1)
                }
                _ => None,
            }
        };
        let straight = points(&names.organization, &names.role).map(|points| Likeness {
            points,
            is_swapped: false,
        });
        straight.or_else(|| {
            let points = entry
                .unsure_names
                .then(|| points(&names.role, &names.organization))??;
            Some(Likeness {
                points,
                is_swapped: true,
            })
        })
    }

    fn compare_roles(&self, known: &Entry, role: &str) -> Role {
        if known.role.iter().any(|(_, text)| is_same(text, role)) {
            return Role::Same;
        }
        match known.role.get(self.incoming.language) {
            None if known.role.is_empty() && role.is_empty() => Role::Same,
            None => Role::Unknown,
            Some(_) if role.is_empty() => Role::Unknown,
            Some(_) => Role::Other,
        }
    }

    /// Asks about each field where the file says more than the profile, or something else.
    fn differences(
        &mut self,
        known: &Entry,
        entry: &IncomingEntry,
        names: &Names,
        is_swapped: bool,
    ) {
        let language = self.incoming.language;
        let mut ask = |difference| {
            let matter = Matter::Differs {
                of: known.id.clone(),
                difference,
            };
            self.ask(matter, &entry.lines);
        };
        let start = entry
            .start
            .filter(|new| known.start.is_none_or(|old| !is_within(*new, old)));
        let has_end = match (known.end, entry.end) {
            (_, End::Unknown) => true,
            (End::On(old), End::On(new)) => is_within(new, old),
            (old, new) => old == new,
        };
        if start.is_some() || !has_end {
            ask(Difference::Dates {
                start,
                end: if has_end { End::Unknown } else { entry.end },
            });
        }
        let place = short(&entry.place).unwrap_or_default();
        if !place.is_empty() && !plain(&known.place).contains(&plain(&place)) {
            ask(Difference::Place { text: place });
        }
        let role = if is_swapped {
            &names.organization
        } else {
            &names.role
        };
        if !role.is_empty() && !known.role.iter().any(|(_, text)| is_same(text, role)) {
            let text = role.clone();
            ask(Difference::Role { language, text });
        }
    }
}

/// The names of an entry of a file, within the limits of a profile.
struct Names {
    organization: String,
    role: String,
    /// The words of the file that say them.
    words: String,
}

/// An entry of the profile that the file has too.
struct Match {
    known: usize,
    /// The profile has it from the same words, so the person has already decided what differs.
    is_same_text: bool,
    is_swapped: bool,
}

struct Likeness {
    points: u8,
    is_swapped: bool,
}

/// The points of an entry that came from the same words.
const SAME_TEXT: u8 = 9;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Same,
    /// They cannot be compared, because one is missing or they are in different languages.
    Unknown,
    Other,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Known {
    Same,
    Missing,
    Other,
}

/// Whether the kind is about learning. A file can call a course a study, but never a job.
fn is_learning(kind: EntryKind) -> bool {
    matches!(kind, EntryKind::Study | EntryKind::Course)
}

/// Whether one of the wordings is the text, or the thing came from it.
fn says(words: &Words, origin: &Origin, text: &str) -> bool {
    words.iter().any(|(_, known)| is_same(known, text)) || came_from(origin, text)
}

fn came_from(origin: &Origin, text: &str) -> bool {
    matches!(origin, Origin::File { words, .. } if is_same(words, text))
}

fn is_same_fact(known: &Fact, fact: &IncomingFact, text: &str) -> bool {
    match (&known.kind, &fact.kind) {
        (FactKind::Language { language: old, .. }, FactKind::Language { language: new, .. }) => {
            old == new
        }
        // Somebody can know a program and also have its certificate. The person can have changed the kind of a known one.
        (FactKind::Skill, FactKind::Certificate { .. })
        | (FactKind::Certificate { .. }, FactKind::Skill) => came_from(&known.origin, text),
        _ => says(&known.words, &known.origin, text),
    }
}

fn has_detail(person: &Person, detail: Detail, text: &str) -> bool {
    let digits = |text: &str| -> String { text.chars().filter(char::is_ascii_digit).collect() };
    match detail {
        Detail::Name => is_same(&person.name, text),
        Detail::Email => is_same(&person.email, text),
        Detail::Phone => !digits(text).is_empty() && digits(&person.phone) == digits(text),
        Detail::Place => is_same(&person.place, text),
        Detail::Country => is_same(&person.country, text),
        Detail::Link => person
            .links
            .iter()
            .any(|link| comparable_address(&link.url) == comparable_address(text)),
    }
}

/// The text of a fact, or nothing when it is empty or too long for one.
fn fact_text(text: &str) -> Option<&str> {
    let text = text.trim();
    (!text.is_empty() && text.chars().count() <= LONGEST_TEXT).then_some(text)
}

/// Cuts a text into pieces that a dossier can have, between two words if there is a space.
fn within_limit(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text.trim();
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let end = rest
            .char_indices()
            .nth(LONGEST_TEXT)
            .map_or(rest.len(), |(limit, _)| {
                let space = rest[..limit].rfind(char::is_whitespace);
                space.filter(|space| *space > 0).unwrap_or(limit)
            });
        let (piece, left) = rest.split_at(end);
        rest = left.trim_start();
        Some(piece)
    })
}

/// Whether a date says nothing that the other one does not say, as `2024` beside `2024-05`.
fn is_within(new: PartialDate, old: PartialDate) -> bool {
    let has = |new: Option<i8>, old: Option<i8>| new.is_none() || new == old;
    new.year() == old.year() && has(new.month(), old.month()) && has(new.day(), old.day())
}

fn compare_dates(old: Option<PartialDate>, new: Option<PartialDate>) -> Known {
    match (old, new) {
        (Some(old), Some(new)) if is_within(new, old) || is_within(old, new) => Known::Same,
        (Some(_), Some(_)) => Known::Other,
        _ => Known::Missing,
    }
}

fn compare_ends(old: End, new: End) -> Known {
    match (old, new) {
        (End::Unknown, _) | (_, End::Unknown) => Known::Missing,
        (End::On(old), End::On(new)) => compare_dates(Some(old), Some(new)),
        (old, new) if old == new => Known::Same,
        _ => Known::Other,
    }
}

/// Whether both entries have a time in common. Nothing is known without all the dates.
fn overlap(known: &Entry, entry: &IncomingEntry) -> bool {
    let is_before = |start: Option<PartialDate>, end: End| match (start, end) {
        (Some(_), End::Current) => true,
        (Some(start), End::On(end)) => start.order(end) == Ordering::Less,
        _ => false,
    };
    is_before(known.start, entry.end) && is_before(entry.start, known.end)
}
