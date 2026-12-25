//! Opens a file that the app wrote with the reader of CV files, and compares its words with the document.

use lg_import::ImportError;

use crate::model::Document;

/// The first place where a file does not say what the document says.
#[derive(Clone, Debug, PartialEq, Eq)]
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
    let found = words(found);
    let same = expected
        .iter()
        .zip(&found)
        .take_while(|(one, other)| one == other)
        .count();
    if same == expected.len() && same == found.len() {
        return None;
    }
    let from = |words: &[&str]| {
        let end = words.len().min(same + SHOWN);
        words[same..end].join(" ")
    };
    Some(Difference {
        at: same,
        expected: from(&expected),
        found: from(&found),
    })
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
}
