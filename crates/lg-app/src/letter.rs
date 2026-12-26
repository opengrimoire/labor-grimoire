//! The letter of an application. Nobody has to write one, so a letter that nobody began is only a proposal and stops
//! nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use lg_core::change::{ChangeError, LONGEST_TEXT};
use lg_core::language::{Language, Words};
use lg_core::letter::{Letter, LetterChange, Paragraph, Part, Place};
use lg_core::profile::Id;
use lg_core::text::regular;
use lg_document::letter::{can_show, compose, usual};
use lg_document::model::Document;
use lg_forms::answer::AnswerError;
use lg_forms::form::Source;
use lg_forms::plan::Field;
use lg_match::letter::{closest, is_for_letter, propose};
use lg_store::{SavedJob, Write};
use serde::Serialize;

use crate::answers::{Answering, Application};
use crate::cv::spawn;
use crate::session::{JobStep, Session};
use crate::{App, AppError, CvFile, FileKind, JobRow, Steps, new_id};

/// The most facts of a letter. It is short, and the CV has the other ones.
const MOST_FACTS: usize = 6;

/// Where the words of a part come from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum PartFrom {
    /// The app, for every letter.
    Usual,
    /// The person, for this letter.
    Here,
    /// A paragraph that the person keeps.
    Kept {
        /// Its name.
        id: Id,
    },
    /// Nobody. Only the person can write it.
    Nobody,
}

/// Why a letter cannot go out with some words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Trouble {
    /// They are in another language than the letter.
    Language,
    /// The letters of the page do not have one of their signs.
    Signs,
}

/// One part of a letter.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PartView {
    /// Where it is.
    pub place: Place,
    /// Its words, or nothing.
    pub text: String,
    /// The language of the words.
    pub language: Language,
    /// Where they come from.
    pub from: PartFrom,
    /// What is wrong with them.
    pub trouble: Option<Trouble>,
}

/// A fact that a letter has, or can have.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LetterFact {
    /// Its name.
    pub id: Id,
    /// Its words.
    pub text: String,
    /// The language of the words.
    pub language: Language,
    /// What is wrong with them.
    pub trouble: Option<Trouble>,
}

/// A paragraph that the person can take.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LetterOffer {
    /// Its name.
    pub id: Id,
    /// Where it goes.
    pub place: Place,
    /// Its words.
    pub text: String,
}

/// What the form of an application says about a letter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FormAsks {
    /// Nobody read the form yet.
    Unknown,
    /// It has no place for one.
    No,
    /// It has a place for one, and goes out without it too.
    Optional,
    /// It does not go out without one.
    Required,
}

/// A letter that can go out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ReadyLetter {
    /// The document, as [`Document::revision`] names it. A saved file has the same one, unless the letter changed.
    pub revision: String,
    /// The whole text without the name and the contact details above it.
    pub text: String,
}

/// A letter as the interface shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LetterView {
    /// The job.
    pub row: JobRow,
    /// The language of the letter.
    pub language: Language,
    /// The parts in their order. The line above the facts is there only with facts.
    pub parts: Vec<PartView>,
    /// The facts in their order.
    pub facts: Vec<LetterFact>,
    /// The paragraphs that the person keeps and that are not in the letter. The newest one is first.
    pub paragraphs: Vec<LetterOffer>,
    /// The other facts that the letter can have, those that are closest to the job first. There are none when it is full.
    pub more_facts: Vec<LetterFact>,
    /// How many words it has.
    pub words: usize,
    /// The letter that can go out, when nothing is missing or wrong.
    pub ready: Option<ReadyLetter>,
    /// The person began it. Otherwise it is a proposal.
    pub is_begun: bool,
    /// What the form says about a letter.
    pub form: FormAsks,
    /// The steps that are possible.
    #[serde(flatten)]
    pub steps: Steps,
}

/// How far the letter of an application is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Progress {
    /// Nobody began one.
    Absent,
    /// Something is missing or wrong.
    Unfinished,
    /// It can go out.
    Ready(Document),
}

impl Progress {
    /// The text for a form.
    pub(crate) fn text(&self) -> Option<String> {
        match self {
            Self::Ready(document) => Some(document.body_text()),
            Self::Absent | Self::Unfinished => None,
        }
    }
}

