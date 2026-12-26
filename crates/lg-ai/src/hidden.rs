//! What never leaves the device: how to reach the person, and the numbers of their documents.
//!
//! Each piece becomes a mark such as `[email 1]`, and the answer gets the real words back on this device. These are
//! rules for the usual forms, so the person also reads the text before it leaves.

use std::ops::Range;

use lg_core::profile::Person;
use lg_core::text::{Word, plain, words};

/// The fewest digits of a phone number.
const FEWEST_DIGITS: usize = 8;
/// The fewest digits of a phone number when a word says that it is one, or when the person has it.
const FEWEST_LOCAL_DIGITS: usize = 6;
/// The most digits of a phone number, with its country.
const MOST_DIGITS: usize = 15;
/// A shorter part of a name, such as "Li", is hidden alone only inside a sentence.
const SHORT_NAME: usize = 3;
/// The fewest letters of a part of a name that show that a page is of the person.
const NAME_OF_PAGE: usize = 4;
/// The most pieces that one text can hide. A real file has a few.
const MOST_PIECES: usize = 500;
/// Parts of a name that are also words of any text.
const PARTICLES: [&str; 18] = [
    "de", "la", "las", "los", "el", "del", "y", "da", "das", "do", "dos", "di", "du", "van", "von",
    "der", "den", "san",
];
/// The ends of an address without `https`, so "Node.js/React" is not a page.
const ENDS: [&str; 18] = [
    "com", "org", "net", "edu", "gob", "gov", "io", "dev", "me", "app", "mx", "es", "us", "uk",
    "co", "ar", "cl", "info",
];
/// What people write in place of "@".
const AT: [&str; 6] = ["(at)", "[at]", "{at}", "(arroba)", "[arroba]", "{arroba}"];
/// Words before a phone number.
const PHONES: [&str; 11] = [
    "tel",
    "telefono",
    "telephone",
    "phone",
    "cel",
    "celular",
    "cell",
    "whatsapp",
    "movil",
    "mobile",
    "fax",
];
/// What follows one of these is about the person and not about their work.
const PRIVATE_LABELS: [&str; 44] = [
    "curp",
    "rfc",
    "nss",
    "imss",
    "ine",
    "ssn",
    "dni",
    "clabe",
    "iban",
    "clave de elector",
    "id number",
    "social security number",
    "numero de seguro social",
    "passport",
    "passport number",
    "pasaporte",
    "cedula profesional",
    "date of birth",
    "place of birth",
    "birth date",
    "birthday",
    "born",
    "born on",
    "born in",
    "nacida el",
    "nacido el",
    "nacida en",
    "nacido en",
    "fecha de nacimiento",
    "lugar de nacimiento",
    "nacimiento",
    "edad",
    "age",
    "estado civil",
    "marital status",
    "civil status",
    "sexo",
    "gender",
    "nacionalidad",
    "nationality",
    "religion",
    "domicilio",
    "direccion",
    "address",
];
/// A marital status that stands alone between commas.
const MARITAL: [&str; 15] = [
    "casada",
    "casado",
    "soltera",
    "soltero",
    "divorciada",
    "divorciado",
    "viuda",
    "viudo",
    "union libre",
    "married",
    "single",
    "divorced",
    "widowed",
    "widow",
    "widower",
];
/// Words that only an address of a house has next to a number.
const STREETS: [&str; 16] = [
    "calle",
    "av",
    "avenida",
    "col",
    "colonia",
    "cp",
    "fracc",
    "fraccionamiento",
    "andador",
    "street",
    "ave",
    "avenue",
    "road",
    "apt",
    "zip",
    "blvd",
];
/// The ones that come after the number and the name, as in "40 Main Street".
const LATE_STREETS: [&str; 6] = ["street", "st", "ave", "avenue", "road", "blvd"];
/// The most words between the word for a street and the number of a house.
const STREET_NAME: usize = 4;
/// The most words of a part of a file that is an address.
const LONGEST_ADDRESS: usize = 20;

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

/// The details of one person, and the pieces that one request hid, to put them back in its answer.
#[derive(Clone, Default)]
pub struct Hidden {
    names: Vec<String>,
    /// The name as it is written, when its letters have no capitals and may touch other words.
    whole_name: Option<String>,
    /// The digits of the phone.
    phone: String,
    /// The pages of the person, without `https://` and `www.`.
    pages: Vec<String>,
    /// Whether the line before was only a label, such as "Domicilio", so the next one has its value.
    is_next_private: bool,
    pieces: Vec<(String, String)>,
}

