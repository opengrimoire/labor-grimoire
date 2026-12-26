//! What the core and the interface say to each other. The tests of the interface read the same files, so a change of a
//! shape on one side fails on the other.

use lg_ai::{Kind, Task};
use lg_app::{
    About, App, BackupProblem, BackupView, Browser, BrowserState, BrowserView, Change,
    CompanyOffer, CompanyRow, CvView, Dossier, ExtensionView, Failure, FindView, FormData,
    FoundJob, Happened, Help, HelpAsk, HelpMark, HelpProblem, HelpStep, Id, JobChange, JobFilter,
    JobView, JobsView, JournalChange, KeyPlace, Language, Left, LetterChange, LibraryChange,
    LinkProblem, LinkedJob, LocalCompanies, ModelView, NewAnswer, NewServer, NewTruth, OpeningRow,
    Proposal, Reader, Remind, RemoteRow, RemoteSearch, RemoteView, Reply, ServerInfo,
    ServerProblem, ServerStep, ServerView, Setting, Spot, Target,
};
use lg_core::letter::Place;
use lg_core::life::{Action, Failed, Outcome, Shown};
use lg_core::opening::Trouble;
use lg_document::image::Area;
use lg_jobs::plan::Decision;
use lg_jobs::warning::{Region, Sign};
use lg_sources::net::model::{Dialect, ModelError};
use serde_json::{Value, json};

const VIEW: &str = include_str!("../../../fixtures/boundary/profile-view.json");
const CHANGES: &str = include_str!("../../../fixtures/boundary/changes.json");
const JOB_VIEW: &str = include_str!("../../../fixtures/boundary/job-view.json");
const JOBS_VIEW: &str = include_str!("../../../fixtures/boundary/jobs-view.json");
const JOB_CHANGES: &str = include_str!("../../../fixtures/boundary/job-changes.json");
const CV_VIEW: &str = include_str!("../../../fixtures/boundary/cv-view.json");
const ANSWERS: &str = include_str!("../../../fixtures/boundary/new-answers.json");
const SIGNS: &str = include_str!("../../../fixtures/boundary/signs.json");
const HAPPENED: &str = include_str!("../../../fixtures/boundary/happened.json");
const REMINDS: &str = include_str!("../../../fixtures/boundary/reminds.json");
const SENT_VIEW: &str = include_str!("../../../fixtures/boundary/sent-view.json");
const JOURNAL_VIEW: &str = include_str!("../../../fixtures/boundary/journal-view.json");
const JOURNAL_CHANGES: &str = include_str!("../../../fixtures/boundary/journal-changes.json");
const LIFE: &str = include_str!("../../../fixtures/boundary/life.json");
const SHEET_VIEW: &str = include_str!("../../../fixtures/boundary/sheet-view.json");
const TODAY_VIEW: &str = include_str!("../../../fixtures/boundary/today-view.json");
const LIBRARY_VIEW: &str = include_str!("../../../fixtures/boundary/library-view.json");
const REPLIES: &str = include_str!("../../../fixtures/boundary/replies.json");
const LIBRARY_CHANGES: &str = include_str!("../../../fixtures/boundary/library-changes.json");
const LETTER_VIEW: &str = include_str!("../../../fixtures/boundary/letter-view.json");
const LETTER_CHANGES: &str = include_str!("../../../fixtures/boundary/letter-changes.json");
const FILES_VIEW: &str = include_str!("../../../fixtures/boundary/files-view.json");
const EXTENSION_VIEW: &str = include_str!("../../../fixtures/boundary/extension-view.json");
const EXTENSIONS: &str = include_str!("../../../fixtures/boundary/extensions.json");
const HELP: &str = include_str!("../../../fixtures/boundary/help.json");
const SERVER: &str = include_str!("../../../fixtures/boundary/server.json");
const SETTINGS: &str = include_str!("../../../fixtures/boundary/settings.json");
const LINKED_JOBS: &str = include_str!("../../../fixtures/boundary/linked-jobs.json");
const FIND_VIEW: &str = include_str!("../../../fixtures/boundary/find-view.json");
const REMOTE_VIEW: &str = include_str!("../../../fixtures/boundary/remote-view.json");
/// A posting of an invented company. Its signs outside of the basic plane count twice in an interface.
const POSTING: &str = "🍳 Cocinera de línea\nEmpresa: Casa Nube\nUbicación: Puebla, Puebla\nSueldo: $12,000 a $14,000 mensuales\nContrato: Tiempo indeterminado\n\nRequisitos:\n- 2 años de experiencia en cocina 🔥 y repostería\n- Inglés básico\n\nDeseable:\n- Manejo de cámara fría\n\nEdad de 22 a 45 años. Pagar $350 por el examen médico. CV a rh@casanube.example.mx.\n";
/// It asks for things that the person has, has in part and does not have.
const CV_POSTING: &str =
    "Recepcionista\n\nRequisitos:\n- Manejo de Excel\n- Licencia de conducir\n- Soldadura\n";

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

