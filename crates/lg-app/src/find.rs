//! The open jobs of the companies that the person follows, with filters that hide nothing without saying it.

use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap};

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use lg_core::language::Language;
use lg_core::opening::{Company, Followed, Listed, Trouble};
use lg_core::profile::Id;
use lg_core::text::{comparable, has_words};
use lg_sources::net::Address;
use lg_sources::systems::{Board, link};
use lg_store::Write;
use serde::{Deserialize, Serialize};

use crate::{App, AppError, LinkedJob};

/// The most jobs that one view has.
const MOST_ROWS: usize = 1_000;

/// Which jobs the person wants to see. Without a choice it has all of them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct JobFilter {
    /// Words of the name of the job, of its place or of its company.
    pub words: String,
    /// The code of a country where the job has to be, or from where the person can do it.
    pub country: Option<String>,
    /// The jobs that name no country are there too.
    pub with_unknown: bool,
    /// Only jobs that the company calls remote.
    pub is_remote: bool,
    /// Leaves out the jobs whose name is surely in another language.
    pub language: Option<Language>,
    /// The board of one company.
    pub board: Option<String>,
    /// How many jobs the view has at most.
    pub most: usize,
}

/// A company that the person follows, as the interface shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CompanyRow {
    /// The name of its board in the app.
    pub board: String,
    /// Name of the company.
    pub name: String,
    /// The system that has its jobs.
    pub system: &'static str,
    /// The page of its jobs.
    pub address: String,
    /// When the list was last read. Without it nobody knows whether there are jobs.
    pub checked: Option<Timestamp>,
    /// What went wrong when the app last asked. The jobs are then those of the last list.
    pub trouble: Option<Trouble>,
    /// When the site can be asked again, if it wants a pause.
    pub waits: Option<Timestamp>,
    /// How many jobs it has.
    pub jobs: usize,
    /// How many of them are new.
    pub new: usize,
}

/// An open job, as the interface shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OpeningRow {
    /// The board of its company.
    pub board: String,
    /// How the site names the job.
    pub id: String,
    /// Name of the company.
    pub company: String,
    /// Name of the job.
    pub title: String,
    /// Where it is, in the words of the company, or an empty text.
    pub place: String,
    /// The codes of the countries that it names.
    pub countries: BTreeSet<String>,
    /// Whether the company says that it is remote.
    pub is_remote: bool,
    /// Day of the posting, when the company says it.
    pub posted: Option<Date>,
    /// The day when the app first saw it.
    pub found: Date,
    /// Last day to apply.
    pub closes: Option<Date>,
    /// The page of the job.
    pub address: String,
    /// The app found it after the person last looked.
    pub is_new: bool,
    /// The last list did not have it, but that does not prove that it is closed.
    pub is_missing: bool,
    /// The saved job of the person, if there is one.
    pub job: Option<Id>,
}

/// The jobs of the companies that the person follows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FindView {
    /// The companies by name.
    pub companies: Vec<CompanyRow>,
    /// The jobs that fit the filter, the newest day first.
    pub openings: Vec<OpeningRow>,
    /// How many jobs fit the filter. It can be more than what the view has.
    pub count: usize,
    /// How many more jobs would fit if they named a country.
    pub unknown: usize,
    /// The countries that the jobs name.
    pub countries: BTreeSet<String>,
}

/// What a filter says about one job.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fits {
    Yes,
    No,
    /// Everything fits, but it names no country.
    Unknown,
}

impl JobFilter {
    fn fits(&self, words: &str, company: &Company, listed: &Listed) -> Fits {
        let opening = &listed.opening;
        let is_other_company = self.board.as_ref().is_some_and(|one| *one != company.board);
        let is_other_language = self
            .language
            .is_some_and(|one| Language::of_name(&opening.title) == Some(one.other()));
        if is_other_company || is_other_language || (self.is_remote && !opening.is_remote) {
            return Fits::No;
        }
        let text = [&opening.title, &opening.place, &company.name].map(|text| comparable(text));
        if !has_words(&text.join(" "), words) {
            return Fits::No;
        }
        match &self.country {
            Some(_) if opening.countries.is_empty() => Fits::Unknown,
            Some(country) if !opening.countries.contains(country) => Fits::No,
            _ => Fits::Yes,
        }
    }
}

/// The name of a board and of a job in it. Sites do not look at the case of the first one.
type Place = (String, String);

