//! What the app does with the questions of the invented forms.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use lg_forms::kind::{Asks, Input, Kind, Question, Reuse, Yours, read_form};
use serde::Deserialize;

#[derive(Deserialize)]
struct Labeled {
    form: u32,
    label: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    options: Vec<String>,
    #[serde(rename = "type")]
    input: String,
    kind: String,
}

fn question(labeled: &Labeled) -> Question {
    Question {
        label: labeled.label.clone(),
        description: labeled.description.clone(),
        options: labeled.options.clone(),
        input: match labeled.input.as_str() {
            "input_file" => Input::File,
            "textarea" => Input::LongText,
            "single_select" | "multi_value_single_select" => Input::Choice,
            "multi_select" | "multi_value_multi_select" => Input::Choices,
            "checkbox" => Input::Checkbox,
            "date" => Input::Date,
            _ => Input::Text,
        },
    }
}

/// Every labeled question with what the rules read, form by form.
fn read_all(language: &str) -> Vec<(Labeled, Asks)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/questions")
        .join(format!("{language}.json"));
    let text = fs::read_to_string(path).expect("the questions of the repository");
    let labeled: Vec<Labeled> = serde_json::from_str(&text).expect("valid questions");
    let mut forms: BTreeMap<u32, Vec<Labeled>> = BTreeMap::new();
    for one in labeled {
        forms.entry(one.form).or_default().push(one);
    }
    forms
        .into_values()
        .flat_map(|form| {
            let asks = read_form(&form.iter().map(question).collect::<Vec<_>>());
            form.into_iter().zip(asks).collect::<Vec<_>>()
        })
        .collect()
}

fn ask(label: &str, options: &[&str]) -> Asks {
    let question = Question {
        label: label.to_owned(),
        description: String::new(),
        options: options.iter().map(|&option| option.to_owned()).collect(),
        input: if options.is_empty() {
            Input::Text
        } else {
            Input::Choice
        },
    };
    read_form(&[question])[0]
}

#[test]
fn only_the_person_answers_the_private_questions() {
    for language in ["spanish", "english"] {
        let private: Vec<_> = read_all(language)
            .into_iter()
            .filter(|(labeled, _)| labeled.kind.starts_with("yours:"))
            .collect();
        assert!(private.len() > 30, "{language} has too few examples");
        for (labeled, asks) in private {
            assert!(
                matches!(asks, Asks::Yours(_)),
                "{language}: {:?} gives {asks:?}",
                labeled.label
            );
        }
    }
}

#[test]
fn a_saved_answer_fills_only_the_same_question() {
    for language in ["spanish", "english"] {
        for (labeled, asks) in read_all(language) {
            let Asks::Known(kind) = asks else { continue };
            if kind.reuse() == Reuse::Fills {
                let name = serde_json::to_value(kind).expect("a name");
                assert_eq!(name, labeled.kind.as_str(), "{:?}", labeled.label);
            }
        }
    }
}

#[test]
fn a_delicate_topic_in_a_question_about_work_stays_unknown() {
    for label in [
        "Do you have experience supporting pregnant patients?",
        "¿Tienes experiencia con personas con discapacidad?",
    ] {
        assert_eq!(ask(label, &[]), Asks::Unknown, "{label}");
    }
}

#[test]
fn a_postal_code_with_more_in_the_same_field_is_not_a_postal_code() {
    assert_eq!(
        ask("Código postal de tu domicilio", &[]),
        Asks::Known(Kind::PostalCode)
    );
    assert_ne!(
        ask("What city and zip code are you located in?", &[]),
        Asks::Known(Kind::PostalCode)
    );
}

#[test]
fn an_answer_about_one_skill_or_place_is_not_used_for_another() {
    for label in [
        "How many years of experience do you have with SQL?",
        "Are you willing to relocate to Puebla?",
    ] {
        let Asks::Known(kind) = ask(label, &["Yes", "No"]) else {
            panic!("{label} has no kind");
        };
        assert_eq!(kind.reuse(), Reuse::Nothing, "{label}");
    }
}

#[test]
fn a_private_topic_wins_over_a_known_kind() {
    assert_eq!(
        ask("Phone number and date of birth", &[]),
        Asks::Yours(Yours::Age)
    );
}