#[test]
fn the_interface_knows_every_sign_and_region() {
    let scams = [Sign::Fee, Sign::MoveMoney, Sign::BankData, Sign::EasyMoney];
    let limits = [
        Sign::Age,
        Sign::Gender,
        Sign::MaritalStatus,
        Sign::Pregnancy,
        Sign::Health,
        Sign::Religion,
        Sign::Origin,
    ];
    assert!(scams.iter().all(|sign| sign.is_of_scams()));
    assert!(limits.iter().all(|sign| !sign.is_of_scams()));
    let expected: Value = serde_json::from_str(SIGNS).expect("a list");
    let known = json!({ "scams": scams, "limits": limits, "regions": [Region::Mexico] });
    assert_eq!(known, expected);
}

#[test]
fn the_interface_can_tell_everything_that_happens_to_an_application() {
    let expected: Value = serde_json::from_str(HAPPENED).expect("a list");
    let read: Vec<Happened> = serde_json::from_str(HAPPENED).expect("the events");
    assert_eq!(serde_json::to_value(&read).expect("a list"), expected);
}

#[test]
fn the_interface_can_choose_every_reminder() {
    let expected: Value = serde_json::from_str(REMINDS).expect("a list");
    let read: Vec<Remind> = serde_json::from_str(REMINDS).expect("the reminders");
    assert_eq!(serde_json::to_value(&read).expect("a list"), expected);
}

#[test]
fn the_interface_knows_every_state_failure_and_end_of_an_application() {
    let expected: Value = serde_json::from_str(LIFE).expect("the names");
    let known = json!({
        "states": [
            Shown::NeedsYou, Shown::Ready, Shown::Preparing, Shown::Saved, Shown::Talking, Shown::Sent, Shown::Closed,
        ],
        "actions": [Action::Prepare, Action::Send, Action::Talk, Action::Close, Action::Back],
        "failures": [Failed::Signs, Failed::Document, Failed::Full, Failed::File],
        "outcomes": [
            Outcome::OfferAccepted, Outcome::OfferDeclined, Outcome::Rejected, Outcome::Withdrawn, Outcome::NoAnswer,
        ],
    });
    assert_eq!(known, expected);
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
    let day = Some("2026-03-09".parse().expect("a day"));
    app.happen(&[id], Happened::Send { on: day })
        .await
        .expect("an application");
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
    let view = serde_json::to_value(job).expect("a view");
    assert_eq!(view, expected, "the view is now {view}");
    let expected: Value = serde_json::from_str(JOBS_VIEW).expect("a view");
    assert_eq!(serde_json::to_value(jobs).expect("a view"), expected);
}

/// A CV with every kind of answer, without what depends on the fonts.
async fn cv() -> CvView {
    let expected: Value = serde_json::from_str(VIEW).expect("a view");
    let dossier: Dossier = serde_json::from_value(expected["dossier"].clone()).expect("a dossier");
    let app = App::sample(&dossier, None).await.expect("an app").at(
        "2026-03-10T09:00:00-06:00[America/Mexico_City]"
            .parse()
            .expect("a time"),
    );
    let id = app.add_job(CV_POSTING).await.expect("a job").view.row.id;
    let decide = |id: &str, decision| JobChange::Decide {
        id: id.to_owned(),
        decision,
    };
    let changes = [
        decide("s1", Decision::Keep),
        decide("k1", Decision::LeaveOut),
    ];
    app.change_job(&id, &changes, None).await.expect("a change");
    let mut view = app.cv_view(&id).await.expect("a CV");
    "r1".clone_into(&mut view.revision);
    for page in &mut view.pages {
        assert!(page.svg.starts_with("<svg"));
        "<svg/>".clone_into(&mut page.svg);
        page.height = page.height.round();
        page.places.truncate(1);
        page.places[0].areas = vec![Area {
            x: 54.5,
            y: 60.0,
            width: 120.25,
            height: 12.0,
        }];
    }
    view
}

