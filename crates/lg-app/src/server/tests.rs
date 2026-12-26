use std::sync::Mutex as Now;

use lg_core::dossier::Dossier;
use lg_sources::net::Later;
use lg_sources::net::model::Said;
use tokio::sync::Semaphore;

use super::*;
use crate::{Failure, Help, HelpAsk, Language, Setting};

const PERSON: &str = include_str!("../../../../fixtures/people/mariana-lopez.json");
const POSTING: &str = "Enfermera general\nEmpresa: Hospital Las Jacarandas\n\nRequisitos:\n- Curación de heridas\n\
    - Trato amable con pacientes y familias\n";
pub(crate) const ADDRESS: &str = "https://api.example.com/v1";
pub(crate) const KEY: &str = "invented-key-0123456789";

/// What a false server got: the address, the key and the text.
type Got = (String, Option<String>, String);

/// A server that answers when the test lets it.
pub(crate) struct False {
    list: Result<Vec<Model>, ModelError>,
    say: fn(&str) -> Result<Said, ModelError>,
    got: Now<Vec<Got>>,
    turns: Semaphore,
}

impl False {
    pub(crate) fn new(say: fn(&str) -> Result<Said, ModelError>, turns: usize) -> Arc<Self> {
        let model = |id: &str| Model {
            id: id.to_owned(),
            name: id.to_uppercase(),
            longest: None,
        };
        Arc::new(Self {
            list: Ok(vec![model("small"), model("large")]),
            say,
            got: Now::default(),
            turns: Semaphore::new(turns),
        })
    }

    fn refusing(problem: ModelError) -> Arc<Self> {
        Arc::new(Self {
            list: Err(problem),
            say: |_| Err(ModelError::Busy),
            got: Now::default(),
            turns: Semaphore::new(0),
        })
    }

    fn note(&self, server: &Server, text: &str) {
        let key = server.key.as_ref().map(|key| key.reveal().to_owned());
        let address = server.address.as_str().to_owned();
        self.got
            .lock()
            .expect("the notes")
            .push((address, key, text.to_owned()));
    }

    fn got(&self) -> Vec<Got> {
        self.got.lock().expect("the notes").clone()
    }
}

impl Models for False {
    fn list<'a>(&'a self, server: &'a Server) -> Later<'a, Result<Vec<Model>, ModelError>> {
        self.note(server, "list");
        Box::pin(std::future::ready(self.list.clone()))
    }

    fn ask<'a>(
        &'a self,
        server: &'a Server,
        _model: &'a Model,
        text: &'a str,
    ) -> Later<'a, Result<Said, ModelError>> {
        Box::pin(async move {
            self.note(server, text);
            self.turns.acquire().await.expect("a turn").forget();
            (self.say)(text)
        })
    }
}

/// A storage of the system in the memory, that can also be locked.
#[derive(Default)]
pub(crate) struct Drawer {
    secret: Now<Option<String>>,
    is_locked: Now<bool>,
}

impl Drawer {
    pub(crate) fn lock(&self, is_locked: bool) {
        *self.is_locked.lock().expect("a lock") = is_locked;
    }

    pub(crate) fn secret(&self) -> Option<String> {
        self.secret.lock().expect("a secret").clone()
    }

    fn open(&self) -> Result<std::sync::MutexGuard<'_, Option<String>>, NoVault> {
        if *self.is_locked.lock().expect("a lock") {
            return Err(NoVault);
        }
        Ok(self.secret.lock().expect("a secret"))
    }
}

impl Vault for Drawer {
    fn read(&self) -> Result<Option<String>, NoVault> {
        Ok(self.open()?.clone())
    }

    fn write(&self, secret: &str) -> Result<(), NoVault> {
        *self.open()? = Some(secret.to_owned());
        Ok(())
    }

    fn delete(&self) -> Result<(), NoVault> {
        *self.open()? = None;
        Ok(())
    }
}