/// A letter with the words that it has now.
struct Resolved {
    language: Language,
    parts: Vec<PartView>,
    facts: Vec<LetterFact>,
}

fn trouble(text: &str, language: Language, wanted: Language) -> Option<Trouble> {
    if text.is_empty() {
        None
    } else if language != wanted {
        Some(Trouble::Language)
    } else {
        (!can_show(text)).then_some(Trouble::Signs)
    }
}

/// The words of a person within the limit, in the form in which they are saved.
pub(crate) fn written(text: &str) -> Result<String, ChangeError> {
    let text = regular(text).trim().to_owned();
    if text.chars().count() > LONGEST_TEXT {
        return Err(ChangeError::TooLong);
    }
    Ok(text)
}

impl Resolved {
    fn document(&self, answering: &Answering) -> Document {
        let parts: BTreeMap<Place, String> = self
            .parts
            .iter()
            .map(|part| (part.place, part.text.clone()))
            .collect();
        let facts: Vec<Id> = self.facts.iter().map(|fact| fact.id.clone()).collect();
        compose(&answering.profile, &parts, &facts, self.language)
    }

    fn is_complete(&self) -> bool {
        let has_reason = |part: &PartView| part.place == Place::Why && !part.text.is_empty();
        self.parts.iter().any(has_reason)
            && self.parts.iter().all(|part| part.trouble.is_none())
            && self.facts.iter().all(|fact| fact.trouble.is_none())
    }
}

impl Answering {
    fn resolve(&self, application: &Application<'_>, letter: &Letter) -> Resolved {
        let language = application.language();
        let facts: Vec<LetterFact> = letter
            .facts
            .iter()
            .flatten()
            .filter_map(|id| self.fact(id, language))
            .collect();
        let parts = Place::ALL
            .into_iter()
            .filter(|place| *place != Place::Lead || !facts.is_empty())
            .map(|place| self.part(application, letter, place))
            .collect();
        Resolved {
            language,
            parts,
            facts,
        }
    }

    /// A fact that is not in the profile any more is not in the letter either.
    fn fact(&self, id: &Id, wanted: Language) -> Option<LetterFact> {
        let (language, text) = self.profile.fact(id)?.words.best(wanted)?;
        Some(LetterFact {
            id: id.clone(),
            text: text.to_owned(),
            language,
            trouble: trouble(text, language, wanted),
        })
    }

    fn part(&self, application: &Application<'_>, letter: &Letter, place: Place) -> PartView {
        let wanted = application.language();
        let about = application.about;
        let (language, text, from) = match letter.parts.get(&place) {
            Some(Part::Here { text, language }) => (*language, text.clone(), PartFrom::Here),
            Some(Part::Kept { id }) => {
                let kept = self.library.paragraph(id);
                match kept.and_then(|kept| kept.words.best(wanted)) {
                    Some((language, text)) => {
                        (language, text.to_owned(), PartFrom::Kept { id: id.clone() })
                    }
                    // The person forgot the paragraph. Another one never takes its place.
                    None => (wanted, String::new(), PartFrom::Nobody),
                }
            }
            None => match usual(place, &about.title, &about.company, wanted) {
                Some(text) => (wanted, text, PartFrom::Usual),
                None => (wanted, String::new(), PartFrom::Nobody),
            },
        };
        PartView {
            place,
            trouble: trouble(&text, language, wanted),
            text,
            language,
            from,
        }
    }

    /// The letter that the app proposes now.
    fn proposal(&self, application: &Application<'_>) -> Letter {
        let proposal = propose(
            &self.profile,
            application.posting,
            application.requirements,
            &self.library.paragraphs,
            application.language(),
        );
        Letter {
            parts: proposal
                .paragraphs
                .into_iter()
                .map(|(place, id)| (place, Part::Kept { id }))
                .collect(),
            facts: Some(proposal.facts),
        }
    }

    fn asks_for_letter(&self, application: &Application<'_>) -> FormAsks {
        let fields = self.fields(application);
        if fields.iter().any(Field::requires_letter) {
            FormAsks::Required
        } else if fields.iter().any(Field::takes_letter) {
            FormAsks::Optional
        } else if application.form.source == Source::Usual {
            FormAsks::Unknown
        } else {
            FormAsks::No
        }
    }

