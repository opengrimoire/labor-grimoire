//! The open jobs of the companies that the person follows.

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp, ZonedDateTime};
use serde::{Deserialize, Serialize};

/// An open job, as its company lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opening {
    /// How the site names the job in an address.
    pub id: String,
    /// Name of the job.
    pub title: String,
    /// Where it is, in the words of the company, or an empty text.
    pub place: String,
    /// The codes of the countries that it names.
    pub countries: BTreeSet<String>,
    /// Whether the company says that it is remote.
    pub is_remote: bool,
    /// Day of the posting.
    pub posted: Option<Date>,
    /// Last day to apply.
    pub closes: Option<Date>,
    /// The page of the job.
    pub address: String,
}

/// Why the last check of a company did not work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trouble {
    /// The app could not reach the site.
    Unreachable,
    /// The site asked the app to wait, or it has a problem.
    Busy,
    /// The site has no list of this company any more.
    Gone,
    /// The site refused, or its answer has another shape.
    Unreadable,
}

/// A company that the person follows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Company {
    /// The board of the company, as `lever/main/nube`.
    pub board: String,
    /// Name of the company.
    pub name: String,
    /// When the person started to follow it.
    pub followed: Timestamp,
    /// When the app last asked its site, also without an answer.
    pub tried: Option<Timestamp>,
    /// Before this moment the app does not ask again by itself.
    pub next: Option<Timestamp>,
    /// When its list of jobs was last read.
    pub checked: Option<Timestamp>,
    /// What went wrong when the app last asked.
    pub trouble: Option<Trouble>,
    /// Whether the last list had every job, so that a job without a place in it is really closed.
    pub is_complete: bool,
    /// The mark that the site gave to its last list.
    pub mark: Option<String>,
    /// The version of the reader that read the last list. Another one has to read it again.
    pub reader: u32,
    /// The jobs that the app found after this moment are new.
    pub seen: Option<Timestamp>,
    /// When the person last looked at its jobs.
    pub shown: Option<Timestamp>,
}

impl Company {
    /// A company that the person starts to follow. Its list was not read yet.
    #[must_use]
    pub fn new(board: String, name: String, now: Timestamp) -> Self {
        Self {
            board,
            name,
            followed: now,
            tried: None,
            next: None,
            checked: None,
            trouble: None,
            is_complete: false,
            mark: None,
            reader: 0,
            seen: None,
            shown: None,
        }
    }

    /// Whether the app may ask its site by itself. A last time in the future is an error of the clock and does not count.
    #[must_use]
    pub fn is_due(&self, now: Timestamp) -> bool {
        self.next.is_none_or(|next| next <= now) || self.tried.is_none_or(|tried| tried > now)
    }

    /// Whether its site asked for a pause that did not end yet. Then the person has to wait too.
    #[must_use]
    pub fn has_to_wait(&self, now: Timestamp) -> bool {
        self.trouble == Some(Trouble::Busy) && !self.is_due(now)
    }
}

/// An open job of a company that the person follows, and what the app knows about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    /// The job.
    pub opening: Opening,
    /// When the app first saw it.
    pub found: Timestamp,
    /// When a list first came without it, while that did not prove that it is closed.
    pub missing: Option<Timestamp>,
}

/// What came from the site of a company.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The list is the same as the one with the last mark.
    Same,
    /// A list.
    List {
        /// The jobs that could be read.
        openings: Vec<Opening>,
        /// Whether a job that is not here is really not open.
        is_complete: bool,
        /// The mark of the list.
        mark: Option<String>,
        /// The version of the reader that read it.
        reader: u32,
    },
    /// No list.
    Failed {
        /// Why.
        trouble: Trouble,
        /// When the site wants the next request.
        until: Option<Timestamp>,
    },
}

/// A company with its jobs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Followed {
    /// The company.
    pub company: Company,
    /// Its jobs that are open, or that may be.
    pub openings: Vec<Listed>,
}

