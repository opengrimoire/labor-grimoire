//! Fields of a job from the codes and numbers that sites write for programs.

use std::collections::HashSet;

use lg_core::language::Language;
use lg_core::text::{comparable, words};

use crate::html::one_line;

/// The longest text of a field. It matches `LONGEST_FIELD` in `lg-jobs`.
const LONGEST_FIELD: usize = 300;
/// How many texts of one field are looked at. A real job has far fewer places.
const MOST_JOINED: usize = 500;

/// Types of contract: the letters of the code, and its words in English and in Spanish.
const CONTRACTS: [(&str, &str, &str); 14] = [
    ("fulltime", "Full time", "Tiempo completo"),
    ("parttime", "Part time", "Medio tiempo"),
    ("contractor", "Contractor", "Por contrato"),
    ("contract", "Contractor", "Por contrato"),
    ("freelance", "Freelance", "Por honorarios"),
    ("temporary", "Temporary", "Temporal"),
    ("fixedterm", "Fixed term", "Tiempo determinado"),
    ("permanent", "Permanent", "Tiempo indeterminado"),
    ("intern", "Internship", "Prácticas"),
    ("internship", "Internship", "Prácticas"),
    ("trainee", "Trainee", "Capacitación"),
    ("volunteer", "Volunteer", "Voluntariado"),
    ("perdiem", "Per day", "Por día"),
    ("hourly", "Per hour", "Por hora"),
];

/// Units of time of a salary, in the same order.
const UNITS: [(&str, &str, &str); 9] = [
    ("hour", "hour", "hora"),
    ("hourly", "hour", "hora"),
    ("day", "day", "día"),
    ("week", "week", "semana"),
    ("month", "month", "mes"),
    ("monthly", "month", "mes"),
    ("year", "year", "año"),
    ("yearly", "year", "año"),
    ("annual", "year", "año"),
];

/// Words that say that the work is not in a fixed place.
const REMOTE: [&str; 5] = ["remote", "remoto", "remota", "teletrabajo", "teleworking"];

fn known(
    list: &[(&str, &'static str, &'static str)],
    code: &str,
    language: Language,
) -> Option<&'static str> {
    let code: String = code
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase();
    list.iter()
        .find(|(name, ..)| *name == code)
        .map(|(_, english, spanish)| match language {
            Language::En => *english,
            Language::Es => *spanish,
        })
}

/// A short text on one line. A text that is too long is not a name, so it is unknown.
pub(crate) fn short(text: &str) -> String {
    let text = one_line(text);
    if text.chars().count() > LONGEST_FIELD {
        String::new()
    } else {
        text
    }
}

/// Joins the known texts, each one once. When they are too many, the end says how many others there are, up to the
/// [`MOST_JOINED`] that it looks at.
pub(crate) fn join(texts: impl IntoIterator<Item = String>, sign: &str) -> String {
    let mut all: Vec<String> = Vec::new();
    let mut there = HashSet::new();
    for text in texts.into_iter().take(MOST_JOINED) {
        let text = short(&text);
        if !text.is_empty() && there.insert(comparable(&text)) {
            all.push(text);
        }
    }
    let mut joined = String::new();
    // The last sign and number need a few letters.
    let most = LONGEST_FIELD - 20;
    for (index, text) in all.iter().enumerate() {
        let before = if index == 0 { "" } else { sign };
        let length = joined.chars().count() + before.chars().count() + text.chars().count();
        if index > 0 && length > most {
            return format!("{joined}{sign}+{}", all.len() - index);
        }
        joined.push_str(before);
        joined.push_str(text);
    }
    joined
}
/// Whether a title has a part of its own that says that the work is remote, such as "Cook (Remote)". The word in the
/// middle of a title can be a trade, such as remote sensing.
pub(crate) fn names_remote(title: &str) -> bool {
    title
        .split([',', '/', '|', '(', ')', '[', ']', ':', '\u{2013}', '\u{2014}'])
        .flat_map(|part| part.split(" - "))
        .any(|part| matches!(words(part).as_slice(), [word] if REMOTE.contains(&word.plain.as_str())))
}

/// Whether a text says that the work is remote.
pub(crate) fn is_remote(text: &str) -> bool {
    words(text)
        .iter()
        .any(|word| REMOTE.contains(&word.plain.as_str()))
}

/// The word for remote work.
pub(crate) const fn remote(language: Language) -> &'static str {
    match language {
        Language::En => "Remote",
        Language::Es => "Remoto",
    }
}