    /// How far the letter is. A list asks it for each application, so it never looks for a proposal.
    pub(crate) fn letter(&self, application: &Application<'_>) -> Progress {
        if !application.letter.is_begun() {
            return Progress::Absent;
        }
        let resolved = self.resolve(application, application.letter);
        if resolved.is_complete() {
            Progress::Ready(resolved.document(self))
        } else {
            Progress::Unfinished
        }
    }

    /// Changes a letter. The first change keeps the proposal as it is on the screen. A letter that is the proposal again
    /// has nothing of the person, so it is not begun.
    fn write_letter(
        &mut self,
        saved: &mut SavedJob,
        change: LetterChange,
        new: Id,
    ) -> Result<(), AppError> {
        let application = Application::from(&*saved);
        let language = application.language();
        let proposal = self.proposal(&application);
        let mut letter = if saved.letter.is_begun() {
            saved.letter.clone()
        } else {
            proposal.clone()
        };
        let facts = letter.facts.get_or_insert_default();
        match change {
            LetterChange::Write { place, text } => {
                let text = written(&text)?;
                let now = self.part(&application, &letter, place);
                let about = application.about;
                let usual = usual(place, &about.title, &about.company, language);
                if usual.as_deref() == Some(&text) || (text.is_empty() && usual.is_none()) {
                    letter.parts.remove(&place);
                } else if text != now.text || language != now.language {
                    letter.parts.insert(place, Part::Here { text, language });
                }
            }
            LetterChange::Reset { place } => {
                letter.parts.remove(&place);
            }
            LetterChange::Take { id } => {
                let kept = self.library.paragraph(&id);
                let kept = kept.ok_or_else(|| ChangeError::Unknown(id.clone()))?;
                letter.parts.insert(kept.place, Part::Kept { id });
            }
            LetterChange::Keep { place } => {
                let Some(Part::Here { text, language }) = letter.parts.get(&place) else {
                    return Err(ChangeError::Unfit.into());
                };
                let id = Arc::make_mut(&mut self.library).keep_paragraph(Paragraph {
                    id: new,
                    place,
                    words: Words::one(*language, text),
                    on: self.today,
                })?;
                letter.parts.insert(place, Part::Kept { id });
            }
            LetterChange::AddFact { id } => {
                let fact = self.profile.fact(&id);
                let fact = fact.ok_or_else(|| ChangeError::Unknown(id.clone()))?;
                if !is_for_letter(fact, language) {
                    return Err(ChangeError::Unfit.into());
                }
                if !facts.contains(&id) {
                    // One that is gone from the profile takes no place.
                    facts.retain(|id| self.profile.fact(id).is_some());
                    if facts.len() >= MOST_FACTS {
                        return Err(ChangeError::TooMany.into());
                    }
                    facts.push(id);
                }
            }
            LetterChange::DropFact { id } => facts.retain(|other| *other != id),
            LetterChange::Discard => letter = proposal.clone(),
        }
        saved.letter = if letter == proposal {
            Letter::default()
        } else {
            letter
        };
        Ok(())
    }

    /// The paragraphs and the facts that are not in the letter. The facts that are closest to the job are first.
    fn letter_offers(
        &self,
        application: &Application<'_>,
        resolved: &Resolved,
    ) -> (Vec<LetterOffer>, Vec<LetterFact>) {
        let is_there = |id: &Id| {
            let from = PartFrom::Kept { id: id.clone() };
            resolved.parts.iter().any(|part| part.from == from)
        };
        let paragraphs = self
            .library
            .paragraphs
            .iter()
            .rev()
            .filter(|one| !is_there(&one.id))
            .filter_map(|one| {
                Some(LetterOffer {
                    id: one.id.clone(),
                    place: one.place,
                    text: one.words.get(resolved.language)?.to_owned(),
                })
            })
            .collect();
        if resolved.facts.len() >= MOST_FACTS {
            return (paragraphs, Vec::new());
        }
        let used: BTreeSet<&Id> = resolved.facts.iter().map(|fact| &fact.id).collect();
        let (posting, requirements) = (application.posting, application.requirements);
        let facts = closest(&self.profile, posting, requirements, resolved.language)
            .iter()
            .filter(|id| !used.contains(id))
            .filter_map(|id| self.fact(id, resolved.language))
            .collect();
        (paragraphs, facts)
    }
}

