//! Whether two addresses are of one job.

use lg_core::text::comparable_address;
use lg_sources::net::Address;
use lg_sources::systems::link;

/// Steps below the page of a posting that belong to its form.
const STEPS: [&str; 17] = [
    "aplicar",
    "application",
    "apply",
    "apply-now",
    "applymanually",
    "applynow",
    "autofillwithresume",
    "form",
    "formulario",
    "new",
    "postulacion",
    "postular",
    "postularme",
    "postulate",
    "solicitar",
    "solicitud",
    "thanks",
];

/// Names of values that say which job a page shows.
const NAMES: [&str; 26] = [
    "ashby_jid",
    "currentjobid",
    "folio",
    "gh_jid",
    "id",
    "idempleo",
    "idoferta",
    "idvacante",
    "jid",
    "jk",
    "job",
    "job_id",
    "jobid",
    "jobreqid",
    "oferta",
    "offer",
    "opening",
    "position",
    "positionid",
    "posting",
    "req",
    "reqid",
    "requisition",
    "token",
    "vacancy",
    "vacante",
];

/// Names of values that only say where the person came from, or how the page looks.
const ORIGINS: [&str; 14] = [
    "fbclid",
    "from",
    "gclid",
    "gh_src",
    "lang",
    "language",
    "lever-origin",
    "lever-source",
    "locale",
    "ref",
    "referrer",
    "source",
    "src",
    "trk",
];
const ORIGIN_START: &str = "utm_";

/// An address in its parts.
struct Parts<'a> {
    /// The site and the path. Many pages write their path after a number sign.
    place: String,
    /// The values after the question mark that the place does not say already.
    values: Vec<(&'a str, &'a str)>,
}

/// Reads the names and the values of a query.
fn pairs(query: &str) -> impl Iterator<Item = (&str, &str)> {
    let pairs = query.split('&').filter(|pair| !pair.is_empty());
    pairs.map(|pair| pair.split_once('=').unwrap_or((pair, "")))
}

impl<'a> Parts<'a> {
    fn new(address: &'a str) -> Self {
        let (address, inner) = address.split_once('#').unwrap_or((address, ""));
        let (place, query) = address.split_once('?').unwrap_or((address, ""));
        let mut place = place.trim_end_matches('/').to_owned();
        let mut values: Vec<_> = pairs(query).collect();
        // Without one of these signs it is a place inside the page.
        if inner.starts_with(['/', '!']) {
            let (inner, query) = inner.split_once('?').unwrap_or((inner, ""));
            values.extend(pairs(query));
            for step in inner.split(['/', '!']).filter(|step| !step.is_empty()) {
                place.push('/');
                place.push_str(step);
            }
        }
        values
            .retain(|(_, value)| !value.is_empty() && !place.split('/').any(|step| step == *value));
        Self { place, values }
    }
}

/// Whether a known system gives both addresses to one job. It can have several sites for the same jobs.
fn is_one_of_a_system(job: &str, page: &str) -> bool {
    let linked = |address: &str| {
        let found = link(&Address::read(address).ok()?)?;
        Some((found.board, found.job?))
    };
    linked(page).is_some_and(|page| linked(job) == Some(page))
}

/// Whether the page of a form is of a saved job. The form is often one step below the posting. Nothing that says
/// another job may be left over, because the person would then fill the form with the wrong application.
pub(crate) fn is_same_job(job: &str, page: &str) -> bool {
    has_same_place(job, page) || is_one_of_a_system(job, page)
}

