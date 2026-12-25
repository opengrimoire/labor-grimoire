//! Changes of a dossier. The interface asks for a list of changes, and all of them happen or none.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::date::PartialDate;
use crate::dossier::{Detail, Difference, Dossier, Matter, OpenMatter, Review};
use crate::language::{Language, Words};
use crate::profile::{
    End, Entry, EntryKind, Fact, FactKind, Id, Introduction, Link, Origin, Person, Profile, State,
};

/// The most letters of one text.
pub const LONGEST_TEXT: usize = 4_000;
/// The most letters of a name of a thing in the dossier.
const LONGEST_ID: usize = 64;
/// The most facts, entries and introductions together.
pub const MOST_THINGS: usize = 5_000;
/// The most pages of a person.
const MOST_LINKS: usize = 30;

/// One change that the person asks for. A position counts the things without the one that moves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "change", rename_all = "snake_case", deny_unknown_fields)]
pub enum Change {
    /// Writes a contact detail. For a link use [`Change::Links`].
    WriteDetail {
        /// Which one.
        detail: Detail,
        /// The new text. An empty one removes it.
        text: String,
    },
    /// Writes all pages of the person.
    Links {
        /// The pages in their order.
        links: Vec<Link>,
    },
    /// Chooses the languages of the documents, the usual one first.
    Languages {
        /// The languages in their order.
        languages: Vec<Language>,
    },
    /// Adds an introduction.
    AddIntroduction {
        /// Its new name.
        id: Id,
        /// The kind of work that it is for.
        direction: String,
        /// Language of the text.
        language: Language,
        /// The text.
        text: String,
    },
    /// Writes the kind of work that an introduction is for.
    WriteDirection {
        /// The introduction.
        id: Id,
        /// The kind of work.
        direction: String,
    },
    /// Adds an entry without facts.
    AddEntry {
        /// Its new name.
        id: Id,
        /// What it is.
        kind: EntryKind,
        /// Its position.
        at: usize,
    },
    /// Writes the employer, the school or the name of the project.
    WriteOrganization {
        /// The entry.
        id: Id,
        /// The new text.
        text: String,
    },
    /// Writes the position or the degree in one language.
    WriteRole {
        /// The entry.
        id: Id,
        /// Language of the text.
        language: Language,
        /// The new text.
        text: String,
    },
    /// Writes the city and state of an entry.
    WritePlace {
        /// The entry.
        id: Id,
        /// The new text.
        text: String,
    },
    /// Writes when an entry began and ended.
    WriteDates {
        /// The entry.
        id: Id,
        /// When it began.
        start: Option<PartialDate>,
        /// When it ended.
        end: End,
    },
    /// Says what an entry is.
    EntryKind {
        /// The entry.
        id: Id,
        /// What it is.
        kind: EntryKind,
    },
    /// Adds a fact.
    AddFact {
        /// Its new name.
        id: Id,
        /// The entry that it belongs to, or none when it belongs to the person.
        entry: Option<Id>,
        /// What it says.
        fact: FactKind,
        /// Language of the text.
        language: Language,
        /// The text.
        text: String,
        /// Its position.
        at: usize,
    },
    /// Writes one wording of a fact or an introduction. When no wording is left, the thing disappears.
    WriteWords {
        /// The fact or the introduction.
        id: Id,
        /// Language of the text.
        language: Language,
        /// The new text.
        text: String,
    },
    /// Says what a fact is.
    FactKind {
        /// The fact.
        id: Id,
        /// What it says.
        fact: FactKind,
    },
    /// Two things say the same in two languages. The first one takes the texts of the second one, which disappears.
    Join {
        /// The fact, the introduction or the entry that stays in its place.
        id: Id,
        /// The one of the same list that says it in the other language. The facts of an entry come with it.
        other: Id,
    },
    /// Marks a fact as important, or removes the mark.
    Star {
        /// The fact.
        id: Id,
        /// Whether it is important.
        starred: bool,
    },
    /// Moves a fact, also to another entry.
    MoveFact {
        /// The fact.
        id: Id,
        /// The entry where it goes, or none for the facts of the person.
        entry: Option<Id>,
        /// Its new position.
        at: usize,
    },
    /// Moves an entry with its facts.
    MoveEntry {
        /// The entry.
        id: Id,
        /// Its new position.
        at: usize,
    },
    /// Removes facts, introductions, and entries with their facts.
    Remove {
        /// What disappears.
        ids: Vec<Id>,
    },
    /// The person says that something is true. An entry includes its facts.
    Confirm {
        /// What is true.
        ids: Vec<Id>,
    },
    /// The organization and the role change places.
    SwapNames {
        /// The entries.
        entries: Vec<Id>,
    },
    /// Writes in the profile what a file says about a contact detail or an entry.
    Accept {
        /// The review.
        review: Id,
        /// The open matter.
        matter: Id,
    },
    /// Makes a fact of a text that the reader could not place.
    Place {
        /// The review.
        review: Id,
        /// The open matter.
        matter: Id,
        /// The name of the new fact.
        id: Id,
        /// The entry that it belongs to, or none when it belongs to the person.
        entry: Option<Id>,
        /// What it says.
        fact: FactKind,
    },
    /// Leaves matters of a file as they are in the profile.
    Dismiss {
        /// The review.
        review: Id,
        /// The open matters.
        matters: Vec<Id>,
    },
    /// Ends the review of a file. What is still a draft in the profile stays a draft.
    EndReview {
        /// The review.
        review: Id,
    },
}