/// The words for a type of contract. A code that is not known is not a word of the site, so it stays unknown.
pub(crate) fn contract(codes: &[&str], language: Language) -> String {
    let texts = codes.iter().flat_map(|code| {
        let code = code.trim();
        if let Some(known) = known(&CONTRACTS, code, language) {
            return vec![known.to_owned()];
        }
        if let Some((time, term)) = code.split_once('_') {
            return [time, term]
                .into_iter()
                .filter_map(|part| known(&CONTRACTS, part, language))
                .map(str::to_owned)
                .collect();
        }
        let is_code = !code.contains(char::is_lowercase);
        if is_code {
            Vec::new()
        } else {
            vec![code.to_owned()]
        }
    });
    join(texts, ", ")
}

/// An amount with its thousands apart, and cents only when it has them.
fn amount(value: f64) -> Option<String> {
    // Sites write a zero when they do not want to say it.
    if !value.is_finite() || value <= 0.0 || value >= 1e12 {
        return None;
    }
    let text = format!("{value:.2}");
    let (whole, cents) = text.split_once('.')?;
    let mut apart = String::new();
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index).is_multiple_of(3) {
            apart.push(',');
        }
        apart.push(digit);
    }
    if cents != "00" {
        apart.push('.');
        apart.push_str(cents);
    }
    Some(apart)
}

/// A salary from its lowest and its highest amount, such as "30,000 - 40,000 MXN / month". It says when only one of
/// them is known. An exact amount is both.
pub(crate) fn salary(
    amounts: [Option<f64>; 2],
    currency: &str,
    unit: &str,
    language: Language,
) -> String {
    let known_amounts = match (amounts.map(|value| value.and_then(amount)), language) {
        ([None, None], _) => return String::new(),
        ([Some(least), Some(most)], _) if least == most => least,
        ([Some(least), Some(most)], _) => format!("{least} - {most}"),
        ([Some(least), None], Language::En) => format!("From {least}"),
        ([Some(least), None], Language::Es) => format!("Desde {least}"),
        ([None, Some(most)], Language::En) => format!("Up to {most}"),
        ([None, Some(most)], Language::Es) => format!("Hasta {most}"),
    };
    let unit = known(&UNITS, unit, language).map_or(String::new(), |unit| format!("/ {unit}"));
    short(&format!("{known_amounts} {} {unit}", short(currency)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_has_words_in_both_languages() {
        assert_eq!(contract(&["FULL_TIME"], Language::Es), "Tiempo completo");
        assert_eq!(contract(&["FullTime"], Language::En), "Full time");
        assert_eq!(
            contract(&["fulltime_permanent"], Language::En),
            "Full time, Permanent"
        );
        assert_eq!(
            contract(&["Employee, night shift"], Language::Es),
            "Employee, night shift"
        );
        assert_eq!(contract(&["OTHER", "X_Y"], Language::En), "");
    }

    #[test]
    fn a_salary_needs_an_amount() {
        let both = [Some(30_000.0), Some(1_040_000.5)];
        assert_eq!(
            salary(both, "MXN", "MONTH", Language::Es),
            "30,000 - 1,040,000.50 MXN / mes"
        );
        assert_eq!(
            salary([Some(500.0), Some(500.0)], "MXN", "", Language::En),
            "500 MXN"
        );
        assert_eq!(salary([Some(0.0), None], "MXN", "MONTH", Language::En), "");
        assert_eq!(
            salary([Some(500.0), Some(0.0)], "MXN", "DAY", Language::Es),
            "Desde 500 MXN / día"
        );
        assert_eq!(
            salary([None, Some(500.0)], "USD", "", Language::En),
            "Up to 500 USD"
        );
        assert_eq!(
            salary([Some(f64::NAN), Some(1e300)], "", "", Language::En),
            ""
        );
    }

    #[test]
    fn many_places_say_how_many_others_there_are() {
        let places = (1..=100).map(|number| format!("Place number {number}"));
        let text = join(places, "; ");
        assert!(text.chars().count() <= LONGEST_FIELD);
        let shown = text.matches("Place").count();
        assert!(text.ends_with(&format!("; +{}", 100 - shown)), "{text}");
        assert_eq!(
            join(["León".to_owned(), "leon ".to_owned(), String::new()], "; "),
            "León"
        );
    }

    #[test]
    fn remote_is_a_whole_word() {
        assert!(is_remote("Mexico (Remote)"));
        assert!(is_remote("Trabajo remoto"));
        assert!(!is_remote("Remotely Street"));
    }
}

#[test]
fn a_title_is_remote_only_with_a_part_of_its_own() {
    for title in ["Cook (Remote)", "Cook - Remoto", "Remote | Cook"] {
        assert!(names_remote(title), "{title}");
    }
    for title in ["Remote Sensing Analyst", "Cook", ""] {
        assert!(!names_remote(title), "{title}");
    }
}

#[test]
fn a_page_with_too_many_places_is_read_at_once() {
    let places = (1..=200_000).map(|number| format!("Place number {number}"));
    let start = std::time::Instant::now();
    assert!(join(places, "; ").chars().count() <= LONGEST_FIELD);
    assert!(start.elapsed().as_secs() < 5);
}
