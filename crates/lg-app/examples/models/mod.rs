//! An invented server of models for the interface in a browser. No request leaves.

use std::future::{pending, ready};

use lg_sources::net::Later;
use lg_sources::net::model::{Model, ModelError, Models, Said, Server};

/// The only server that answers.
const HOST: &str = "models.example";
/// A key that the server does not accept.
const WRONG: &str = "wrong-key";
/// What the server does is the name of its model.
const NAMES: [&str; 4] = ["Good", "Chatty", "Slow", "Poor"];

/// The invented server.
pub struct Invented;

impl Invented {
    fn check(server: &Server) -> Result<(), ModelError> {
        if server.address.host() != HOST {
            return Err(ModelError::Unreachable);
        }
        match &server.key {
            Some(key) if key.reveal() != WRONG => Ok(()),
            _ => Err(ModelError::Key),
        }
    }

    fn say(model: &Model, text: &str) -> Result<Said, ModelError> {
        let code = text
            .split("=== ")
            .nth(1)
            .and_then(|rest| rest.split(' ').next())
            .unwrap_or_default();
        let text = match model.name.as_str() {
            "Good" => {
                format!(r#"{{"request":"{code}","lines":[{{"fact":1,"text":"Built things"}}]}}"#)
            }
            "Chatty" => "What a nice job!".to_owned(),
            _ => return Err(ModelError::Credit),
        };
        Ok(Said {
            text,
            is_question_cut: false,
        })
    }
}

impl Models for Invented {
    fn list<'a>(&'a self, server: &'a Server) -> Later<'a, Result<Vec<Model>, ModelError>> {
        let models = NAMES.map(|name| Model {
            id: name.to_lowercase(),
            name: name.to_owned(),
            longest: None,
        });
        Box::pin(ready(Self::check(server).map(|()| models.into())))
    }

    fn ask<'a>(
        &'a self,
        server: &'a Server,
        model: &'a Model,
        text: &'a str,
    ) -> Later<'a, Result<Said, ModelError>> {
        if model.name == "Slow" {
            return Box::pin(pending());
        }
        Box::pin(ready(
            Self::check(server).and_then(|()| Self::say(model, text)),
        ))
    }
}