impl Hidden {
    /// Hides the details of a person, and any other email address, page or phone number.
    #[must_use]
    pub fn of(person: &Person) -> Self {
        let name = person.name.trim();
        let is_part =
            |word: &String| word.chars().count() > 1 && !PARTICLES.contains(&word.as_str());
        let pages = person.links.iter().map(|link| page_of(&link.url));
        Self {
            names: words(name)
                .into_iter()
                .map(|word| word.plain)
                .filter(is_part)
                .collect(),
            whole_name: (name.chars().count() > 1 && name.chars().any(has_no_case))
                .then(|| name.to_owned()),
            phone: digits_of(&person.phone),
            pages: pages.filter(|page| page.contains('.')).collect(),
            is_next_private: false,
            pieces: Vec::new(),
        }
    }

    /// The text without the details.
    pub fn hide(&mut self, text: &str) -> String {
        self.is_next_private = false;
        self.replace(text, false)
    }

    /// A line of a file of the person, which says more about their life than a text about their work.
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
        if is_file && !text.trim().is_empty() {
            if std::mem::take(&mut self.is_next_private) {
                let start = text.len() - text.trim_start().len();
                found.push((start..text.trim_end().len(), Piece::Private));
            } else {
                self.is_next_private = ends_with_label(text);
            }
        }
        let mut start = 0;
        for line in text.split_inclusive('\n') {
            let mut of_line = Vec::new();
            private(line, is_file, &mut of_line);
            let moved = of_line
                .into_iter()
                .map(|place| (start + place.start..start + place.end, Piece::Private));
            found.extend(moved);
            start += line.len();
        }
        addresses(text, &mut found, |token| {
            is_page(token)
                || is_handle(token)
                || self.is_own_page(token)
                || (is_file && is_site(token))
        });
        spelled_emails(text, &mut found);
        numbers(text, &self.phone, &mut found);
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

    /// Whether the name of a site is a page of the person: one of the profile, or one with their name.
    fn is_own_page(&self, token: &str) -> bool {
        let page = page_of(token);
        if self.pages.contains(&page) {
            return true;
        }
        let is_named = |name: &String| {
            let letters: String = page.chars().filter(|sign| sign.is_alphanumeric()).collect();
            name.chars().count() >= NAME_OF_PAGE && letters.contains(name.as_str())
        };
        is_site(token) && self.names.iter().any(is_named)
    }

    /// The words of the name together in any case, or one of them alone with a capital.
    fn name(&self, text: &str, found: &mut Vec<(Range<usize>, Piece)>) {
        if let Some(name) = &self.whole_name {
            let places = text.match_indices(name.as_str());
            found.extend(places.map(|(at, name)| (at..at + name.len(), Piece::Name)));
        }
        let list = words(text);
        let joins = |index: usize| {
            let between = &text[list[index - 1].place.end..list[index].place.start];
            between
                .chars()
                .all(|sign| " -'.\u{2019}\u{a0}".contains(sign))
        };
        // "de", the letter of a middle name, and the one of "O'Brien".
        let is_small = |word: &str| PARTICLES.contains(&word) || word.chars().count() == 1;
        let mut index = 0;
        while index < list.len() {
            if !self.names.contains(&list[index].plain) {
                index += 1;
                continue;
            }
            let (first, mut last, mut count) = (index, index, 1);
            index += 1;
            while index < list.len() && joins(index) {
                if self.names.contains(&list[index].plain) {
                    last = index;
                    count += 1;
                } else if !is_small(&list[index].plain) {
                    break;
                }
                index += 1;
            }
            let word = &list[first];
            let has_capital = text[word.place.clone()]
                .starts_with(|sign: char| sign.is_uppercase() || has_no_case(sign));
            let is_long = word.plain.chars().count() >= SHORT_NAME;
            if count > 1 || (has_capital && (is_long || !word.starts_sentence)) {
                found.push((word.place.start..list[last].place.end, Piece::Name));
            }
        }
    }
}

