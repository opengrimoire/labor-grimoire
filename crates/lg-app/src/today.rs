//! What needs the person now, over all applications.

use std::cmp::Reverse;
use std::collections::HashMap;

use lg_core::language::Language;
use lg_core::life::Stage;
use lg_core::profile::Id;
use lg_forms::form::same_question;
use lg_forms::plan::Field;
use serde::Serialize;

use crate::answers::{Application, Target, shared};
use crate::letter::Progress;
use crate::session::Steps;
use crate::{App, AppError};

/// A question that some applications wait for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Waiting {
    /// The question. When several forms ask it, this is the one of the first job.
    pub field: Field,
    /// The language of the form.
    pub language: Language,
    /// Everywhere that one answer goes.
    pub targets: Vec<Target>,
}

/// What needs the person now. The last job that was saved is first in each list of jobs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TodayView {
    /// The one that most applications ask is first.
    pub questions: Vec<Waiting>,
    /// The jobs whose letter the person has to finish.
    pub letters: Vec<Id>,
    /// The jobs whose files the app could not make.
    pub failed: Vec<Id>,
    /// The applications that wait for nothing and that the person did not send.
    pub ready: Vec<Id>,
    /// The steps that are possible.
    #[serde(flatten)]
    pub steps: Steps,
}

impl App {
    /// What needs the person now. The same question of several forms is one, when one answer is right for all of them.
    ///
    /// # Errors
    ///
    /// Fails if the jobs cannot be read.
    pub async fn today(&self) -> Result<TodayView, AppError> {
        let session = self.session.lock().await;
        let answering = self.answering(&session);
        let mut view = TodayView {
            questions: Vec::new(),
            letters: Vec::new(),
            failed: Vec::new(),
            ready: Vec::new(),
            steps: session.steps(),
        };
        let mut places: HashMap<(String, Option<String>), usize> = HashMap::new();
        for job in self.store.prepared_jobs().await? {
            let application = Application::from(&job);
            let letter = answering.letter(&application);
            let mut waits_for_letter = letter == Progress::Unfinished;
            let mut is_waiting = false;
            for field in answering.plan(&application, &letter) {
                if !field.is_waiting() {
                    continue;
                }
                is_waiting = true;
                if field.requires_letter() {
                    waits_for_letter = true;
                    continue;
                }
                let target = Target {
                    job: job.id.clone(),
                    key: field.asked.key.clone(),
                };
                let name = shared(&field).map(|(_, country)| {
                    let country = country.map(str::to_owned);
                    (same_question(&field.asked.question), country)
                });
                if let Some(name) = name {
                    if let Some(&place) = places.get(&name) {
                        view.questions[place].targets.push(target);
                        continue;
                    }
                    places.insert(name, view.questions.len());
                }
                view.questions.push(Waiting {
                    field,
                    language: job.about.language,
                    targets: vec![target],
                });
            }
            let has_failed = matches!(job.life.stage, Stage::Prepared { failed: Some(_) });
            if has_failed {
                view.failed.push(job.id.clone());
            }
            if waits_for_letter {
                view.letters.push(job.id);
            } else if !is_waiting && !has_failed {
                view.ready.push(job.id);
            }
        }
        view.questions
            .sort_by_key(|question| Reverse(question.targets.len()));
        Ok(view)
    }
}

#[cfg(test)]
mod tests {
    use lg_core::life::{Event, Failed, Life};
    use lg_core::profile::{Person, Profile};
    use lg_forms::answer::{Basis, Period, Value};
    use lg_store::Write;

    use super::*;
    use crate::{Dossier, Happened, LetterChange, Reply};
    use lg_core::letter::Place;

    async fn app() -> App {
        let person = Person {
            name: "Lucía Ferrer Montes".to_owned(),
            email: "lucia@example.com".to_owned(),
            phone: "222 555 0101".to_owned(),
            place: "Puebla, Puebla".to_owned(),
            country: "MX".to_owned(),
            links: Vec::new(),
        };
        let dossier = Dossier {
            profile: Profile {
                person,
                ..Profile::default()
            },
            ..Dossier::default()
        };
        App::sample(&dossier, None).await.expect("an app")
    }

    /// A job after the work of the app, without the time that it takes.
    async fn finished(app: &App, title: &str, failed: Option<Failed>) -> Id {
        let posting = format!("{title}\nUbicación: Puebla, México\n\nRequisitos:\n- Cocina\n");
        let id = app.add_job(&posting).await.expect("a job").view.row.id;
        let life = Life::default()
            .next(Event::Prepare)
            .and_then(|life| life.next(Event::Finish(failed)))
            .expect("an end");
        app.store
            .write(&[Write::Life(&id, &life)])
            .await
            .expect("a life");
        id
    }

    async fn answer_all(app: &App) {
        for question in app.today().await.expect("today").questions {
            let value = if question.field.asked.question.label == "Pretensión salarial" {
                Value::Salary {
                    cents: 1_400_000,
                    currency: "MXN".to_owned(),
                    period: Period::Month,
                    basis: Basis::Net,
                }
            } else {
                Value::Notice { days: 14 }
            };
            let reply = Reply::Write { value, here: false };
            app.reply(&question.targets, &reply, None)
                .await
                .expect("an answer");
        }
    }

    #[tokio::test]
    async fn an_application_is_only_where_something_can_be_done() {
        let app = app().await;
        let cook = finished(&app, "Cocinera", None).await;
        let baker = finished(&app, "Panadera", None).await;
        let broken = finished(&app, "Mesera", Some(Failed::Full)).await;
        app.add_job("Costurera\n\nRequisitos:\n- Máquina recta\n")
            .await
            .expect("a job that is only saved");
        let today = app.today().await.expect("today");
        assert_eq!(today.questions.len(), 2);
        assert_eq!(today.questions[0].targets.len(), 3);
        assert!(today.ready.is_empty() && today.letters.is_empty());
        assert_eq!(today.failed, std::slice::from_ref(&broken));

        answer_all(&app).await;
        let today = app.today().await.expect("today");
        assert!(today.questions.is_empty());
        assert_eq!(today.ready, [baker.clone(), cook.clone()]);
        assert_eq!(today.failed, [broken]);

        // A letter that somebody began has to be finished first.
        let change = LetterChange::Write {
            place: Place::Greeting,
            text: "Hola:".to_owned(),
        };
        app.change_letter(&cook, change, None)
            .await
            .expect("a letter");
        let today = app.today().await.expect("today");
        assert_eq!(
            (today.letters, today.ready),
            (vec![cook], vec![baker.clone()])
        );

        app.happen(&[baker], Happened::Send { on: None })
            .await
            .expect("it was sent");
        assert!(app.today().await.expect("today").ready.is_empty());
    }
}