fn answer(text: &str, rest: &str) -> Result<Said, ModelError> {
    let code = text
        .split("=== ")
        .nth(1)
        .and_then(|rest| rest.split(' ').next());
    let code = code.expect("a code");
    Ok(Said {
        text: format!(r#"{{"request":"{code}",{rest}}}"#),
        is_question_cut: false,
    })
}

fn better(text: &str) -> Result<Said, ModelError> {
    answer(
        text,
        r#""lines":[{"fact":1,"text":"Atendí a pacientes con amabilidad"}]"#,
    )
}

pub(crate) fn new(address: &str, key: &str) -> NewServer {
    NewServer {
        dialect: Dialect::Compatible,
        address: address.to_owned(),
        key: key.to_owned(),
    }
}

async fn app(models: Arc<False>) -> App {
    let dossier = Dossier {
        profile: serde_json::from_str(PERSON).expect("an invented person"),
        ..Dossier::default()
    };
    let app = App::sample(&dossier, None).await.expect("an app");
    app.save_setting(Setting::Help(true))
        .await
        .expect("a switch");
    app.asking_models(models)
}

/// An app with a server and a model.
async fn ready(models: Arc<False>) -> App {
    let app = app(models).await;
    app.connect_server(new(ADDRESS, KEY))
        .await
        .expect("a server");
    app.choose_model("small").await.expect("a model");
    app
}

async fn ask(app: &App) -> Help {
    let job = app.add_job(POSTING).await.expect("a job").view.row.id;
    let facts = vec!["f1".to_owned()];
    app.ask_help(HelpAsk::Reword { job, facts }, Language::Es)
        .await
        .expect("a request")
}

fn problem<T: fmt::Debug>(result: Result<T, AppError>) -> ServerProblem {
    match result.expect_err("a refusal") {
        AppError::Server(problem) => problem,
        other => panic!("another refusal: {other}"),
    }
}

fn state(view: &ServerView) -> String {
    let view = serde_json::to_value(view).expect("data");
    view["state"].as_str().expect("a state").to_owned()
}

async fn now(app: &App) -> String {
    state(&app.server().await.expect("a server"))
}

#[tokio::test]
async fn a_server_is_connected_and_gets_exactly_the_text_that_the_person_saw() {
    let models = False::new(better, 1);
    let app = app(Arc::clone(&models)).await;
    assert_eq!(now(&app).await, "none");
    let step = app
        .connect_server(new("https://api.example.com/", &format!(" {KEY} ")))
        .await;
    let step = step.expect("a server");
    assert_eq!(
        (state(&step.server).as_str(), step.is_key_left),
        ("no_model", false)
    );
    let list = app.server_models().await.expect("models");
    assert_eq!(list.len(), 2);
    assert_eq!(models.got().len(), 1, "the list is still known");
    let chosen = app.choose_model("large").await.expect("a model");
    let ServerView::Ready { server, model } = chosen else {
        panic!("it is not ready");
    };
    assert_eq!(
        (server.host.as_str(), server.address.as_str()),
        ("api.example.com", ADDRESS)
    );
    assert_eq!(
        (server.key, model.name.as_str()),
        (KeyPlace::Memory, "LARGE")
    );

    let help = ask(&app).await;
    let proposals = app
        .send_help(&help.id, ADDRESS, "large")
        .await
        .expect("proposals");
    assert_eq!(proposals.len(), 1);
    let last = models.got().pop();
    assert_eq!(
        last,
        Some((ADDRESS.to_owned(), Some(KEY.to_owned()), help.text))
    );
}

#[tokio::test]
async fn a_server_that_does_not_answer_is_not_stored() {
    let app = app(False::refusing(ModelError::Key)).await;
    let refused = app.connect_server(new(ADDRESS, KEY)).await;
    assert_eq!(problem(refused), ServerProblem::Model(ModelError::Key));
    assert_eq!(now(&app).await, "none");
    for (address, key, wanted) in [
        ("http://example.com", KEY, ModelError::NotSafe),
        ("example", KEY, ModelError::Address),
        (ADDRESS, "two words", ModelError::NoKey),
    ] {
        let refused = app.connect_server(new(address, key)).await;
        assert_eq!(problem(refused), ServerProblem::Model(wanted));
    }
}

#[tokio::test]
async fn nothing_is_asked_while_the_help_is_off() {
    let models = False::new(better, 1);
    let app = app(Arc::clone(&models)).await;
    app.save_setting(Setting::Help(false))
        .await
        .expect("a switch");
    for refused in [
        app.connect_server(new(ADDRESS, KEY)).await.map(|_| ()),
        app.server_models().await.map(|_| ()),
    ] {
        assert!(matches!(refused, Err(AppError::Help(HelpProblem::Off))));
    }
    assert!(models.got().is_empty());
}

#[tokio::test]
async fn a_sending_stops_and_the_request_stays() {
    let models = False::new(better, 0);
    let app = ready(Arc::clone(&models)).await;
    let help = ask(&app).await;
    let begun = async |count: usize| {
        while models.got().len() < count {
            tokio::task::yield_now().await;
        }
    };
    let stop = async {
        begun(2).await;
        // The rest of the app does not wait for the model.
        app.profile().await;
        app.stop_help(&help.id).await;
    };
    let (sent, ()) = tokio::join!(app.send_help(&help.id, ADDRESS, "small"), stop);
    assert_eq!(problem(sent), ServerProblem::Stopped);

    // A second sending takes the place of the first one, and turning the help off ends each one.
    let second = async {
        begun(3).await;
        app.send_help(&help.id, ADDRESS, "small").await
    };
    let off = async {
        begun(4).await;
        app.save_setting(Setting::Help(false)).await
    };
    let (first, second, off) = tokio::join!(app.send_help(&help.id, ADDRESS, "small"), second, off);
    assert_eq!(problem(first), ServerProblem::Stopped);
    assert_eq!(problem(second), ServerProblem::Stopped);
    assert!(off.is_ok());
}

#[tokio::test]
async fn a_text_goes_only_to_the_server_that_the_person_read() {
    let models = False::new(better, 1);
    let app = ready(Arc::clone(&models)).await;
    let help = ask(&app).await;
    let other = app
        .send_help(&help.id, "https://other.example/v1", "small")
        .await;
    assert_eq!(problem(other), ServerProblem::NoServer);
    app.disconnect_server().await.expect("no server");
    let gone = app.send_help(&help.id, ADDRESS, "small").await;
    assert_eq!(problem(gone), ServerProblem::NoServer);
    assert_eq!(models.got().len(), 1, "only the list");
}

#[tokio::test]
async fn an_answer_that_cannot_be_read_says_why() {
    let app = ready(False::new(
        |text| {
            let is_question_cut = true;
            better(text).map(|said| Said {
                is_question_cut,
                ..said
            })
        },
        1,
    ))
    .await;
    let help = ask(&app).await;
    assert!(
        app.send_help(&help.id, ADDRESS, "small").await.is_ok(),
        "the guess is wrong"
    );
    for (is_question_cut, say) in [
        (
            true,
            (|_| {
                Ok(Said {
                    text: "Hola".to_owned(),
                    is_question_cut: true,
                })
            }) as fn(&str) -> _,
        ),
        (false, |_| {
            Ok(Said {
                text: "Hola".to_owned(),
                is_question_cut: false,
            })
        }),
    ] {
        let app = ready(False::new(say, 1)).await;
        let help = ask(&app).await;
        match app.send_help(&help.id, ADDRESS, "small").await {
            Err(AppError::Server(ServerProblem::QuestionCut)) => assert!(is_question_cut),
            Err(AppError::Help(HelpProblem::NoObject)) => assert!(!is_question_cut),
            other => panic!("another answer: {other:?}"),
        }
    }
}

#[tokio::test]
async fn the_system_keeps_the_key_for_one_address() {
    let models = False::new(better, 9);
    let drawer = Arc::new(Drawer::default());
    let app = app(models).await.storing_keys_in(Arc::clone(&drawer) as _);
    let step = app
        .connect_server(new(ADDRESS, KEY))
        .await
        .expect("a server");
    let ServerView::NoModel { server } = step.server else {
        panic!("another state");
    };
    assert_eq!(server.key, KeyPlace::System);
    assert!(drawer.secret().is_some_and(|secret| secret.contains(KEY)));
    app.choose_model("small").await.expect("a model");
    let help = ask(&app).await;

    drawer.lock(true);
    let locked = app.send_help(&help.id, ADDRESS, "small").await;
    assert_eq!(problem(locked), ServerProblem::KeyLocked);
    drawer.lock(false);
    let other = r#"{"address":"https://other.example/v1","key":"invented-other"}"#;
    let own = drawer
        .secret
        .lock()
        .expect("a secret")
        .replace(other.to_owned());
    let gone = app.send_help(&help.id, ADDRESS, "small").await;
    assert_eq!(problem(gone), ServerProblem::KeyGone);
    *drawer.secret.lock().expect("a secret") = own;
    assert!(app.send_help(&help.id, ADDRESS, "small").await.is_ok());

    // A server without a key does not leave the old one behind.
    let step = app.connect_server(new("http://localhost:11434", "")).await;
    assert!(step.is_ok_and(|step| !step.is_key_left));
    assert_eq!(drawer.secret(), None);

    app.connect_server(new(ADDRESS, KEY))
        .await
        .expect("a server");
    drawer.lock(true);
    let step = app.disconnect_server().await.expect("no server");
    assert_eq!((step.server, step.is_key_left), (ServerView::None, true));
}

#[tokio::test]
async fn a_key_in_the_memory_is_gone_after_the_app_closes() {
    let folder = tempfile::tempdir().expect("a folder");
    let models = False::new(better, 0);
    {
        let app = App::open(folder.path()).await.expect("an app");
        app.save_setting(Setting::Help(true))
            .await
            .expect("a switch");
        let app = app.asking_models(models);
        app.connect_server(new(ADDRESS, KEY))
            .await
            .expect("a server");
        app.choose_model("small").await.expect("a model");
        assert_eq!(now(&app).await, "ready");
    }
    let app = App::open(folder.path()).await.expect("an app");
    assert_eq!(now(&app).await, "key_missing");
}

#[tokio::test]
async fn no_file_and_no_message_has_the_key() {
    let folder = tempfile::tempdir().expect("a folder");
    let drawer = Arc::new(Drawer::default());
    let open = App::open(folder.path()).await.expect("an app");
    open.save_setting(Setting::Help(true))
        .await
        .expect("a switch");
    let app = open
        .asking_models(False::new(|_| Err(ModelError::Key), 9))
        .storing_keys_in(Arc::clone(&drawer) as _);
    let mut told = String::new();
    for is_locked in [false, true] {
        drawer.lock(is_locked);
        let step = app
            .connect_server(new(ADDRESS, KEY))
            .await
            .expect("a server");
        told += &serde_json::to_string(&step).expect("data");
        let view = app.choose_model("small").await.expect("a model");
        told += &format!("{view:?} {app:?} {:?}", app.server_models().await);
    }
    let long = format!("{KEY} {KEY}");
    for refused in [
        new(ADDRESS, &long),
        new(&format!("https://{KEY}@example.com"), KEY),
    ] {
        let error = app.connect_server(refused).await.expect_err("a refusal");
        told += &format!("{error} {error:?}");
        told += &serde_json::to_string(&Failure::from(error)).expect("data");
    }
    assert!(!told.contains(KEY), "{told}");

    let mut files = 0;
    let mut folders = vec![folder.path().to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).expect("a folder") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            files += 1;
            let bytes = std::fs::read(&path).expect("a file");
            let has_key = bytes.windows(KEY.len()).any(|part| part == KEY.as_bytes());
            assert!(!has_key, "{}", path.display());
        }
    }
    assert!(files > 1, "the database and its log");
}