impl App {
    pub(crate) async fn letter_view(
        &self,
        session: &Session,
        saved: &SavedJob,
    ) -> Result<LetterView, AppError> {
        let answering = self.answering(session);
        let application = Application::from(saved);
        let is_begun = saved.letter.is_begun();
        let resolved = if is_begun {
            answering.resolve(&application, &saved.letter)
        } else {
            answering.resolve(&application, &answering.proposal(&application))
        };
        let design = self.settings().await?.design;
        let document = Document {
            design,
            ..resolved.document(&answering)
        };
        let text = document.body_text();
        let (paragraphs, more_facts) = answering.letter_offers(&application, &resolved);
        Ok(LetterView {
            row: self.row_of(&answering, saved),
            language: resolved.language,
            words: text.split_whitespace().count(),
            ready: if is_begun && resolved.is_complete() {
                Some(ReadyLetter {
                    revision: document.revision()?,
                    text,
                })
            } else {
                None
            },
            is_begun,
            form: answering.asks_for_letter(&application),
            parts: resolved.parts,
            facts: resolved.facts,
            paragraphs,
            more_facts,
            steps: session.steps(),
        })
    }

    /// The letter of an application, or the one that the app proposes.
    ///
    /// # Errors
    ///
    /// Fails if the job does not exist or cannot be read.
    pub async fn letter(&self, id: &str) -> Result<LetterView, AppError> {
        let session = self.session.lock().await;
        let saved = self.saved_job(id).await?;
        self.letter_view(&session, &saved).await
    }

    /// Changes the letter of an application. It is one step of undo. `writing` names the field where the person writes,
    /// as in [`App::change`].
    ///
    /// # Errors
    ///
    /// Fails if the job, the paragraph or the fact does not exist, the words are too many, the part cannot be kept or
    /// something cannot be stored. Everything is then as before.
    pub async fn change_letter(
        &self,
        id: &str,
        change: LetterChange,
        writing: Option<&str>,
    ) -> Result<LetterView, AppError> {
        let mut session = self.session.lock().await;
        let mut saved = self.saved_job(id).await?;
        self.change_letter_now(&mut session, &mut saved, change, writing)
            .await?;
        self.letter_view(&session, &saved).await
    }

    /// Changes the letter of a job that was read with this session.
    pub(crate) async fn change_letter_now(
        &self,
        session: &mut Session,
        saved: &mut SavedJob,
        change: LetterChange,
        writing: Option<&str>,
    ) -> Result<(), AppError> {
        let mut answering = self.answering(session);
        let last = saved.letter.clone();
        answering.write_letter(saved, change, new_id('p')?)?;
        let (mut writes, mut steps) = (Vec::new(), Vec::new());
        if saved.letter != last {
            writes.push(Write::Letter(&saved.id, &saved.letter));
            steps.push(JobStep::Letter(saved.id.clone(), last));
        }
        self.keep_step(session, &answering, writes, steps, writing)
            .await
    }

    /// Makes a file of the letter for a job, and reads it back.
    ///
    /// # Errors
    ///
    /// Fails if the job does not exist, its letter is not ready, or the file cannot be made or read at all.
    pub async fn letter_file(&self, id: &str, kind: FileKind) -> Result<CvFile, AppError> {
        let maker = self.cv_maker(id).await?;
        let document = maker.letter.ok_or(AnswerError::Unfit)?;
        spawn(move || CvFile::of(&document, kind)).await
    }
}

#[cfg(test)]
mod tests {
    use lg_core::dossier::{Detail, Dossier};
    use lg_core::life::Shown;
    use lg_core::profile::Profile;
    use lg_forms::kind::{Input, Question};
    use lg_jobs::job::JobChange;
    use lg_store::Copy;
    use tokio::task::JoinHandle;

    use super::*;
    use crate::{Change, FormData, Happened, LibraryChange, Reply, Target};