#[tokio::test]
async fn the_interface_gets_a_cv_in_the_shape_that_it_knows() {
    let view = serde_json::to_value(cv().await).expect("a view");
    let expected: Value = serde_json::from_str(CV_VIEW).expect("a view");
    assert_eq!(view, expected, "the view is now {view}");
}

#[test]
fn the_interface_writes_the_answer_to_a_requirement() {
    let expected: Value = serde_json::from_str(ANSWERS).expect("a list");
    let read: Vec<NewAnswer> = serde_json::from_str(ANSWERS).expect("the answers");
    assert_eq!(serde_json::to_value(&read).expect("a list"), expected);
}

#[test]
fn the_interface_can_answer_a_question_and_change_a_saved_answer() {
    let expected: Value = serde_json::from_str(REPLIES).expect("a list");
    let read: Vec<Reply> = serde_json::from_str(REPLIES).expect("the replies");
    assert_eq!(serde_json::to_value(&read).expect("a list"), expected);
    let expected: Value = serde_json::from_str(LIBRARY_CHANGES).expect("a list");
    let read: Vec<LibraryChange> = serde_json::from_str(LIBRARY_CHANGES).expect("the changes");
    assert_eq!(serde_json::to_value(&read).expect("a list"), expected);
}

#[test]
fn the_interface_can_ask_for_every_change_of_a_letter() {
    let expected: Value = serde_json::from_str(LETTER_CHANGES).expect("a list");
    let read: Vec<LetterChange> = serde_json::from_str(LETTER_CHANGES).expect("the changes");
    assert_eq!(serde_json::to_value(&read).expect("a list"), expected);
}

#[tokio::test]
async fn the_interface_can_ask_for_every_change_of_the_notes_and_reads_them() {
    let expected: Value = serde_json::from_str(JOURNAL_CHANGES).expect("a list");
    let mut changes: Vec<JournalChange> = serde_json::from_str(JOURNAL_CHANGES).expect("changes");
    assert_eq!(serde_json::to_value(&changes).expect("a list"), expected);

    // The last change takes the contact away again.
    changes.pop();
    let app = App::sample(&Dossier::default(), None)
        .await
        .expect("an app");
    let id = app.add_job(POSTING).await.expect("a job").view.row.id;
    for change in changes {
        app.change_journal(&id, change, None)
            .await
            .expect("a change");
    }
    let view = serde_json::to_value(app.journal(&id).await.expect("the notes")).expect("a view");
    let expected: Value = serde_json::from_str(JOURNAL_VIEW).expect("a view");
    assert_eq!(view, expected, "the view is now {view:#}");
}

/// The questions of a page, one for each thing that can happen with a field.
const PAGE: &str = r#"{ "from": "page", "questions": [
    { "label": "Correo electrónico", "input": "text" },
    { "label": "Apellidos", "input": "text", "section": "Tus datos" },
    { "label": "Pretensión salarial", "input": "text" },
    { "label": "¿Cuándo puedes empezar?", "input": "text" },
    { "label": "Modalidad de trabajo", "input": "choice", "options": ["Remoto", "Presencial"] },
    { "label": "Fecha de nacimiento", "input": "date" },
    { "label": "¿Qué te gusta de las nubes?", "description": "Con tus palabras", "input": "long_text", "is_required": false },
    { "label": "Currículum", "input": "file" }
] }"#;

/// Gives a name that does not change to everything that the app named by chance.
fn named(mut view: Value, names: &[(&str, &str)]) -> Value {
    let mut text = view.to_string();
    for (chance, name) in names {
        text = text.replace(chance, name);
    }
    view = serde_json::from_str(&text).expect("a view");
    view
}

