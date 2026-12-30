//! What the program does: it takes each request of the browser to the open app, and brings the answer back.

use std::path::Path;
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncWrite};
use tokio::time::timeout;

use crate::door::{Visit, VisitError, visit};
use crate::frame::{self, FrameError};
use crate::message::{Answer, Failure, FoundJob, Outcome, Request};
use crate::waiting::{WaitError, leave};

/// How long the app can take for one answer.
const LONGEST_ANSWER: Duration = Duration::from_secs(10);
/// How long it can take for a file, because it can have to make the files of other applications first.
const LONGEST_FILE: Duration = Duration::from_mins(1);

/// Carries messages until the browser ends the stream.
///
/// Each request has its own way to the app, so the app can close and open between two of them.
///
/// # Errors
///
/// Fails if the browser sends something that is not a message, or does not take the answers.
pub async fn serve(
    data: &Path,
    from: &mut (impl AsyncRead + Unpin),
    to: &mut (impl AsyncWrite + Unpin),
) -> Result<(), FrameError> {
    while let Some(bytes) = frame::read(from).await? {
        let answer = match Request::read(&bytes) {
            Ok(request) => carry(data, &request, &bytes).await,
            Err(answer) => answer,
        };
        let id = answer.id;
        match frame::write(to, &bytes_of(&answer)?).await {
            Err(FrameError::TooLarge(_)) => {
                let answer = Answer::failed(id, Failure::TooLarge);
                frame::write(to, &bytes_of(&answer)?).await?;
            }
            result => result?,
        }
    }
    Ok(())
}

fn bytes_of(answer: &Answer) -> Result<Vec<u8>, FrameError> {
    Ok(serde_json::to_vec(answer).map_err(std::io::Error::from)?)
}

async fn carry(data: &Path, request: &Request, bytes: &[u8]) -> Answer {
    let longest = if request.ask["ask"] == "file" {
        LONGEST_FILE
    } else {
        LONGEST_ANSWER
    };
    let asked = timeout(longest, ask(data, bytes)).await;
    let answer = match asked.map_err(VisitError::from) {
        Ok(Ok(answer)) if answer.id == request.id => answer,
        Ok(Ok(_)) => Answer::failed(request.id, Failure::Unreadable),
        Ok(Err(error)) | Err(error) => {
            eprintln!("The app does not answer: {error}");
            let why = match error {
                VisitError::Silent(_) => Failure::Busy,
                _ => Failure::Closed,
            };
            Answer::failed(request.id, why)
        }
    };
    let Outcome::Failed {
        why: Failure::Closed | Failure::Busy | Failure::NotKept,
    } = answer.result
    else {
        return answer;
    };
    // The app can have stored the job before the answer was lost. The same job again changes nothing there.
    let Some(job) = FoundJob::of(&request.ask) else {
        return answer;
    };
    match leave(data, &job) {
        Ok(()) => Answer::new(request.id, Outcome::Waits),
        Err(WaitError::Full) => Answer::failed(request.id, Failure::Full),
        Err(error) => {
            eprintln!("The job cannot wait: {error}");
            answer
        }
    }
}

async fn ask(data: &Path, request: &[u8]) -> Result<Answer, VisitError> {
    let mut app = visit(data, Visit::Browser).await?;
    frame::write(&mut app, request).await?;
    let bytes = frame::read(&mut app).await?;
    let bytes = bytes.ok_or_else(|| std::io::Error::from(std::io::ErrorKind::UnexpectedEof))?;
    Ok(serde_json::from_slice(&bytes)?)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::waiting;
    use crate::{Door, message::VERSION};

    fn request(id: u32, ask: &Value) -> Vec<u8> {
        json!({"version": VERSION, "id": id, "ask": ask})
            .to_string()
            .into_bytes()
    }

    async fn answers(data: &Path, requests: &[Vec<u8>]) -> Vec<Answer> {
        let mut sent = Vec::new();
        for bytes in requests {
            frame::write(&mut sent, bytes).await.expect("a message");
        }
        let mut came = Vec::new();
        serve(data, &mut sent.as_slice(), &mut came)
            .await
            .expect("the end");
        let mut came = came.as_slice();
        let mut answers = Vec::new();
        while let Some(bytes) = frame::read(&mut came).await.expect("an answer") {
            answers.push(serde_json::from_slice(&bytes).expect("an answer"));
        }
        answers
    }

    fn save() -> Value {
        json!({"ask": "save_job", "address": "https://jobs.example/1", "text": "Baker"})
    }

    /// An app that gives these answers, one for each visitor. Nothing is an app that ends in the middle.
    async fn app(mut door: Door, results: Vec<Option<Outcome>>) {
        for result in results {
            let visitor = door.next().await.expect("a visitor");
            let (_, mut stream) = visitor.welcome().await.expect("the program");
            let bytes = frame::read(&mut stream)
                .await
                .expect("a request")
                .expect("a request");
            let Some(result) = result else { continue };
            let asked = Request::read(&bytes).expect("a request");
            let answer = serde_json::to_vec(&Answer::new(asked.id, result)).expect("a text");
            frame::write(&mut stream, &answer)
                .await
                .expect("the program");
        }
    }

    #[tokio::test]
    async fn without_the_app_only_a_job_waits() {
        let data = tempfile::tempdir().expect("a folder");
        let requests = [
            request(1, &json!({"ask": "hello"})),
            request(2, &save()),
            b"{}".to_vec(),
        ];
        let answers = answers(data.path(), &requests).await;
        assert_eq!(
            answers,
            [
                Answer::failed(1, Failure::Closed),
                Answer::new(2, Outcome::Waits),
                Answer::failed(0, Failure::Unreadable),
            ]
        );
        let jobs = waiting(data.path()).expect("the folder");
        assert_eq!(jobs[0].job.as_ref().expect("a job").text, "Baker");
    }

    #[tokio::test]
    async fn the_answers_of_the_app_come_back_in_order() {
        let data = tempfile::tempdir().expect("a folder");
        let door = Door::open(data.path()).expect("a door");
        let done = |value| Outcome::Done { value };
        let results = vec![Some(done(json!("one"))), Some(done(json!("two")))];
        let hello = json!({"ask": "hello"});
        let requests = [request(7, &hello), request(8, &hello)];
        let (answers, ()) = tokio::join!(answers(data.path(), &requests), app(door, results));
        assert_eq!(
            answers,
            [
                Answer::new(7, done(json!("one"))),
                Answer::new(8, done(json!("two")))
            ]
        );
    }

    #[tokio::test]
    async fn a_job_waits_when_the_app_ends_in_the_middle_or_cannot_store_it() {
        let data = tempfile::tempdir().expect("a folder");
        let door = Door::open(data.path()).expect("a door");
        let refused = Outcome::Failed {
            why: Failure::NotKept,
        };
        let requests = [request(1, &save()), request(2, &save())];
        let (answers, ()) = tokio::join!(
            answers(data.path(), &requests),
            app(door, vec![None, Some(refused)])
        );
        assert_eq!(
            answers,
            [
                Answer::new(1, Outcome::Waits),
                Answer::new(2, Outcome::Waits)
            ]
        );
        assert_eq!(waiting(data.path()).expect("the folder").len(), 2);
    }
}
