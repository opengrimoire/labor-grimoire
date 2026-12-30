//! The CV of a job as the interface shows it: its pages, why each line is there, and what stayed out.

use std::collections::BTreeSet;

use lg_core::design::Design;
use lg_core::language::Language;
use lg_core::profile::{Confirmed, Entry, Id};
use lg_document::image::{Image, draw};
use lg_document::model::{Block, Document};
use lg_document::page::missing_signs;
use lg_document::{DocumentError, MissingSign};
use lg_jobs::plan::Length;
use lg_match::cover::Coverage;
use lg_match::select::Reason;
use serde::Serialize;

use crate::cv::{Cv, spawn};
use crate::{App, AppError};

/// What a line of a CV can come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ThingKind {
    /// An introduction.
    Introduction,
    /// A job, a study or similar, with its name and dates.
    Entry,
    /// A fact.
    Fact,
}

/// Something confirmed in the profile, in the language of the CV when it has that text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Thing {
    /// Its name.
    pub id: Id,
    /// What it is.
    pub kind: ThingKind,
    /// Its text. An entry has its role and its organization.
    pub text: String,
    /// The job or study that a fact belongs to.
    pub entry: Option<Id>,
}

/// Something that the CV has.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CvLine {
    /// What it comes from.
    #[serde(flatten)]
    pub thing: Thing,
    /// Why it is here, the strongest reason first.
    pub reasons: Vec<Reason>,
}

/// Something that the CV does not have.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Other {
    /// What it is.
    #[serde(flatten)]
    pub thing: Thing,
    /// The person left it out. Otherwise there was no space for it.
    pub is_left_out: bool,
}

/// The CV of a job. Everything confirmed is in `lines` or in `others`, and never in both.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CvView {
    /// The name of this content. A file that was made from the same one has it too.
    pub revision: String,
    /// The pages as images, with the place of each line.
    pub pages: Vec<Image>,
    /// What the CV has, in the order of reading.
    pub lines: Vec<CvLine>,
    /// What it does not have, in the order of the profile.
    pub others: Vec<Other>,
    /// The lines that can change their order between them, in the order of now.
    pub groups: Vec<Vec<Id>>,
    /// What answers each requirement that counts. A line answers it when it is in one of its two lists.
    pub coverage: Vec<Coverage>,
    /// Signs that the PDF cannot show.
    pub missing_signs: Vec<MissingSign>,
    /// It needs more pages than the person allows.
    pub is_longer: bool,
    /// The language of the CV.
    pub language: Language,
    /// The person chose the language. Otherwise it is the one of the posting.
    pub is_language_chosen: bool,
    /// How long it may be.
    pub length: Length,
    /// Its design.
    pub design: Design,
}