#[tokio::test]
async fn the_interface_gets_the_questions_in_the_shape_that_it_knows() {
    let expected: Value = serde_json::from_str(VIEW).expect("a view");
    let dossier: Dossier = serde_json::from_value(expected["dossier"].clone()).expect("a dossier");
    let reader = env!("CARGO_BIN_EXE_lg-reader").into();
    let app = App::sample(&dossier, None)
        .await
        .expect("an app")
        .reading_with(Reader::new(reader))
        .at("2026-03-10T09:00:00-06:00[America/Mexico_City]"
            .parse()
            .expect("a time"));
    let id = app.add_job(POSTING).await.expect("a job").view.row.id;
    let form: FormData = serde_json::from_str(PAGE).expect("a form");
    let fields = app.receive_form(&id, form).await.expect("a sheet").fields;
    let answer = Reply::Write {
        value: serde_json::from_value(json!({
            "is": "salary", "cents": 1_400_000, "currency": "MXN", "period": "month", "basis": "net",
        }))
        .expect("a salary"),
        here: false,
    };
    let target = Target {
        job: id.clone(),
        key: fields[2].asked.key.clone(),
    };
    app.reply(&[target], &answer, None).await.expect("a reply");
    app.happen(std::slice::from_ref(&id), Happened::Prepare)
        .await
        .expect("a start");
    let work = tokio::spawn({
        let app = app.clone();
        async move { app.work(|error| panic!("{error}")).await }
    });
    app.progress(0).await.expect("the end");
    work.abort();

    // The letter can have a fact only after the person confirmed it.
    let confirm = json!([{ "change": "confirm", "ids": ["e1", "f1", "f2"] }]);
    let confirm: Vec<Change> = serde_json::from_value(confirm).expect("a change");
    app.change(&confirm, None).await.expect("two facts");
    // One paragraph is in the letter, and the other one is an offer.
    for text in [
        "Cocino desde los quince años.",
        "Me gusta el orden en la cocina.",
    ] {
        let change = LibraryChange::AddParagraph {
            place: Place::Opening,
            language: Language::Es,
            text: text.to_owned(),
        };
        app.change_library(change, Language::Es, None)
            .await
            .expect("a paragraph");
    }
    let library = app.library(Language::Es).await;
    let write = |place, text: &str| LetterChange::Write {
        place,
        text: text.to_owned(),
    };
    app.change_letter(&id, write(Place::Greeting, "Hola, Casa Nube:"), None)
        .await
        .expect("a letter");
    let begun = app.today().await.expect("a view");
    app.change_letter(&id, LetterChange::AddFact { id: "f1".into() }, None)
        .await
        .expect("a letter");
    let letter = app
        .change_letter(&id, write(Place::Why, "Vivo cerca."), None)
        .await
        .expect("a letter");
    let names = [
        (id.as_str(), "j1"),
        (library.answers[0].saved.id.as_str(), "a1"),
        (library.paragraphs[0].id.as_str(), "p2"),
        (library.paragraphs[1].id.as_str(), "p1"),
    ];
    let view = |view: Value| named(view, &names);
    let sheet = view(serde_json::to_value(app.sheet(&id).await.expect("a sheet")).expect("a view"));
    let waiting = view(serde_json::to_value(&begun).expect("a view"));
    let letter = view(serde_json::to_value(&letter).expect("a view"));
    let library = view(serde_json::to_value(&library).expect("a view"));
    let files = app.files(&id, |error| panic!("{error}")).await;
    let files = view(serde_json::to_value(files.expect("the files")).expect("a view"));
    app.happen(std::slice::from_ref(&id), Happened::Send { on: None })
        .await
        .expect("an application");
    let sent = app.sent(&id).await.expect("what was sent");
    let sent = serde_json::to_value(sent).expect("a view");
    for (view, expected) in [
        (sheet, SHEET_VIEW),
        (waiting, TODAY_VIEW),
        (library, LIBRARY_VIEW),
        (letter, LETTER_VIEW),
        (files, FILES_VIEW),
        (sent, SENT_VIEW),
    ] {
        let expected: Value = serde_json::from_str(expected).expect("a view");
        assert_eq!(view, expected, "the view is now {view}");
    }
}

#[test]
fn the_interface_gets_the_browsers_in_the_shape_that_it_knows() {
    let expected: Value = serde_json::from_str(EXTENSION_VIEW).expect("a view");
    let of = |browser, state| BrowserView { browser, state };
    let view = ExtensionView {
        folder: Some("/home/ana/.local/share/labor/extension/labor-grimoire".into()),
        browsers: vec![
            of(
                Browser::Chrome,
                BrowserState::Seen {
                    on: "2026-03-10".parse().expect("a day"),
                },
            ),
            of(Browser::Chromium, BrowserState::Apart),
            of(Browser::Brave, BrowserState::Ready),
            of(Browser::Edge, BrowserState::Failed),
            of(Browser::Edge, BrowserState::Found),
        ],
    };
    assert_eq!(serde_json::to_value(view).expect("a value"), expected);
}