    const PERSON: &str = include_str!("../../../fixtures/people/mariana-lopez.json");
    const POSTING: &str = "Asesora de ventas\n\nRequisitos:\n- Atención a clientes\n- Ventas\n";
    const WHY: &str = "Compro en su tienda desde hace años.";

    async fn app() -> App {
        let dossier = Dossier {
            profile: serde_json::from_str(PERSON).expect("an invented person"),
            ..Dossier::default()
        };
        App::sample(&dossier, None).await.expect("an app")
    }

    async fn job(app: &App, posting: &str) -> Id {
        app.add_job(posting).await.expect("a job").view.row.id
    }

    fn write(place: Place, text: &str) -> LetterChange {
        LetterChange::Write {
            place,
            text: text.to_owned(),
        }
    }

    async fn change(app: &App, id: &Id, change: LetterChange) -> LetterView {
        app.change_letter(id, change, None).await.expect("a change")
    }

    /// Keeps a paragraph, and gives its name.
    async fn keep(app: &App, place: Place, language: Language, text: &str) -> Id {
        let change = LibraryChange::AddParagraph {
            place,
            language,
            text: text.to_owned(),
        };
        let library = app.change_library(change, language, None).await;
        library.expect("a paragraph").paragraphs[0].id.clone()
    }

    fn part(view: &LetterView, place: Place) -> &PartView {
        let mut parts = view.parts.iter();
        parts.find(|part| part.place == place).expect("the part")
    }

    async fn state(app: &App, id: &Id) -> Shown {
        app.job(id).await.expect("the job").row.state
    }

    fn work(app: &App) -> JoinHandle<()> {
        let app = app.clone();
        tokio::spawn(async move { app.work(|error| panic!("{error}")).await })
    }

    async fn files(app: &App, id: &Id) -> lg_store::Files {
        let saved = app.saved_job(id).await.expect("the job");
        saved.files.expect("the files")
    }

    #[tokio::test]
    async fn a_letter_that_nobody_began_follows_the_library_and_stops_nothing() {
        let app = app().await;
        let id = job(&app, POSTING).await;
        let view = app.letter(&id).await.expect("a letter");
        assert!(!view.is_begun && view.ready.is_none());
        assert!(!view.facts.is_empty());
        assert_eq!(part(&view, Place::Opening).from, PartFrom::Nobody);
        assert!(part(&view, Place::Purpose).text.contains("Asesora"));
        let opening = keep(&app, Place::Opening, Language::Es, "Vendo desde 2018.").await;
        let view = app.letter(&id).await.expect("a letter");
        assert_eq!(
            part(&view, Place::Opening).from,
            PartFrom::Kept { id: opening }
        );
        assert!(app.today().await.expect("a list").letters.is_empty());
        assert!(app.saved_job(&id).await.expect("a job").letter == Letter::default());
    }

    #[tokio::test]
    async fn the_first_words_keep_what_was_on_the_screen() {
        let app = app().await;
        let id = job(&app, POSTING).await;
        let opening = keep(&app, Place::Opening, Language::Es, "Vendo desde 2018.").await;
        let before = app.letter(&id).await.expect("a letter");
        let view = change(&app, &id, write(Place::Why, WHY)).await;
        assert!(view.is_begun);
        assert_eq!(view.facts, before.facts);
        assert!(view.ready.expect("it is ready").text.contains(WHY));

        // A closer paragraph does not go in, but a correction of the chosen one does.
        keep(
            &app,
            Place::Opening,
            Language::Es,
            "Asesora de ventas con atención a clientes.",
        )
        .await;
        let correct = |text: &str| LibraryChange::WriteParagraph {
            id: opening.clone(),
            language: Language::Es,
            text: text.to_owned(),
        };
        for text in ["Vendo desde 2017.", ""] {
            app.change_library(correct(text), Language::Es, None)
                .await
                .expect("a correction");
            let view = app.letter(&id).await.expect("a letter");
            assert_eq!(part(&view, Place::Opening).text, text);
        }
        // Without its paragraph the part is empty, and the letter is still ready.
        let view = app.letter(&id).await.expect("a letter");
        assert_eq!(part(&view, Place::Opening).from, PartFrom::Nobody);
        assert!(view.ready.is_some());
        assert_eq!(view.paragraphs.len(), 1);
    }

