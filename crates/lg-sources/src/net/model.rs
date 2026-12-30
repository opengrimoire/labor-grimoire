//! The server of a model that the person chose. Only the person makes the app ask it.
//!
//! This client is apart from the one for the job sites, because its rules are other ones. It sends a key, so it never
//! follows a server to another address, and it asks over plain http only on this computer. A text of the server never
//! comes back in an error, because it can repeat a part of the key.

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use reqwest::header::{self, HeaderValue};
use reqwest::{Client, RequestBuilder, redirect};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;
use url::{Host, Url};

use super::{CLIENT_NAME, CONNECT, Later};
use crate::words::short;

/// The version of the Anthropic format that this file writes and reads.
const ANTHROPIC_VERSION: &str = "2026-10-21";

/// The longest answer that the Anthropic format asks for, in tokens. The longest answer of the app, a whole CV, fits.
const LONGEST_ANSWER: u32 = 32_000;

/// The largest list of models.
const LARGEST_LIST: usize = 8_000_000;

/// The largest answer of a model.
const LARGEST_ANSWER: usize = 1_000_000;

/// How many models of a list are kept.
const MOST_MODELS: usize = 2_000;

/// The longest name that a model can have for its server.
const LONGEST_NAME: usize = 200;

/// The longest key.
const LONGEST_KEY: usize = 4_096;

/// The longest address of a server.
const LONGEST_ADDRESS: usize = 500;

/// How many letters one token has at most in a usual text. A model that counts fewer tokens did not read everything.
const LETTERS_OF_TOKEN: usize = 8;

/// How a server wants its questions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dialect {
    /// The format that most servers understand, also those on the computer of the person.
    Compatible,
    /// The format of Anthropic.
    Anthropic,
}

/// Why a server gives no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error, Serialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum ModelError {
    /// It is not an address of a server.
    #[error("it is not an address of a server")]
    Address,
    /// Others on the way could read the key and the text.
    #[error("the address is not safe")]
    NotSafe,
    /// The text cannot be a key.
    #[error("the text cannot be a key")]
    NoKey,
    /// The server does not accept the key, or wants one.
    #[error("the server does not accept the key")]
    Key,
    /// The account has no credit, or came to its limit of cost.
    #[error("the account has no credit")]
    Credit,
    /// The server does not know the address or the model.
    #[error("the server does not know the address or the model")]
    NotFound,
    /// The server has too much work or a fault.
    #[error("the server has too much work")]
    Busy,
    /// The model cannot read so much text.
    #[error("the text is too long for the model")]
    TooLong,
    /// The answer ended before its end.
    #[error("the answer is not complete")]
    Cut,
    /// The model does not want to answer.
    #[error("the model does not answer this")]
    Declined,
    /// The answer has too many letters.
    #[error("the answer is too large")]
    TooLarge,
    /// The answer took too long.
    #[error("the server is too slow")]
    TooSlow,
    /// The answer is not in the format of the server.
    #[error("the answer has another format")]
    Unreadable,
    /// The server cannot be reached.
    #[error("the server cannot be reached")]
    Unreachable,
    /// The server refused for another reason.
    #[error("the server refused with the number {status}")]
    Refused {
        /// The HTTP number.
        status: u16,
    },
}

/// The address of a server, with the path that comes before the name of each service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerAddress(Url);

impl ServerAddress {
    /// Reads what the person wrote. An address without a path gets the usual one.
    ///
    /// # Errors
    ///
    /// Fails if it is not an address, or if others could read what the app sends there.
    pub fn read(text: &str) -> Result<Self, ModelError> {
        let text = text.trim();
        if text.len() > LONGEST_ADDRESS {
            return Err(ModelError::Address);
        }
        let mut url = Url::parse(text).map_err(|_| ModelError::Address)?;
        let is_here = match url.host() {
            Some(Host::Domain(name)) => name == "localhost",
            Some(Host::Ipv4(ip)) => ip.is_loopback(),
            Some(Host::Ipv6(ip)) => ip.is_loopback(),
            None => return Err(ModelError::Address),
        };
        match url.scheme() {
            "https" => {}
            "http" if is_here => {}
            "http" => return Err(ModelError::NotSafe),
            _ => return Err(ModelError::Address),
        }
        let has_more = url.query().is_some() || url.fragment().is_some();
        if has_more || !url.username().is_empty() || url.password().is_some() {
            return Err(ModelError::Address);
        }
        let path = url.path().trim_end_matches('/').to_owned();
        url.set_path(if path.is_empty() { "/v1" } else { &path });
        Ok(Self(url))
    }

