//! What never leaves the device: how to reach the person, and the numbers of their documents.
//!
//! Each piece becomes a mark such as `[email 1]`, and the answer gets the real words back on this device.

use std::ops::Range;

use lg_core::profile::Person;
use lg_core::text::{plain, words};

/// The fewest digits of a phone number.
const FEWEST_DIGITS: usize = 8;
/// The most digits of a phone number, with its country.
const MOST_DIGITS: usize = 15;
/// A word of a name with fewer letters, such as "de" or "la", is also a word of any text.
const SHORTEST_NAME: usize = 3;
/// The most pieces that one text can hide. A real file has a few.
const MOST_PIECES: usize = 500;
/// The ends of an address without `https`, so "Node.js/React" is not a page.
const ENDS: [&str; 18] = [
    "com", "org", "net", "edu", "gob", "gov", "io", "dev", "me", "app", "mx", "es", "us", "uk",
    "co", "ar", "cl", "info",
];
/// What follows one of these in a file is about the person and not about their work.
const PRIVATE_LABELS: [&str; 26] = [
    "curp",
    "rfc",
    "nss",
    "imss",
    "ine",
    "ssn",
    "social security number",
    "numero de seguro social",
    "passport",
    "pasaporte",
    "cedula profesional",
    "date of birth",
    "birth date",
    "birthday",
    "born",
    "fecha de nacimiento",
    "nacimiento",
    "edad",
    "age",
    "estado civil",
    "marital status",
    "civil status",
    "sexo",
    "gender",
    "domicilio",
    "direccion",
];
/// Words that only an address of a house has next to a number.
const STREETS: [&str; 17] = [
    "calle",
    "av",
    "avenida",
    "col",
    "colonia",
    "cp",
    "fracc",
    "fraccionamiento",
    "privada",
    "andador",
    "street",
    "ave",
    "avenue",
    "road",
    "apt",
    "zip",
    "blvd",
];

/// What a piece is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Piece {
    Name,
    Email,
    Phone,
    Link,
    Private,
}

impl Piece {
    const fn label(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Email => "email",
            Self::Phone => "number",
            Self::Link => "link",
            Self::Private => "private",
        }
    }
}

/// The pieces that one request hid, to put them back in its answer.
#[derive(Clone, Default)]
pub struct Hidden {
    names: Vec<String>,
    pieces: Vec<(String, String)>,
}

impl Hidden {
    /// Hides the details of a person, and any other email address, page or phone number.
    #[must_use]
    pub fn of(person: &Person) -> Self {
        let names = person.name.split(|sign: char| !sign.is_alphanumeric());
        Self {
            names: names
                .map(plain)
                .filter(|word| word.chars().count() >= SHORTEST_NAME)
                .collect(),
            pieces: Vec::new(),
        }
    }

    /// The text without the details.
    pub fn hide(&mut self, text: &str) -> String {
        self.replace(text, false)
    }

    /// A line of a file of the person, which can also have an address, an age or the number of a document.
    pub fn hide_line(&mut self, line: &str) -> String {
        self.replace(line, true)
    }

    /// The answer with the real words again.
    #[must_use]
    pub fn restore(&self, text: &str) -> String {
        let mut restored = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(start) = rest.find('[') {
            restored.push_str(&rest[..start]);
            rest = &rest[start..];
            let piece = self
                .pieces
                .iter()
                .find(|(mark, _)| rest.starts_with(mark.as_str()));
            if let Some((mark, real)) = piece {
                restored.push_str(real);
                rest = &rest[mark.len()..];
            } else {
                restored.push('[');
                rest = &rest[1..];
            }
        }
        restored.push_str(rest);
        restored
    }

