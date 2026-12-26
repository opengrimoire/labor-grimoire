//! One person looks for work, from an empty home to applications that were sent. `pnpm run scenario` prints one line for
//! each check. The person, the jobs, the forms and the answers of an AI are invented, and nothing here uses a network. The
//! first run has no AI at all. The second one copies a text and pastes an answer.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Display;
use std::path::Path;
use std::process::ExitCode;

use common::{confirm_everything, details, empty_home, one_profile, people, reader};
use jiff::civil::date;
use jiff::tz::TimeZone;
use lg_app::{
    App, AppError, Change, FileKind, FormData, Happened, Help, HelpAsk, HelpProblem, LetterChange,
    Moved, PartFrom, Reply, Setting, Waiting,
};
use lg_core::dossier::{Detail, Dossier};
use lg_core::language::Language;
use lg_core::letter::Place;
use lg_core::life::{Outcome, Shown};
use lg_core::profile::{Confirmed, Id, Profile};
use lg_core::text::comparable;
use lg_document::compose::{Content, compose};
use lg_document::model;
use lg_document::{docx, pdf};
use lg_forms::answer::{Basis, Period, Value};
use lg_forms::form::Source;
use lg_forms::kind::{Asks, Input, Kind, Question};
use lg_forms::plan::State;

const PERSON: &str = "daniela-ortiz";

/// Jobs that this person would look at. Three are in English and three in Spanish.
const JOBS: [&str; 6] = [
    include_str!("../../../fixtures/jobs/daniela-ortiz-2.txt"),
    include_str!("../../../fixtures/jobs/daniela-ortiz-1.txt"),
    "Accounts Payable Lead\nCopperline Foods Mexico\nQuerétaro, Mexico\n\nRequirements:\n\
     - 3 years in accounts payable, with supplier invoices in SAP\n- Weekly payment runs in several currencies\n\
     - Travel expenses and payment controls (SOX)\n- Written English\n\nMonthly salary: 32,000 MXN gross\n",
    "Analista de Tesorería\nGrupo Almena\nToluca, Estado de México, México\n\nRequisitos:\n\
     - Flujo de efectivo y pronósticos de 13 semanas\n- Conciliación de cuentas bancarias\n\
     - Corridas de pago a proveedores en pesos y dólares\n- Excel avanzado\n\nSueldo: $28,000 mensuales brutos\n",
    "Internal Auditor\nHarrow Medical Devices\nMexico City, Mexico\n\nRequirements:\n\
     - Experience in audits: cash counts, balance confirmations and inventory tests\n\
     - Anti-money laundering rules\n- Basic knowledge of IFRS\n- Public accountant with a degree\n",
    "Contadora o contador para despacho\nDespacho Olmos y Rivera\nCiudad de México, México\n\nRequisitos:\n\
     - Contabilidad de clientes personas físicas\n- Declaraciones anuales y régimen RESICO\n- CONTPAQi y Aspel COI\n\
     - Nómina y cuotas del seguro social\n",
];

/// The public data of one job, as Greenhouse gives it before the person opens the page.
const GREENHOUSE: &str = r#"{
    "questions": [
        {"label": "First Name", "required": true, "fields": [{"name": "first_name", "type": "input_text", "values": []}]},
        {"label": "Last Name", "required": true, "fields": [{"name": "last_name", "type": "input_text", "values": []}]},
        {"label": "Email", "required": true, "fields": [{"name": "email", "type": "input_text", "values": []}]},
        {"label": "Resume/CV", "required": true, "fields": [{"name": "resume", "type": "input_file", "values": []}]},
        {"label": "Cover Letter", "required": true, "fields": [{"name": "cover_letter", "type": "input_file", "values": []}]},
        {"label": "Are you legally authorized to work in Mexico?", "required": true,
         "fields": [{"name": "question_1", "type": "multi_value_single_select",
            "values": [{"label": "Yes", "value": 1}, {"label": "No", "value": 0}]}]},
        {"label": "What are your salary expectations?", "required": true,
         "fields": [{"name": "question_2", "type": "input_text", "values": []}]},
        {"label": "What does a good budget smell like?", "required": false,
         "fields": [{"name": "question_3", "type": "input_text", "values": []}]}],
    "demographic_questions": {"header": "About you", "questions": [
        {"id": 7, "label": "What is your gender?", "required": false, "type": "multi_value_single_select",
         "answer_options": [{"id": 1, "label": "Woman"}, {"id": 2, "label": "Man"}]}]}
}"#;

