//! The page of a letter, and the usual words of its parts. The app writes only words that every letter has. Who the
//! person is and why they want this job are never among them.

use std::collections::BTreeMap;

use lg_core::design::{Design, Paper};
use lg_core::language::Language;
use lg_core::letter::Place;
use lg_core::profile::{Confirmed, Fact, Id};

use crate::compose::contacts;
use crate::model::{Block, Document, Kind, Line, Section, clean};
use crate::page;

/// The usual words of a place, for the job with this title at this company. Nothing means that only the person can write
/// it. No word here assumes the gender of anybody.
#[must_use]
pub fn usual(place: Place, title: &str, company: &str, language: Language) -> Option<String> {
    let text = match (place, language) {
        (Place::Purpose, _) => return Some(purpose(&clean(title), &clean(company), language)),
        (Place::Greeting, Language::Es) => "A quien corresponda:",
        (Place::Greeting, Language::En) => "Dear hiring team,",
        (Place::Lead, Language::Es) => "De mi experiencia, esto responde a lo que piden:",
        (Place::Lead, Language::En) => {
            "This is the part of my experience that fits what you ask for:"
        }
        (Place::Farewell, Language::Es) => "Atentamente,",
        (Place::Farewell, Language::En) => "Kind regards,",
        (Place::Opening | Place::Why | Place::Closing, _) => return None,
    };
    Some(text.to_owned())
}

fn purpose(title: &str, company: &str, language: Language) -> String {
    match (language, title.is_empty(), company.is_empty()) {
        (Language::Es, false, false) => {
            format!("Me dirijo a ustedes para postularme al puesto de {title} en {company}.")
        }
        (Language::Es, false, true) => {
            format!("Me dirijo a ustedes para postularme al puesto de {title}.")
        }
        (Language::Es, true, false) => {
            format!("Me dirijo a ustedes para postularme a la vacante que publicó {company}.")
        }
        (Language::Es, true, true) => {
            "Me dirijo a ustedes para postularme a la vacante que publicaron.".to_owned()
        }
        (Language::En, false, false) => {
            format!("I am writing to apply for the position of {title} at {company}.")
        }
        (Language::En, false, true) => {
            format!("I am writing to apply for the position of {title}.")
        }
        (Language::En, true, false) => {
            format!("I am writing to apply for the position that {company} posted.")
        }
        (Language::En, true, true) => {
            "I am writing to apply for the position that you posted.".to_owned()
        }
    }
}

/// Builds a letter. A place without words is not on the page, and neither is a fact without words in the language.
#[must_use]
pub fn compose(
    profile: &Confirmed,
    parts: &BTreeMap<Place, String>,
    facts: &[Id],
    language: Language,
) -> Document {
    let name = clean(&profile.person.name);
    let mut blocks = Vec::new();
    for place in Place::ALL {
        if place == Place::Why {
            let lines = lines(profile, facts, language);
            if !lines.is_empty() {
                blocks.push(Block::List { lines });
            }
        }
        let text = parts.get(&place).map_or("", String::as_str);
        let is_last = place == Place::Farewell && !text.is_empty() && !text.contains(&name);
        let texts = text.lines().chain(is_last.then_some(name.as_str()));
        blocks.extend(
            texts
                .map(clean)
                .filter(|text| !text.is_empty())
                .map(|text| {
                    Block::Paragraph(Line {
                        text,
                        source: place.name().to_owned(),
                        language,
                    })
                }),
        );
    }
    let kind = Kind::Letter;
    Document {
        kind,
        language,
        country: profile.person.country.clone(),
        design: Design::default(),
        paper: Paper::of(&profile.person.country),
        title: format!("{} {name}", kind.word(language))
            .trim_end()
            .to_owned(),
        name,
        contacts: contacts(profile),
        sections: vec![Section {
            heading: String::new(),
            blocks,
        }],
    }
}

fn lines(profile: &Confirmed, facts: &[Id], language: Language) -> Vec<Line> {
    let find = |id: &Id| -> Option<&Fact> {
        let mut all = profile.all_facts();
        all.find_map(|(_, fact)| (fact.id == *id).then_some(fact))
    };
    facts
        .iter()
        .filter_map(|id| {
            let text = clean(find(id)?.words.get(language)?);
            (!text.is_empty()).then(|| Line {
                text,
                source: id.clone(),
                language,
            })
        })
        .collect()
}

/// Whether the page can show every sign of a text.
#[must_use]
pub fn can_show(text: &str) -> bool {
    clean(text).chars().all(page::has_sign)
}

#[cfg(test)]
mod tests {
    use lg_core::profile::Profile;

    use super::*;

    fn person() -> Confirmed {
        let text = include_str!("../../../fixtures/people/mariana-lopez.json");
        let profile: Profile = serde_json::from_str(text).expect("an invented person");
        profile.confirmed()
    }

    fn letter(parts: &[(Place, &str)], facts: &[Id]) -> Document {
        let parts = parts
            .iter()
            .map(|(place, text)| (*place, (*text).to_owned()));
        compose(&person(), &parts.collect(), facts, Language::Es)
    }

    #[test]
    fn the_facts_are_between_their_line_and_the_reason() {
        let person = person();
        let fact = &person.entries[0].facts[0];
        let words = fact.words.get(Language::Es).expect("a wording").to_owned();
        let document = letter(
            &[
                (Place::Why, "Vivo cerca.\n\nConozco su tienda."),
                (Place::Lead, "Hice esto:"),
                (Place::Farewell, "Atentamente,"),
            ],
            std::slice::from_ref(&fact.id),
        );
        let name = &document.name;
        assert_eq!(
            document.body_text(),
            format!(
                "Hice esto:\n\n- {words}\n\nVivo cerca.\n\nConozco su tienda.\n\nAtentamente,\n\n{name}"
            )
        );
        assert!(document.plain_text().starts_with(name));
    }

    #[test]
    fn the_name_is_there_once() {
        let name = person().person.name.clone();
        let signed = letter(&[(Place::Farewell, &format!("Saludos,\n{name}"))], &[]);
        assert_eq!(signed.body_text(), format!("Saludos,\n\n{name}"));
        assert_eq!(
            letter(&[(Place::Why, "Vivo cerca.")], &[]).body_text(),
            "Vivo cerca."
        );
    }

    #[test]
    fn the_purpose_says_only_what_is_known() {
        let purpose = |title, company, language| {
            usual(Place::Purpose, title, company, language).expect("a purpose")
        };
        for language in Language::ALL {
            let all = purpose("Cajera", "Tienda Sol", language);
            assert!(all.contains("Cajera") && all.contains("Tienda Sol"));
            for (title, company) in [("Cajera", ""), ("", "Tienda Sol"), ("", " ")] {
                let text = purpose(title, company, language);
                assert!(text.contains(title) && text.contains(company.trim()));
                assert!(!text.contains("  ") && !text.contains(" ."), "{text}");
            }
        }
    }

    #[test]
    fn the_app_never_writes_who_the_person_is_or_why() {
        for place in [Place::Opening, Place::Why, Place::Closing] {
            for language in Language::ALL {
                assert_eq!(usual(place, "Cajera", "Tienda Sol", language), None);
            }
        }
    }

    #[test]
    fn the_page_knows_which_signs_it_can_show() {
        assert!(can_show("Atención, ¡sí! 100 % — “bien”"));
        assert!(!can_show("Hola 日本"));
    }
}