/// Whether a letter belongs to a script without capitals.
fn has_no_case(sign: char) -> bool {
    sign.is_alphabetic() && !sign.is_lowercase() && !sign.is_uppercase()
}

fn digits_of(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

/// An address in the form in which two of them can be compared.
fn page_of(address: &str) -> String {
    let lower = address.trim().to_lowercase();
    let page = lower
        .split_once("://")
        .map_or(lower.as_str(), |(_, page)| page);
    page.trim_start_matches("www.")
        .trim_end_matches('/')
        .to_owned()
}

/// The name of an account, such as "@ana". "@angular/core" is a package.
fn is_handle(token: &str) -> bool {
    token.strip_prefix('@').is_some_and(|name| {
        name.chars().count() > 1
            && name
                .chars()
                .all(|sign| sign.is_alphanumeric() || "._-".contains(sign))
    })
}

/// Email addresses such as "ana (at) example.com".
fn spelled_emails(text: &str, found: &mut Vec<(Range<usize>, Piece)>) {
    // Only ASCII letters change, so the places are the same.
    let lower = text.to_ascii_lowercase();
    for at in AT {
        for (start, _) in lower.match_indices(at) {
            let before = text[..start].trim_end_matches(' ');
            let from = before
                .rfind(|sign: char| sign.is_whitespace() || ",;:<>()".contains(sign))
                .map_or(0, |edge| {
                    edge + before[edge..].chars().next().map_or(0, char::len_utf8)
                });
            let after = &text[start + at.len()..];
            let gap = after.len() - after.trim_start_matches(' ').len();
            let length = after[gap..]
                .find(|sign: char| sign.is_whitespace() || ",;<>()".contains(sign))
                .unwrap_or(after.len() - gap);
            if from < before.len() && length > 0 {
                let end = start + at.len() + gap + length;
                found.push((from..end, Piece::Email));
            }
        }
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
fn addresses(text: &str, found: &mut Vec<(Range<usize>, Piece)>, is_link: impl Fn(&str) -> bool) {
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
fn numbers(text: &str, phone: &str, found: &mut Vec<(Range<usize>, Piece)>) {
    let is_part =
        |sign: char| sign.is_ascii_digit() || " -().+\u{a0}\u{2011}\u{2013}".contains(sign);
    let mut start = 0;
    for part in text.split_inclusive(|sign| !is_part(sign)) {
        let run = part.trim_end_matches(|sign| !is_part(sign));
        let from = run.find(|sign: char| sign.is_ascii_digit() || sign == '+' || sign == '(');
        let to = run.rfind(|sign: char| sign.is_ascii_digit());
        if let (Some(from), Some(to)) = (from, to)
            && from < to
        {
            let digits = digits_of(&run[from..=to]);
            let is_own = || phone.ends_with(&digits);
            let is_labeled = || {
                let mut before = text[..start + from].rsplit(|sign: char| !sign.is_alphabetic());
                let label = before.find(|word| !word.is_empty());
                label.is_some_and(|word| PHONES.contains(&plain(word).as_str()))
            };
            let is_local = (FEWEST_LOCAL_DIGITS..=MOST_DIGITS).contains(&digits.len());
            if is_long_number(&run[from..=to]) || (is_local && (is_own() || is_labeled())) {
                found.push((start + from..start + to + 1, Piece::Phone));
            }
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

/// Where the words of a label start in a list, and where they end.
fn labels(list: &[Word]) -> Vec<Range<usize>> {
    let is_at = |start: usize, label: &str| {
        let mut length = 0;
        let is_same = label.split(' ').all(|part| {
            length += 1;
            list.get(start + length - 1)
                .is_some_and(|word| word.plain == part)
        });
        is_same.then(|| start..start + length)
    };
    (0..list.len())
        .flat_map(|start| {
            PRIVATE_LABELS
                .iter()
                .filter_map(move |label| is_at(start, label))
        })
        .collect()
}

/// Whether a line is only a label, or ends with one and its sign.
fn ends_with_label(line: &str) -> bool {
    let list = words(line);
    let has_sign = line.trim_end().ends_with(':');
    labels(&list)
        .into_iter()
        .any(|label| label.end == list.len() && (label.start == 0 || has_sign))
}

/// The parts of a line that are about the person and not about their work.
fn private(line: &str, is_file: bool, found: &mut Vec<Range<usize>>) {
    let mut start = 0;
    for part in line.split_inclusive(['|', '•', '\t']) {
        let list = words(part);
        let shift = |place: Range<usize>| start + place.start..start + place.end;
        let end = part
            .trim_end_matches(['|', '•', '\t', '\n', '\r', ' '])
            .len();
        let value = labels(&list).into_iter().find_map(|label| {
            let after = list.get(label.end)?;
            let before = &part[list[label.end - 1].place.end..after.place.start];
            // A label has its sign, or a number after it. "Age of Empires" has none.
            let has_number = after.plain.starts_with(|sign: char| sign.is_ascii_digit());
            let is_label =
                before.trim_start().starts_with(':') || (is_file && label.start == 0 && has_number);
            is_label.then_some(after.place.start)
        });
        let is_address = is_file
            && part.contains(|sign: char| sign.is_ascii_digit())
            && list.len() <= LONGEST_ADDRESS
            && list
                .iter()
                .any(|word| STREETS.contains(&word.plain.as_str()));
        if let Some(from) = value {
            found.push(shift(from..end.max(from)));
        }
        if is_address && value.is_none() {
            let from = list.first().map_or(0, |word| word.place.start);
            found.push(shift(from..end.max(from)));
        } else {
            let houses = houses(part, &list);
            found.extend(houses.into_iter().map(shift));
        }
        let ids = list.iter().filter(|word| is_document(&word.plain));
        found.extend(ids.map(|word| shift(word.place.clone())));
        if is_file {
            let mut from = 0;
            for piece in part.split_inclusive([',', ';']) {
                let list = words(piece);
                if let (Some(first), Some(last)) = (list.first(), list.last())
                    && is_life(&list)
                {
                    found.push(shift(from + first.place.start..from + last.place.end));
                }
                from += piece.len();
            }
        }
        start += part.len();
    }
}

/// Whether a piece between commas is only an age or a marital status.
fn is_life(piece: &[Word]) -> bool {
    let all: Vec<&str> = piece.iter().map(|word| word.plain.as_str()).collect();
    match all.as_slice() {
        [age, "anos" | "years"]
        | [age, "years", "old"]
        | [age, "anos", "de", "edad"]
        | [age, "anos", "cumplidos"] => age.parse::<u8>().is_ok_and(|age| (16..100).contains(&age)),
        _ => MARITAL.contains(&all.join(" ").as_str()),
    }
}

/// The addresses of houses inside a text: "Calle Luna 12", "40 Main Street", "C.P. 72000".
fn houses(text: &str, list: &[Word]) -> Vec<Range<usize>> {
    let is_number = |word: &Word| word.plain.starts_with(|sign: char| sign.is_ascii_digit());
    let is_named = |word: &Word| {
        let has_capital = text[word.place.clone()].starts_with(char::is_uppercase);
        has_capital || is_number(word) || PARTICLES.contains(&word.plain.as_str())
    };
    let mut found = Vec::new();
    for (index, word) in list.iter().enumerate() {
        let is_post_code = |at: usize| {
            list.get(at)
                .is_some_and(|code| code.plain.len() == 5 && is_number(code))
        };
        let end = match word.plain.as_str() {
            "cp" | "zip" => is_post_code(index + 1).then_some(index + 1),
            "c" if list.get(index + 1).is_some_and(|word| word.plain == "p") => {
                is_post_code(index + 2).then_some(index + 2)
            }
            street if STREETS.contains(&street) || street == "privada" => {
                let rest = &list[index + 1..];
                let number = rest.iter().take(STREET_NAME + 1).position(is_number);
                // "Seguridad Privada 2018" is a trade and a year.
                let least = usize::from(street == "privada");
                number
                    .filter(|&number| number >= least && rest[..number].iter().all(is_named))
                    .map(|number| index + 1 + number)
            }
            _ => None,
        };
        if let Some(end) = end {
            found.push(word.place.start..list[end].place.end);
        }
        if is_number(word) {
            let rest = &list[index + 1..];
            let street = rest
                .iter()
                .take(STREET_NAME)
                .position(|word| LATE_STREETS.contains(&word.plain.as_str()));
            if let Some(street) = street
                && street > 0
                && rest[..=street].iter().all(is_named)
            {
                found.push(word.place.start..rest[street].place.end);
            }
        }
    }
    found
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

    #[test]
    fn the_forms_that_people_write_leave_in_no_form() {
        for (text, sent) in [
            ("Mira anatorre.com hoy", "Mira [link 1] hoy"),
            ("Mira ana-torre.dev hoy", "Mira [link 1] hoy"),
            ("Soy ana de la torre ruiz", "Soy [name 1]"),
            ("Soy ana torre", "Soy [name 1]"),
            ("Sígueme en @anatorre", "Sígueme en [link 1]"),
            ("ana (at) example.com", "[email 1]"),
            (
                "Correo: ana[arroba]ejemplo.mx, gracias",
                "Correo: [email 1], gracias",
            ),
            ("Tel. 234 5678", "Tel. [number 1]"),
            ("Marca 2012-3456", "Marca [number 1]"),
            ("Mi número es 12 34 57", "Mi número es 12 34 57"),
            ("Tengo CURP TORA900101MPLRRN09", "Tengo CURP [private 1]"),
            ("I work well. Age: 34", "I work well. Age: [private 1]"),
            (
                "Vivo en Calle Luna 12 y vendo pan",
                "Vivo en [private 1] y vendo pan",
            ),
            ("I live at 40 Main Street now", "I live at [private 1] now"),
            ("Vivo cerca, C.P. 72000", "Vivo cerca, [private 1]"),
        ] {
            let mut hidden = ana();
            assert_eq!(hidden.hide(text), sent);
            assert_eq!(hidden.restore(sent), text);
        }
    }

    #[test]
    fn what_only_looks_like_a_detail_stays() {
        for text in [
            "Atendí a 30 clientes de la colonia",
            "Atendí a 40 clientes en la calle",
            "I drove 40 clients on the road",
            "Seguridad Privada 2018 - 2021",
            "Usé Node.js y @angular/core",
            "Vendí 120 000 pesos",
            "Kept the address book of 40 clients",
            "La torre es alta",
        ] {
            assert_eq!(ana().hide(text), text);
        }
    }

    #[test]
    fn a_short_name_and_one_without_capitals_leave_too() {
        let named = |name: &str| {
            Hidden::of(&Person {
                name: name.into(),
                ..Person::default()
            })
        };
        let mut hidden = named("Bo Li");
        assert_eq!(hidden.hide("Bo Li sold bread"), "[name 1] sold bread");
        assert_eq!(hidden.hide("They call me Bo"), "They call me [name 2]");
        assert_eq!(named("李小龙").hide("我叫李小龙。"), "我叫[name 1]。");
        let mut hidden = named("Maeve O'Brien");
        assert_eq!(hidden.hide("I am Maeve O'Brien"), "I am [name 1]");
    }

    #[test]
    fn a_page_of_the_profile_leaves_without_its_start() {
        let mut hidden = Hidden::of(&Person {
            name: "Bo Li".into(),
            links: vec![lg_core::profile::Link {
                label: "Portfolio".into(),
                url: "https://www.breadmaker.studio/".into(),
            }],
            ..Person::default()
        });
        assert_eq!(hidden.hide("See breadmaker.studio."), "See [link 1].");
    }

    #[test]
    fn a_file_hides_what_it_says_about_the_life_of_the_person() {
        for (line, sent) in [
            ("Cajera, Edad: 34, Casada", "Cajera, Edad: [private 1]"),
            (
                "Cajera, 34 años, casada",
                "Cajera, [private 1], [private 2]",
            ),
            (
                "Lugar y fecha de nacimiento: Puebla, 12/03/1990",
                "Lugar y fecha de nacimiento: [private 1]",
            ),
            ("Portafolio panadera.com", "Portafolio [link 1]"),
            ("Cajera, 5 años", "Cajera, 5 años"),
            (
                "Seguridad Privada 2018 - 2021",
                "Seguridad Privada 2018 - 2021",
            ),
        ] {
            assert_eq!(ana().hide_line(line), sent);
        }
        let mut hidden = ana();
        let lines = ["Domicilio", "", "Luna 12, Centro", "Cajera"];
        let sent = lines.map(|line| hidden.hide_line(line));
        assert_eq!(sent, ["Domicilio", "", "[private 1]", "Cajera"]);
    }
}