/// Why this person wants to work at two of the companies. Nobody else can write it.
const REASONS: [(usize, &str); 2] = [
    (
        0,
        "Your team closes its budget in five days, and I want to learn how you do it.",
    ),
    (
        3,
        "Quiero trabajar cerca de mi casa y con una tesorería que paga a tiempo.",
    ),
];

/// Prints each check, and counts the ones that fail.
#[derive(Default)]
struct Checks {
    done: usize,
    failed: usize,
}

impl Checks {
    fn check(&mut self, what: impl Display, problems: &[String]) {
        self.done += 1;
        if problems.is_empty() {
            println!("pass  {what}");
        } else {
            self.failed += 1;
            println!("FAIL  {what}");
            for problem in problems {
                println!("      {problem}");
            }
        }
    }

    /// Checks that something is as it has to be.
    fn same<T: PartialEq + std::fmt::Debug>(&mut self, what: impl Display, found: &T, wanted: &T) {
        let problem = (found != wanted).then(|| format!("found {found:?}, wanted {wanted:?}"));
        self.check(what, problem.as_slice());
    }
}

/// Opens the home, always on the same day.
async fn open(home: &Path) -> App {
    let moment = date(2026, 3, 2)
        .at(9, 0, 0, 0)
        .to_zoned_datetime(TimeZone::UTC)
        .expect("a moment");
    App::open(home)
        .await
        .expect("a home")
        .reading_with(reader())
        .at(moment)
}

/// The person as the invented files tell it.
fn person() -> Profile {
    people()
        .into_iter()
        .find(|person| person.id == PERSON)
        .expect("the person")
}

/// Brings in a PDF in Spanish and a DOCX in English, says which lines are the same, and confirms everything.
async fn import(app: &App, truth: &Confirmed) {
    let document = |language| compose(truth, &Content::all(truth), language);
    let spanish = pdf::write(&document(Language::Es)).expect("a PDF").bytes;
    let english = docx::write(&document(Language::En)).expect("a DOCX");
    app.receive("cv.pdf", &spanish).await.expect("a CV");
    let received = app.receive("resume.docx", &english).await.expect("a CV");
    let dossier = received.view.dossier;
    let changes = one_profile(&dossier, truth);
    app.change(&changes, None).await.expect("one profile");
    confirm_everything(app).await;
}

/// The words of every fact in one language, in a form that ignores spaces and signs.
fn facts(profile: &Profile, language: Language) -> BTreeSet<String> {
    profile
        .all_facts()
        .filter_map(|(_, fact)| fact.words.best(language).map(|(_, text)| text))
        .map(comparable)
        .collect()
}

/// What this person answers to a question.
fn answer(question: &Waiting) -> Value {
    let asked = &question.field.asked;
    match asked.asks {
        Asks::Known(Kind::ExpectedSalary) => Value::Salary {
            cents: 1_450_000,
            currency: "MXN".to_owned(),
            period: Period::Month,
            basis: Basis::Net,
        },
        Asks::Known(Kind::StartDate) => Value::Notice { days: 14 },
        _ if asked.question.input == Input::Choice => Value::Options {
            options: vec![asked.question.options[0].clone()],
        },
        _ => panic!("no answer for {:?}", asked.question.label),
    }
}

/// The state of each application, in the order of `ids`.
async fn states(app: &App, ids: &[Id]) -> Vec<Shown> {
    let rows = app.jobs().await.expect("the jobs").jobs;
    let state = |id: &Id| rows.iter().find(|row| row.id == *id).map(|row| row.state);
    ids.iter().filter_map(state).collect()
}

/// Answers the first question that waits until none is left. Gives the number of answers.
async fn answer_all(app: &App) -> usize {
    let mut count = 0;
    while let Some(question) = app.today().await.expect("the questions").questions.first() {
        let reply = Reply::Write {
            value: answer(question),
            here: false,
        };
        app.reply(&question.targets, &reply, None)
            .await
            .expect("an answer");
        count += 1;
    }
    count
}