/// After a site could not be reached, the app waits this long.
const PAUSE: SignedDuration = SignedDuration::from_hours(1);
/// Some systems answer an empty list for a company that they do not know now. A second one after this time proves it.
const SURE_WHEN_EMPTY: SignedDuration = SignedDuration::from_hours(12);
/// A job that is missing for this long goes away, also when the lists had something that the app could not read.
const SURE: SignedDuration = SignedDuration::from_hours(7 * 24);

impl Followed {
    /// The company and its jobs after an answer of its site.
    #[must_use]
    pub fn after(self, answer: Answer, now: &ZonedDateTime) -> Self {
        let moment = now.timestamp();
        let Self {
            mut company,
            openings: known,
        } = self;
        company.tried = Some(moment);
        company.trouble = None;
        company.next = Some(tomorrow(now));
        let openings = match answer {
            Answer::Same => {
                company.checked = Some(moment);
                known
            }
            Answer::List {
                openings,
                is_complete,
                mark,
                reader,
            } => {
                // Everything is new in the first list, so nothing is marked as new.
                if company.checked.is_none() {
                    company.seen = Some(moment);
                }
                company.checked = Some(moment);
                company.is_complete = is_complete;
                company.reader = reader;
                let sure = match (is_complete, openings.is_empty()) {
                    (true, false) => SignedDuration::ZERO,
                    (true, true) => SURE_WHEN_EMPTY,
                    (false, _) => SURE,
                };
                let next = merged(known, openings, moment, sure);
                // Without a mark the next answer is a whole list, which can prove that the missing jobs are closed.
                company.mark = mark.filter(|_| next.iter().all(|one| one.missing.is_none()));
                next
            }
            Answer::Failed { trouble, until } => {
                company.trouble = Some(trouble);
                match trouble {
                    Trouble::Unreachable => company.next = Some(later(moment, PAUSE)),
                    Trouble::Busy => {
                        company.next = Some(later(moment, PAUSE).max(until.unwrap_or(moment)));
                    }
                    Trouble::Gone | Trouble::Unreadable => {}
                }
                if trouble == Trouble::Gone {
                    company.mark = None;
                    merged(known, Vec::new(), moment, SURE)
                } else {
                    known
                }
            }
        };
        Self { company, openings }
    }

    /// Remembers that the person looks at its jobs. What was new stays new for the rest of the day. Gives whether
    /// there is something to remember.
    pub fn look(&mut self, now: &ZonedDateTime) -> bool {
        let day = |moment: Timestamp| moment.to_zoned_datetime(now.time_zone().clone()).date();
        let Some(shown) = self.company.shown else {
            self.company.shown = Some(now.timestamp());
            return true;
        };
        let is_other_day = day(shown) != now.date();
        if is_other_day {
            self.company.seen = self.company.seen.max(Some(shown));
        }
        let changes = is_other_day || self.openings.iter().any(|one| one.found > shown);
        if changes {
            self.company.shown = Some(now.timestamp());
        }
        changes
    }

    /// Whether the app found a job after the person last looked.
    #[must_use]
    pub fn is_new(&self, listed: &Listed) -> bool {
        self.company.seen.is_some_and(|seen| listed.found > seen)
    }
}

/// The jobs of a new list, each one once. Those that are missing in it stay for less time than what makes it sure that
/// they are closed.
fn merged(
    known: Vec<Listed>,
    openings: Vec<Opening>,
    now: Timestamp,
    sure: SignedDuration,
) -> Vec<Listed> {
    let mut known: BTreeMap<String, Listed> = known
        .into_iter()
        .map(|listed| (listed.opening.id.clone(), listed))
        .collect();
    let mut ids = BTreeSet::new();
    let mut next: Vec<Listed> = openings
        .into_iter()
        .filter(|opening| ids.insert(opening.id.clone()))
        .map(|opening| Listed {
            found: known.remove(&opening.id).map_or(now, |last| last.found),
            opening,
            missing: None,
        })
        .collect();
    if !sure.is_zero() {
        next.extend(known.into_values().filter_map(|last| {
            let missing = last.missing.unwrap_or(now);
            (now.duration_since(missing) < sure).then_some(Listed {
                missing: Some(missing),
                ..last
            })
        }));
    }
    next
}

