//! The companies that the person follows. Their sites are asked at most once in a day while the app is open, and again
//! only when the person asks for it.

use std::time::Duration;

use lg_core::opening::{Answer, Company, Trouble};
use lg_sources::companies;
use lg_sources::follow::{ListError, READER, read_list};
use lg_sources::net::{Address, Asker, Refusal, Sites};
use lg_sources::systems::{Board, link};
use lg_store::Write;
use serde::Serialize;
use tokio::time::sleep;

use crate::prepare::Finished;
use crate::session::Step;
use crate::{App, AppError, Steps};

/// The most companies that a person can follow. Each one is a request in every day.
const MOST_FOLLOWED: usize = 200;
/// The most companies that a search shows.
const MOST_OFFERS: usize = 8;
/// How often the app looks whether a company is due. A computer that slept does not count the time, so it is short.
const LOOK: Duration = Duration::from_secs(5 * 60);
/// How long it waits when the database refused something.
const PAUSE: Duration = Duration::from_secs(60 * 60);

/// A company that the person can follow.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CompanyOffer {
    /// The name of its board in the app.
    pub board: String,
    /// Name of the company.
    pub name: String,
    /// The system that has its jobs.
    pub system: &'static str,
    /// The page of its jobs.
    pub address: String,
    /// The person follows it already.
    pub is_followed: bool,
    /// It had open jobs in the country of the question when the list of the app was made.
    pub is_local: bool,
}

/// The companies that had open jobs in one country.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LocalCompanies {
    /// The day when their sites said so, such as `2026-12-26`.
    pub seen: &'static str,
    /// How many there are.
    pub count: usize,
    /// The first ones, by their name.
    pub companies: Vec<CompanyOffer>,
}

/// Whether a company has this board. Sites do not look at the case of a name.
fn is_board(company: &Company, board: &str) -> bool {
    company.board.eq_ignore_ascii_case(board)
}

/// A board that the address of a page names.
fn board_of(text: &str) -> Option<Board> {
    let address = lg_jobs::address::address(text)?;
    Some(link(&Address::read(&address).ok()?)?.board)
}

fn failed(error: &ListError) -> Answer {
    let (trouble, until) = match error {
        ListError::Site(Refusal::NotFound) => (Trouble::Gone, None),
        ListError::Site(Refusal::Busy { until }) => (Trouble::Busy, Some(*until)),
        ListError::Site(Refusal::Unreachable | Refusal::TooSlow) => (Trouble::Unreachable, None),
        ListError::Site(_) | ListError::Unreadable => (Trouble::Unreadable, None),
    };
    Answer::Failed { trouble, until }
}

async fn ask(sites: &dyn Sites, board: &Board, company: &Company, asker: Asker) -> Answer {
    let mark = company.mark.as_deref().filter(|_| company.reader == READER);
    match read_list(sites, board, mark, asker).await {
        Ok(None) => Answer::Same,
        Ok(Some(list)) => Answer::List {
            openings: list.openings,
            is_complete: list.is_complete,
            mark: list.mark,
            reader: READER,
        },
        Err(error) => failed(&error),
    }
}

/// What the page shows of a company, with the ones that the person follows already.
fn offer(
    board: &Board,
    name: String,
    is_local: bool,
    followed: &[Company],
) -> Option<CompanyOffer> {
    let key = board.key();
    Some(CompanyOffer {
        is_followed: followed.iter().any(|one| is_board(one, &key)),
        system: board.system().title(),
        address: board.home().ok()?.as_str().to_owned(),
        board: key,
        name,
        is_local,
    })
}

impl App {
    /// The companies with a name or a link of their jobs. Those with jobs in the country come first among the names
    /// that fit as well. Nothing is asked from the internet.
    ///
    /// # Errors
    ///
    /// Fails if the followed companies cannot be read.
    pub async fn search_companies(
        &self,
        text: &str,
        country: Option<&str>,
    ) -> Result<Vec<CompanyOffer>, AppError> {
        let followed = self.store.companies().await?;
        if let Some(board) = board_of(text) {
            let name = companies::name_of(&board).map_or_else(|| board.words(), str::to_owned);
            return Ok(offer(&board, name, false, &followed).into_iter().collect());
        }
        Ok(companies::search(text, country, MOST_OFFERS)
            .into_iter()
            .filter_map(|one| offer(&one.board, one.name.to_owned(), one.is_local, &followed))
            .collect())
    }