/// Why a change cannot happen.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ChangeError {
    /// The thing does not exist any more.
    #[error("`{0}` does not exist")]
    Unknown(Id),
    /// Two things would have the same name, or the name is not valid.
    #[error("`{0}` is not a free name")]
    Name(Id),
    /// A text is longer than the limit.
    #[error("the text has more than {LONGEST_TEXT} letters")]
    TooLong,
    /// A new fact or introduction has no text.
    #[error("the text is empty")]
    Empty,
    /// The dossier has more things than the limit.
    #[error("the profile has too many facts")]
    TooMany,
    /// The change does not fit the thing that it is for.
    #[error("the change does not fit this thing")]
    Unfit,
}

/// Result of a change.
type Changed = Result<(), ChangeError>;

impl Dossier {
    /// The dossier after a list of changes. This one stays as it is, so a change that fails has no effect.
    ///
    /// # Errors
    ///
    /// Fails if one of the changes cannot happen.
    pub fn changed(&self, changes: &[Change]) -> Result<Self, ChangeError> {
        let mut next = self.clone();
        for change in changes {
            next.apply(change)?;
        }
        next.check_names()?;
        next.forget_removed();
        Ok(next)
    }

    fn apply(&mut self, change: &Change) -> Changed {
        match change {
            Change::WriteDetail { .. }
            | Change::Links { .. }
            | Change::Languages { .. }
            | Change::AddIntroduction { .. }
            | Change::WriteDirection { .. } => self.profile.apply_to_person(change),
            Change::AddEntry { .. }
            | Change::WriteOrganization { .. }
            | Change::WriteRole { .. }
            | Change::WritePlace { .. }
            | Change::WriteDates { .. }
            | Change::EntryKind { .. }
            | Change::MoveEntry { .. } => self.profile.apply_to_entry(change),
            Change::AddFact { .. }
            | Change::WriteWords { .. }
            | Change::FactKind { .. }
            | Change::Star { .. }
            | Change::MoveFact { .. } => self.profile.apply_to_fact(change),
            Change::Join { id, other } => self.join(id, other),
            Change::Confirm { ids } => ids.iter().try_for_each(|id| self.confirm(id)),
            Change::Remove { ids } => ids.iter().try_for_each(|id| self.profile.remove(id)),
            Change::SwapNames { entries } => entries.iter().try_for_each(|id| self.swap(id)),
            Change::Accept { review, matter } => self.accept(review, matter),
            Change::Place {
                review,
                matter,
                id,
                entry,
                fact,
            } => self.place(review, matter, id, entry.as_deref(), fact),
            Change::Dismiss { review, matters } => {
                let review = self.review(review)?;
                matters
                    .iter()
                    .try_for_each(|matter| take(review, matter).map(drop))
            }
            Change::EndReview { review } => {
                let at = position(&self.reviews, review, |review| &review.id)?;
                self.reviews.remove(at);
                Ok(())
            }
        }
    }