    /// The whole address.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// The name that tells the person who gets the text, with the port when it is not the usual one.
    #[must_use]
    pub fn host(&self) -> String {
        let host = self.0.host_str().unwrap_or_default();
        match self.0.port() {
            Some(port) => format!("{host}:{port}"),
            None => host.to_owned(),
        }
    }

    fn service(&self, name: &str) -> Url {
        let mut url = self.0.clone();
        url.set_path(&format!("{}/{name}", self.0.path()));
        url
    }
}

/// A key of the person. It has no `Debug` and no `Serialize`, so no log and no message can have it.
#[derive(Clone, PartialEq, Eq)]
pub struct Key(String);

impl Key {
    /// Reads what the person pasted.
    ///
    /// # Errors
    ///
    /// Fails if no key looks like this. The error does not repeat it.
    pub fn read(text: &str) -> Result<Self, ModelError> {
        let text = text.trim();
        let is_key = (1..=LONGEST_KEY).contains(&text.len())
            && text.bytes().all(|letter| letter.is_ascii_graphic());
        if is_key {
            Ok(Self(text.to_owned()))
        } else {
            Err(ModelError::NoKey)
        }
    }

    /// The letters, for the storage of the system and for nothing else.
    #[must_use]
    pub fn reveal(&self) -> &str {
        &self.0
    }
}

/// Who gets a question.
#[derive(Clone)]
pub struct Server {
    /// How it wants its questions.
    pub dialect: Dialect,
    /// Where it is.
    pub address: ServerAddress,
    /// The key for this address. A server on this computer mostly needs none.
    pub key: Option<Key>,
}

/// A model of a server.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Model {
    /// The name for the server.
    pub id: String,
    /// The name for a person.
    pub name: String,
    /// The longest answer that it can give, in tokens, when the server says it.
    pub longest: Option<u32>,
}

impl Model {
    /// Whether a server can have a model with this name.
    #[must_use]
    pub fn is_usable(&self) -> bool {
        (1..=LONGEST_NAME).contains(&self.id.len()) && !self.id.chars().any(char::is_control)
    }
}

/// What a model said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    /// Its words.
    pub text: String,
    /// It counted far fewer tokens than the question has, so it probably did not read all of it. It is only a guess.
    pub is_question_cut: bool,
}

/// The servers of models. A test gives invented ones.
pub trait Models: Send + Sync {
    /// Asks which models there are.
    fn list<'a>(&'a self, server: &'a Server) -> Later<'a, Result<Vec<Model>, ModelError>>;

    /// Sends a text to a model. When the answer is dropped, the connection closes.
    fn ask<'a>(
        &'a self,
        server: &'a Server,
        model: &'a Model,
        text: &'a str,
    ) -> Later<'a, Result<Said, ModelError>>;
}

/// No server at all, for an app that must not use the network.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoModels;

impl Models for NoModels {
    fn list<'a>(&'a self, _server: &'a Server) -> Later<'a, Result<Vec<Model>, ModelError>> {
        Box::pin(std::future::ready(Err(ModelError::Unreachable)))
    }

    fn ask<'a>(
        &'a self,
        _server: &'a Server,
        _model: &'a Model,
        _text: &'a str,
    ) -> Later<'a, Result<Said, ModelError>> {
        Box::pin(std::future::ready(Err(ModelError::Unreachable)))
    }
}

/// Asks real servers.
#[derive(Clone)]
pub struct ModelNet {
    client: Client,
    /// How long a list may take.
    list: Duration,
    /// How long an answer may take. A model on a small computer writes slowly, and the person can stop it.
    ask: Duration,
}

impl ModelNet {
    /// Prepares the way to the servers. It asks nothing yet.
    ///
    /// # Errors
    ///
    /// Fails when the system gives no way to open safe connections.
    pub fn new() -> Result<Self, reqwest::Error> {
        // This name always means this computer, whatever the network says about it. The address gives the port.
        let here = [
            SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
            SocketAddr::from((Ipv6Addr::LOCALHOST, 0)),
        ];
        let client = Client::builder()
            .user_agent(CLIENT_NAME)
            .redirect(redirect::Policy::none())
            .referer(false)
            .no_proxy()
            .connect_timeout(CONNECT)
            // A model can think for minutes, and some networks close a connection where nothing moves.
            .tcp_keepalive(Duration::from_secs(30))
            .pool_max_idle_per_host(0)
            .resolve_to_addrs("localhost", &here)
            .build()?;
        Ok(Self {
            client,
            list: Duration::from_secs(30),
            ask: Duration::from_secs(600),
        })
    }

