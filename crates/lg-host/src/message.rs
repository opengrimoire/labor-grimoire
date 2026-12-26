//! What the extension and the app say to each other. The program between them knows only what it needs: which message it
//! is, and a job that has to wait until the app opens.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Version of the messages. Another one is never guessed, because the extension and the app can have different ages.
pub const VERSION: u32 = 1;

/// Something that the extension asks for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    /// Version of the messages of the extension.
    pub version: u32,
    /// Number that the answer repeats.
    pub id: u32,
    /// What it asks for. The app reads it, with its own types and limits.
    pub ask: Value,
}

/// What every version of a request has.
#[derive(Deserialize)]
struct Head {
    version: u32,
    id: u32,
}

impl Request {
    /// Reads a request of this version.
    ///
    /// # Errors
    ///
    /// Fails with the answer that says why, for a request of another version or one that cannot be read.
    pub fn read(bytes: &[u8]) -> Result<Self, Answer> {
        let unreadable = |id| Answer::failed(id, Failure::Unreadable);
        let head: Head = serde_json::from_slice(bytes).map_err(|_| unreadable(0))?;
        match head.version.cmp(&VERSION) {
            std::cmp::Ordering::Less => Err(Answer::failed(head.id, Failure::OldExtension)),
            std::cmp::Ordering::Greater => Err(Answer::failed(head.id, Failure::OldApp)),
            std::cmp::Ordering::Equal => {
                serde_json::from_slice(bytes).map_err(|_| unreadable(head.id))
            }
        }
    }
}

/// The answer to one request.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answer {
    /// Version of the messages of the app.
    pub version: u32,
    /// Number of the request.
    pub id: u32,
    /// What happened.
    pub result: Outcome,
}

impl Answer {
    /// The app did what the request asks.
    #[must_use]
    pub const fn new(id: u32, result: Outcome) -> Self {
        Self {
            version: VERSION,
            id,
            result,
        }
    }

    /// The app did not do it.
    #[must_use]
    pub const fn failed(id: u32, why: Failure) -> Self {
        Self::new(id, Outcome::Failed { why })
    }
}

/// What happened to a request.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "snake_case", deny_unknown_fields)]
pub enum Outcome {
    /// It is done.
    Done {
        /// What the request asked for.
        value: Value,
    },
    /// The app is closed. It takes the job when it opens.
    Waits,
    /// It did not happen.
    Failed {
        /// The reason.
        why: Failure,
    },
}

/// Why a request did not happen. The extension has the words for each one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Failure {
    /// The app is not open.
    Closed,
    /// The app is open, but it does not answer in time.
    Busy,
    /// The app is older than the extension.
    OldApp,
    /// The extension is older than the app.
    OldExtension,
    /// The request or the answer has something that nobody can read.
    Unreadable,
    /// The answer is too long for one message.
    TooLarge,
    /// The app cannot store anything now.
    NotKept,
    /// The app does not accept this content.
    Refused,
    /// The application does not have this file yet.
    NotReady,
    /// The application is not there any more.
    NoJob,
    /// The files changed, so the parts that came before belong to other ones.
    Changed,
    /// Too many jobs wait for the app.
    Full,
}

/// A job of a page, as the person saw it before saving.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoundJob {
    /// Address of the page.
    pub address: String,
    /// The text of the posting.
    pub text: String,
    /// Name of the job, or an empty text.
    #[serde(default)]
    pub title: String,
    /// Name of the company, or an empty text.
    #[serde(default)]
    pub company: String,
    /// Where the job is, or an empty text.
    #[serde(default)]
    pub place: String,
    /// What it pays, in the words of the page, or an empty text.
    #[serde(default)]
    pub salary: String,
    /// Type of contract, in the words of the page, or an empty text.
    #[serde(default)]
    pub contract: String,
    /// Day of the posting, as `2026-12-25`, or an empty text.
    #[serde(default)]
    pub posted: String,
}

/// Name of the message that saves a job.
const SAVE_JOB: &str = "save_job";

impl FoundJob {
    /// Reads the job of a message that saves one, or returns nothing for another message or one with a wrong shape.
    #[must_use]
    pub fn of(ask: &Value) -> Option<Self> {
        let mut fields = ask.as_object()?.clone();
        if fields.remove("ask")? != SAVE_JOB {
            return None;
        }
        serde_json::from_value(Value::Object(fields)).ok()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn read(value: &Value) -> Result<Request, Failure> {
        Request::read(value.to_string().as_bytes()).map_err(|answer| match answer.result {
            Outcome::Failed { why } => why,
            other => panic!("{other:?}"),
        })
    }

    #[test]
    fn a_request_of_another_version_says_which_side_is_old() {
        let ask = json!({"ask": "hello"});
        let now = json!({"version": VERSION, "id": 3, "ask": ask});
        assert_eq!(read(&now).expect("a request").ask, ask);
        // A newer version can have parts that nobody knows here.
        let newer = json!({"version": VERSION + 1, "id": 3, "ask": ask, "more": true});
        assert_eq!(read(&newer), Err(Failure::OldApp));
        let older = json!({"version": VERSION - 1, "id": 3});
        assert_eq!(read(&older), Err(Failure::OldExtension));
        let strange = json!({"version": VERSION, "id": 3, "ask": ask, "more": true});
        assert_eq!(read(&strange), Err(Failure::Unreadable));
        assert_eq!(read(&json!([])), Err(Failure::Unreadable));
    }

    #[test]
    fn only_a_message_that_saves_a_job_has_one() {
        let job = json!({"ask": "save_job", "address": "https://jobs.example/1", "text": "Baker"});
        assert_eq!(FoundJob::of(&job).expect("a job").text, "Baker");
        let other = json!({"ask": "plan", "address": "https://jobs.example/1", "text": "Baker"});
        assert_eq!(FoundJob::of(&other), None);
        let strange = json!({"ask": "save_job", "address": "", "text": "", "run": "this"});
        assert_eq!(FoundJob::of(&strange), None);
        assert_eq!(FoundJob::of(&json!("save_job")), None);
    }
}
