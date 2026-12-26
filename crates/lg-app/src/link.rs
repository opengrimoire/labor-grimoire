//! The job of a link that the person pastes. The site is asked once, and only because the person gave the link.

use std::fmt;
use std::sync::Arc;

use lg_core::profile::Id;
use lg_host::FoundJob;
use lg_jobs::address::address;
use lg_jobs::job::{Field as AboutField, JobChange};
use lg_sources::net::{Address, NoSites, Refusal, Sites};
use lg_sources::systems::{himalayas, link};
use lg_sources::{LinkError, read_link};
use serde::Serialize;
use thiserror::Error;

use crate::job::AddedJob;
use crate::same_job::is_same_job;
use crate::{App, AppError};

/// The open web, as the app may ask it.
#[derive(Clone)]
pub(crate) struct Web(pub(crate) Arc<dyn Sites>);

impl Web {
    /// No web at all.
    pub(crate) fn none() -> Self {
        Self(Arc::new(NoSites))
    }
}

impl fmt::Debug for Web {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Web")
    }
}

/// What a link leads to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LinkedJob {
    /// A job that is saved and not closed. No site was asked.
    Known {
        /// Name of the job.
        id: Id,
    },
    /// The job of the page. Nothing is saved yet.
    Found {
        /// What the page says.
        job: FoundJob,
    },
}

/// Why a link gives no job. Pasting the text of the job works in every case.
#[derive(Clone, Debug, PartialEq, Eq, Error, Serialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum LinkProblem {
    /// It is not an address of a public page.
    #[error("it is not an address of a public page")]
    Address,
    /// The site forbids programs, so it was not asked.
    #[error("{site} forbids programs")]
    Forbidden {
        /// Name of the site.
        site: String,
    },
    /// There is no open job there.
    #[error("there is no open job there")]
    Gone,
    /// The app cannot read a job in the page.
    #[error("the page has no job that the app can read")]
    Unreadable,
    /// The site has too much work now.
    #[error("the site has too much work now")]
    Busy,
    /// No answer came.
    #[error("the site does not answer")]
    Unreachable,
}

impl From<Refusal> for LinkProblem {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::BadAddress | Refusal::NotPublic => Self::Address,
            Refusal::Closed { site } => Self::Forbidden { site: site.into() },
            Refusal::NotFound => Self::Gone,
            Refusal::Refused | Refusal::NeedsKey | Refusal::TooLarge | Refusal::WrongType => {
                Self::Unreadable
            }
            Refusal::Busy { .. } => Self::Busy,
            Refusal::TooSlow | Refusal::Unreachable => Self::Unreachable,
        }
    }
}

impl From<LinkError> for LinkProblem {
    fn from(error: LinkError) -> Self {
        match error {
            LinkError::Site(refusal) => refusal.into(),
            LinkError::Closed => Self::Gone,
            LinkError::NoJob => Self::Unreadable,
        }
    }
}

impl App {
    /// Asks the sites of the web in this way. Without it, the app asks nothing.
    #[must_use]
    pub fn asking(self, sites: Arc<dyn Sites>) -> Self {
        Self {
            web: Web(sites),
            ..self
        }
    }

    /// Reads the job of a link. It saves nothing, so the person can go on with other things until the site answers.
    ///
    /// # Errors
    ///
    /// Fails if the link gives no job, or if the saved jobs cannot be read.
    pub async fn read_link(&self, text: &str) -> Result<LinkedJob, AppError> {
        let written = address(text).ok_or(LinkProblem::Address)?;
        let asked = Address::read(&written).map_err(LinkProblem::from)?;
        // Only the address of a known system names one job for sure. Any other page can show another one now.
        if link(&asked).is_some_and(|link| link.job.is_some())
            || himalayas::job_of(&asked).is_some()
        {
            let known = self.store.jobs().await?.into_iter().find(|one| {
                one.life.closed.is_none() && is_same_job(&one.about.address, asked.as_str())
            });
            if let Some(known) = known {
                return Ok(LinkedJob::Known { id: known.id });
            }
        }
        let linked = read_link(&*self.web.0, &asked)
            .await
            .map_err(LinkProblem::from)?;
        let posting = linked.posting;
        Ok(LinkedJob::Found {
            job: FoundJob {
                address: linked.address.as_str().to_owned(),
                text: posting.text,
                title: posting.title,
                company: posting.company,
                place: posting.place,
                salary: posting.salary,
                contract: posting.contract,
                posted: posting
                    .posted
                    .map(|day| day.to_string())
                    .unwrap_or_default(),
            },
        })
    }

