//! A small check of a JSON schema, with only the keywords that the schema of JSON Resume uses. A keyword that it does
//! not know is a problem of its own, so a newer schema cannot pass without a look.

use jiff::civil::Date;
use serde_json::Value;

/// The dates of the standard, the only pattern that the check understands.
const DATES: &str = "^([1-2][0-9]{3}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])|[1-2][0-9]{3}-(0[1-9]|1[0-2])|[1-2][0-9]{3})$";

/// Keywords that explain and do not restrict.
const NOTES: [&str; 5] = ["$schema", "$id", "title", "description", "definitions"];

/// Everything that is wrong in the value, with its place.
pub fn problems(schema: &Value, value: &Value) -> Vec<String> {
    let mut found = Vec::new();
    check(schema, schema, value, "", &mut found);
    found
}

fn check(root: &Value, schema: &Value, value: &Value, at: &str, found: &mut Vec<String>) {
    let Value::Object(rules) = schema else {
        found.push(format!("{at}: the schema is not an object"));
        return;
    };
    for (keyword, rule) in rules {
        match keyword.as_str() {
            "$ref" => {
                let place = rule.as_str().and_then(|text| text.strip_prefix('#'));
                match place.and_then(|place| root.pointer(place)) {
                    Some(schema) => check(root, schema, value, at, found),
                    None => found.push(format!("{at}: no schema at {rule}")),
                }
            }
            "type" if !has_type(rule, value) => found.push(format!("{at}: not of type {rule}")),
            "type" => {}
            "properties" => {
                for (key, schema) in rule.as_object().into_iter().flatten() {
                    if let Some(value) = value.get(key) {
                        check(root, schema, value, &format!("{at}/{key}"), found);
                    }
                }
            }
            "additionalProperties" => {
                let known = rules.get("properties");
                let extra = value.as_object().into_iter().flatten();
                for (key, value) in
                    extra.filter(|(key, _)| known.is_none_or(|known| known.get(key).is_none()))
                {
                    match rule {
                        Value::Bool(true) => {}
                        Value::Bool(false) => found.push(format!("{at}: unknown field {key}")),
                        schema => check(root, schema, value, &format!("{at}/{key}"), found),
                    }
                }
            }
            "items" => {
                for (place, value) in value.as_array().into_iter().flatten().enumerate() {
                    check(root, rule, value, &format!("{at}/{place}"), found);
                }
            }
            "anyOf" | "oneOf" => {
                let fits = rule
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|schema| {
                        let mut found = Vec::new();
                        check(root, schema, value, at, &mut found);
                        found.is_empty()
                    })
                    .count();
                if fits == 0 || (keyword == "oneOf" && fits > 1) {
                    found.push(format!("{at}: {fits} choices fit"));
                }
            }
            "pattern" if rule == DATES => {
                if value.as_str().is_some_and(|text| !is_date(text)) {
                    found.push(format!("{at}: not a date"));
                }
            }
            "format" => {
                let is_right = match (rule.as_str(), value.as_str()) {
                    (_, None) => true,
                    (Some("uri"), Some(text)) => text
                        .split_once("://")
                        .is_some_and(|(_, rest)| !rest.is_empty() && !text.contains(' ')),
                    (Some("email"), Some(text)) => text
                        .split_once('@')
                        .is_some_and(|(name, host)| !name.is_empty() && host.contains('.')),
                    _ => false,
                };
                if !is_right {
                    found.push(format!("{at}: not of format {rule}"));
                }
            }
            note if NOTES.contains(&note) => {}
            other => found.push(format!("{at}: the check does not know {other}")),
        }
    }
}

fn has_type(rule: &Value, value: &Value) -> bool {
    match rule.as_str() {
        Some("object") => value.is_object(),
        Some("array") => value.is_array(),
        Some("string") => value.is_string(),
        Some("number") => value.is_number(),
        Some("boolean") => value.is_boolean(),
        _ => false,
    }
}

/// A year, a month or a day, in the numbers that the pattern allows.
fn is_date(text: &str) -> bool {
    let rest = ["", "-01", "-01-01"]
        .into_iter()
        .find(|rest| rest.len() + text.len() == 10);
    text.starts_with(['1', '2'])
        && rest.is_some_and(|rest| format!("{text}{rest}").parse::<Date>().is_ok())
}