/// Reads the CV files of one application from the disk with the program that reads any CV.
async fn read_back(
    folder: &Path,
    truth: &Profile,
    language: Language,
) -> (BTreeSet<String>, Vec<String>) {
    let mut problems = Vec::new();
    let mut read = BTreeMap::new();
    for file in std::fs::read_dir(folder).expect("the files") {
        let path = file.expect("a file").path();
        let name = path
            .file_name()
            .expect("a name")
            .to_string_lossy()
            .into_owned();
        if name.contains(model::Kind::Letter.word(language)) {
            continue;
        }
        let bytes = std::fs::read(&path).expect("the content");
        let empty = empty_home().await;
        let received = empty.receive(&name, &bytes).await.expect("a CV");
        let found = facts(&received.view.dossier.profile, language);
        let known = facts(truth, language);
        for strange in found.difference(&known) {
            problems.push(format!("{name} says {strange:?}, which nobody confirmed"));
        }
        let waits = common::open(&received.view.dossier);
        for detail in details(truth).difference(&waits) {
            problems.push(format!("{name} lost {detail}"));
        }
        let extension = path
            .extension()
            .expect("a format")
            .to_string_lossy()
            .into_owned();
        read.insert(extension, found);
    }
    let formats: Vec<&str> = read.keys().map(String::as_str).collect();
    if formats != ["docx", "pdf"] {
        problems.push(format!("the formats are {formats:?}"));
    }
    let mut contents = read.into_values();
    let content = contents.next().unwrap_or_default();
    if content.is_empty() {
        problems.push("the files have no facts".to_owned());
    }
    if contents.any(|other| other != content) {
        problems.push("the two files say different things".to_owned());
    }
    (content, problems)
}

/// Writes a part of a letter.
async fn write(app: &App, id: &str, place: Place, text: &str) {
    let text = text.to_owned();
    let change = LetterChange::Write { place, text };
    app.change_letter(id, change, None).await.expect("a letter");
}

/// Reads the two files of a letter, and gives what is wrong with them.
async fn read_letter(app: &App, id: &str, reason: &str, truth: &Profile) -> Vec<String> {
    let mut problems = Vec::new();
    let letter = app.letter(id).await.expect("a letter");
    let known = facts(truth, letter.language);
    if letter.facts.is_empty() {
        problems.push("the letter has no facts".to_owned());
    }
    for fact in letter.facts {
        if !known.contains(&comparable(&fact.text)) {
            problems.push(format!("nobody confirmed {:?}", fact.text));
        }
    }
    for kind in FileKind::ALL {
        let file = app.letter_file(id, kind).await.expect("a file");
        if let Some(difference) = file.difference {
            problems.push(format!("{} differs: {difference:?}", file.name));
        }
        for text in [reason, &truth.person.name] {
            if !comparable(&file.text).contains(&comparable(text)) {
                problems.push(format!("{} does not say {text:?}", file.name));
            }
        }
    }
    problems
}