    #[tokio::test]
    async fn a_letter_without_words_of_the_person_is_a_proposal_again() {
        let app = app().await;
        let id = job(&app, POSTING).await;
        let first = app.letter(&id).await.expect("a letter");
        assert!(change(&app, &id, write(Place::Why, WHY)).await.is_begun);
        assert!(!change(&app, &id, write(Place::Why, " ")).await.is_begun);

        change(&app, &id, write(Place::Greeting, "")).await;
        let view = change(&app, &id, write(Place::Why, WHY)).await;
        assert_eq!(part(&view, Place::Greeting).text, "");
        assert_eq!(part(&view, Place::Greeting).from, PartFrom::Here);
        let greeting = LetterChange::Reset {
            place: Place::Greeting,
        };
        let view = change(&app, &id, greeting).await;
        assert_eq!(part(&view, Place::Greeting).from, PartFrom::Usual);
        assert!(!change(&app, &id, LetterChange::Discard).await.is_begun);
        let moved = app.undo().await.expect("an undo");
        assert_eq!(moved.applications, std::slice::from_ref(&id));
        let view = app.letter(&id).await.expect("a letter");
        assert_eq!(part(&view, Place::Why).text, WHY);
        for _ in 0..6 {
            app.undo().await.expect("an undo");
        }
        app.redo().await.expect("the job");
        assert_eq!(app.letter(&id).await.expect("a letter").parts, first.parts);
    }

    #[tokio::test]
    async fn the_person_chooses_the_facts() {
        let app = app().await;
        let id = job(&app, POSTING).await;
        let view = app.letter(&id).await.expect("a letter");
        let fact = view.facts[0].id.clone();
        let view = change(&app, &id, LetterChange::DropFact { id: fact.clone() }).await;
        assert!(view.facts.iter().all(|other| other.id != fact));
        assert!(view.more_facts.iter().any(|other| other.id == fact));
        let mut view = change(&app, &id, LetterChange::AddFact { id: fact.clone() }).await;
        assert_eq!(view.facts.last().expect("a fact").id, fact);
        while let Some(more) = view.more_facts.first() {
            view = change(
                &app,
                &id,
                LetterChange::AddFact {
                    id: more.id.clone(),
                },
            )
            .await;
        }
        assert_eq!(view.facts.len(), MOST_FACTS);
        let all = app.profile().await.dossier.profile.confirmed();
        let used: Vec<&Id> = view.facts.iter().map(|fact| &fact.id).collect();
        let other = all
            .all_facts()
            .map(|(_, fact)| fact)
            .find(|fact| is_for_letter(fact, Language::Es) && !used.contains(&&fact.id))
            .expect("another fact");
        let add = LetterChange::AddFact {
            id: other.id.clone(),
        };
        let refused = app.change_letter(&id, add, None).await;
        assert!(matches!(
            refused,
            Err(AppError::Change(ChangeError::TooMany))
        ));
        for fact in used {
            app.change_letter(&id, LetterChange::DropFact { id: fact.clone() }, None)
                .await
                .expect("a removal");
        }
        let view = app.letter(&id).await.expect("a letter");
        assert!(view.parts.iter().all(|part| part.place != Place::Lead));
    }

    #[tokio::test]
    async fn a_kept_paragraph_is_one_step_with_the_letter() {
        let app = app().await;
        let id = job(&app, POSTING).await;
        let refused = app
            .change_letter(&id, LetterChange::Keep { place: Place::Why }, None)
            .await;
        assert!(refused.is_err());
        change(&app, &id, write(Place::Closing, "Puedo empezar pronto.")).await;
        let kept = LetterChange::Keep {
            place: Place::Closing,
        };
        let view = change(&app, &id, kept).await;
        let from = &part(&view, Place::Closing).from;
        let paragraphs = app.library(Language::Es).await.paragraphs;
        assert_eq!(
            *from,
            PartFrom::Kept {
                id: paragraphs[0].id.clone()
            }
        );
        assert!(app.undo().await.expect("an undo").library);
        assert!(app.library(Language::Es).await.paragraphs.is_empty());
        let view = app.letter(&id).await.expect("a letter");
        assert_eq!(part(&view, Place::Closing).from, PartFrom::Here);
        assert_eq!(part(&view, Place::Closing).text, "Puedo empezar pronto.");
    }