/// The place of a saved job, if it is in a system that the app knows.
fn place_of(address: &str) -> Option<Place> {
    let found = link(&Address::read(address).ok()?)?;
    Some((found.board.key().to_lowercase(), found.job?))
}

fn company_row(followed: &Followed, now: Timestamp) -> Option<CompanyRow> {
    let company = &followed.company;
    // Only a change of the program could make a stored board unknown.
    let board = Board::of_key(&company.board)?;
    Some(CompanyRow {
        board: company.board.clone(),
        name: company.name.clone(),
        system: board.system().title(),
        address: board.home().ok()?.as_str().to_owned(),
        checked: company.checked,
        trouble: company.trouble,
        waits: company.next.filter(|_| company.has_to_wait(now)),
        jobs: followed.openings.len(),
        new: followed
            .openings
            .iter()
            .filter(|one| followed.is_new(one))
            .count(),
    })
}

fn opening_row(
    followed: &Followed,
    listed: &Listed,
    zone: &TimeZone,
    saved: &HashMap<Place, Id>,
) -> OpeningRow {
    let (company, opening) = (&followed.company, listed.opening.clone());
    let place = (company.board.to_lowercase(), opening.id.clone());
    OpeningRow {
        board: company.board.clone(),
        company: company.name.clone(),
        found: listed.found.to_zoned_datetime(zone.clone()).date(),
        is_new: followed.is_new(listed),
        is_missing: listed.missing.is_some(),
        job: saved.get(&place).cloned(),
        id: opening.id,
        title: opening.title,
        place: opening.place,
        countries: opening.countries,
        is_remote: opening.is_remote,
        posted: opening.posted,
        closes: opening.closes,
        address: opening.address,
    }
}

impl App {
    /// The jobs of the companies that the person follows. The person sees them now, so they are not new tomorrow. A
    /// search for words or for one company shows only a part, so what it leaves out stays new.
    ///
    /// # Errors
    ///
    /// Fails if the data cannot be read or stored.
    pub async fn find(&self, filter: &JobFilter) -> Result<FindView, AppError> {
        let now = self.now();
        let _session = self.session.lock().await;
        let mut all = self.store.followed().await?;
        let is_search = !comparable(&filter.words).is_empty();
        let is_seen = |board: &str| {
            let is_this = filter.board.as_deref().is_none_or(|only| only == board);
            is_this && !is_search
        };
        let changed: Vec<bool> = all
            .iter_mut()
            .map(|one| is_seen(&one.company.board) && one.look(&now))
            .collect();
        let writes: Vec<Write<'_>> = all
            .iter()
            .zip(changed)
            .filter(|(_, changed)| *changed)
            .map(|(one, _)| Write::Company(&one.company))
            .collect();
        if !writes.is_empty() {
            self.store.write(&writes).await?;
        }
        // The open application wins over a closed one of the same job.
        let mut jobs = self.store.jobs().await?;
        jobs.sort_by_key(|job| job.life.closed.is_none());
        let saved: HashMap<Place, Id> = jobs
            .into_iter()
            .filter_map(|job| Some((place_of(&job.about.address)?, job.id)))
            .collect();

        let words = comparable(&filter.words);
        let mut unknown = 0;
        let mut fitting: Vec<(&Followed, &Listed, Date)> = Vec::new();
        for followed in &all {
            for listed in &followed.openings {
                let fits = filter.fits(&words, &followed.company, listed);
                if fits == Fits::Unknown {
                    unknown += 1;
                }
                if fits == Fits::Yes || (fits == Fits::Unknown && filter.with_unknown) {
                    let found = listed.found.to_zoned_datetime(now.time_zone().clone());
                    let day = listed.opening.posted.unwrap_or_else(|| found.date());
                    fitting.push((followed, listed, day));
                }
            }
        }
        fitting.sort_by_cached_key(|(followed, listed, day)| {
            (
                Reverse(*day),
                comparable(&followed.company.name),
                comparable(&listed.opening.title),
                listed.opening.id.clone(),
            )
        });
        let mut companies: Vec<CompanyRow> = all
            .iter()
            .filter_map(|one| company_row(one, now.timestamp()))
            .collect();
        companies.sort_by_cached_key(|one| (comparable(&one.name), one.board.clone()));
        Ok(FindView {
            companies,
            count: fitting.len(),
            openings: fitting
                .into_iter()
                .take(filter.most.min(MOST_ROWS))
                .map(|(followed, listed, _)| opening_row(followed, listed, now.time_zone(), &saved))
                .collect(),
            unknown,
            countries: all
                .iter()
                .flat_map(|one| &one.openings)
                .flat_map(|one| one.opening.countries.iter().cloned())
                .collect(),
        })
    }