async fn run(checks: &mut Checks, home: &Path) {
    let app = open(home).await;
    let view = app.profile().await;
    let is_empty = *view.dossier == Dossier::default();
    let jobs = app.jobs().await.expect("the jobs").jobs.len();
    checks.same("the home starts empty", &(is_empty, jobs), &(true, 0));

    let truth = person().confirmed();
    import(&app, &truth).await;
    let profile = app.profile().await.dossier.profile.confirmed();
    for (language, name) in [(Language::Es, "Spanish"), (Language::En, "English")] {
        let found = facts(&profile, language);
        let what = format!(
            "the profile has the {} facts of the CV in {name}",
            found.len()
        );
        checks.same(what, &found, &facts(&truth, language));
    }
    checks.same(
        "the person confirmed the contact details",
        &details(&profile),
        &details(&truth),
    );

    let mut ids: Vec<Id> = Vec::new();
    let mut languages = Vec::new();
    for posting in JOBS {
        let row = app.add_job(posting).await.expect("a job").view.row;
        languages.push(app.sheet(&row.id).await.expect("a sheet").language);
        ids.push(row.id);
    }
    let count = |wanted| {
        languages
            .iter()
            .filter(|&&language| language == wanted)
            .count()
    };
    checks.same(
        "6 pasted jobs are saved, 3 in each language",
        &(count(Language::En), count(Language::Es)),
        &(3, 3),
    );

    let greenhouse = FormData::Greenhouse {
        json: GREENHOUSE.to_owned(),
    };
    let sheet = app.receive_form(&ids[0], greenhouse).await.expect("a form");
    let private = sheet
        .fields
        .iter()
        .filter(|field| matches!(field.state, State::Yours { .. }));
    let unknown = sheet
        .fields
        .iter()
        .filter(|field| matches!(field.state, State::Unknown));
    checks.same(
        "a form of Greenhouse is known in advance, with 1 private and 1 unknown question",
        &(sheet.source, private.count(), unknown.count()),
        &(Source::Greenhouse, 1, 1),
    );
    let page = FormData::Page {
        questions: [
            "Nombre completo",
            "Correo electrónico",
            "Pretensión salarial mensual",
        ]
        .map(|label| Question {
            label: label.to_owned(),
            ..Question::default()
        })
        .to_vec(),
    };
    let sheet = app.receive_form(&ids[4], page).await.expect("a form");
    checks.same(
        "the questions of a page are read",
        &(sheet.source, sheet.fields.len()),
        &(Source::Page, 3),
    );

    let (early, reason) = REASONS[1];
    let opening = "Soy contadora y llevo la tesorería de empresas medianas.";
    write(&app, &ids[early], Place::Opening, opening).await;
    let place = Place::Opening;
    app.change_letter(&ids[early], LetterChange::Keep { place }, None)
        .await
        .expect("a saved paragraph");
    write(&app, &ids[early], Place::Why, reason).await;
    let next = app.letter(&ids[1]).await.expect("a letter");
    let proposed = next.parts.iter().find(|part| part.place == place);
    checks.same(
        "a paragraph that the person saved is in the next letter",
        &proposed.map(|part| {
            (
                part.text.as_str(),
                matches!(part.from, PartFrom::Kept { .. }),
            )
        }),
        &Some((opening, true)),
    );

    app.happen(&ids, Happened::Prepare).await.expect("a start");
    checks.same(
        "6 applications wait for their files",
        &states(&app, &ids).await,
        &vec![Shown::Preparing; 6],
    );
    let worker = app.clone();
    let work = tokio::spawn(async move { worker.work(|error| panic!("{error}")).await });
    app.progress(ids.len() - 1).await.expect("the files");
    checks.same(
        "the files are ready and the questions wait",
        &states(&app, &ids).await,
        &vec![Shown::NeedsYou; 6],
    );

    let questions = app.today().await.expect("the questions").questions;
    let places: usize = questions
        .iter()
        .map(|question| question.targets.len())
        .sum();
    let answers = answer_all(&app).await;
    let what = format!("{answers} answers are enough for {places} open questions");
    checks.check(what, &[]);
    let (late, reason) = REASONS[0];
    let letters = app.today().await.expect("the letters").letters;
    checks.same(
        "1 application waits for the letter that its form requires",
        &letters,
        &vec![ids[late].clone()],
    );
    write(&app, &ids[late], Place::Why, reason).await;
    // The app has no fact that surely fits this job, so the person takes the closest one.
    let letter = app.letter(&ids[late]).await.expect("a letter");
    let id = letter.more_facts[0].id.clone();
    app.change_letter(&ids[late], LetterChange::AddFact { id }, None)
        .await
        .expect("a fact");
    checks.same(
        "6 applications are ready",
        &states(&app, &ids).await,
        &vec![Shown::Ready; 6],
    );

    let mut found = Vec::new();
    for &at in &[late, early] {
        let view = app.files(&ids[at], |error| panic!("{error}")).await;
        found.push(view.expect("the files").files.len());
    }
    checks.same(
        "a letter that was finished after the CV has its 2 files too",
        &found,
        &vec![4, 4],
    );

    let mut contents = BTreeSet::new();
    let mut problems = Vec::new();
    for (id, language) in ids.iter().zip(&languages) {
        let folder = home.join("documents").join(id);
        let (content, found) = read_back(&folder, &truth, *language).await;
        problems.extend(found);
        contents.insert(content);
    }
    checks.check(
        "6 PDF and 6 DOCX files say only confirmed facts when they are read back",
        &problems,
    );
    let mut problems = Vec::new();
    for (at, reason) in REASONS {
        problems.extend(read_letter(&app, &ids[at], reason, &truth).await);
    }
    let folder = home.join("documents").join(&ids[early]);
    let files = std::fs::read_dir(folder).expect("the files").count();
    if files != 4 {
        problems.push(format!("{files} files are beside the CV and the letter"));
    }
    checks.check(
        "2 letters say the reason of the person and only confirmed facts",
        &problems,
    );
    checks.same(
        "the 6 applications have different facts",
        &contents.len(),
        &6,
    );

    states_of_applications(checks, app, work, home, &ids).await;
}