    fn review(&mut self, id: &str) -> Result<&mut Review, ChangeError> {
        find(&mut self.reviews, id, |review| &review.id)
    }

    fn confirm(&mut self, id: &str) -> Changed {
        self.profile.confirm(id)?;
        self.settle_names(id);
        Ok(())
    }

    /// Makes one thing of two that say the same in two languages. The files still show where each text comes from.
    fn join(&mut self, id: &str, other: &str) -> Changed {
        self.profile.join(id, other)?;
        for review in &mut self.reviews {
            if let Some(lines) = review.sources.remove(other) {
                let kept = review.sources.entry(id.to_owned()).or_default();
                kept.extend(lines);
                kept.sort_unstable();
                kept.dedup();
            }
            for open in &mut review.open {
                if let Matter::Differs { of, .. } = &mut open.matter
                    && of == other
                {
                    id.clone_into(of);
                }
            }
        }
        Ok(())
    }

    /// Exchanges the organization and the role. The role takes the language of the text that it had.
    fn swap(&mut self, id: &str) -> Changed {
        let usual = self
            .reviews
            .iter()
            .rev()
            .find(|review| review.sources.contains_key(id))
            .map(|review| review.language)
            .or(self.profile.languages.first().copied())
            .unwrap_or(Language::Es);
        let entry = self.profile.entry_mut(id)?;
        let roles: Vec<(Language, &str)> = entry.role.iter().collect();
        let (language, role) = match roles[..] {
            [] => (usual, String::new()),
            [(language, role)] => (language, role.to_owned()),
            // An organization has one name, so the wording in the other language would be lost.
            _ => return Err(ChangeError::Unfit),
        };
        entry.role = Words::one(language, std::mem::replace(&mut entry.organization, role));
        self.settle_names(id);
        Ok(())
    }

    /// The person decided which name of an entry is the organization.
    fn settle_names(&mut self, id: &str) {
        for review in &mut self.reviews {
            review.unsure_names.retain(|entry| entry != id);
        }
    }

    /// Writes in the profile what a file says. A text without a place needs [`Change::Place`].
    fn accept(&mut self, review: &str, matter: &str) -> Changed {
        match take(self.review(review)?, matter)?.matter {
            Matter::Detail { detail, text } => self.profile.person.accept(detail, text),
            Matter::Differs { of, difference } => self.profile.accept(&of, difference),
            Matter::Unplaced { .. } => Err(ChangeError::Unfit),
        }
    }

    /// Takes out of the reviews what they say about things that the profile does not have any more.
    fn forget_removed(&mut self) {
        let ids: HashSet<&Id> = self.profile.ids().collect();
        for review in &mut self.reviews {
            review.sources.retain(|id, _| ids.contains(id));
            review.unsure_names.retain(|id| ids.contains(id));
            review.open.retain(
                |open| !matches!(&open.matter, Matter::Differs { of, .. } if !ids.contains(of)),
            );
        }
    }

    fn place(
        &mut self,
        review: &str,
        matter: &str,
        id: &str,
        entry: Option<&str>,
        kind: &FactKind,
    ) -> Changed {
        let review = self.review(review)?;
        let OpenMatter {
            matter: Matter::Unplaced { text },
            lines,
            ..
        } = take(review, matter)?
        else {
            return Err(ChangeError::Unfit);
        };
        review.sources.insert(id.to_owned(), lines);
        let fact = Fact {
            id: id.to_owned(),
            kind: fitting(kind)?,
            words: Words::one(review.language, text.clone()),
            starred: false,
            // The person read it to place it.
            state: State::Confirmed,
            origin: Origin::File {
                name: review.name.clone(),
                words: text,
            },
        };
        self.profile.facts_of(entry)?.push(fact);
        Ok(())
    }

