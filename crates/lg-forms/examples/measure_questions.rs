//! Measures the rules of the questions against labels.
//! `cargo run --example measure_questions -- <questions> <labels> [quiet]`
//!
//! The questions are a list with `id`, `form`, `label`, `description`, `type` and `options`. The labels are an object
//! by `id` with `kind`, or absent when each question has its own `kind`. With `quiet` it prints only totals, for the
//! questions that nobody may read.

use std::collections::BTreeMap;
use std::{env, fs};

use lg_forms::kind::{Asks, Input, Question, read_form};
use serde_json::Value;

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn input(name: &str) -> Input {
    match name {
        "input_file" => Input::File,
        "textarea" => Input::LongText,
        "single_select" | "multi_value_single_select" => Input::Choice,
        "multi_select" | "multi_value_multi_select" => Input::Choices,
        "checkbox" => Input::Checkbox,
        "date" => Input::Date,
        _ => Input::Text,
    }
}

fn name(asks: Asks) -> String {
    let part = |value: Value| text(&value);
    match asks {
        Asks::Yours(group) => format!(
            "yours:{}",
            part(serde_json::to_value(group).expect("a name"))
        ),
        Asks::Known(kind) => part(serde_json::to_value(kind).expect("a name")),
        Asks::FollowUp | Asks::Unknown => "other".to_owned(),
    }
}

fn main() {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let read = |path: &str| -> Value {
        serde_json::from_str(&fs::read_to_string(path).expect("a file")).expect("valid data")
    };
    let questions = read(&arguments[0]);
    let labels = arguments
        .get(1)
        .filter(|path| *path != "-")
        .map(|path| read(path));
    let is_quiet = arguments.get(2).is_some_and(|word| word == "quiet");
    let mut forms: BTreeMap<String, Vec<&Value>> = BTreeMap::new();
    for question in questions.as_array().expect("a list") {
        forms
            .entry(question["form"].to_string())
            .or_default()
            .push(question);
    }
    let (mut all, mut assigned, mut right, mut missed_yours, mut yours, mut false_yours) =
        (0, 0, 0, 0, 0, 0);
    // The worst mistake: the app thinks that it knows the answer of a question that only the person answers.
    let mut yours_as_known = 0;
    for form in forms.values() {
        let parsed: Vec<Question> = form
            .iter()
            .map(|question| Question {
                label: text(&question["label"]),
                description: text(&question["description"]),
                options: question["options"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(text)
                    .collect(),
                input: input(&text(&question["type"])),
            })
            .collect();
        for (question, asks) in form.iter().zip(read_form(&parsed)) {
            let expected = labels
                .as_ref()
                .map_or(
                    &question["kind"],
                    |labels| &labels[text(&question["id"])]["kind"],
                )
                .as_str()
                .expect("a label");
            let found = name(asks);
            let is_yours = expected.starts_with("yours:");
            all += 1;
            yours += u32::from(is_yours);
            // The group of a question that only the person answers does not change what the app does.
            let is_right = found == expected || (is_yours && found.starts_with("yours:"));
            if found != "other" {
                assigned += 1;
                right += u32::from(is_right);
            }
            missed_yours += u32::from(is_yours && !found.starts_with("yours:"));
            yours_as_known +=
                u32::from(is_yours && !found.starts_with("yours:") && found != "other");
            false_yours += u32::from(!is_yours && found.starts_with("yours:"));
            if !is_quiet && !is_right {
                println!(
                    "{expected} -> {found}: {} {}",
                    question["label"], question["options"]
                );
            }
        }
    }
    println!(
        "questions {all}, with a kind {assigned} ({:.1}%), right {right} ({:.1}%), yours {yours}, missed yours \
         {missed_yours} ({yours_as_known} as a known kind), false yours {false_yours}",
        100.0 * f64::from(assigned) / f64::from(all),
        100.0 * f64::from(right) / f64::from(assigned),
    );
}