/// Looks at what was sent, at the days to ask again and at the table of all jobs. The last job with a letter was sent,
/// and nobody answered.
async fn follow_up(checks: &mut Checks, app: &App, ids: &[Id]) {
    let id = &ids[REASONS[1].0];
    let sent = app.sent(id).await.expect("what was sent");
    let (cv, letter) = (sent.cv.as_deref(), sent.letter.as_deref());
    let has_reason = letter.is_some_and(|letter| letter.contains(REASONS[1].1));
    checks.same(
        "the copy of a sent application has 4 files, the CV and the letter",
        &(
            sent.files.len(),
            cv.is_some_and(|cv| !cv.is_empty()),
            has_reason,
        ),
        &(4, true, true),
    );
    let change = Change::WriteDetail {
        detail: Detail::Phone,
        text: "+52 55 5555 0199".to_owned(),
    };
    app.change(&[change], None).await.expect("a new phone");
    checks.same(
        "what was sent stays the same after a change of the profile",
        &app.sent(id).await.expect("what was sent"),
        &sent,
    );

    let jobs = app.jobs().await.expect("the jobs").jobs;
    let next = |id: &Id| {
        jobs.iter()
            .find(|row| row.id == *id)
            .and_then(|row| row.next)
    };
    checks.same(
        "only an application without an answer has a day to ask again",
        &ids.iter().map(next).collect::<Vec<_>>(),
        &vec![
            None,
            None,
            Some(date(2026, 3, 9)),
            Some(date(2026, 3, 9)),
            None,
            None,
        ],
    );

    let table = app.table(Language::Es).await.expect("a table");
    let mut reader = csv::Reader::from_reader(table.bytes.as_slice());
    let states: Vec<String> = reader
        .records()
        .map(|row| row.expect("a row")[5].to_owned())
        .collect();
    checks.same(
        "the table for a spreadsheet has the 6 jobs with their states",
        &states,
        &[
            "Lista",
            "Lista",
            "Enviada",
            "Enviada",
            "En contacto",
            "Dijeron que no",
        ]
        .map(str::to_owned)
        .to_vec(),
    );
}

/// Sends some applications, closes the app, and opens it again.
async fn states_of_applications(
    checks: &mut Checks,
    app: App,
    work: tokio::task::JoinHandle<()>,
    home: &Path,
    ids: &[Id],
) {
    let on = Some(date(2026, 3, 2));
    app.happen(&ids[..4], Happened::Send { on })
        .await
        .expect("a day");
    app.happen(&ids[..2], Happened::Talk).await.expect("a talk");
    let end = Happened::Close {
        outcome: Outcome::Rejected,
        on: None,
    };
    app.happen(&ids[..1], end).await.expect("an end");
    let wanted = vec![
        Shown::Closed,
        Shown::Talking,
        Shown::Sent,
        Shown::Sent,
        Shown::Ready,
        Shown::Ready,
    ];
    checks.same(
        "each application has its state",
        &states(&app, ids).await,
        &wanted,
    );
    let Moved { applications, .. } = app.undo().await.expect("an undo");
    let undone = states(&app, ids).await[0];
    app.redo().await.expect("a redo");
    checks.same(
        "an end can be taken back",
        &(applications.len(), undone),
        &(1, Shown::Talking),
    );

    follow_up(checks, &app, ids).await;

    let before = (
        app.profile().await.dossier,
        app.jobs().await.expect("the jobs").jobs,
    );
    work.abort();
    // The home stays open as long as the work has it.
    assert!(work.await.is_err());
    drop(app);
    let app = open(home).await;
    let after = (
        app.profile().await.dossier,
        app.jobs().await.expect("the jobs").jobs,
    );
    checks.same("everything is the same after a restart", &after, &before);
    from_a_backup(checks, &app, home, &ids[2], &ids[4]).await;
}