#[tokio::test]
async fn a_new_key_for_the_same_server_keeps_the_model() {
    let app = ready(False::new(better, 0)).await;
    app.connect_server(new(ADDRESS, "another-key"))
        .await
        .expect("a server");
    assert_eq!(now(&app).await, "ready");
    app.connect_server(new("https://other.example/v1", KEY))
        .await
        .expect("a server");
    assert_eq!(now(&app).await, "no_model");
}

#[tokio::test]
async fn the_same_server_keeps_its_key_when_the_field_is_empty() {
    let models = False::new(better, 1);
    let drawer = Arc::new(Drawer::default());
    let stored = app(Arc::clone(&models))
        .await
        .storing_keys_in(Arc::clone(&drawer) as _);
    for app in [app(Arc::clone(&models)).await, stored] {
        for key in [KEY, ""] {
            app.connect_server(new(ADDRESS, key))
                .await
                .expect("a server");
            app.choose_model("small").await.expect("a model");
            let asked = models.got().pop().expect("a list");
            assert_eq!(asked.1.as_deref(), Some(KEY));
            assert_eq!(now(&app).await, "ready");
        }
    }
    assert!(drawer.secret().is_some_and(|secret| secret.contains(KEY)));

    // Another server gets no key that is not its own.
    let app = ready(Arc::clone(&models)).await;
    app.connect_server(new("https://other.example/v1", ""))
        .await
        .expect("a server");
    assert_eq!(models.got().pop().expect("a list").1, None);
    let again = app.connect_server(new(ADDRESS, "")).await;
    let ServerView::NoModel { server } = again.expect("a server").server else {
        panic!("another state");
    };
    assert_eq!(server.key, KeyPlace::None);
}