    /// Checks that each name is valid and appears once, and that the dossier is not larger than the limit.
    pub(crate) fn check_names(&self) -> Changed {
        if check_ids(self.profile.ids())? > MOST_THINGS {
            return Err(ChangeError::TooMany);
        }
        check_ids(self.reviews.iter().map(|review| &review.id))?;
        for review in &self.reviews {
            check_ids(review.open.iter().map(|open| &open.id))?;
        }
        Ok(())
    }
}

/// Checks that names are valid and different, and counts them.
///
/// # Errors
///
/// Fails with the first name that is not valid or not the only one.
pub fn check_ids<'a>(ids: impl Iterator<Item = &'a Id>) -> Result<usize, ChangeError> {
    let mut names = HashSet::new();
    for id in ids {
        let is_valid = !id.is_empty()
            && id.len() <= LONGEST_ID
            && id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
        if !is_valid || !names.insert(id) {
            return Err(ChangeError::Name(id.clone()));
        }
    }
    Ok(names.len())
}

impl Person {
    fn field(&mut self, detail: Detail) -> Option<&mut String> {
        match detail {
            Detail::Name => Some(&mut self.name),
            Detail::Email => Some(&mut self.email),
            Detail::Phone => Some(&mut self.phone),
            Detail::Place => Some(&mut self.place),
            Detail::Country => Some(&mut self.country),
            Detail::Link => None,
        }
    }

    fn accept(&mut self, detail: Detail, text: String) -> Changed {
        if let Some(field) = self.field(detail) {
            *field = text;
            return Ok(());
        }
        if self.links.len() >= MOST_LINKS {
            return Err(ChangeError::TooMany);
        }
        self.links.push(Link {
            label: String::new(),
            url: text,
        });
        Ok(())
    }
}

impl Profile {
    /// Writes what a file says about an entry or a fact.
    fn accept(&mut self, id: &str, difference: Difference) -> Changed {
        match difference {
            Difference::Dates { start, end } => {
                let entry = self.entry_mut(id)?;
                // The person can have changed the other date after the file came in.
                entry.start = start.or(entry.start);
                if end != End::Unknown {
                    entry.end = end;
                }
            }
            Difference::Place { text } => self.entry_mut(id)?.place = text,
            Difference::Role { language, text } => self.entry_mut(id)?.role.set(language, text),
            Difference::Level { level: new } => match &mut self.fact_mut(id)?.kind {
                FactKind::Language { level, .. } => *level = Some(new),
                _ => return Err(ChangeError::Unfit),
            },
            Difference::Certificate { organization, date } => {
                let kind = &mut self.fact_mut(id)?.kind;
                let (old, old_date) = match kind {
                    FactKind::Certificate { organization, date } => {
                        (std::mem::take(organization), *date)
                    }
                    FactKind::Language { .. } => return Err(ChangeError::Unfit),
                    FactKind::Statement | FactKind::Skill | FactKind::License => {
                        (String::new(), None)
                    }
                };
                *kind = FactKind::Certificate {
                    organization: if organization.is_empty() {
                        old
                    } else {
                        organization
                    },
                    date: date.or(old_date),
                };
            }
            Difference::Words { language, text } => self.fact_mut(id)?.words.set(language, text),
        }
        Ok(())
    }

    /// The name of each introduction, entry and fact.
    fn ids(&self) -> impl Iterator<Item = &Id> {
        self.introductions
            .iter()
            .map(|introduction| &introduction.id)
            .chain(self.entries.iter().map(|entry| &entry.id))
            .chain(self.all_facts().map(|(_, fact)| &fact.id))
    }

