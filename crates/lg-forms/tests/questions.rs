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
        ..Question::default()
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
        options: options.iter().map(|&option| option.to_owned()).collect(),
        input: if options.is_empty() {
            Input::Text
        } else {
            Input::Choice
        },
        ..Question::default()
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

#[test]
fn an_exception_excuses_only_its_own_words() {
    for (label, group) in [
        ("Número de teléfono y cuenta bancaria", Yours::Bank),
        (
            "Phone number (I consent to receive WhatsApp messages)",
            Yours::Consent,
        ),
        (
            "How old are you? You must have reached the age of 18.",
            Yours::Age,
        ),
        ("Date of birth. The job is 40 hours per week", Yours::Age),
    ] {
        assert_eq!(ask(label, &[]), Asks::Yours(group), "{label}");
    }
    assert_eq!(
        ask("Número de teléfono con WhatsApp", &[]),
        Asks::Known(Kind::Phone)
    );
}

#[test]
fn a_field_about_somebody_else_is_never_filled() {
    let fills = |label: &str, description: &str| {
        let question = Question {
            label: label.to_owned(),
            description: description.to_owned(),
            ..Question::default()
        };
        matches!(read_form(&[question])[0], Asks::Known(kind) if kind.reuse() == Reuse::Fills)
    };
    for (label, description) in [
        ("Previous employer phone number", ""),
        ("Teléfono de tu jefe anterior", ""),
        ("Email of your supervisor", ""),
        ("First name (emergency contact)", ""),
        ("Phone", "Of your emergency contact"),
        ("Teléfono", "De un familiar que no viva contigo"),
        ("Full name", "Person who referred you"),
        ("Mobile development experience", ""),
        ("How many LinkedIn followers do you have?", ""),
    ] {
        assert!(!fills(label, description), "{label} {description}");
    }
    for (label, description) in [
        ("Phone number (optional)", "We call you if you pass."),
        ("Correo electrónico", ""),
        ("LinkedIn profile URL", ""),
        ("Nombre completo", ""),
        ("Your current city", ""),
    ] {
        assert!(fills(label, description), "{label} {description}");
    }
}

#[test]
fn what_follows_an_unknown_question_is_unknown() {
    let question = |label: &str| Question {
        label: label.to_owned(),
        ..Question::default()
    };
    let follow_up = question("If yes, please explain");
    let asks = read_form(&[question("Zorp blim?"), follow_up.clone()]);
    assert_eq!(asks, [Asks::Unknown, Asks::Unknown]);
    let asks = read_form(&[question("Are you willing to travel?"), follow_up]);
    assert_eq!(asks, [Asks::Known(Kind::Travel), Asks::FollowUp]);
}

#[test]
fn the_title_above_a_field_says_whose_it_is() {
    let under = |section: &str, label: &str| {
        let question = Question {
            section: section.to_owned(),
            label: label.to_owned(),
            ..Question::default()
        };
        read_form(&[question])[0]
    };
    for (section, label) in [
        ("References", "Phone"),
        ("Referencias", "Nombre completo"),
        ("Emergency contact", "Email"),
        ("Contacto de emergencia", "Teléfono"),
        ("Employment history", "Start date"),
        ("Work Experience", "City"),
        ("Experiencia laboral", "Teléfono"),
        ("Último empleo", "Ciudad"),
        ("Education", "City"),
        ("Datos académicos", "Ciudad"),
        ("Signature", "Full name"),
        ("Jefe inmediato", "Teléfono"),
        ("Voluntary self-identification", "Full name"),
    ] {
        assert_eq!(under(section, label), Asks::Unknown, "{section}: {label}");
    }
    for (section, label, kind) in [
        ("Datos personales", "Teléfono", Kind::Phone),
        ("Personal information", "Email", Kind::Email),
        ("Contact information", "Phone", Kind::Phone),
        ("Datos de contacto", "Correo electrónico", Kind::Email),
        ("Expectativas", "Pretensión salarial", Kind::ExpectedSalary),
        ("Account manager", "Phone", Kind::Phone),
        (
            "Work experience",
            "How many years of experience do you have with SQL?",
            Kind::Experience,
        ),
    ] {
        assert_eq!(
            under(section, label),
            Asks::Known(kind),
            "{section}: {label}"
        );
    }
    assert_eq!(
        under("Referencias", "Fecha de nacimiento"),
        Asks::Yours(Yours::Age)
    );
}

/// The questions as the extension reads them from the pages in `fixtures/forms`. A test of the extension proves that.
#[test]
fn the_questions_that_the_extension_reads_are_known() {
    let text = include_str!("../../../fixtures/forms/questions.json");
    let pages: BTreeMap<String, Vec<Question>> = serde_json::from_str(text).expect("the pages");
    let asks = |page: &str| -> Vec<Asks> { read_form(&pages[page]) };
    assert_eq!(
        asks("ashby.html"),
        [
            Asks::Known(Kind::FullName),
            Asks::Known(Kind::Email),
            Asks::Known(Kind::CvFile),
            Asks::Known(Kind::Phone),
            Asks::Known(Kind::Linkedin),
            Asks::Known(Kind::AboutYou),
            Asks::Known(Kind::HeardFrom),
            Asks::Known(Kind::LanguageLevel),
            Asks::Known(Kind::WorkPermission),
            Asks::Yours(Yours::Gender),
        ]
    );
    assert_eq!(
        asks("greenhouse.html"),
        [
            Asks::Known(Kind::FirstName),
            Asks::Known(Kind::LastName),
            Asks::Known(Kind::Email),
            Asks::Known(Kind::Country),
            Asks::Known(Kind::Phone),
            Asks::Known(Kind::CvFile),
            Asks::Known(Kind::Linkedin),
            Asks::Known(Kind::WorkPermission),
            Asks::Yours(Yours::Gender),
        ]
    );
    assert_eq!(
        asks("lever.html"),
        [
            Asks::Known(Kind::CvFile),
            Asks::Known(Kind::FullName),
            Asks::Known(Kind::Email),
            Asks::Known(Kind::Phone),
            Asks::Known(Kind::CurrentEmployer),
            Asks::Known(Kind::Linkedin),
            Asks::Known(Kind::Schedule),
            Asks::Unknown,
            Asks::Yours(Yours::Race),
        ]
    );
    assert_eq!(
        asks("workable.html"),
        [
            Asks::Known(Kind::FirstName),
            Asks::Known(Kind::LastName),
            Asks::Known(Kind::Email),
            Asks::Unknown,
            Asks::Known(Kind::Phone),
            Asks::Known(Kind::StreetAddress),
            Asks::Unknown,
            Asks::Unknown,
            Asks::Known(Kind::CvFile),
            Asks::Known(Kind::LetterFile),
            Asks::Known(Kind::License),
            Asks::Known(Kind::ExpectedSalary),
            Asks::Yours(Yours::Consent),
        ]
    );
}