    #[tokio::test]
    async fn another_language_or_a_strange_sign_stops_the_letter() {
        let app = app().await;
        let id = job(&app, POSTING).await;
        app.happen(std::slice::from_ref(&id), Happened::Prepare)
            .await
            .expect("a start");
        let work = work(&app);
        app.progress(0).await.expect("the end");
        change(&app, &id, write(Place::Why, WHY)).await;
        let language = JobChange::ChooseCvLanguage {
            language: Some(Language::En),
        };
        app.change_job(&id, &[language], None).await.expect("a job");
        let view = app.letter(&id).await.expect("a letter");
        assert!(view.ready.is_none());
        assert_eq!(part(&view, Place::Why).trouble, Some(Trouble::Language));
        assert_eq!(
            app.today().await.expect("a list").letters,
            std::slice::from_ref(&id)
        );
        assert_eq!(state(&app, &id).await, Shown::NeedsYou);
        assert!(app.letter_file(&id, FileKind::Pdf).await.is_err());

        let view = change(&app, &id, write(Place::Why, "I like your shop.")).await;
        assert!(view.ready.is_some());
        let view = change(&app, &id, write(Place::Why, "I like your shop 🛒")).await;
        assert_eq!(part(&view, Place::Why).trouble, Some(Trouble::Signs));
        assert!(app.cv_file(&id, FileKind::Pdf).await.is_ok());
        work.abort();
    }

    #[tokio::test]
    async fn a_form_that_needs_a_letter_waits_for_the_reason() {
        let app = app().await;
        let id = job(&app, POSTING).await;
        let letter = |input| Question {
            label: "Carta de presentación".to_owned(),
            input,
            ..Question::default()
        };
        let asks = async || app.letter(&id).await.expect("a letter").form;
        assert_eq!(asks().await, FormAsks::Unknown);
        for (label, asked) in [
            ("Correo electrónico", FormAsks::No),
            ("Carta de presentación (opcional)", FormAsks::Optional),
        ] {
            let question = Question {
                label: label.to_owned(),
                is_required: false,
                ..letter(Input::LongText)
            };
            let form = FormData::Page {
                questions: vec![question],
            };
            app.receive_form(&id, form).await.expect("a form");
            assert_eq!(asks().await, asked);
        }
        let form = |input| FormData::Page {
            questions: vec![letter(input)],
        };
        app.receive_form(&id, form(Input::File))
            .await
            .expect("a form");
        app.happen(std::slice::from_ref(&id), Happened::Prepare)
            .await
            .expect("a start");
        let work = work(&app);
        app.progress(0).await.expect("the end");
        assert_eq!(
            app.letter(&id).await.expect("a letter").form,
            FormAsks::Required
        );
        assert_eq!(state(&app, &id).await, Shown::NeedsYou);
        let waiting = app.today().await.expect("a list");
        assert!(waiting.questions.is_empty());
        assert_eq!(waiting.letters, std::slice::from_ref(&id));

        // The letter has one place where the person writes it.
        let key = app.sheet(&id).await.expect("a sheet").fields[0]
            .asked
            .key
            .clone();
        let reply = Reply::Write {
            value: lg_forms::answer::Value::Text {
                text: WHY.to_owned(),
            },
            here: true,
        };
        let target = Target {
            job: id.clone(),
            key,
        };
        let refused = app.reply(&[target], &reply, None).await;
        assert!(matches!(refused, Err(AppError::Answer(AnswerError::Unfit))));

        let view = change(&app, &id, write(Place::Why, WHY)).await;
        assert_eq!(state(&app, &id).await, Shown::Ready);
        app.receive_form(&id, form(Input::LongText))
            .await
            .expect("a form");
        let fields = app.sheet(&id).await.expect("a sheet").fields;
        let lg_forms::plan::State::Ready { proposal } = &fields[0].state else {
            panic!("the letter is ready");
        };
        assert_eq!(
            Some(&proposal.text),
            view.ready.as_ref().map(|letter| &letter.text)
        );
        work.abort();
    }