/// Whether the page is the one of the job or the form below it, for any site.
fn has_same_place(job: &str, page: &str) -> bool {
    let (job, page) = (comparable_address(job), comparable_address(page));
    if job.is_empty() {
        return false;
    }
    let (job, page) = (Parts::new(&job), Parts::new(&page));
    let is_origin = |name: &str| name.starts_with(ORIGIN_START) || ORIGINS.contains(&name);
    let has_number = |text: &str| text.contains(|sign: char| sign.is_ascii_digit());
    // When the path of the job has no number, a number with an unknown name can be the one of another job.
    let is_named = job
        .place
        .split_once('/')
        .is_some_and(|(_, path)| has_number(path));
    let is_of_another = |name: &str, value: &str| {
        NAMES.contains(&name) || (!is_named && !is_origin(name) && has_number(value))
    };
    let mut own = job.values.iter().filter(|(name, _)| !is_origin(name));
    let mut others = page.values.iter();
    own.all(|value| page.values.contains(value))
        && others.all(|value| job.values.contains(value) || !is_of_another(value.0, value.1))
        && page.place.strip_prefix(&job.place).is_some_and(|rest| {
            rest.is_empty()
                || (rest.starts_with('/')
                    && job.place.contains('/')
                    && rest[1..].split('/').all(|step| STEPS.contains(&step)))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const JOB: &str = "https://jobs.example.com/nube/42";

    #[test]
    fn a_form_is_of_the_job_when_nothing_says_another_one() {
        for (job, page) in [
            (JOB, "https://jobs.example.com/nube/42/"),
            (JOB, "https://www.jobs.example.com/nube/42/apply"),
            (JOB, "https://jobs.example.com/nube/42/Apply/applyManually/"),
            (JOB, "https://jobs.example.com/nube/42?ref=a#form"),
            (JOB, "https://jobs.example.com/nube/42/?gh_jid=42"),
            (JOB, "https://jobs.example.com/nube/42#/apply"),
            (
                "https://jobs.example.com/nube/42?gh_jid=42&utm_source=x",
                "https://jobs.example.com/nube/42/application",
            ),
            (
                "https://example.com/careers?job=1",
                "https://example.com/careers?source=board&job=1",
            ),
            (
                "https://example.com/careers#/jobs/1",
                "https://example.com/careers/#/jobs/1/apply",
            ),
            (
                "https://boards.greenhouse.io/nube/jobs/42",
                "https://job-boards.greenhouse.io/nube/jobs/42?gh_src=a",
            ),
            (
                "https://job-boards.greenhouse.io/nube/jobs/42",
                "https://boards.greenhouse.io/embed/job_app?for=nube&token=42",
            ),
        ] {
            assert!(is_same_job(job, page), "{job} {page}");
        }
    }

    #[test]
    fn another_job_of_the_same_site_is_another_job() {
        for (job, page) in [
            (JOB, "https://jobs.example.com/nube/421"),
            (JOB, "https://jobs.example.com/nube/42/43"),
            (JOB, "https://jobs.example.com/nube"),
            (JOB, "https://other.example.com/nube/42"),
            (JOB, "https://jobs.example.com/nube/42?job=43"),
            (
                "https://boards.greenhouse.io/nube/jobs/42",
                "https://job-boards.greenhouse.io/nube/jobs/43",
            ),
            (
                "https://boards.greenhouse.io/nube/jobs/42",
                "https://job-boards.greenhouse.io/other/jobs/42",
            ),
            (
                "https://example.com/careers",
                "https://example.com/careers/baker",
            ),
            (
                "https://example.com/careers",
                "https://example.com/careers?gh_jid=2",
            ),
            (
                "https://example.com/careers",
                "https://example.com/careers?opening=2",
            ),
            (
                "https://example.com/careers",
                "https://example.com/careers#/jobs/2",
            ),
            (
                "https://example.com/careers#/jobs/1",
                "https://example.com/careers#/jobs/2",
            ),
            (
                "https://example.com/careers#!/jobs?id=1",
                "https://example.com/careers#!/jobs?id=2",
            ),
            (
                "https://example.com/careers?job=1",
                "https://example.com/careers?job=2",
            ),
            (
                "https://example.com/careers?p=1",
                "https://example.com/careers",
            ),
            ("https://example.com", "https://example.com/apply"),
            ("", ""),
        ] {
            assert!(!is_same_job(job, page), "{job} {page}");
        }
    }
}