    /// The first companies, by name, that had open jobs in a country. Nothing is asked from the internet.
    ///
    /// # Errors
    ///
    /// Fails if the followed companies cannot be read.
    pub async fn local_companies(
        &self,
        country: &str,
        most: usize,
    ) -> Result<LocalCompanies, AppError> {
        let followed = self.store.companies().await?;
        let found = companies::in_country(country);
        Ok(LocalCompanies {
            seen: companies::seen(),
            count: found.len(),
            companies: found
                .into_iter()
                .take(most)
                .filter_map(|one| offer(&one.board, one.name.to_owned(), one.is_local, &followed))
                .collect(),
        })
    }

    /// Starts to follow a company. Its jobs come with [`App::check_company`]. It is one step of undo.
    ///
    /// # Errors
    ///
    /// Fails if the board does not exist, if the person follows too many companies, or if it cannot be stored.
    pub async fn follow(&self, board: &str) -> Result<Steps, AppError> {
        let good = Board::of_key(board).ok_or_else(|| AppError::NoCompany(board.to_owned()))?;
        let mut session = self.session.lock().await;
        let followed = self.store.companies().await?;
        if followed.iter().any(|one| is_board(one, board)) {
            return Ok(session.steps());
        }
        if followed.len() >= MOST_FOLLOWED {
            return Err(AppError::TooManyCompanies);
        }
        let name = companies::name_of(&good).map_or_else(|| good.words(), str::to_owned);
        let company = Company::new(good.key(), name, self.now().timestamp());
        self.store.write(&[Write::Company(&company)]).await?;
        session.remember(Step::company(company.board, None), None);
        Ok(session.steps())
    }

    /// Stops following a company, and forgets its list. The saved jobs stay. It is one step of undo.
    ///
    /// # Errors
    ///
    /// Fails if the person does not follow it, or if the change cannot be stored.
    pub async fn unfollow(&self, board: &str) -> Result<Steps, AppError> {
        let mut session = self.session.lock().await;
        let followed = self.store.company(board).await?;
        let followed = followed.ok_or_else(|| AppError::NoCompany(board.to_owned()))?;
        self.store.write(&[Write::NoCompany(board)]).await?;
        session.remember(Step::company(board.to_owned(), Some(followed)), None);
        Ok(session.steps())
    }

    /// Reads the list of a company now, because the person asks for it. What went wrong at its site is in the company
    /// and not an error. When the site asked for a pause, nothing happens until its end.
    ///
    /// # Errors
    ///
    /// Fails if the person does not follow the company, or if the list cannot be stored.
    pub async fn check_company(&self, board: &str) -> Result<(), AppError> {
        self.check(board, Asker::Person).await?;
        Ok(())
    }

    /// Asks the site of a company, if it is the moment. Gives whether something changed.
    async fn check(&self, key: &str, asker: Asker) -> Result<bool, AppError> {
        let no_company = || AppError::NoCompany(key.to_owned());
        let board = Board::of_key(key).ok_or_else(no_company)?;
        let companies = self.store.companies().await?;
        let company = companies.into_iter().find(|one| one.board == key);
        let company = company.ok_or_else(no_company)?;
        let now = self.now().timestamp();
        let is_early = match asker {
            Asker::Person => company.has_to_wait(now),
            Asker::App => !company.is_due(now),
        };
        if is_early {
            return Ok(false);
        }
        let answer = ask(&*self.web.0, &board, &company, asker).await;
        // The person does other things while a site answers, so the company is read again.
        let _session = self.session.lock().await;
        let last = self.store.company(key).await?;
        let Some(last) = last.filter(|last| last.company.followed == company.followed) else {
            return Ok(false);
        };
        let next = last.after(answer, &self.now());
        self.store.write(&[Write::Followed(&next)]).await?;
        Ok(true)
    }