    /// Whether a text has a mark that this request did not give. The model made it up, or changed its number.
    #[must_use]
    pub(crate) fn has_unknown_mark(&self, text: &str) -> bool {
        let known = self.restore(text);
        let labels = [
            Piece::Name,
            Piece::Email,
            Piece::Phone,
            Piece::Link,
            Piece::Private,
        ];
        labels.iter().any(|piece| {
            let start = format!("[{}", piece.label());
            known.match_indices(&start).any(|(at, _)| {
                let rest = known[at + start.len()..]
                    .trim_start_matches([' ', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9']);
                rest.starts_with(']')
            })
        })
    }

    fn replace(&mut self, text: &str, is_file: bool) -> String {
        let mut found = Vec::new();
        if is_file {
            private(text, &mut found);
        }
        addresses(text, &mut found, is_page);
        numbers(text, &mut found);
        self.name(text, &mut found);
        // The first of two pieces that share letters wins, and the longer one when both start together.
        found.sort_by_key(|(place, _)| (place.start, std::cmp::Reverse(place.end)));
        let mut hidden = String::with_capacity(text.len());
        let mut end = 0;
        for (place, piece) in found {
            if place.end <= end {
                continue;
            }
            let start = place.start.max(end);
            hidden.push_str(&text[end..start]);
            hidden.push_str(&self.mark(piece, &text[start..place.end]));
            end = place.end;
        }
        hidden.push_str(&text[end..]);
        hidden
    }

    /// The mark of a piece. The same words always have the same one.
    fn mark(&mut self, piece: Piece, real: &str) -> String {
        if let Some((mark, _)) = self.pieces.iter().find(|(_, known)| known == real) {
            return mark.clone();
        }
        if self.pieces.len() >= MOST_PIECES {
            // Too many to put back. It still never leaves.
            return format!("[{}]", piece.label());
        }
        let start = format!("[{} ", piece.label());
        let count = self
            .pieces
            .iter()
            .filter(|(mark, _)| mark.starts_with(&start))
            .count();
        let mark = format!("{start}{}]", count + 1);
        self.pieces.push((mark.clone(), real.to_owned()));
        mark
    }

    /// The words of the name together, or one of them alone with a capital.
    fn name(&self, text: &str, found: &mut Vec<(Range<usize>, Piece)>) {
        let mut run: Option<Range<usize>> = None;
        // Where the last word of the run ends, also a short one that can still be outside of the name.
        let mut reach = 0;
        for word in words(text) {
            let has_capital = text[word.place.clone()].starts_with(char::is_uppercase);
            let is_name = has_capital && self.names.contains(&word.plain);
            let joins = run.is_some() && {
                let between = &text[reach..word.place.start];
                between.chars().all(|sign| sign == ' ' || sign == '-')
            };
            let is_short = word.plain.chars().count() < SHORTEST_NAME;
            let end = word.place.end;
            match (&mut run, is_name) {
                (Some(run), true) if joins => run.end = end,
                (_, true) => {
                    found.extend(run.take().map(|run| (run, Piece::Name)));
                    run = Some(word.place);
                }
                // "de la" stays between two words of a name.
                (Some(_), false) if joins && is_short => {}
                (_, false) => found.extend(run.take().map(|run| (run, Piece::Name))),
            }
            reach = end;
        }
        found.extend(run.map(|run| (run, Piece::Name)));
    }
}

/// The email addresses, the pages and the names of sites of a text. An answer can only repeat those of its sources.
pub(crate) fn contacts(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    addresses(text, &mut found, |token| is_page(token) || is_site(token));
    found.into_iter().map(|(place, _)| place).collect()
}

/// The name of a site alone, such as "example.com", or any page without `https`.
fn is_site(token: &str) -> bool {
    let lower = token.to_ascii_lowercase();
    let (host, has_page) = lower
        .split_once('/')
        .map_or((lower.as_str(), false), |(host, _)| (host, true));
    host.rsplit_once('.').is_some_and(|(name, end)| {
        let is_word = end.len() > 1 && end.chars().all(|sign| sign.is_ascii_alphabetic());
        let is_end = ENDS.contains(&end) || (has_page && is_word && end != "js");
        !name.is_empty() && name != "asp" && is_end
    })
}

/// The email addresses and the pages.
fn addresses(text: &str, found: &mut Vec<(Range<usize>, Piece)>, is_link: fn(&str) -> bool) {
    let is_edge = |sign: char| sign.is_whitespace() || "<>()[]{}|,;\"'".contains(sign);
    let mut start = 0;
    for part in text.split_inclusive(is_edge) {
        let token = part
            .trim_end_matches(is_edge)
            .trim_end_matches(['.', ':', '!', '?']);
        let place = start..start + token.len();
        start += part.len();
        if is_email(token) {
            found.push((place, Piece::Email));
        } else if is_link(token) {
            found.push((place, Piece::Link));
        }
    }
}

fn is_email(token: &str) -> bool {
    token.rsplit_once('@').is_some_and(|(before, after)| {
        !before.is_empty() && after.contains('.') && !after.starts_with('.')
    })
}

fn is_page(token: &str) -> bool {
    let lower = token.to_ascii_lowercase();
    if lower.contains("://") || lower.starts_with("www.") {
        return true;
    }
    let Some((host, _)) = lower.split_once('/') else {
        return false;
    };
    let end = host.rsplit_once('.');
    end.is_some_and(|(name, end)| !name.is_empty() && name != "asp" && ENDS.contains(&end))
}

/// Phone numbers, and any other long number written like one.
fn numbers(text: &str, found: &mut Vec<(Range<usize>, Piece)>) {
    let is_part =
        |sign: char| sign.is_ascii_digit() || " -().+\u{a0}\u{2011}\u{2013}".contains(sign);
    let mut start = 0;
    for part in text.split_inclusive(|sign| !is_part(sign)) {
        let run = part.trim_end_matches(|sign| !is_part(sign));
        let from = run.find(|sign: char| sign.is_ascii_digit() || sign == '+' || sign == '(');
        let to = run.rfind(|sign: char| sign.is_ascii_digit());
        if let (Some(from), Some(to)) = (from, to)
            && from < to
            && is_long_number(&run[from..=to])
        {
            found.push((start + from..start + to + 1, Piece::Phone));
        }
        start += part.len();
    }
}

fn is_long_number(run: &str) -> bool {
    let groups: Vec<&str> = run
        .split(|sign: char| !sign.is_ascii_digit())
        .filter(|group| !group.is_empty())
        .collect();
    let digits: usize = groups.iter().map(|group| group.len()).sum();
    // "2018 - 2021" and "03 2018 - 02 2021" are dates.
    let is_date = |group: &&str| {
        let value = group.parse::<u32>().unwrap_or(u32::MAX);
        match group.len() {
            1 | 2 => value <= 31,
            4 => (1900..2100).contains(&value),
            _ => false,
        }
    };
    (FEWEST_DIGITS..=MOST_DIGITS).contains(&digits) && !groups.iter().all(is_date)
}

/// The parts of a line of a file that are about the person and not about their work.
fn private(line: &str, found: &mut Vec<(Range<usize>, Piece)>) {
    let mut start = 0;
    for part in line.split_inclusive(['|', '•', '\t']) {
        let list = words(part);
        let shift = |place: Range<usize>| start + place.start..start + place.end;
        let end = part.trim_end_matches(['|', '•', '\t', ' ']).len();
        let label = PRIVATE_LABELS.iter().find_map(|label| {
            let of_label: Vec<&str> = label.split(' ').collect();
            let begins = list.len() > of_label.len()
                && list
                    .iter()
                    .zip(&of_label)
                    .all(|(word, label)| word.plain == *label);
            // A label has its sign, or a number after it. "Age of Empires" has none.
            let after = list.get(of_label.len())?;
            let before = &part[list[of_label.len() - 1].place.end..after.place.start];
            let is_label =
                before.contains(':') || after.plain.starts_with(|sign: char| sign.is_ascii_digit());
            (begins && is_label).then_some(after.place.start)
        });
        let has_number = part.contains(|sign: char| sign.is_ascii_digit());
        if let Some(from) = label {
            found.push((shift(from..end.max(from)), Piece::Private));
        } else if has_number
            && list.len() <= 20
            && list
                .iter()
                .any(|word| STREETS.contains(&word.plain.as_str()))
        {
            let from = list.first().map_or(0, |word| word.place.start);
            found.push((shift(from..end.max(from)), Piece::Private));
        } else {
            let ids = list.into_iter().filter(|word| is_document(&word.plain));
            found.extend(ids.map(|word| (shift(word.place), Piece::Private)));
        }
        start += part.len();
    }
}

/// Whether a word has the shape of a CURP or an RFC.
fn is_document(word: &str) -> bool {
    let shape: String = word
        .chars()
        .map(|sign| if sign.is_ascii_digit() { '0' } else { 'a' })
        .collect();
    let has_shape = |start: &str, length: usize| shape.starts_with(start) && shape.len() == length;
    has_shape("aaaa000000aaaaaa", 18) || has_shape("aaaa000000", 13) || has_shape("aaa000000", 12)
}

#[cfg(test)]
mod tests {
    use lg_core::profile::Person;

    use super::*;

    fn ana() -> Hidden {
        Hidden::of(&Person {
            name: "Ana de la Torre Ruiz".into(),
            email: "ana@ejemplo.mx".into(),
            phone: "+52 55 2012 3456".into(),
            place: "Puebla".into(),
            country: "MX".into(),
            links: Vec::new(),
        })
    }

    #[test]
    fn the_name_leaves_in_no_form_and_comes_back() {
        let mut hidden = ana();
        let text = "ANA DE LA TORRE, cajera. Ana trabaja en Puebla. La torre es alta.";
        let sent = hidden.hide(text);
        assert_eq!(
            sent,
            "[name 1], cajera. [name 2] trabaja en Puebla. La torre es alta."
        );
        assert_eq!(hidden.restore(&sent), text);
    }

    #[test]
    fn addresses_and_phones_leave_in_no_form() {
        let mut hidden = ana();
        let text = "Escribe a ana@ejemplo.mx, llama al (55) 2012-3456 o mira linkedin.com/in/ana-torre y https://ana.example.";
        let sent = hidden.hide(text);
        assert_eq!(
            sent,
            "Escribe a [email 1], llama al [number 1] o mira [link 1] y [link 2]."
        );
        assert_eq!(hidden.restore(&sent), text);
    }

    #[test]
    fn dates_amounts_and_tools_stay() {
        let mut hidden = ana();
        for text in [
            "2018 - 2021",
            "03 2018 - 02 2021",
            "Ventas de 12,500,000 pesos",
            "Node.js/React, ASP.net/C# y CI/CD",
            "Turno 8 - 17, 40 horas",
        ] {
            assert_eq!(hidden.hide(text), text);
        }
    }

    #[test]
    fn a_file_keeps_its_numbers_of_documents_and_its_address() {
        let mut hidden = ana();
        for (line, sent) in [
            ("CURP: TORA900101MPLRRN09", "CURP: [private 1]"),
            ("Edad: 34 años | Cajera", "Edad: [private 2] | Cajera"),
            ("Estado civil: soltera", "Estado civil: [private 3]"),
            ("Calle Luna 12, Col. Centro", "[private 4]"),
            ("Mi registro TORA900101AB1", "Mi registro [private 5]"),
            ("Age of Empires, torneo", "Age of Empires, torneo"),
        ] {
            assert_eq!(hidden.hide_line(line), sent);
            assert_eq!(hidden.restore(sent), line);
        }
    }

    #[test]
    fn a_mark_that_nobody_made_stays_as_it_is() {
        assert_eq!(ana().restore("[email 9] and [ ["), "[email 9] and [ [");
    }
}