    /// Reads a job of a list with its text, as [`App::read_link`]. Its page is the one of the system, because a company
    /// can show its jobs at an address of its own that names no system.
    ///
    /// # Errors
    ///
    /// Fails if the job does not exist any more, or if its site does not answer.
    pub async fn read_opening(&self, board: &str, id: &str) -> Result<LinkedJob, AppError> {
        let known = Board::of_key(board).ok_or_else(|| AppError::NoCompany(board.to_owned()))?;
        let page = known.page(id).map_err(crate::LinkProblem::from)?;
        self.read_link(page.as_str()).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::company::tests::{BOARD, Site, app, job, list};

    /// An app that follows one company with five jobs.
    async fn following() -> App {
        let (app, site) = app(Site::default()).await;
        let jobs = [
            job(1, "Ejecutivo de ventas", "Mérida, México", "2026-11-20"),
            job(2, "Sales executive", "Austin, United States", "2026-11-22"),
            job(3, "Technical writer", "Remote", "2026-11-21"),
            job(4, "Técnica de hornos", "Remote, México", "2026-11-28"),
            job(5, "Product manager", "", "2026-11-19"),
        ];
        site.say(Ok(Some((list(&jobs), "one"))));
        app.follow(BOARD).await.expect("a company");
        app.check_company(BOARD).await.expect("a list");
        app
    }

    async fn found(app: &App, filter: JobFilter) -> (Vec<String>, usize, usize) {
        let view = app.find(&filter).await.expect("the jobs");
        let ids = view.openings.into_iter().map(|one| one.id).collect();
        (ids, view.count, view.unknown)
    }

    fn all() -> JobFilter {
        JobFilter {
            most: 100,
            ..JobFilter::default()
        }
    }

    #[tokio::test]
    async fn the_newest_day_is_first_and_the_view_says_how_many_there_are() {
        let app = following().await;
        let (ids, count, unknown) = found(&app, all()).await;
        assert_eq!(ids, ["4", "2", "3", "1", "5"]);
        assert_eq!((count, unknown), (5, 0));
        let (ids, count, _) = found(&app, JobFilter { most: 2, ..all() }).await;
        assert_eq!((ids.len(), count), (2, 5));
        let view = app.find(&all()).await.expect("the jobs");
        assert_eq!(view.countries, BTreeSet::from(["MX".into(), "US".into()]));
    }

    #[tokio::test]
    async fn a_job_without_a_country_is_counted_and_not_hidden_in_silence() {
        let app = following().await;
        let mexico = JobFilter {
            country: Some("MX".into()),
            ..all()
        };
        let (ids, count, unknown) = found(&app, mexico.clone()).await;
        assert_eq!((ids, count, unknown), (vec!["4".into(), "1".into()], 2, 2));
        let (ids, count, unknown) = found(
            &app,
            JobFilter {
                with_unknown: true,
                ..mexico
            },
        )
        .await;
        assert_eq!(ids, ["4", "3", "1", "5"]);
        assert_eq!((count, unknown), (4, 2));
    }

    #[tokio::test]
    async fn a_language_leaves_out_only_what_is_surely_in_the_other_one() {
        let app = following().await;
        let spanish = JobFilter {
            language: Some(Language::Es),
            ..all()
        };
        assert_eq!(found(&app, spanish).await.0, ["4", "1", "5"]);
    }

    #[tokio::test]
    async fn words_look_at_the_name_the_place_and_the_company() {
        let app = following().await;
        for (words, ids) in [
            ("VENTAS merida", vec!["1"]),
            ("casa tec", vec!["4", "3"]),
            ("ustin", vec![]),
        ] {
            let filter = JobFilter {
                words: words.into(),
                ..all()
            };
            assert_eq!(found(&app, filter).await.0, ids, "{words}");
        }
        let other = JobFilter {
            board: Some("lever/main/otra".into()),
            ..all()
        };
        assert_eq!(found(&app, other).await.1, 0);
    }
}