/// Moves everything to another computer with a backup, and makes the files of a ready application there.
async fn from_a_backup(checks: &mut Checks, app: &App, home: &Path, sent: &str, ready: &str) {
    let folder = home.with_file_name("elsewhere");
    std::fs::create_dir(&folder).expect("a folder");
    let backup = folder.join(app.backup_name());
    app.save_backup(&backup).await.expect("a backup");
    let other = open(&folder.join("home")).await;
    let view = other.choose_backup(&backup).await.expect("a backup");
    let before = app.jobs().await.expect("the jobs").jobs;
    checks.same(
        "a backup says whose it is and how many jobs it has",
        &(view.name.as_str(), view.jobs),
        &(person().person.name.as_str(), before.len()),
    );
    other.restore().await.expect("everything");
    let with_files = before.iter().filter(|row| row.state == Shown::Ready);
    let worker = other.clone();
    let work = tokio::spawn(async move { worker.work(|error| panic!("{error}")).await });
    let made = other.progress(with_files.count() - 1).await;
    made.expect("the files of the ready ones");
    checks.same(
        "another computer has everything after a restore, also what was sent",
        &(
            other.profile().await.dossier,
            other.jobs().await.expect("the jobs").jobs,
            other.sent(sent).await.expect("what was sent"),
        ),
        &(
            app.profile().await.dossier,
            before,
            app.sent(sent).await.expect("what was sent"),
        ),
    );
    let made = other.files(ready, |error| panic!("{error}")).await;
    checks.same(
        "the files of a ready application are made again there",
        &made.expect("the files").files.len(),
        &2,
    );
    work.abort();
}

/// The answer of a model that this test wrote, as a person pastes it.
fn pasted(help: &Help, rest: &str) -> String {
    let code = &help.id[help.id.len() - 6..];
    format!("Claro, aquí está:\n```json\n{{\"request\":\"{code}\",{rest}}}\n```\n")
}

/// The number that a fact has in the text of a request.
fn number_of(help: &Help, fact: &str) -> usize {
    let line = help.text.lines().find(|line| line.contains(fact));
    line.and_then(|line| line.split('.').next()?.parse().ok())
        .expect("a fact with a number")
}

