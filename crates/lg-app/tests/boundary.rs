//! What the core and the interface say to each other. The tests of the interface read the same files, so a change of a
//! shape on one side fails on the other.

use lg_app::{App, Change, Dossier, JobChange, JobView, JobsView};
use serde_json::Value;

const VIEW: &str = include_str!("../../../fixtures/boundary/profile-view.json");
const CHANGES: &str = include_str!("../../../fixtures/boundary/changes.json");
const JOB_VIEW: &str = include_str!("../../../fixtures/boundary/job-view.json");
const JOBS_VIEW: &str = include_str!("../../../fixtures/boundary/jobs-view.json");
const JOB_CHANGES: &str = include_str!("../../../fixtures/boundary/job-changes.json");
/// A posting of an invented company. Its signs outside of the basic plane count twice in an interface.
const POSTING: &str = "🍳 Cocinera de línea\nEmpresa: Casa Nube\nUbicación: Puebla, Puebla\nSueldo: $12,000 a $14,000 mensuales\nContrato: Tiempo indeterminado\n\nRequisitos:\n- 2 años de experiencia en cocina 🔥 y repostería\n- Inglés básico\n\nDeseable:\n- Manejo de cámara fría\n";

#[tokio::test]
async fn the_interface_gets_the_profile_in_the_shape_that_it_knows() {
    let expected: Value = serde_json::from_str(VIEW).expect("a view");
    let dossier: Dossier = serde_json::from_value(expected["dossier"].clone()).expect("a dossier");
    let app = App::sample(&dossier, None).await.expect("an app");
    let view = serde_json::to_value(app.profile().await).expect("a view");
    assert_eq!(view, expected);
}

#[test]
fn the_interface_can_ask_for_every_change() {
    let expected: Value = serde_json::from_str(CHANGES).expect("a list");
    let changes: Vec<Change> = serde_json::from_str(CHANGES).expect("the changes");
    assert_eq!(serde_json::to_value(&changes).expect("a list"), expected);
}

#[test]
fn the_interface_can_ask_for_every_change_of_a_job() {
    let expected: Value = serde_json::from_str(JOB_CHANGES).expect("a list");
    let changes: Vec<JobChange> = serde_json::from_str(JOB_CHANGES).expect("the changes");
    assert_eq!(serde_json::to_value(&changes).expect("a list"), expected);
}

/// The job of [`POSTING`] after the person selected words in its text, with the name `j1`.
async fn views() -> (JobView, JobsView) {
    let app = App::temporary(None).await.expect("an app").at(
        "2026-03-10T09:00:00-06:00[America/Mexico_City]"
            .parse()
            .expect("a time"),
    );
    let id = app.add_job(POSTING).await.expect("a job").view.row.id;
    // The interface counts UTF-16 units, and each sign outside of the basic plane has two.
    let start = POSTING
        .encode_utf16()
        .collect::<Vec<_>>()
        .windows(10)
        .position(|units| String::from_utf16_lossy(units) == "repostería")
        .expect("the words");
    let select = JobChange::AddRequirement {
        id: "s1".to_owned(),
        start,
        end: start + 10,
    };
    let mut job = app
        .change_job(&id, &[select], None)
        .await
        .expect("a change");
    let mut jobs = app.jobs().await.expect("the jobs");
    "j1".clone_into(&mut job.row.id);
    "j1".clone_into(&mut jobs.jobs[0].id);
    (job, jobs)
}

#[tokio::test]
async fn the_interface_gets_a_job_in_the_shape_that_it_knows() {
    let (job, jobs) = views().await;
    let added = job.requirements.iter().find(|asked| asked.id == "s1");
    assert_eq!(added.map(|asked| asked.text.as_str()), Some("repostería"));
    let expected: Value = serde_json::from_str(JOB_VIEW).expect("a view");
    assert_eq!(serde_json::to_value(job).expect("a view"), expected);
    let expected: Value = serde_json::from_str(JOBS_VIEW).expect("a view");
    assert_eq!(serde_json::to_value(jobs).expect("a view"), expected);
}