fn later(now: Timestamp, wait: SignedDuration) -> Timestamp {
    now.saturating_add(wait).unwrap_or(now)
}

/// The start of the next day where the person is.
fn tomorrow(now: &ZonedDateTime) -> Timestamp {
    now.tomorrow()
        .and_then(|day| day.start_of_day())
        .map_or_else(
            |_| later(now.timestamp(), SignedDuration::from_hours(24)),
            |day| day.timestamp(),
        )
}

#[cfg(test)]
mod tests {
    use jiff::tz::{Offset, TimeZone};

    use super::*;

    fn at(text: &str) -> ZonedDateTime {
        let mexico = TimeZone::fixed(Offset::constant(-6));
        text.parse::<jiff::civil::DateTime>()
            .and_then(|moment| moment.to_zoned_datetime(mexico))
            .expect("a moment")
    }

    fn opening(id: &str) -> Opening {
        Opening {
            id: id.to_owned(),
            title: format!("Puesto {id}"),
            place: "Mérida".to_owned(),
            countries: BTreeSet::from(["MX".to_owned()]),
            is_remote: false,
            posted: None,
            closes: None,
            address: format!("https://empleos.example/{id}"),
        }
    }

    fn list(ids: &[&str], is_complete: bool) -> Answer {
        Answer::List {
            openings: ids.iter().map(|id| opening(id)).collect(),
            is_complete,
            mark: Some(ids.join("-")),
            reader: 1,
        }
    }

    fn failed(trouble: Trouble) -> Answer {
        Answer::Failed {
            trouble,
            until: None,
        }
    }

    /// A company with the jobs 1 and 2 on the morning of the first of December.
    fn company() -> Followed {
        let now = at("2026-12-01T09:00");
        Followed {
            company: Company::new(
                "lever/main/nube".into(),
                "Casa Nube".into(),
                now.timestamp(),
            ),
            openings: Vec::new(),
        }
        .after(list(&["1", "2"], true), &now)
    }

    /// The jobs, with a mark for the missing ones.
    fn ids(followed: &Followed) -> Vec<String> {
        followed
            .openings
            .iter()
            .map(|one| {
                let sign = if one.missing.is_some() { "?" } else { "" };
                format!("{}{sign}", one.opening.id)
            })
            .collect()
    }

    fn new(followed: &Followed) -> Vec<&str> {
        followed
            .openings
            .iter()
            .filter(|one| followed.is_new(one))
            .map(|one| one.opening.id.as_str())
            .collect()
    }

    #[test]
    fn nothing_is_new_in_the_first_list() {
        let first = company();
        assert_eq!(ids(&first), ["1", "2"]);
        assert!(new(&first).is_empty());
        let second = first.after(list(&["2", "3", "2"], true), &at("2026-12-02T09:00"));
        assert_eq!(ids(&second), ["2", "3"]);
        assert_eq!(new(&second), ["3"]);
    }

    #[test]
    fn a_job_that_changes_is_not_new() {
        let mut changed = opening("2");
        changed.title = "Otro nombre".into();
        let next = company().after(
            Answer::List {
                openings: vec![opening("1"), changed],
                is_complete: true,
                mark: None,
                reader: 1,
            },
            &at("2026-12-02T09:00"),
        );
        assert_eq!(next.openings[1].opening.title, "Otro nombre");
        assert!(new(&next).is_empty());
    }

    #[test]
    fn new_jobs_stay_new_until_the_next_day_of_looking() {
        let mut followed = company();
        followed.look(&at("2026-12-01T10:00"));
        let mut followed = followed.after(list(&["1", "2", "3"], true), &at("2026-12-02T09:00"));
        followed.look(&at("2026-12-02T10:00"));
        assert_eq!(new(&followed), ["3"]);
        followed.look(&at("2026-12-02T20:00"));
        assert_eq!(new(&followed), ["3"]);
        // This one comes after the last look, so the next look has to show it.
        let mut followed =
            followed.after(list(&["1", "2", "3", "4"], true), &at("2026-12-03T09:00"));
        assert_eq!(new(&followed), ["3", "4"]);
        followed.look(&at("2026-12-03T10:00"));
        assert_eq!(new(&followed), ["4"]);
    }