#[test]
fn the_extension_knows_the_hosts_the_browsers_and_every_answer() {
    let expected: Value = serde_json::from_str(EXTENSIONS).expect("a file");
    assert_eq!(expected["version"], lg_host::VERSION);
    let [released, developed] = [lg_host::RELEASE, lg_host::DEVELOPMENT];
    assert_eq!(
        expected["hosts"],
        json!({ released.id: released.host, developed.id: developed.host })
    );
    let browsers = [
        Browser::Chrome,
        Browser::Chromium,
        Browser::Brave,
        Browser::Edge,
    ];
    assert_eq!(
        expected["browsers"],
        serde_json::to_value(browsers).expect("names")
    );
    let answers: Vec<lg_host::Answer> =
        serde_json::from_value(expected["answers"].clone()).expect("answers");
    assert_eq!(
        serde_json::to_value(answers).expect("a value"),
        expected["answers"]
    );
}

#[test]
fn the_interface_reads_what_a_link_gives_and_why_it_gives_nothing() {
    let expected: Value = serde_json::from_str(LINKED_JOBS).expect("a file");
    let job: FoundJob = serde_json::from_value(expected["links"][1]["job"].clone()).expect("a job");
    let links = [
        json!(LinkedJob::Known {
            id: serde_json::from_value(json!("j1")).expect("a name"),
        }),
        json!(LinkedJob::Found { job }),
    ];
    let problems = [
        LinkProblem::Address,
        LinkProblem::Forbidden {
            site: "LinkedIn".into(),
        },
        LinkProblem::Gone,
        LinkProblem::Unreadable,
        LinkProblem::Busy,
        LinkProblem::Unreachable,
    ];
    assert_eq!(
        json!({ "links": links, "problems": problems.map(Failure::Link) }),
        expected
    );
}

#[test]
fn the_interface_gets_the_found_jobs_in_the_shape_that_it_knows() {
    let expected: Value = serde_json::from_str(FIND_VIEW).expect("a file");
    let filters: Vec<JobFilter> =
        serde_json::from_value(expected["filters"].clone()).expect("filters");
    assert_eq!(filters.len(), 2);
    assert_eq!(filters[1].country.as_deref(), Some("MX"));
    let board = "greenhouse/main/casanube";
    let address = "https://job-boards.greenhouse.io/casanube";
    let offer = CompanyOffer {
        board: board.into(),
        name: "Casa Nube".into(),
        system: "Greenhouse",
        address: address.into(),
        is_followed: false,
        is_local: true,
    };
    let local = LocalCompanies {
        seen: "2026-03-01",
        count: 12,
        companies: vec![offer.clone()],
    };
    let moment = |text: &str| Some(text.parse().expect("a moment"));
    let bakery = CompanyRow {
        board: board.into(),
        name: "Casa Nube".into(),
        system: "Greenhouse",
        address: address.into(),
        checked: moment("2026-03-10T15:00:00Z"),
        trouble: None,
        waits: None,
        jobs: 2,
        new: 1,
    };
    let ovens = CompanyRow {
        board: "lever/main/hornos".into(),
        name: "Hornos".into(),
        system: "Lever",
        address: "https://jobs.lever.co/hornos".into(),
        checked: None,
        trouble: Some(Trouble::Busy),
        waits: moment("2026-03-10T16:00:00Z"),
        jobs: 0,
        new: 0,
    };
    let baker = OpeningRow {
        board: board.into(),
        id: "7".into(),
        company: "Casa Nube".into(),
        title: "Panadera".into(),
        place: "Puebla, México".into(),
        countries: ["MX".to_owned()].into(),
        is_remote: false,
        posted: Some("2026-03-09".parse().expect("a day")),
        found: "2026-03-10".parse().expect("a day"),
        closes: Some("2026-04-01".parse().expect("a day")),
        address: "https://casanube.example.mx/vacantes?gh_jid=7".into(),
        is_new: true,
        is_missing: false,
        job: Some("j1".into()),
    };
    let driver = OpeningRow {
        id: "8".into(),
        title: "Repartidor".into(),
        place: String::new(),
        countries: [].into(),
        is_remote: true,
        posted: None,
        found: "2026-03-08".parse().expect("a day"),
        closes: None,
        address: "https://casanube.example.mx/vacantes?gh_jid=8".into(),
        is_new: false,
        is_missing: true,
        job: None,
        ..baker.clone()
    };
    let view = FindView {
        companies: vec![bakery, ovens],
        openings: vec![baker, driver],
        count: 4,
        unknown: 1,
        countries: ["MX".to_owned(), "US".to_owned()].into(),
    };
    let troubles = [
        Trouble::Unreachable,
        Trouble::Busy,
        Trouble::Gone,
        Trouble::Unreadable,
    ];
    assert_eq!(
        json!({
            "filters": expected["filters"],
            "offer": offer,
            "local": local,
            "view": view,
            "troubles": troubles,
        }),
        expected
    );
}