    #[tokio::test]
    async fn the_files_of_a_letter_are_beside_the_cv_and_in_the_copy() {
        let app = app().await;
        let ids = [job(&app, POSTING).await];
        let id = &ids[0];
        app.happen(&ids, Happened::Prepare).await.expect("a start");
        let task = work(&app);
        // The work has taken what it needs before the person writes.
        tokio::task::yield_now().await;
        let view = change(&app, id, write(Place::Why, WHY)).await;
        let text = view.ready.expect("a letter").text;
        app.progress(0).await.expect("the end");
        let first = files(&app, id).await;
        let letter = first.letter.clone().expect("the letter");
        assert_eq!(
            letter.names,
            [
                "Mariana López Carta de presentación.pdf",
                "Mariana López Carta de presentación.docx"
            ]
            .map(|name| name.replace("Mariana López", &name_of(&app)))
        );
        let pdf = app.letter_file(id, FileKind::Pdf).await.expect("a file");
        assert_eq!(letter.source, pdf.revision);
        assert!(pdf.difference.is_none() && pdf.text.contains(WHY));

        // What was sent stays as it was.
        app.happen(&ids, Happened::Send { on: None })
            .await
            .expect("it was sent");
        change(&app, id, write(Place::Why, "Vivo cerca.")).await;
        let life = app.saved_job(id).await.expect("a job").life;
        let copy = &life.sending().expect("it was sent").copy;
        let copy: Copy = app
            .store
            .copy(copy)
            .await
            .expect("a store")
            .expect("a copy");
        assert_eq!(copy.content.letter, Some(text));
        assert_eq!(copy.files.len(), 4);

        // Another letter does not make the CV old, and without a letter its files go away.
        app.happen(&ids, Happened::Back).await.expect("a mistake");
        app.happen(&ids, Happened::Prepare).await.expect("a start");
        app.progress(1).await.expect("the end");
        let second = files(&app, id).await;
        assert_eq!(second.source, first.source);
        assert_ne!(second.letter.expect("a letter").source, letter.source);
        change(&app, id, LetterChange::Discard).await;
        app.happen(&ids, Happened::Prepare).await.expect("a start");
        app.progress(2).await.expect("the end");
        task.abort();
        assert!(files(&app, id).await.letter.is_none());
        let folder = std::fs::read_dir(app.documents.of(id)).expect("the folder");
        assert_eq!(folder.count(), 2);
    }

    fn name_of(_: &App) -> String {
        let profile: Profile = serde_json::from_str(PERSON).expect("an invented person");
        profile.person.name
    }

    #[tokio::test]
    async fn a_job_that_comes_back_has_its_letter() {
        let app = app().await;
        let id = job(&app, POSTING).await;
        change(&app, &id, write(Place::Why, WHY)).await;
        app.remove_job(&id).await.expect("a removal");
        app.undo().await.expect("an undo");
        let view = app.letter(&id).await.expect("a letter");
        assert_eq!(part(&view, Place::Why).text, WHY);
    }

    #[tokio::test]
    async fn words_in_the_letter_and_in_the_form_are_different_steps() {
        let app = app().await;
        let id = job(&app, POSTING).await;
        for text in ["V", "Vi", "Vivo cerca."] {
            app.change_letter(&id, write(Place::Why, text), Some("why"))
                .await
                .expect("a change");
        }
        app.undo().await.expect("an undo");
        assert!(!app.letter(&id).await.expect("a letter").is_begun);
        let long = "a".repeat(LONGEST_TEXT + 1);
        let refused = app.change_letter(&id, write(Place::Why, &long), None).await;
        assert!(matches!(
            refused,
            Err(AppError::Change(ChangeError::TooLong))
        ));
        let name = Change::WriteDetail {
            detail: Detail::Name,
            text: "Mariana Soto".to_owned(),
        };
        app.change(&[name], None).await.expect("a name");
        let view = change(&app, &id, write(Place::Why, WHY)).await;
        assert!(view.ready.expect("a letter").text.ends_with("Mariana Soto"));
    }
}