    /// Saves the job of a page. The page often says the title and the company better than its text. A job that is there
    /// already stays as it is. It is one step of undo.
    ///
    /// # Errors
    ///
    /// Fails if the text cannot be a posting or the job cannot be stored.
    pub async fn add_found(&self, found: &FoundJob) -> Result<AddedJob, AppError> {
        self.add_with(&found.text, found_changes(found)).await
    }
}

/// The fields of a page. Its words are not better than those of anybody else: one that cannot be a field is left out
/// when the job is saved.
fn found_changes(found: &FoundJob) -> Vec<JobChange> {
    let texts = [
        (AboutField::Title, &found.title),
        (AboutField::Company, &found.company),
        (AboutField::Place, &found.place),
        (AboutField::Salary, &found.salary),
        (AboutField::Contract, &found.contract),
    ];
    let mut changes: Vec<JobChange> = texts
        .into_iter()
        .filter(|(_, text)| !text.trim().is_empty())
        .map(|(field, text)| JobChange::Write {
            field,
            text: text.clone(),
        })
        .collect();
    changes.push(JobChange::WriteAddress {
        text: found.address.clone(),
    });
    if let Ok(date) = found.posted.parse() {
        changes.push(JobChange::WritePosted { date: Some(date) });
    }
    changes
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use lg_core::life::Outcome;
    use lg_jobs::job::PostingError;
    use lg_sources::net::{Ask, Fresh, Got, Later};

    use super::*;
    use crate::{Dossier, Happened};

    const LEVER: &str = "https://jobs.lever.co/casanube/0b9f2c1e-1111-4222-8333-444455556666";
    const PAGE: &str = r#"<html lang="es"><title>Panadera</title><h1>Panadera</h1>
        <script type="application/ld+json">{"@type": "JobPosting", "title": "Panadera",
        "hiringOrganization": {"name": "Casa Nube"}, "datePosted": "2026-12-20",
        "description": "Buscamos a una persona para el turno de la mañana. Requisitos: dos años de experiencia en panadería y repostería, trato amable con la gente y ganas de aprender. Ofrecemos prestaciones de ley, comida y descanso los domingos."}</script>
        <p>Panadera en Casa Nube. Buscamos a una persona para el turno de la mañana.</p></html>"#;

    /// Sites that always say the same, and remember what the app asked.
    struct Said {
        answer: Result<(&'static str, &'static str), Refusal>,
        asked: Mutex<Vec<String>>,
    }

    impl Sites for Said {
        fn get<'a>(&'a self, ask: &'a Ask) -> Later<'a, Result<Got, Refusal>> {
            let mut asked = self.asked.lock().expect("the list");
            asked.push(ask.address.as_str().to_owned());
            let answer = self.answer.clone().and_then(|(address, body)| {
                Ok(Got::Fresh(Fresh {
                    address: Address::read(address)?,
                    bytes: body.into(),
                    charset: None,
                    mark: None,
                }))
            });
            Box::pin(std::future::ready(answer))
        }
    }

    async fn app(answer: Result<(&'static str, &'static str), Refusal>) -> (App, Arc<Said>) {
        let said = Arc::new(Said {
            answer,
            asked: Mutex::default(),
        });
        let app = App::sample(&Dossier::default(), None)
            .await
            .expect("an app");
        (app.asking(said.clone()), said)
    }

    async fn problem(app: &App, link: &str) -> LinkProblem {
        match app.read_link(link).await {
            Err(AppError::Link(problem)) => problem,
            other => panic!("{other:?}"),
        }
    }

    /// A system whose interface for programs wants a key, with a page of the job for everybody.
    struct Locked;

    impl Sites for Locked {
        fn get<'a>(&'a self, ask: &'a Ask) -> Later<'a, Result<Got, Refusal>> {
            let answer = if ask.address.as_str().contains("/api/") {
                Err(Refusal::NeedsKey)
            } else {
                Ok(Got::Fresh(Fresh {
                    address: ask.address.clone(),
                    bytes: PAGE.into(),
                    charset: None,
                    mark: None,
                }))
            };
            Box::pin(std::future::ready(answer))
        }
    }

    #[tokio::test]
    async fn a_system_that_wants_a_key_still_has_the_page_of_the_job() {
        const LINK: &str = "https://casanube.recruitee.com/o/panadera";
        let app = App::sample(&Dossier::default(), None)
            .await
            .expect("an app")
            .asking(Arc::new(Locked));
        let LinkedJob::Found { job } = app.read_link(LINK).await.expect("a job") else {
            panic!("nothing was saved before");
        };
        assert_eq!(
            (job.title.as_str(), job.address.as_str()),
            ("Panadera", LINK)
        );
    }

    #[tokio::test]
    async fn a_page_gives_its_job_and_its_last_address() {
        let (app, _) = app(Ok(("https://casanube.example.mx/vacantes/7", PAGE))).await;
        let LinkedJob::Found { job } = app.read_link(" www.example.com/s/7 ").await.expect("a job")
        else {
            panic!("nothing was saved before");
        };
        assert_eq!(app.jobs().await.expect("the jobs").jobs.len(), 0);
        let added = app.add_found(&job).await.expect("a saved job");
        assert!(added.is_new);
        let about = &added.view.row.about;
        assert_eq!(about.title, "Panadera");
        assert_eq!(about.company, "Casa Nube");
        assert_eq!(about.address, "https://casanube.example.mx/vacantes/7");
        assert_eq!(
            about.posted.map(|day| day.to_string()).as_deref(),
            Some("2026-12-20")
        );
        assert!(!app.add_found(&job).await.expect("the same job").is_new);
        app.undo().await.expect("one step back");
        assert_eq!(app.jobs().await.expect("the jobs").jobs.len(), 0);
    }

    #[tokio::test]
    async fn a_saved_job_of_a_known_system_needs_no_request_until_it_is_closed() {
        let (app, said) = app(Err(Refusal::NotFound)).await;
        let found = FoundJob {
            address: LEVER.into(),
            text: "Panadera\n\nRequisitos:\n- Pan".into(),
            title: "Panadera".into(),
            ..FoundJob::default()
        };
        let id = app.add_found(&found).await.expect("a job").view.row.id;
        let form = format!("{LEVER}/apply?lever-source=mail");
        let known = app.read_link(&form).await.expect("the job");
        assert_eq!(known, LinkedJob::Known { id: id.clone() });
        assert!(said.asked.lock().expect("the list").is_empty());
        let closed = Happened::Close {
            outcome: Outcome::Withdrawn,
            on: None,
        };
        app.happen(&[id], closed).await.expect("a closed job");
        assert_eq!(problem(&app, &form).await, LinkProblem::Gone);
        assert_eq!(said.asked.lock().expect("the list").len(), 1);
    }

    #[tokio::test]
    async fn a_link_that_gives_no_job_says_why() {
        let (app, said) = app(Err(Refusal::Unreachable)).await;
        for text in [
            "mailto:rh@example.com",
            "rh@example.com",
            "http://127.0.0.1/",
            "a b",
        ] {
            assert_eq!(problem(&app, text).await, LinkProblem::Address, "{text}");
        }
        let site = String::from("LinkedIn");
        assert_eq!(
            problem(&app, "https://www.linkedin.com/jobs/view/1").await,
            LinkProblem::Forbidden { site }
        );
        assert!(said.asked.lock().expect("the list").is_empty());
        assert_eq!(problem(&app, LEVER).await, LinkProblem::Unreachable);
        let (app, _) = self::app(Ok((LEVER, "<h1>Entrar</h1><input type=password>"))).await;
        let page = "https://example.com/vacante";
        assert_eq!(problem(&app, page).await, LinkProblem::Unreadable);
        // A site that sends the link of a job to its first page has no such job any more.
        let (app, _) = self::app(Ok(("https://example.com/", PAGE))).await;
        assert_eq!(problem(&app, page).await, LinkProblem::Gone);
    }

    #[tokio::test]
    async fn an_app_without_sites_asks_nothing() {
        let app = App::sample(&Dossier::default(), None)
            .await
            .expect("an app");
        assert_eq!(problem(&app, LEVER).await, LinkProblem::Unreachable);
        let empty = app.add_found(&FoundJob::default()).await;
        assert!(matches!(empty, Err(AppError::Posting(PostingError::Empty))));
    }
}