fn name_of(entry: &Entry, language: Language) -> String {
    let role = entry.role.best(language).map_or("", |(_, role)| role);
    [role, entry.organization.as_str()]
        .into_iter()
        .filter(|name| !name.trim().is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Everything confirmed, in the order of the profile.
fn things(profile: &Confirmed, language: Language) -> Vec<Thing> {
    let text = |words: &lg_core::language::Words| {
        words
            .best(language)
            .map_or_else(String::new, |(_, text)| text.to_owned())
    };
    let introductions = profile.introductions.iter().map(|one| Thing {
        id: one.id.clone(),
        kind: ThingKind::Introduction,
        text: text(&one.words),
        entry: None,
    });
    let entries = profile.entries.iter().map(|entry| Thing {
        id: entry.id.clone(),
        kind: ThingKind::Entry,
        text: name_of(entry, language),
        entry: None,
    });
    let facts = profile.all_facts().map(|(entry, fact)| Thing {
        id: fact.id.clone(),
        kind: ThingKind::Fact,
        text: text(&fact.words),
        entry: entry.map(|entry| entry.id.clone()),
    });
    introductions
        .chain(entries)
        .chain(facts)
        .filter(|thing| !thing.text.trim().is_empty())
        .collect()
}

fn groups(document: &Document) -> Vec<Vec<Id>> {
    document
        .sections
        .iter()
        .flat_map(|section| &section.blocks)
        .filter_map(|block| match block {
            Block::Paragraph(_) => None,
            Block::Entry(entry) => Some(&entry.points),
            Block::Run { lines, .. } | Block::List { lines } => Some(lines),
        })
        .map(|lines| lines.iter().map(|line| line.source.clone()).collect())
        .filter(|group: &Vec<Id>| group.len() > 1)
        .collect()
}

fn view(profile: &Confirmed, cv: Cv) -> Result<CvView, DocumentError> {
    let mut known = things(profile, cv.document.language);
    let mut order: Vec<Id> = Vec::new();
    let mut seen = BTreeSet::new();
    cv.document.each_text(|source, _| {
        if let Some(source) = source
            && seen.insert(source.clone())
        {
            order.push(source.clone());
        }
    });
    let lines = order
        .iter()
        .filter_map(|id| {
            let thing = known.remove(known.iter().position(|thing| thing.id == *id)?);
            let choice = cv.choices.iter().find(|choice| choice.id == *id)?;
            Some(CvLine {
                thing,
                reasons: choice.reasons.clone(),
            })
        })
        .collect();
    Ok(CvView {
        revision: cv.document.revision()?,
        pages: draw(&cv.document)?,
        lines,
        others: known
            .into_iter()
            .map(|thing| Other {
                is_left_out: cv.plan.leave_out.contains(&thing.id),
                thing,
            })
            .collect(),
        groups: groups(&cv.document),
        coverage: cv.coverage,
        missing_signs: missing_signs(&cv.document),
        is_longer: cv.is_longer,
        language: cv.document.language,
        is_language_chosen: cv.plan.language.is_some(),
        length: cv.plan.length,
        design: cv.document.design,
    })
}

impl App {
    /// The CV for a job, for the screen.
    ///
    /// # Errors
    ///
    /// Fails if the job does not exist or its page cannot be laid out.
    pub async fn cv_view(&self, id: &str) -> Result<CvView, AppError> {
        let make = self.cv_maker(id).await?;
        spawn(move || view(&make.confirmed(), make.cv()?)).await
    }
}

#[cfg(test)]
mod tests {
    use lg_core::change::ChangeError;
    use lg_core::dossier::Dossier;
    use lg_core::profile::FactKind;
    use lg_jobs::job::JobChange;
    use lg_jobs::plan::Decision;
    use lg_match::cover::Answer;

    use super::*;
    use crate::{FileKind, NewAnswer};

    const POSTING: &str = "Encargada de restaurante\n\nRequisitos:\n- Experiencia en control de inventarios\n\
        - Manejo de punto de venta\n- Capacitar personal nuevo\n- Certificado en soldadura\n- Inglés intermedio";

    async fn app() -> (App, Id) {
        let profile =
            serde_json::from_str(include_str!("../../../fixtures/people/alicia-mendoza.json"))
                .expect("an invented person");
        let dossier = Dossier {
            profile,
            ..Dossier::default()
        };
        let app = App::sample(&dossier, None).await.expect("an app");
        let id = app.add_job(POSTING).await.expect("a job").view.row.id;
        (app, id)
    }

    /// The requirement with these words.
    async fn asked(app: &App, job: &str, words: &str) -> Id {
        let view = app.job(job).await.expect("the job");
        let mut requirements = view.requirements.into_iter();
        let asked = requirements.find(|asked| asked.text.contains(words));
        asked.expect("a requirement").id
    }

    fn of<'a>(view: &'a CvView, requirement: &Id) -> &'a Coverage {
        let mut all = view.coverage.iter();
        all.find(|coverage| coverage.requirement == *requirement)
            .expect("an answer")
    }

    #[tokio::test]
    async fn a_requirement_and_its_lines_point_to_each_other() {
        let (app, job) = app().await;
        let view = app.cv_view(&job).await.expect("a CV");
        let mut links = 0;
        for coverage in &view.coverage {
            for line in &view.lines {
                let says = line.reasons.iter().any(|reason| {
                    matches!(reason, Reason::Answers { requirement } if *requirement == coverage.requirement)
                });
                let mut answers = coverage.facts.iter().chain(&coverage.close);
                assert_eq!(
                    says,
                    answers.any(|id| *id == line.thing.id),
                    "{}",
                    line.thing.text
                );
                links += usize::from(says);
            }
        }
        assert!(links > 3, "only {links} links");
    }

    #[tokio::test]
    async fn everything_confirmed_is_in_the_cv_or_beside_it() {
        let (app, job) = app().await;
        let view = app.cv_view(&job).await.expect("a CV");
        let profile = app.profile().await.dossier.profile.confirmed();
        let lines = view.lines.iter().map(|line| &line.thing.id);
        let all: Vec<&Id> = lines
            .chain(view.others.iter().map(|other| &other.thing.id))
            .collect();
        let once: BTreeSet<&Id> = all.iter().copied().collect();
        assert_eq!(
            (all.len(), once.len()),
            (things(&profile, Language::Es).len(), all.len())
        );
        // Each line has a place on a page.
        let places: BTreeSet<&Id> = view
            .pages
            .iter()
            .flat_map(|page| &page.places)
            .map(|place| &place.source)
            .collect();
        for line in &view.lines {
            assert!(places.contains(&line.thing.id), "{}", line.thing.text);
        }
    }

    #[tokio::test]
    async fn a_correction_adds_to_what_the_app_proposes() {
        let (app, job) = app().await;
        let view = app.cv_view(&job).await.expect("a CV");
        let mut coverage = view.coverage.iter();
        let shown = coverage.find(|one| one.answer == Answer::Shown);
        let requirement = shown.expect("an answer").requirement.clone();
        let facts = |view: &CvView| -> BTreeSet<Id> {
            of(view, &requirement).facts.iter().cloned().collect()
        };
        let proposed = facts(&view);
        assert!(!proposed.is_empty());
        let mut known = view.lines.iter().map(|line| &line.thing);
        let other = known
            .find(|thing| thing.kind != ThingKind::Introduction && !proposed.contains(&thing.id))
            .expect("another line")
            .id
            .clone();
        let add = JobChange::AddAnswer {
            id: requirement.clone(),
            answer: other.clone(),
        };
        app.change_job(&job, &[add], None).await.expect("a change");
        let mut all = proposed.clone();
        all.insert(other.clone());
        assert_eq!(facts(&app.cv_view(&job).await.expect("a CV")), all);

        let first = proposed.first().expect("a proposal").clone();
        let drop = JobChange::DropAnswer {
            id: requirement.clone(),
            answer: first.clone(),
        };
        app.change_job(&job, &[drop], None).await.expect("a change");
        all.remove(&first);
        assert_eq!(facts(&app.cv_view(&job).await.expect("a CV")), all);
    }

    #[tokio::test]
    async fn a_file_names_the_cv_that_it_was_made_from() {
        let (app, job) = app().await;
        let view = app.cv_view(&job).await.expect("a CV");
        for kind in FileKind::ALL {
            let file = app.cv_file(&job, kind).await.expect("a file");
            assert_eq!(file.revision, view.revision);
        }
        let shown = view
            .lines
            .iter()
            .find(|line| line.thing.kind != ThingKind::Entry);
        let gone = JobChange::Decide {
            id: shown.expect("a line").thing.id.clone(),
            decision: Decision::LeaveOut,
        };
        app.change_job(&job, &[gone], None).await.expect("a change");
        let next = app.cv_view(&job).await.expect("a CV");
        assert_ne!(next.revision, view.revision);
        app.undo().await.expect("an undo");
        let before = app.cv_view(&job).await.expect("a CV");
        assert_eq!(before.revision, view.revision);
    }

    #[tokio::test]
    async fn a_new_fact_answers_its_requirement_at_once() {
        let (app, job) = app().await;
        let requirement = asked(&app, &job, "soldadura").await;
        let before = app.cv_view(&job).await.expect("a CV");
        assert_eq!(of(&before, &requirement).answer, Answer::Unclear);
        let new = |text: &str| NewAnswer {
            requirement: requirement.clone(),
            id: "n1".to_owned(),
            entry: None,
            fact: FactKind::Skill,
            language: Language::Es,
            text: text.to_owned(),
        };
        let refused = app.answer(&job, new(" ")).await.expect_err("no text");
        assert!(matches!(refused, AppError::Change(ChangeError::Empty)));
        assert_eq!(app.cv_view(&job).await.expect("a CV"), before);

        // The words have nothing in common with the requirement.
        let moved = app
            .answer(&job, new("Unión de metales"))
            .await
            .expect("a fact");
        assert_eq!(moved.job.as_ref(), Some(&job));
        let after = app.cv_view(&job).await.expect("a CV");
        let coverage = of(&after, &requirement);
        assert_eq!(
            (coverage.answer, &coverage.facts),
            (Answer::Shown, &vec!["n1".to_owned()])
        );
        assert!(after.lines.iter().any(|line| line.thing.id == "n1"));

        // One step takes back both the fact and the answer, and another one brings them again.
        app.undo().await.expect("an undo");
        assert_eq!(app.cv_view(&job).await.expect("a CV"), before);
        app.redo().await.expect("a redo");
        assert_eq!(app.cv_view(&job).await.expect("a CV"), after);
    }

    #[tokio::test]
    async fn the_person_corrects_what_answers_a_requirement() {
        let (app, job) = app().await;
        let requirement = asked(&app, &job, "inventarios").await;
        let say = |answers: Option<BTreeSet<Id>>| JobChange::Answer {
            id: requirement.clone(),
            answers,
        };
        let nothing = say(Some(BTreeSet::new()));
        app.change_job(&job, &[nothing], None)
            .await
            .expect("a change");
        let view = app.cv_view(&job).await.expect("a CV");
        assert_eq!(of(&view, &requirement).answer, Answer::Missing);
        assert!(!view.lines.iter().any(|line| {
            line.reasons.contains(&Reason::Answers {
                requirement: requirement.clone(),
            })
        }));
    }
}