    #[test]
    fn one_empty_list_does_not_prove_that_the_jobs_are_closed() {
        let once = company().after(list(&[], true), &at("2026-12-02T09:00"));
        assert_eq!(ids(&once), ["1?", "2?"]);
        assert_eq!(
            once.company.mark, None,
            "the next answer must be a whole list"
        );
        let soon = once.clone().after(list(&[], true), &at("2026-12-02T09:05"));
        assert_eq!(ids(&soon), ["1?", "2?"]);
        let twice = soon.after(list(&[], true), &at("2026-12-03T09:00"));
        assert!(twice.openings.is_empty());
        let back = once.after(list(&["1", "2"], true), &at("2026-12-03T09:00"));
        assert_eq!(ids(&back), ["1", "2"]);
        assert!(new(&back).is_empty());
    }

    #[test]
    fn a_job_that_cannot_be_read_does_not_keep_the_closed_ones_forever() {
        let mut followed = company();
        for day in 2..=8 {
            followed = followed.after(list(&["1"], false), &at(&format!("2026-12-0{day}T09:00")));
            assert_eq!(ids(&followed), ["1", "2?"], "day {day}");
        }
        let last = followed.after(list(&["1"], false), &at("2026-12-09T09:00"));
        assert_eq!(ids(&last), ["1"]);
    }

    #[test]
    fn a_failure_keeps_the_jobs_and_the_day_of_the_last_list() {
        let first = company();
        let checked = first.company.checked;
        for trouble in [Trouble::Unreachable, Trouble::Busy, Trouble::Unreadable] {
            let next = first
                .clone()
                .after(failed(trouble), &at("2026-12-02T09:00"));
            assert_eq!(ids(&next), ["1", "2"]);
            assert_eq!(next.company.checked, checked);
            assert_eq!(next.company.trouble, Some(trouble));
        }
        let gone = first.after(failed(Trouble::Gone), &at("2026-12-02T09:00"));
        assert_eq!(ids(&gone), ["1?", "2?"]);
        let gone = gone.after(failed(Trouble::Gone), &at("2026-12-09T09:00"));
        assert!(gone.openings.is_empty());
    }

    #[test]
    fn a_site_is_asked_once_in_a_day() {
        let is_due =
            |followed: &Followed, text: &str| followed.company.is_due(at(text).timestamp());
        let first = company();
        assert!(!is_due(&first, "2026-12-01T23:59"));
        assert!(is_due(&first, "2026-12-02T00:00"));
        assert!(is_due(&first, "2026-11-20T09:00"), "the clock was wrong");

        let away = first
            .clone()
            .after(failed(Trouble::Unreachable), &at("2026-12-02T09:00"));
        assert!(!is_due(&away, "2026-12-02T09:59"));
        assert!(is_due(&away, "2026-12-02T10:00"));

        let busy = first.after(
            Answer::Failed {
                trouble: Trouble::Busy,
                until: Some(at("2026-12-04T09:00").timestamp()),
            },
            &at("2026-12-02T09:00"),
        );
        assert!(!is_due(&busy, "2026-12-03T09:00"));
        assert!(busy.company.has_to_wait(at("2026-12-03T09:00").timestamp()));
        assert!(is_due(&busy, "2026-12-04T09:00"));
    }

    #[test]
    fn the_same_list_is_a_good_check() {
        let away = company().after(failed(Trouble::Unreachable), &at("2026-12-02T09:00"));
        let next = away.after(Answer::Same, &at("2026-12-02T10:00"));
        assert_eq!(ids(&next), ["1", "2"]);
        assert_eq!(next.company.trouble, None);
        assert_eq!(
            next.company.checked,
            Some(at("2026-12-02T10:00").timestamp())
        );
        assert_eq!(next.company.mark.as_deref(), Some("1-2"));
    }
}