/// A server that lists its models only when the test lets it.
struct Waiting {
    inner: Arc<False>,
    begun: Semaphore,
    go: Semaphore,
}

impl Models for Waiting {
    fn list<'a>(&'a self, server: &'a Server) -> Later<'a, Result<Vec<Model>, ModelError>> {
        Box::pin(async move {
            self.begun.add_permits(1);
            self.go.acquire().await.expect("a turn").forget();
            self.inner.list(server).await
        })
    }

    fn ask<'a>(
        &'a self,
        server: &'a Server,
        model: &'a Model,
        text: &'a str,
    ) -> Later<'a, Result<Said, ModelError>> {
        self.inner.ask(server, model, text)
    }
}

#[tokio::test]
async fn a_slow_connection_does_not_undo_what_the_person_did_meanwhile() {
    let models = Arc::new(Waiting {
        inner: False::new(better, 0),
        begun: Semaphore::new(0),
        go: Semaphore::new(1),
    });
    let app = app(False::new(better, 0))
        .await
        .asking_models(Arc::clone(&models) as _);
    app.connect_server(new(ADDRESS, KEY))
        .await
        .expect("a server");
    models.begun.acquire().await.expect("a turn").forget();

    let gone = async {
        models.begun.acquire().await.expect("a turn").forget();
        app.disconnect_server().await.expect("no server");
        models.go.add_permits(1);
    };
    let (step, ()) = tokio::join!(app.connect_server(new(ADDRESS, "")), gone);
    assert_eq!(problem(step), ServerProblem::Stopped);
    assert_eq!(now(&app).await, "none");

    let off = async {
        models.begun.acquire().await.expect("a turn").forget();
        let off = app.save_setting(Setting::Help(false)).await;
        off.expect("a switch");
        models.go.add_permits(1);
    };
    let (step, ()) = tokio::join!(app.connect_server(new(ADDRESS, KEY)), off);
    assert!(matches!(step, Err(AppError::Help(HelpProblem::Off))));
    assert_eq!(now(&app).await, "none");
}

#[tokio::test]
async fn a_text_goes_only_to_the_model_that_the_person_read() {
    let models = False::new(better, 1);
    let app = ready(Arc::clone(&models)).await;
    let help = ask(&app).await;
    app.choose_model("large").await.expect("a model");
    let other = app.send_help(&help.id, ADDRESS, "small").await;
    assert_eq!(problem(other), ServerProblem::NoModel);
    assert_eq!(models.got().len(), 1, "only the list");
    assert!(app.send_help(&help.id, ADDRESS, "large").await.is_ok());
}
