//! Opens a file that the app wrote with the reader of CV files, and compares its words with the document.

use lg_import::ImportError;

use crate::model::Document;

/// The first place where a file does not say what the document says.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Difference {
    /// How many words before it are the same.
    pub at: usize,
    /// The words of the document from there.
    pub expected: String,
    /// The words of the file from there.
    pub found: String,
}

/// How many words a difference shows.
const SHOWN: usize = 8;

/// Compares the words and their order. Returns the text that a machine reads, and the first difference.
///
/// # Errors
///
/// Fails if the reader cannot read the file at all.
pub fn compare(
    document: &Document,
    file: &[u8],
) -> Result<(String, Option<Difference>), ImportError> {
    let sheet = lg_import::read(file)?;
    let lines: Vec<String> = sheet
        .lines
        .iter()
        .map(lg_import::sheet::Line::text)
        .collect();
    let text = lines.join("\n");
    let difference = difference(&document.paragraphs().join("\n"), &text);
    Ok((text, difference))
}

fn difference(expected: &str, found: &str) -> Option<Difference> {
    let expected = words(expected);
    let found = joined(&expected, found);
    let same = expected
        .iter()
        .zip(&found)
        .take_while(|(one, other)| one == other)
        .count();
    if same == expected.len() && same == found.len() {
        return None;
    }
    let expected_there: Vec<&str> = expected.iter().skip(same).take(SHOWN).copied().collect();
    let found_there: Vec<&str> = found
        .iter()
        .skip(same)
        .take(SHOWN)
        .map(String::as_str)
        .collect();
    Some(Difference {
        at: same,
        expected: expected_there.join(" "),
        found: found_there.join(" "),
    })
}

/// The words of a file. A word that is longer than a line, such as an address, goes on in the next one, and here it is
/// one word again. Nothing joins two words of the same line.
fn joined(expected: &[&str], found: &str) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for line in found.lines() {
        for (place, word) in words(line).into_iter().enumerate() {
            let begun = all.len().checked_sub(1);
            let goes_on = begun.filter(|begun| {
                let whole = expected.get(*begun).copied().unwrap_or_default();
                let rest = whole.strip_prefix(all[*begun].as_str()).unwrap_or_default();
                place == 0 && !rest.is_empty() && rest.starts_with(word)
            });
            match goes_on {
                Some(begun) => all[begun].push_str(word),
                None => all.push(word.to_owned()),
            }
        }
    }
    all
}

/// The words of a text. A sign alone, such as a separator, is not a word.
fn words(text: &str) -> Vec<&str> {
    text.split_whitespace()
        .filter(|word| word.contains(char::is_alphanumeric))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lost_a_moved_and_a_new_word_are_differences() {
        let expected = "Ana Ruiz | ana@example.com\nVendedora 2020";
        assert_eq!(
            difference(expected, "Ana Ruiz ana@example.com Vendedora\t2020"),
            None
        );
        let lost = difference(expected, "Ana Ruiz ana@example.com 2020").expect("a difference");
        assert_eq!((lost.at, lost.found.as_str()), (3, "2020"));
        assert!(difference(expected, "Ana Ruiz Vendedora ana@example.com 2020").is_some());
        assert!(difference(expected, "Ana Ruiz ana@example.com Vendedora 2020 más").is_some());
    }

    #[test]
    fn a_word_longer_than_a_line_is_one_word() {
        let expected = "Ana\nexample.org/one/two/three\nVendedora";
        let broken = "Ana\nexample.org/one/\ntwo/\nthree\nVendedora";
        assert_eq!(difference(expected, broken), None);
        assert!(difference(expected, "Ana\nexample.org/one/ two/three\nVendedora").is_some());
        assert!(difference(expected, "Ana\nexample.org/one/\nthree\nVendedora").is_some());
    }
}