#[test]
fn the_interface_gets_the_remote_jobs_in_the_shape_that_it_knows() {
    let expected: Value = serde_json::from_str(REMOTE_VIEW).expect("a file");
    let search: RemoteSearch = serde_json::from_value(expected["search"].clone()).expect("words");
    assert_eq!((search.country.as_deref(), search.page), (Some("MX"), 1));
    let support = RemoteRow {
        title: "Agente de soporte".into(),
        company: "Casa Nube".into(),
        salary: "20000 a 25000 MXN al mes".into(),
        countries: ["AR".to_owned(), "MX".to_owned()].into(),
        others: 1,
        posted: Some("2026-03-10".parse().expect("a day")),
        address: "https://himalayas.app/companies/casa-nube/jobs/agente-de-soporte".into(),
        job: Some("j1".into()),
    };
    let editor = RemoteRow {
        title: "Editor".into(),
        company: "Hornos del Sur".into(),
        salary: String::new(),
        countries: std::collections::BTreeSet::new(),
        others: 0,
        posted: None,
        address: "https://himalayas.app/companies/hornos-del-sur/jobs/editor".into(),
        job: None,
    };
    let view = RemoteView {
        jobs: vec![support, editor],
        is_last: false,
    };
    assert_eq!(json!(view), expected["view"]);
}

#[test]
fn the_interface_can_ask_for_help_and_reads_every_proposal_and_problem() {
    let expected: Value = serde_json::from_str(HELP).expect("a file");
    let asks: Vec<HelpAsk> = serde_json::from_value(expected["asks"].clone()).expect("the asks");
    let truths: Vec<NewTruth> =
        serde_json::from_value(expected["truths"].clone()).expect("the truths");
    let id = |id: &str| -> Id { id.into() };
    let mark = |start, end, kind| HelpMark { start, end, kind };
    let proposal = |spot, before: &str, after: &str, marks: Vec<HelpMark>, facts| Proposal {
        spot,
        before: before.to_owned(),
        after: after.to_owned(),
        marks,
        facts,
    };
    let requirement = Spot::Requirement {
        start: 3,
        end: 9,
        required: true,
    };
    let cv = Spot::Cv {
        entries: 2,
        facts: 9,
        unplaced: 1,
    };
    let proposals = [
        proposal(
            Spot::Fact {
                id: id("f1"),
                language: Language::Es,
            },
            "Preparé platillos",
            "Preparé 80 platillos",
            vec![mark(8, 10, Kind::Number)],
            vec![id("f1")],
        ),
        proposal(
            Spot::Letter {
                place: Place::Opening,
            },
            "",
            "Hola",
            vec![],
            vec![],
        ),
        proposal(
            Spot::Answer { key: "q1".into() },
            "",
            "Hola",
            [
                Kind::Date,
                Kind::Name,
                Kind::Title,
                Kind::Level,
                Kind::Stronger,
                Kind::Personal,
            ]
            .map(|kind| mark(0, 4, kind))
            .into(),
            vec![],
        ),
        proposal(requirement, "", "Inglés", vec![], vec![]),
        proposal(cv, "", "", vec![], vec![]),
    ];
    let problems = [
        HelpProblem::Off,
        HelpProblem::Gone,
        HelpProblem::Old,
        HelpProblem::NoFacts,
        HelpProblem::NotForHelp,
        HelpProblem::Empty,
        HelpProblem::TooLong,
        HelpProblem::NoObject,
        HelpProblem::Unfinished,
        HelpProblem::OtherRequest,
        HelpProblem::WrongForm,
        HelpProblem::Nothing,
        HelpProblem::NotEnough,
    ];
    let view = json!({
        "asks": asks,
        "truths": truths,
        "help": Help { id: id("h1"), task: Task::Reword, text: "…".into(), is_cut: false },
        "proposals": proposals,
        "step": HelpStep { marks: vec![mark(0, 4, Kind::Name)], moved: None },
        "problems": problems.map(Failure::Help),
    });
    assert_eq!(view, expected, "the view is now {view}");
}