    /// Reads the lists of the companies that are due, one after another, and goes on until the app ends. `report` gets
    /// what the database refused.
    pub async fn watch(&self, report: impl Fn(&AppError)) {
        loop {
            let pause = match self.check_due().await {
                Ok(()) => LOOK,
                // What a site answered may be lost, and the site must not get the same question again and again.
                Err(error) => {
                    report(&error);
                    PAUSE
                }
            };
            sleep(pause).await;
        }
    }

    async fn check_due(&self) -> Result<(), AppError> {
        for company in self.store.companies().await? {
            match self.check(&company.board, Asker::App).await {
                Ok(true) => self.tell(Finished::Company),
                // The second one: the person stopped following it meanwhile.
                Ok(false) | Err(AppError::NoCompany(_)) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    use jiff::civil::DateTime;
    use jiff::tz::{Offset, TimeZone};
    use jiff::{SignedDuration, ZonedDateTime};
    use lg_core::dossier::Dossier;
    use lg_sources::net::{Ask, Fresh, Got, Later};
    use tokio::sync::Notify;

    use super::*;
    use crate::{FindView, JobFilter, LinkedJob};

    pub(crate) const BOARD: &str = "greenhouse/main/casanube";

    /// What a site says to one question: a list with its mark, that nothing changed, or no answer.
    type Said = Result<Option<(String, &'static str)>, Refusal>;

    /// A site that says one thing after another, and remembers what the app asked.
    #[derive(Default)]
    pub(crate) struct Site {
        says: Mutex<VecDeque<Said>>,
        asked: Mutex<Vec<(String, Option<String>)>>,
        /// With it, each answer waits until the test lets it go on.
        gate: Option<(Notify, Notify)>,
    }

    impl Site {
        pub(crate) fn say(&self, said: Said) {
            self.says.lock().expect("the answers").push_back(said);
        }

        /// The marks that the app sent, one for each question.
        fn marks(&self) -> Vec<Option<String>> {
            let asked = self.asked.lock().expect("the questions");
            asked.iter().map(|(_, mark)| mark.clone()).collect()
        }
    }

    impl Sites for Site {
        fn get<'a>(&'a self, ask: &'a Ask) -> Later<'a, Result<Got, Refusal>> {
            Box::pin(async move {
                let question = (ask.address.as_str().to_owned(), ask.known.clone());
                self.asked.lock().expect("the questions").push(question);
                if let Some((started, goes_on)) = &self.gate {
                    started.notify_one();
                    goes_on.notified().await;
                }
                let said = self.says.lock().expect("the answers").pop_front();
                Ok(match said.expect("an answer for each question")? {
                    None => Got::Same,
                    Some((body, mark)) => Got::Fresh(Fresh {
                        address: ask.address.clone(),
                        bytes: body.into(),
                        charset: None,
                        mark: Some(mark.to_owned()),
                    }),
                })
            })
        }
    }

    /// A job of the list. Its page is at an address of the company.
    pub(crate) fn job(id: u32, title: &str, place: &str, day: &str) -> String {
        format!(
            r#"{{"id":{id},"title":"{title}","company_name":"Casa Nube","location":{{"name":"{place}"}},
            "first_published":"{day}T11:00:00-06:00","absolute_url":"https://casanube.example/vacantes?gh_jid={id}",
            "content":"&lt;p&gt;Buscamos a una persona con ganas de aprender el oficio y de trabajar con el equipo.&lt;/p&gt;"}}"#
        )
    }

    pub(crate) fn list(jobs: &[String]) -> String {
        format!(r#"{{"jobs":[{}]}}"#, jobs.join(","))
    }

    fn jobs(ids: &[u32]) -> String {
        let all: Vec<String> = ids
            .iter()
            .map(|id| job(*id, "Panadera", "Mérida, México", "2026-11-20"))
            .collect();
        list(&all)
    }

    pub(crate) fn at(text: &str) -> ZonedDateTime {
        let mexico = TimeZone::fixed(Offset::constant(-6));
        text.parse::<DateTime>()
            .and_then(|moment| moment.to_zoned_datetime(mexico))
            .expect("a moment")
    }

    /// An app on the morning of the first of December.
    pub(crate) async fn app(site: Site) -> (App, Arc<Site>) {
        let site = Arc::new(site);
        let app = App::sample(&Dossier::default(), None)
            .await
            .expect("an app");
        (app.asking(site.clone()).at(at("2026-12-01T09:00")), site)
    }

    pub(crate) async fn see(app: &App) -> FindView {
        let filter = JobFilter {
            most: 100,
            ..JobFilter::default()
        };
        app.find(&filter).await.expect("the jobs")
    }

    fn ids(view: &FindView) -> Vec<&str> {
        view.openings.iter().map(|one| one.id.as_str()).collect()
    }

    /// An app that follows a company with the jobs 1 and 2, which the person saw.
    async fn following() -> (App, Arc<Site>) {
        let (app, site) = app(Site::default()).await;
        site.say(Ok(Some((jobs(&[1, 2]), "one"))));
        app.follow(BOARD).await.expect("a company");
        app.check_company(BOARD).await.expect("a list");
        see(&app).await;
        (app, site)
    }

    #[tokio::test]
    async fn a_company_that_was_not_read_does_not_say_that_it_has_no_jobs() {
        let (app, site) = app(Site::default()).await;
        app.follow(BOARD).await.expect("a company");
        let view = see(&app).await;
        assert_eq!(
            (view.companies[0].checked, view.companies[0].jobs),
            (None, 0)
        );
        site.say(Err(Refusal::Unreachable));
        app.check_company(BOARD).await.expect("no error");
        let view = see(&app).await;
        assert_eq!(view.companies[0].checked, None);
        assert_eq!(view.companies[0].trouble, Some(Trouble::Unreachable));
    }

    #[tokio::test]
    async fn the_app_asks_once_in_a_day_and_shows_what_is_new() {
        let (app, site) = following().await;
        app.check_due().await.expect("nothing to do");
        assert_eq!(site.marks(), [None]);

        site.say(Ok(Some((jobs(&[1, 2, 3]), "two"))));
        let tomorrow = app.clone().at(at("2026-12-02T08:00"));
        tomorrow.check_due().await.expect("a list");
        tomorrow.check_due().await.expect("nothing to do");
        assert_eq!(site.marks(), [None, Some("one".to_owned())]);
        let progress = tomorrow.progress(0).await.expect("the progress");
        assert!(progress.companies && !progress.from_browser && progress.jobs.is_empty());
        let view = see(&tomorrow).await;
        assert_eq!((view.companies[0].jobs, view.companies[0].new), (3, 1));
        let new: Vec<_> = view.openings.iter().filter(|one| one.is_new).collect();
        assert_eq!(new.len(), 1);
        assert_eq!(new[0].id, "3");

        // The same list again, and the look of another day.
        site.say(Ok(None));
        let later = app.clone().at(at("2026-12-03T08:00"));
        later.check_due().await.expect("the same list");
        let view = see(&later).await;
        assert_eq!((view.companies[0].jobs, view.companies[0].new), (3, 0));
        assert_eq!(view.companies[0].checked, Some(later.now().timestamp()));
    }

    #[tokio::test]
    async fn a_search_leaves_what_it_does_not_show_as_new() {
        let (app, site) = following().await;
        site.say(Ok(Some((jobs(&[1, 2, 3]), "two"))));
        let tomorrow = app.clone().at(at("2026-12-02T08:00"));
        tomorrow.check_due().await.expect("a list");
        for (words, board) in [("nothing like this", None), ("", Some("lever/main/otra"))] {
            let part = JobFilter {
                words: words.into(),
                board: board.map(Into::into),
                most: 100,
                ..JobFilter::default()
            };
            tomorrow.find(&part).await.expect("a part of the jobs");
        }

        site.say(Ok(None));
        let later = app.clone().at(at("2026-12-03T08:00"));
        assert_eq!(see(&later).await.companies[0].new, 1);
        let last = app.clone().at(at("2026-12-04T08:00"));
        assert_eq!(see(&last).await.companies[0].new, 0);
    }

    #[tokio::test]
    async fn a_failure_keeps_the_jobs_and_the_age_of_their_list() {
        let (app, site) = following().await;
        let read = app.now().timestamp();
        let tomorrow = app.clone().at(at("2026-12-02T08:00"));
        site.say(Err(Refusal::Unreachable));
        tomorrow.check_due().await.expect("no error");
        let view = see(&tomorrow).await;
        assert_eq!(view.companies[0].trouble, Some(Trouble::Unreachable));
        assert_eq!(view.companies[0].checked, Some(read));
        assert_eq!(ids(&view).len(), 2);

        // Without a network the app tries again soon, and not at each look.
        tomorrow.check_due().await.expect("nothing to do");
        let until = at("2026-12-02T15:00").timestamp();
        site.say(Err(Refusal::Busy { until }));
        let next = app.clone().at(at("2026-12-02T09:00"));
        next.check_due().await.expect("no error");
        assert_eq!(site.marks().len(), 3);

        // The site wants a pause, so the person waits too.
        let noon = app.clone().at(at("2026-12-02T12:00"));
        noon.check_company(BOARD).await.expect("no error");
        assert_eq!(site.marks().len(), 3);
        assert_eq!(see(&noon).await.companies[0].waits, Some(until));
        site.say(Ok(None));
        let evening = app.at(at("2026-12-02T15:00"));
        evening.check_company(BOARD).await.expect("a list");
        assert_eq!(see(&evening).await.companies[0].trouble, None);
    }

    #[tokio::test]
    async fn another_reader_asks_for_the_whole_list() {
        let (app, site) = following().await;
        let mut last = app.store.company(BOARD).await.expect("a row").expect("one");
        last.company.reader = READER + 1;
        let write = [Write::Company(&last.company)];
        app.store.write(&write).await.expect("a write");
        site.say(Ok(Some((jobs(&[1, 2]), "one"))));
        app.check_company(BOARD).await.expect("a list");
        assert_eq!(site.marks(), [None, None]);
    }

    #[tokio::test]
    async fn an_undo_brings_the_company_back_with_its_jobs() {
        let (app, _) = following().await;
        let before = app.store.followed().await.expect("the companies");
        app.unfollow(BOARD).await.expect("a step");
        assert!(see(&app).await.companies.is_empty());
        let later = app.clone().at(at("2026-12-01T18:00"));
        assert!(later.undo().await.expect("an undo").companies);
        assert_eq!(app.store.followed().await.expect("the companies"), before);
        app.redo().await.expect("a redo");
        assert!(see(&app).await.openings.is_empty());
        app.undo().await.expect("an undo");
        // The step before it is the follow.
        app.undo().await.expect("an undo");
        assert!(see(&app).await.companies.is_empty());
        app.redo().await.expect("a redo");
        assert_eq!(app.store.followed().await.expect("the companies"), before);
    }

    #[tokio::test]
    async fn an_answer_changes_only_the_company_that_was_asked() {
        let gate = Some((Notify::new(), Notify::new()));
        let (app, site) = app(Site {
            gate,
            ..Site::default()
        })
        .await;
        let (started, goes_on) = site.gate.as_ref().expect("a gate");
        app.follow(BOARD).await.expect("a company");

        // The person stops and starts again while the site answers.
        site.say(Ok(Some((jobs(&[1]), "one"))));
        let again = app.clone().at(at("2026-12-01T09:01"));
        let (checked, ()) = tokio::join!(app.check_company(BOARD), async {
            started.notified().await;
            again.unfollow(BOARD).await.expect("a step");
            again.follow(BOARD).await.expect("a company");
            goes_on.notify_one();
        });
        checked.expect("no error");
        assert_eq!(see(&again).await.companies[0].checked, None);

        // A look while the site answers is not lost.
        site.say(Ok(Some((jobs(&[1]), "one"))));
        let later = app.clone().at(at("2026-12-01T10:00"));
        let (checked, ()) = tokio::join!(later.check_company(BOARD), async {
            started.notified().await;
            see(&later).await;
            goes_on.notify_one();
        });
        checked.expect("a list");
        let last = app.store.company(BOARD).await.expect("a row").expect("one");
        assert_eq!(last.openings.len(), 1);
        assert!(last.company.shown.is_some());
    }

    #[tokio::test]
    async fn a_job_of_the_list_is_saved_by_its_place_in_the_system() {
        let (app, site) = following().await;
        site.say(Ok(Some((
            job(1, "Panadera", "Mérida, México", "2026-11-20"),
            "",
        ))));
        let found = app.read_opening(BOARD, "1").await.expect("a job");
        let LinkedJob::Found { job } = found else {
            panic!("nothing was saved before");
        };
        assert!(see(&app).await.openings.iter().all(|one| one.job.is_none()));
        let added = app.add_found(&job).await.expect("a job");
        let view = see(&app).await;
        let saved: Vec<_> = view.openings.iter().map(|one| one.job.clone()).collect();
        let id = Some(added.view.row.id);
        assert_eq!(
            saved.iter().filter(|one| **one == id).count(),
            1,
            "{saved:?}"
        );
        // No site is asked for a job that is there.
        let known = app.read_opening(BOARD, "1").await.expect("a job");
        assert!(matches!(known, LinkedJob::Known { .. }));
        assert!(app.read_opening(BOARD, "../1").await.is_err());
    }

    #[tokio::test]
    async fn the_companies_of_a_country_come_by_name_with_the_day_of_the_list() {
        let (app, site) = app(Site::default()).await;
        let here = app.local_companies("MX", 3).await.expect("companies");
        assert_eq!(here.companies.len(), 3);
        assert!(here.count > 100 && here.seen.starts_with("202"));
        assert!(
            here.companies
                .iter()
                .all(|one| one.is_local && !one.is_followed)
        );
        let board = &here.companies[1].board;
        app.follow(board).await.expect("a company");
        let again = app.local_companies("MX", 3).await.expect("companies");
        let followed: Vec<_> = again.companies.iter().map(|one| one.is_followed).collect();
        assert_eq!(followed, [false, true, false]);
        let name = &here.companies[0].name;
        let found = app.search_companies(name, Some("MX")).await.expect("one");
        assert!(found[0].is_local, "{found:?}");
        let none = app.local_companies("", 3).await.expect("no company");
        assert_eq!((none.count, none.companies), (0, vec![]));
        assert_eq!(site.marks().len(), 0);
    }

    #[tokio::test]
    async fn a_company_is_found_by_its_name_or_by_a_link() {
        let (app, site) = following().await;
        let link = "https://job-boards.greenhouse.io/casanube/jobs/1";
        let offers = app.search_companies(link, None).await.expect("companies");
        assert_eq!(offers.len(), 1);
        assert!(offers[0].is_followed);
        assert_eq!(
            (offers[0].name.as_str(), offers[0].system),
            ("casanube", "Greenhouse")
        );
        assert_eq!(app.search_companies("  ", None).await.expect("none"), []);
        let some = app
            .search_companies("gitlab", None)
            .await
            .expect("companies");
        assert!(
            some.iter()
                .any(|one| one.name.contains("GitLab") && !one.is_followed)
        );
        assert_eq!(site.marks().len(), 1);
        for bad in ["", "greenhouse/main/", "nothing/main/casanube"] {
            let error = app.follow(bad).await;
            assert!(matches!(error, Err(AppError::NoCompany(_))), "{bad}");
        }
        let steps = app.follow(BOARD).await.expect("it is there");
        assert!(steps.can_undo);
        assert_eq!(app.store.companies().await.expect("one").len(), 1);
    }

    #[tokio::test]
    async fn the_app_goes_on_with_the_other_companies() {
        let (app, site) = app(Site::default()).await;
        for board in [BOARD, "greenhouse/main/panes", "greenhouse/main/telas"] {
            app.follow(board).await.expect("a company");
        }
        site.say(Ok(Some((jobs(&[1]), "one"))));
        site.say(Err(Refusal::NotFound));
        site.say(Ok(Some((jobs(&[2]), "one"))));
        app.check_due().await.expect("two lists");
        let view = see(&app).await;
        let troubles: Vec<_> = view.companies.iter().map(|one| one.trouble).collect();
        assert_eq!(troubles, [None, Some(Trouble::Gone), None]);
        let hour = SignedDuration::from_hours(1);
        let later = app.now().checked_add(hour).expect("a moment");
        app.clone().at(later).check_due().await.expect("nothing");
        assert_eq!(site.marks().len(), 3);
    }
}