    fn entry_mut(&mut self, id: &str) -> Result<&mut Entry, ChangeError> {
        find(&mut self.entries, id, |entry| &entry.id)
    }

    /// The facts of an entry, or the facts of the person.
    fn facts_of(&mut self, entry: Option<&str>) -> Result<&mut Vec<Fact>, ChangeError> {
        match entry {
            Some(id) => Ok(&mut self.entry_mut(id)?.facts),
            None => Ok(&mut self.facts),
        }
    }

    /// The list that a fact is in, with its position.
    fn home_of(&mut self, id: &str) -> Result<(&mut Vec<Fact>, usize), ChangeError> {
        std::iter::once(&mut self.facts)
            .chain(self.entries.iter_mut().map(|entry| &mut entry.facts))
            .find_map(|facts| {
                let at = facts.iter().position(|fact| fact.id == id)?;
                Some((facts, at))
            })
            .ok_or_else(|| ChangeError::Unknown(id.to_owned()))
    }

    fn fact_mut(&mut self, id: &str) -> Result<&mut Fact, ChangeError> {
        self.home_of(id).map(|(facts, at)| &mut facts[at])
    }

    fn apply_to_person(&mut self, change: &Change) -> Changed {
        match change {
            Change::WriteDetail { detail, text } => {
                *self.person.field(*detail).ok_or(ChangeError::Unfit)? = short(text)?;
            }
            Change::Links { links } => {
                if links.len() > MOST_LINKS {
                    return Err(ChangeError::TooMany);
                }
                self.person.links = links
                    .iter()
                    .map(|link| {
                        Ok(Link {
                            label: short(&link.label)?,
                            url: written(&link.url)?,
                        })
                    })
                    .collect::<Result<_, ChangeError>>()?;
            }
            Change::Languages { languages } => {
                let mut chosen = Vec::new();
                for language in languages {
                    if !chosen.contains(language) {
                        chosen.push(*language);
                    }
                }
                self.languages = chosen;
            }
            Change::AddIntroduction {
                id,
                direction,
                language,
                text,
            } => self.introductions.push(Introduction {
                id: id.clone(),
                direction: short(direction)?,
                words: Words::one(*language, written(text)?),
                state: State::Confirmed,
                origin: Origin::Typed,
            }),
            Change::WriteDirection { id, direction } => {
                let introduction = find(&mut self.introductions, id, |found| &found.id)?;
                introduction.direction = short(direction)?;
            }
            _ => return Err(ChangeError::Unfit),
        }
        Ok(())
    }

    fn apply_to_entry(&mut self, change: &Change) -> Changed {
        match change {
            Change::AddEntry { id, kind, at } => {
                let entry = Entry {
                    id: id.clone(),
                    kind: *kind,
                    organization: String::new(),
                    role: Words::default(),
                    place: String::new(),
                    start: None,
                    end: End::Unknown,
                    facts: Vec::new(),
                    state: State::Confirmed,
                    origin: Origin::Typed,
                };
                insert(&mut self.entries, *at, entry);
            }
            Change::WriteOrganization { id, text } => {
                self.entry_mut(id)?.organization = short(text)?;
            }
            Change::WriteRole { id, language, text } => {
                self.entry_mut(id)?.role.set(*language, short(text)?);
            }
            Change::WritePlace { id, text } => self.entry_mut(id)?.place = short(text)?,
            Change::WriteDates { id, start, end } => {
                let entry = self.entry_mut(id)?;
                entry.start = *start;
                entry.end = *end;
            }
            Change::EntryKind { id, kind } => self.entry_mut(id)?.kind = *kind,
            Change::MoveEntry { id, at } => {
                let from = position(&self.entries, id, |entry| &entry.id)?;
                let entry = self.entries.remove(from);
                insert(&mut self.entries, *at, entry);
            }
            _ => return Err(ChangeError::Unfit),
        }
        Ok(())
    }