/// The same person and one job, with an AI that the person asks by hand. The app only copies a text and reads another.
async fn run_with_help(checks: &mut Checks, home: &Path) {
    let app = open(home).await;
    import(&app, &person().confirmed()).await;
    let row = app.add_job(JOBS[5]).await.expect("a job").view.row;
    let job = row.id;
    let question = Question {
        label: "¿Por qué te interesa este puesto?".to_owned(),
        input: Input::LongText,
        ..Question::default()
    };
    let form = FormData::Page {
        questions: vec![question],
    };
    let sheet = app.receive_form(&job, form).await.expect("a form");
    let key = sheet.fields[0].asked.key.clone();
    let reword = HelpAsk::Reword {
        job: job.clone(),
        facts: Vec::new(),
    };
    let letter = HelpAsk::Letter { job: job.clone() };
    let reply = HelpAsk::Answer {
        job: job.clone(),
        key,
    };

    let refused = app.ask_help(reword.clone(), Language::Es).await;
    checks.same(
        "with AI: the help is off until the person turns it on",
        &matches!(refused, Err(AppError::Help(HelpProblem::Off))),
        &true,
    );
    app.save_setting(Setting::Help(true))
        .await
        .expect("a stored switch");

    let mut helps = Vec::new();
    for ask in [reword, letter, reply] {
        helps.push(app.ask_help(ask, Language::Es).await.expect("a request"));
    }
    let contact = person().person;
    let told: Vec<String> = [contact.name, contact.email, contact.phone]
        .into_iter()
        .filter(|private| helps.iter().any(|help| help.text.contains(private)))
        .collect();
    checks.same(
        "with AI: no text to copy has the name, the email or the phone",
        &told,
        &Vec::new(),
    );

    let [reword, letter, reply] = &helps[..] else {
        panic!("3 requests")
    };
    let old = "Presenté declaraciones anuales y recuperé saldos a favor para nueve clientes";
    let new = "Para nueve clientes presenté declaraciones anuales y recuperé saldos a favor";
    let false_line = "Presenté declaraciones anuales para 90 clientes de Deloitte";
    let from = number_of(reword, old);
    let line = |text| {
        pasted(
            reword,
            &format!(r#""lines":[{{"fact":{from},"text":"{text}"}}]"#),
        )
    };

    let read = app.read_help(&reword.id, &line(false_line)).await;
    let marks = read.expect("a proposal")[0].marks.len();
    let step = app.use_help(&reword.id, 0, false_line).await;
    let is_kept_out = step.expect("a look").moved.is_none();
    let words = facts(&app.profile().await.dossier.profile, Language::Es);
    checks.same(
        "with AI: a line with an invented number and company cannot be used",
        &(marks > 0, is_kept_out, words.contains(&comparable(old))),
        &(true, true, true),
    );

    let opening = "Soy contadora y presenté declaraciones anuales para nueve clientes.";
    let because = "Presenté declaraciones anuales y pasé a cinco clientes al RESICO.";
    let declared = number_of(letter, old);
    let moved = number_of(reply, "Pasé a cinco clientes al RESICO");
    let answered = number_of(reply, old);
    let answers = [
        (
            letter,
            pasted(
                letter,
                &format!(
                    r#""parts":[{{"part":"opening","text":"{opening}","facts":[{declared}]}}]"#
                ),
            ),
        ),
        (
            reply,
            pasted(
                reply,
                &format!(r#""text":"{because}","facts":[{moved},{answered}]"#),
            ),
        ),
        (reword, line(new)),
    ];
    let mut problems = Vec::new();
    for (help, answer) in answers {
        let offers = app.read_help(&help.id, &answer).await.expect("proposals");
        let text = &offers[0].after;
        let step = app.use_help(&help.id, 0, text).await.expect("a step");
        if step.moved.is_none() {
            problems.push(format!("{text:?} has marks: {:?}", step.marks));
        }
    }
    checks.check(
        "with AI: a new wording, a letter and an answer with only true facts are used",
        &problems,
    );
    let rest = format!(r#""parts":[{{"part":"opening","text":"{old}.","facts":[{declared}]}}]"#);
    let late = pasted(letter, &rest);
    let late = app.read_help(&letter.id, &late).await;
    checks.same(
        "with AI: an answer about words that changed since is refused",
        &matches!(late, Err(AppError::Help(HelpProblem::Old))),
        &true,
    );

    let ids = [job.clone()];
    // The reason is never in a proposal, so the person writes it.
    let reason = "Quiero llevar la contabilidad de personas que apenas empiezan su negocio.";
    write(&app, &job, Place::Why, reason).await;
    app.happen(&ids, Happened::Prepare).await.expect("a start");
    let worker = app.clone();
    let work = tokio::spawn(async move { worker.work(|error| panic!("{error}")).await });
    app.progress(0).await.expect("the files");
    let view = app.files(&job, |error| panic!("{error}")).await;
    let count = view.expect("the files").files.len();
    checks.same("with AI: the CV and the letter have 4 files", &count, &4);
    let truth = app.profile().await.dossier.profile.confirmed();
    let folder = home.join("documents").join(&job);
    let (content, mut problems) = read_back(&folder, &truth, Language::Es).await;
    if !content.contains(&comparable(new)) || content.contains(&comparable(old)) {
        problems.push("the CV does not have the new wording".to_owned());
    }
    for said in [opening, reason] {
        problems.extend(read_letter(&app, &job, said, &truth).await);
    }
    checks.check(
        "with AI: the files read back with the new words and only confirmed facts",
        &problems,
    );
    checks.same(
        "with AI: the application is ready",
        &states(&app, &ids).await,
        &vec![Shown::Ready],
    );
    let on = Some(date(2026, 3, 2));
    app.happen(&ids, Happened::Send { on })
        .await
        .expect("a day");
    checks.same(
        "with AI: the application is sent when the person says it",
        &states(&app, &ids).await,
        &vec![Shown::Sent],
    );
    work.abort();
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let folder = tempfile::tempdir().expect("a folder");
    let mut checks = Checks::default();
    run(&mut checks, &folder.path().join("home")).await;
    run_with_help(&mut checks, &folder.path().join("helped")).await;
    println!(
        "{} of {} checks passed",
        checks.done - checks.failed,
        checks.done
    );
    if checks.failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