#[test]
fn the_interface_can_connect_a_server_and_reads_every_state_and_problem() {
    let expected: Value = serde_json::from_str(SERVER).expect("a file");
    let new: NewServer = serde_json::from_value(expected["new"].clone()).expect("a new server");
    assert_eq!(
        (new.dialect, new.address.as_str(), new.key.as_str()),
        (Dialect::Compatible, "http://localhost:11434", "")
    );
    let home = ServerInfo {
        dialect: Dialect::Compatible,
        address: "http://localhost:11434/v1".into(),
        host: "localhost:11434".into(),
        key: KeyPlace::None,
    };
    let away = |key| ServerInfo {
        dialect: Dialect::Anthropic,
        address: "https://models.example/v1".into(),
        host: "models.example".into(),
        key,
    };
    let views = [
        ServerView::None,
        ServerView::NoModel { server: home },
        ServerView::Ready {
            server: away(KeyPlace::System),
            model: ModelView {
                id: "good".into(),
                name: "Good".into(),
            },
        },
        ServerView::KeyMissing {
            server: away(KeyPlace::Memory),
        },
    ];
    let of_the_app = [
        ServerProblem::NoServer,
        ServerProblem::NoModel,
        ServerProblem::KeyGone,
        ServerProblem::KeyLocked,
        ServerProblem::Stopped,
        ServerProblem::QuestionCut,
    ];
    let of_the_server = [
        ModelError::Address,
        ModelError::NotSafe,
        ModelError::NoKey,
        ModelError::Key,
        ModelError::Credit,
        ModelError::NotFound,
        ModelError::Busy,
        ModelError::TooLong,
        ModelError::Cut,
        ModelError::Declined,
        ModelError::TooLarge,
        ModelError::TooSlow,
        ModelError::Unreadable,
        ModelError::Unreachable,
        ModelError::Refused { status: 418 },
    ]
    .map(ServerProblem::Model);
    let problems: Vec<Failure> = of_the_app
        .into_iter()
        .chain(of_the_server)
        .map(Failure::Server)
        .collect();
    let view = json!({
        "new": expected["new"],
        "views": views,
        "step": ServerStep { server: ServerView::None, is_key_left: true },
        "problems": problems,
    });
    assert_eq!(view, expected, "the view is now {view}");
}

#[tokio::test]
async fn the_interface_can_store_every_choice_and_reads_what_happens_with_all_data() {
    let expected: Value = serde_json::from_str(SETTINGS).expect("a file");
    let app = App::sample(&Dossier::default(), None)
        .await
        .expect("an app");
    let choices: Vec<Setting> =
        serde_json::from_value(expected["choices"].clone()).expect("the choices");
    for choice in choices {
        app.save_setting(choice).await.expect("a stored choice");
    }
    let problems = [
        BackupProblem::Damaged,
        BackupProblem::Newer,
        BackupProblem::TooLarge,
        BackupProblem::Unreadable,
        BackupProblem::Inside,
        BackupProblem::NotChosen,
    ]
    .map(Failure::Backup);
    let seen = json!({
        "choices": expected["choices"],
        "preferences": app.preferences().await.expect("the choices"),
        "about": About {
            version: "0.1.0".into(),
            code: "https://code.example/app".into(),
            companies: vec!["api.example".into(), "company.jobs.example".into()],
            search: vec!["search.example".into()],
        },
        "backup": BackupView {
            name: "Ana Torres".into(),
            jobs: 3,
        },
        "left": [Left::Traces, Left::Documents, Left::Key, Left::Extension],
        "problems": problems,
    });
    assert_eq!(seen, expected);
}