    fn apply_to_fact(&mut self, change: &Change) -> Changed {
        match change {
            Change::AddFact {
                id,
                entry,
                fact,
                language,
                text,
                at,
            } => {
                let fact = Fact {
                    id: id.clone(),
                    kind: fitting(fact)?,
                    words: Words::one(*language, written(text)?),
                    starred: false,
                    state: State::Confirmed,
                    origin: Origin::Typed,
                };
                insert(self.facts_of(entry.as_deref())?, *at, fact);
            }
            Change::WriteWords { id, language, text } => {
                self.write(id, *language, &short(text)?)?
            }
            Change::FactKind { id, fact } => self.fact_mut(id)?.kind = fitting(fact)?,
            Change::Star { id, starred } => self.fact_mut(id)?.starred = *starred,
            Change::MoveFact { id, entry, at } => {
                let (facts, from) = self.home_of(id)?;
                let fact = facts.remove(from);
                insert(self.facts_of(entry.as_deref())?, *at, fact);
            }
            _ => return Err(ChangeError::Unfit),
        }
        Ok(())
    }

    /// Writes a wording. What the person wrote is true, so a draft is a draft no more. An empty text says nothing.
    fn write(&mut self, id: &str, language: Language, text: &str) -> Changed {
        let introduction = self.introductions.iter_mut().find(|found| found.id == id);
        let (words, state) = if let Some(introduction) = introduction {
            (&mut introduction.words, &mut introduction.state)
        } else {
            let fact = self.fact_mut(id)?;
            (&mut fact.words, &mut fact.state)
        };
        words.set(language, text);
        if !text.is_empty() {
            *state = State::Confirmed;
        }
        if words.is_empty() {
            self.remove(id)?;
        }
        Ok(())
    }

    fn confirm(&mut self, id: &str) -> Changed {
        if let Some(introduction) = self.introductions.iter_mut().find(|found| found.id == id) {
            introduction.state = State::Confirmed;
        } else if let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id) {
            entry.state = State::Confirmed;
            for fact in &mut entry.facts {
                fact.state = State::Confirmed;
            }
        } else {
            self.fact_mut(id)?.state = State::Confirmed;
        }
        Ok(())
    }

    /// The person read both texts, so what they say is true when it is one fact. An entry is only as sure as the surest
    /// of the two, because its other facts are still to read.
    fn join(&mut self, id: &str, other: &str) -> Changed {
        if let Ok(from) = position(&self.introductions, other, |found| &found.id) {
            let at = position(&self.introductions, id, |found| &found.id)?;
            let words = joined(
                &self.introductions[at].words,
                &self.introductions[from].words,
            )?;
            let direction = self.introductions[from].direction.clone();
            let kept = &mut self.introductions[at];
            kept.words = words;
            kept.state = State::Confirmed;
            fill(&mut kept.direction, direction);
            self.introductions.remove(from);
        } else if let Ok(from) = position(&self.entries, other, |entry| &entry.id) {
            let at = position(&self.entries, id, |entry| &entry.id)?;
            if id == other || self.entries[at].kind != self.entries[from].kind {
                return Err(ChangeError::Unfit);
            }
            let role = joined(&self.entries[at].role, &self.entries[from].role)?;
            let gone = self.entries[from].clone();
            let kept = &mut self.entries[at];
            kept.role = role;
            fill(&mut kept.organization, gone.organization);
            fill(&mut kept.place, gone.place);
            kept.start = kept.start.or(gone.start);
            if kept.end == End::Unknown {
                kept.end = gone.end;
            }
            if gone.state == State::Confirmed {
                kept.state = State::Confirmed;
            }
            kept.facts.extend(gone.facts);
            self.entries.remove(from);
        } else {
            let (facts, at) = self.home_of(id)?;
            let from = position(facts, other, |fact| &fact.id)?;
            let words = joined(&facts[at].words, &facts[from].words)?;
            let kind = same_kind(&facts[at].kind, &facts[from].kind)?;
            let starred = facts[at].starred || facts[from].starred;
            let kept = &mut facts[at];
            kept.words = words;
            kept.kind = kind;
            kept.starred = starred;
            kept.state = State::Confirmed;
            facts.remove(from);
        }
        Ok(())
    }

    /// Removes a fact, an introduction, or an entry with its facts.
    fn remove(&mut self, id: &str) -> Changed {
        if let Ok(at) = position(&self.introductions, id, |found| &found.id) {
            self.introductions.remove(at);
        } else if let Ok(at) = position(&self.entries, id, |entry| &entry.id) {
            self.entries.remove(at);
        } else {
            let (facts, at) = self.home_of(id)?;
            facts.remove(at);
        }
        Ok(())
    }
}

