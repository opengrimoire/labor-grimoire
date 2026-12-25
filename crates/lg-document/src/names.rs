//! The words that the app itself writes in a document. All of them are here, in both languages.

use lg_core::date::PartialDate;
use lg_core::language::Language;
use lg_core::profile::{End, EntryKind, Level};

/// A part of a CV.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Introduction,
    Entries(EntryKind),
    Skills,
    Languages,
    Certificates,
    /// What the person says of themself outside of any job or study.
    Others,
}

/// The title of a part. Readers of CV files know these words.
pub(crate) const fn heading(part: Part, language: Language) -> &'static str {
    let (es, en) = match part {
        Part::Introduction => ("Perfil profesional", "Professional summary"),
        Part::Entries(EntryKind::Job) => ("Experiencia laboral", "Work experience"),
        Part::Entries(EntryKind::Study) => ("Educación", "Education"),
        Part::Entries(EntryKind::Project) => ("Proyectos", "Projects"),
        Part::Entries(EntryKind::Course) => ("Cursos", "Courses"),
        Part::Entries(EntryKind::Volunteer) => ("Voluntariado", "Volunteering"),
        Part::Skills => ("Habilidades", "Skills"),
        Part::Languages => ("Idiomas", "Languages"),
        Part::Certificates => ("Certificaciones y licencias", "Certifications and licenses"),
        Part::Others => ("Más información", "Additional information"),
    };
    match language {
        Language::Es => es,
        Language::En => en,
    }
}

const MONTHS_ES: [&str; 12] = [
    "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
];
const MONTHS_EN: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// A date with its month when the person knows it. A document never shows the day.
pub(crate) fn date(date: PartialDate, language: Language) -> String {
    let names = match language {
        Language::Es => MONTHS_ES,
        Language::En => MONTHS_EN,
    };
    let month = date
        .month()
        .and_then(|month| usize::try_from(month - 1).ok())
        .and_then(|month| names.get(month));
    match month {
        Some(month) => format!("{month} {}", date.year()),
        None => date.year().to_string(),
    }
}

/// A period. What the profile does not know is not there.
pub(crate) fn period(start: Option<PartialDate>, end: End, language: Language) -> String {
    let start = start.map(|start| date(start, language));
    let end = match end {
        End::Unknown => None,
        End::Current => Some(
            match language {
                Language::Es => "actualidad",
                Language::En => "present",
            }
            .to_owned(),
        ),
        End::On(end) => Some(date(end, language)),
    };
    match (start, end) {
        (Some(start), Some(end)) if start == end => start,
        (Some(start), Some(end)) => format!("{start} – {end}"),
        (Some(one), None) | (None, Some(one)) => one,
        (None, None) => String::new(),
    }
}

/// The name of a level, except the first language, which the person says in words.
pub(crate) const fn level(level: Level) -> Option<&'static str> {
    match level {
        Level::A1 => Some("A1"),
        Level::A2 => Some("A2"),
        Level::B1 => Some("B1"),
        Level::B2 => Some("B2"),
        Level::C1 => Some("C1"),
        Level::C2 => Some("C2"),
        Level::Native => None,
    }
}

/// The language with a region, which a text editor needs to check the spelling.
pub(crate) fn locale(language: Language, country: &str) -> String {
    let (code, countries, usual): (&str, &[&str], &str) = match language {
        Language::Es => (
            "es",
            &[
                "AR", "BO", "CL", "CO", "CR", "DO", "EC", "ES", "GT", "HN", "MX", "NI", "PA", "PE",
                "PR", "PY", "SV", "US", "UY", "VE",
            ],
            "ES",
        ),
        Language::En => (
            "en",
            &["AU", "CA", "GB", "IE", "IN", "NZ", "US", "ZA"],
            "US",
        ),
    };
    let region = if countries.contains(&country) {
        country
    } else {
        usual
    };
    format!("{code}-{region}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> PartialDate {
        text.parse().expect("a date")
    }

    #[test]
    fn a_period_shows_only_what_is_known() {
        let period = |start: Option<&str>, end| period(start.map(at), end, Language::Es);
        assert_eq!(
            period(Some("2023-09"), End::Current),
            "sep 2023 – actualidad"
        );
        assert_eq!(
            period(Some("2020"), End::On(at("2021-03"))),
            "2020 – mar 2021"
        );
        assert_eq!(period(Some("2020"), End::Unknown), "2020");
        assert_eq!(period(Some("2020"), End::On(at("2020"))), "2020");
        assert_eq!(period(None, End::Unknown), "");
    }

    #[test]
    fn a_language_has_a_region_that_exists() {
        assert_eq!(locale(Language::Es, "MX"), "es-MX");
        assert_eq!(locale(Language::En, "MX"), "en-US");
        assert_eq!(locale(Language::Es, ""), "es-ES");
    }
}