    /// Sends one request and reads its answer as data.
    async fn call(
        &self,
        server: &Server,
        request: RequestBuilder,
        most: usize,
        patience: Duration,
    ) -> Result<Value, ModelError> {
        let mut request = request.header(header::ACCEPT, "application/json");
        if server.dialect == Dialect::Anthropic {
            request = request.header("anthropic-version", ANTHROPIC_VERSION);
        }
        if let Some(key) = &server.key {
            let mut value = HeaderValue::from_str(&format!("Bearer {}", key.reveal()))
                .map_err(|_| ModelError::NoKey)?;
            value.set_sensitive(true);
            request = request.header(header::AUTHORIZATION, value);
        }
        let answer = async {
            let mut response = request.send().await.map_err(|error| problem(&error))?;
            let status = response.status();
            if status.is_redirection() {
                return Err(ModelError::NotFound);
            }
            let mut bytes = Vec::new();
            while let Some(part) = response.chunk().await.map_err(|error| problem(&error))? {
                if bytes.len() + part.len() > most {
                    // The number says more than the size of a page with an error.
                    return Err(if status.is_success() {
                        ModelError::TooLarge
                    } else {
                        refusal(status.as_u16(), &Value::Null)
                    });
                }
                bytes.extend_from_slice(&part);
            }
            let body = serde_json::from_slice::<Value>(&bytes);
            if !status.is_success() {
                return Err(refusal(status.as_u16(), &body.unwrap_or(Value::Null)));
            }
            body.map_err(|_| ModelError::Unreadable)
        };
        tokio::time::timeout(patience, answer)
            .await
            .unwrap_or(Err(ModelError::TooSlow))
    }

    async fn list(&self, server: &Server) -> Result<Vec<Model>, ModelError> {
        let mut address = server.address.service("models");
        if server.dialect == Dialect::Anthropic {
            // The largest page, so one request is enough.
            address.set_query(Some("limit=1000"));
        }
        let request = self.client.get(address);
        let body = self.call(server, request, LARGEST_LIST, self.list).await?;
        models(&body)
    }

    async fn ask(&self, server: &Server, model: &Model, text: &str) -> Result<Said, ModelError> {
        let messages = json!([{ "role": "user", "content": text }]);
        let (service, body) = match server.dialect {
            // The names of a limit of the answer are not the same in all servers, so the app only stops reading.
            Dialect::Compatible => (
                "chat/completions",
                json!({ "model": model.id, "messages": messages, "stream": false }),
            ),
            Dialect::Anthropic => {
                let longest = model
                    .longest
                    .map_or(LONGEST_ANSWER, |most| most.min(LONGEST_ANSWER));
                (
                    "messages",
                    json!({ "model": model.id, "messages": messages, "max_tokens": longest }),
                )
            }
        };
        let request = self
            .client
            .post(server.address.service(service))
            .header(header::CONTENT_TYPE, "application/json")
            .body(body.to_string());
        let body = self.call(server, request, LARGEST_ANSWER, self.ask).await?;
        let (words, read) = match server.dialect {
            Dialect::Compatible => compatible(&body)?,
            Dialect::Anthropic => anthropic(&body)?,
        };
        Ok(Said {
            is_question_cut: read
                .filter(|read| *read > 0)
                .is_some_and(|read| text.chars().count() / LETTERS_OF_TOKEN > read),
            text: words,
        })
    }
}

impl Models for ModelNet {
    fn list<'a>(&'a self, server: &'a Server) -> Later<'a, Result<Vec<Model>, ModelError>> {
        Box::pin(Self::list(self, server))
    }

    fn ask<'a>(
        &'a self,
        server: &'a Server,
        model: &'a Model,
        text: &'a str,
    ) -> Later<'a, Result<Said, ModelError>> {
        Box::pin(Self::ask(self, server, model, text))
    }
}

fn problem(error: &reqwest::Error) -> ModelError {
    if error.is_timeout() {
        ModelError::TooSlow
    } else if error.is_decode() {
        ModelError::Unreadable
    } else {
        ModelError::Unreachable
    }
}

