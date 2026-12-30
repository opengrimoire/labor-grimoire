//! The search in an open board of remote jobs. It asks the site only when the person searches.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp};
use lg_core::profile::Id;
use lg_sources::follow::ListError;
use lg_sources::net::Address;
use lg_sources::systems::himalayas::{self, KEPT_HOURS, RemoteJob, Search, job_of};
use serde::{Deserialize, Serialize};

use crate::link::LinkProblem;
use crate::open::Target;
use crate::{App, AppError};

/// The most answers that the app keeps at the same time.
const MOST_KEPT: usize = 100;

/// What the person looks for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RemoteSearch {
    /// Words of the job.
    pub words: String,
    /// The code of the country from where the person would work.
    pub country: Option<String>,
    /// Which part of the answer, from 1.
    pub page: u32,
}

/// A remote job, as the interface shows it. Its link is the one of the site.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RemoteRow {
    /// Name of the job.
    pub title: String,
    /// Name of the company.
    pub company: String,
    /// What it pays, or an empty text.
    pub salary: String,
    /// The codes of the countries from where a person can do it.
    pub countries: BTreeSet<String>,
    /// How many more countries the site names. Without any country, the job is open to all of them.
    pub others: usize,
    /// The day when the site last changed it.
    pub posted: Option<Date>,
    /// The page of the job in the site.
    pub address: String,
    /// The saved job of the person, if there is one.
    pub job: Option<Id>,
}

/// One part of the answer to a search.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RemoteView {
    /// The jobs in the order of the site, the newest first.
    pub jobs: Vec<RemoteRow>,
    /// There are no more parts.
    pub is_last: bool,
}

/// One part of an answer, with the moment when it came. Without jobs, there are no more parts.
#[derive(Clone, Debug)]
struct Part {
    came: Timestamp,
    jobs: Option<Vec<RemoteJob>>,
}

/// The last answers, only while the app is open.
#[derive(Clone, Debug, Default)]
pub(crate) struct Answers(Arc<Mutex<HashMap<Search, Part>>>);

impl Answers {
    /// An answer that is still good.
    fn get(&self, search: &Search, now: Timestamp) -> Option<Part> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|_, part| {
            let age = now.duration_since(part.came);
            (SignedDuration::ZERO..SignedDuration::from_hours(KEPT_HOURS)).contains(&age)
        });
        all.get(search).cloned()
    }

    fn keep(&self, search: Search, part: Part) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if all.len() < MOST_KEPT {
            all.insert(search, part);
        }
    }

    /// Forgets what the person searched.
    pub(crate) fn clear(&self) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.clear();
    }
}

impl From<ListError> for LinkProblem {
    fn from(error: ListError) -> Self {
        match error {
            ListError::Site(refusal) => refusal.into(),
            ListError::Unreadable => Self::Unreadable,
        }
    }
}

impl App {
    /// Searches in the open board, because the person asks for it. The same search within an hour asks nothing.
    ///
    /// # Errors
    ///
    /// Fails if the site does not give an answer, or if the saved jobs cannot be read.
    pub async fn search_remote(&self, search: RemoteSearch) -> Result<RemoteView, AppError> {
        let search = Search {
            words: search.words.trim().to_owned(),
            country: search.country,
            page: search.page.max(1),
        };
        let now = self.now().timestamp();
        let part = if let Some(part) = self.answers.get(&search, now) {
            part
        } else {
            let jobs = himalayas::search(&*self.web.0, &search)
                .await
                .map_err(LinkProblem::from)?;
            let part = Part { came: now, jobs };
            self.answers.keep(search, part.clone());
            part
        };
        // The open application wins over a closed one of the same job.
        let mut saved = self.store.jobs().await?;
        saved.sort_by_key(|job| job.life.closed.is_none());
        let saved: HashMap<String, Id> = saved
            .into_iter()
            .filter_map(|job| Some((job_of(&Address::read(&job.about.address).ok()?)?, job.id)))
            .collect();
        let is_last = part.jobs.is_none();
        let jobs = part.jobs.unwrap_or_default().into_iter();
        Ok(RemoteView {
            is_last,
            jobs: jobs
                .filter(|job| job.expires > now)
                .map(|job| RemoteRow {
                    job: job_of(&job.address).and_then(|one| saved.get(&one).cloned()),
                    title: job.title,
                    company: job.company,
                    salary: job.salary,
                    countries: job.countries,
                    others: job.others,
                    posted: job.posted,
                    address: job.address.as_str().to_owned(),
                })
                .collect(),
        })
    }