/// The texts of two things together. A language in both would lose one of its texts.
fn joined(words: &Words, other: &Words) -> Result<Words, ChangeError> {
    let mut joined = words.clone();
    for (language, text) in other.iter() {
        if words.get(language).is_some() {
            return Err(ChangeError::Unfit);
        }
        joined.set(language, text);
    }
    Ok(joined)
}

/// The kind of two facts that say the same. The first one wins, and the second one completes it.
fn same_kind(kind: &FactKind, other: &FactKind) -> Result<FactKind, ChangeError> {
    match (kind, other) {
        (FactKind::Statement, FactKind::Statement)
        | (FactKind::Skill, FactKind::Skill)
        | (FactKind::License, FactKind::License) => Ok(kind.clone()),
        (
            FactKind::Certificate { organization, date },
            FactKind::Certificate {
                organization: other,
                date: other_date,
            },
        ) => {
            let mut organization = organization.clone();
            fill(&mut organization, other.clone());
            Ok(FactKind::Certificate {
                organization,
                date: date.or(*other_date),
            })
        }
        // A person speaks each language once, so two of them are never the same by a choice.
        _ => Err(ChangeError::Unfit),
    }
}

/// Writes a text where there is none.
fn fill(text: &mut String, other: String) {
    if text.is_empty() {
        *text = other;
    }
}

/// Takes an open matter out of a review.
fn take(review: &mut Review, matter: &str) -> Result<OpenMatter, ChangeError> {
    let at = position(&review.open, matter, |open| &open.id)?;
    Ok(review.open.remove(at))
}

fn position<T>(things: &[T], id: &str, name: impl Fn(&T) -> &Id) -> Result<usize, ChangeError> {
    things
        .iter()
        .position(|thing| name(thing) == id)
        .ok_or_else(|| ChangeError::Unknown(id.to_owned()))
}

fn find<'a, T>(
    things: &'a mut [T],
    id: &str,
    name: impl Fn(&T) -> &Id,
) -> Result<&'a mut T, ChangeError> {
    let at = position(things, id, name)?;
    Ok(&mut things[at])
}

/// Inserts a thing. A position after the end is the end.
fn insert<T>(things: &mut Vec<T>, at: usize, thing: T) {
    things.insert(at.min(things.len()), thing);
}

/// A text within the limit, without space around it.
pub(crate) fn short(text: &str) -> Result<String, ChangeError> {
    let text = text.trim();
    if text.chars().count() > LONGEST_TEXT {
        return Err(ChangeError::TooLong);
    }
    Ok(text.to_owned())
}

/// A kind of fact whose own texts are within the limits.
pub(crate) fn fitting(kind: &FactKind) -> Result<FactKind, ChangeError> {
    Ok(match kind {
        FactKind::Language { language, .. }
            if !matches!(language.len(), 2 | 3)
                || !language.bytes().all(|byte| byte.is_ascii_lowercase()) =>
        {
            return Err(ChangeError::Unfit);
        }
        FactKind::Certificate { organization, date } => FactKind::Certificate {
            organization: short(organization)?,
            date: *date,
        },
        other => other.clone(),
    })
}

/// A text within the limit that says something.
fn written(text: &str) -> Result<String, ChangeError> {
    let text = short(text)?;
    if text.is_empty() {
        return Err(ChangeError::Empty);
    }
    Ok(text)
}