/// The reason behind a number and the codes that come with it. The message for people stays out.
fn refusal(status: u16, body: &Value) -> ModelError {
    let error = &body["error"];
    let codes = [
        &error["code"],
        &error["type"],
        &error["details"]["error_code"],
        &body["code"],
    ];
    let has = |code: &str| codes.iter().any(|known| known.as_str() == Some(code));
    if [
        "insufficient_quota",
        "billing_error",
        "enforced_spend_limit_reached",
    ]
    .into_iter()
    .any(has)
    {
        return ModelError::Credit;
    }
    if has("context_length_exceeded") {
        return ModelError::TooLong;
    }
    match status {
        401 => ModelError::Key,
        402 => ModelError::Credit,
        404 => ModelError::NotFound,
        413 => ModelError::TooLong,
        408 | 504 => ModelError::TooSlow,
        429 | 500 | 502 | 503 | 529 => ModelError::Busy,
        _ => ModelError::Refused { status },
    }
}

/// The error that some servers put in an answer that says that it is good.
fn hidden_refusal(holder: &Value) -> Option<ModelError> {
    let error = holder.get("error").filter(|error| !error.is_null())?;
    let code = &error["code"];
    let status = code
        .as_u64()
        .or_else(|| code.as_str()?.parse().ok())
        .and_then(|code| u16::try_from(code).ok())
        .filter(|code| (400..600).contains(code));
    Some(refusal(status.unwrap_or(200), holder))
}

fn models(body: &Value) -> Result<Vec<Model>, ModelError> {
    if let Some(refusal) = hidden_refusal(body) {
        return Err(refusal);
    }
    let list = match (body, &body["data"]) {
        (Value::Array(list), _) | (_, Value::Array(list)) => list,
        // A server without any model.
        (_, Value::Null) if body["object"] == "list" => return Ok(Vec::new()),
        _ => return Err(ModelError::Unreadable),
    };
    let read = |model: &Value| {
        let id = model["id"].as_str()?;
        let names = ["display_name", "name"];
        let name = names
            .iter()
            .filter_map(|field| model[*field].as_str())
            .map(short)
            .find(|name| !name.is_empty());
        let model = Model {
            id: id.to_owned(),
            name: name.unwrap_or_else(|| short(id)),
            longest: model["max_tokens"]
                .as_u64()
                .and_then(|most| u32::try_from(most).ok())
                .filter(|most| *most > 0),
        };
        model.is_usable().then_some(model)
    };
    let mut models: Vec<Model> = Vec::new();
    for model in list.iter().filter_map(read) {
        // A name chooses one model, so a second one with the same name could never be chosen.
        if models.len() < MOST_MODELS && models.iter().all(|other| other.id != model.id) {
            models.push(model);
        }
    }
    Ok(models)
}

/// The words of an answer and how many tokens of the question the model read.
type Words = (String, Option<usize>);

fn count(number: &Value) -> Option<usize> {
    number
        .as_u64()
        .and_then(|count| usize::try_from(count).ok())
}

fn compatible(body: &Value) -> Result<Words, ModelError> {
    let choice = &body["choices"][0];
    if let Some(refusal) = hidden_refusal(body).or_else(|| hidden_refusal(choice)) {
        return Err(refusal);
    }
    match choice["finish_reason"].as_str() {
        Some("length") => return Err(ModelError::Cut),
        Some("content_filter") => return Err(ModelError::Declined),
        _ => {}
    }
    let message = &choice["message"];
    let text = match &message["content"] {
        Value::String(text) => text.clone(),
        Value::Array(parts) => texts(parts),
        _ => String::new(),
    };
    if !text.trim().is_empty() {
        return Ok((text, count(&body["usage"]["prompt_tokens"])));
    }
    Err(if message["refusal"].is_string() {
        ModelError::Declined
    } else {
        ModelError::Unreadable
    })
}

fn anthropic(body: &Value) -> Result<Words, ModelError> {
    match body["stop_reason"].as_str() {
        Some("max_tokens" | "model_context_window_exceeded") => return Err(ModelError::Cut),
        Some("refusal") => return Err(ModelError::Declined),
        _ => {}
    }
    let parts = body["content"].as_array().ok_or(ModelError::Unreadable)?;
    let text = texts(parts);
    if text.trim().is_empty() {
        return Err(ModelError::Unreadable);
    }
    Ok((text, count(&body["usage"]["input_tokens"])))
}

/// The parts that are text, one after another. Other parts are thoughts and tools.
fn texts(parts: &[Value]) -> String {
    let texts = parts.iter().filter(|part| part["type"] == "text");
    texts.filter_map(|part| part["text"].as_str()).collect()
}

#[cfg(test)]
mod tests;