    /// Opens a public page of a company, of a job or of a site, with the browser of the person.
    ///
    /// # Errors
    ///
    /// Fails if it is not an address of a public page, or if the system cannot open it.
    pub async fn open_page(&self, address: &str) -> Result<(), AppError> {
        let page = Address::read(address).map_err(LinkProblem::from)?;
        self.opener
            .open(&Target::Address(page.as_str().to_owned()))
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::company::tests::{Site, app, at};
    use crate::{Failure, LinkedJob};
    use lg_sources::net::Refusal;

    /// A job as the site gives it, open until the evening of the first of December.
    fn job(name: &str) -> String {
        format!(
            r#"{{"title":"{name}","companyName":"Nube Azul","minSalary":null,"maxSalary":null,
            "locationRestrictions":["Mexico"],"description":"<p>{}</p>","pubDate":1796083200,"expiryDate":1796176800,
            "applicationLink":"https://himalayas.app/companies/nube-azul/jobs/{name}?utm_source=api"}}"#,
            "Respondes a los clientes de la empresa por correo. ".repeat(4)
        )
    }

    fn list(names: &[&str]) -> String {
        let jobs: Vec<String> = names.iter().map(|name| job(name)).collect();
        format!(r#"{{"jobs":[{}]}}"#, jobs.join(","))
    }

    fn search(page: u32) -> RemoteSearch {
        RemoteSearch {
            words: "soporte".into(),
            country: Some("MX".into()),
            page,
        }
    }

    fn names(view: &RemoteView) -> Vec<&str> {
        view.jobs.iter().map(|job| job.title.as_str()).collect()
    }

    #[tokio::test]
    async fn the_same_search_asks_the_site_once_an_hour() {
        let (app, site) = app(Site::default()).await;
        site.say(Ok(Some((list(&["agente", "cocina"]), "one"))));
        for _ in 0..2 {
            let view = app.search_remote(search(1)).await.expect("jobs");
            assert_eq!(names(&view), ["agente", "cocina"]);
            assert!(!view.is_last);
        }
        site.say(Ok(Some((list(&[]), "two"))));
        assert!(app.search_remote(search(2)).await.expect("jobs").is_last);
        site.say(Ok(Some((list(&["nueva"]), "three"))));
        let later = app.clone().at(at("2026-12-01T10:00"));
        let view = later.search_remote(search(1)).await.expect("jobs");
        assert_eq!(names(&view), ["nueva"]);
    }

    #[tokio::test]
    async fn a_job_that_expires_goes_away_also_from_a_kept_answer() {
        let (app, site) = app(Site::default()).await;
        site.say(Ok(Some((list(&["agente"]), "one"))));
        let evening = app.clone().at(at("2026-12-01T19:30"));
        assert_eq!(
            evening
                .search_remote(search(1))
                .await
                .expect("jobs")
                .jobs
                .len(),
            1
        );
        let night = app.at(at("2026-12-01T20:15"));
        let view = night.search_remote(search(1)).await.expect("jobs");
        assert_eq!((view.jobs.len(), view.is_last), (0, false));
    }

    #[tokio::test]
    async fn a_site_that_does_not_answer_is_not_a_search_without_jobs() {
        let (app, site) = app(Site::default()).await;
        site.say(Err(Refusal::Unreachable));
        let error = app.search_remote(search(1)).await.expect_err("no answer");
        assert_eq!(
            Failure::from(error),
            Failure::Link(LinkProblem::Unreachable)
        );
        site.say(Ok(Some((list(&["agente"]), "one"))));
        assert_eq!(
            app.search_remote(search(1)).await.expect("jobs").jobs.len(),
            1
        );
    }

    #[tokio::test]
    async fn a_job_is_saved_with_the_link_of_the_site_and_then_known() {
        // The page is read with the clock of the system, so this job is open for a long time.
        let long = |text: String| text.replace("1796176800", "4102444800");
        let (app, site) = app(Site::default()).await;
        site.say(Ok(Some((long(list(&["agente"])), "one"))));
        let view = app.search_remote(search(1)).await.expect("jobs");
        let address = view.jobs[0].address.clone();
        site.say(Ok(Some((
            long(format!(r#"{{"job":{}}}"#, job("agente"))),
            "one",
        ))));
        let LinkedJob::Found { job: found } = app.read_link(&address).await.expect("a job") else {
            panic!("the job is not saved yet")
        };
        assert_eq!(found.address, address);
        let added = app.add_found(&found).await.expect("a saved job");
        let view = app.search_remote(search(1)).await.expect("jobs");
        assert_eq!(view.jobs[0].job.as_ref(), Some(&added.view.row.id));
        assert_eq!(
            app.read_link(&address).await.expect("a job"),
            LinkedJob::Known {
                id: added.view.row.id
            }
        );
    }

    #[tokio::test]
    async fn only_a_public_page_can_be_opened() {
        let (app, _site) = app(Site::default()).await;
        for address in [
            "file:///etc/passwd",
            "http://127.0.0.1/",
            "mailto:a@b.example",
            "",
        ] {
            let error = app.open_page(address).await.expect_err(address);
            assert_eq!(Failure::from(error), Failure::Link(LinkProblem::Address));
        }
    }
}
