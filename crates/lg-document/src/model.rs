//! What a document says, before anything decides how it looks.

use std::fmt::Write;

use lg_core::design::Design;
use lg_core::language::Language;
use lg_core::profile::Id;
use lg_core::text::is_invisible;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;

use crate::DocumentError;
use crate::page::PAGE;

/// Bytes of the hash in the name of a content. Two documents of one person never meet with this many.
const REVISION_BYTES: usize = 16;

/// Size of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Paper {
    /// 8.5 by 11 inches.
    Letter,
    /// 210 by 297 millimeters.
    A4,
}

impl Paper {
    /// The usual paper of a country, as two letters of ISO 3166.
    #[must_use]
    pub fn of(country: &str) -> Self {
        match country {
            "US" | "CA" | "MX" | "CO" | "CL" | "VE" | "PH" | "GT" | "CR" | "SV" | "HN" | "NI"
            | "PA" | "DO" | "PR" => Self::Letter,
            _ => Self::A4,
        }
    }
}

/// A piece of text, with the fact that it comes from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Line {
    /// The text on one line, without signs that a file cannot have.
    pub text: String,
    /// The fact or the introduction that it comes from.
    pub source: Id,
    /// The language of the text. It is another one than the language of the document when a wording is missing.
    pub language: Language,
}

/// A way to reach the person.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Contact {
    /// The text on the page.
    pub text: String,
    /// The address that opens, if there is one.
    pub address: Option<String>,
}

/// A job, a study or something similar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct EntryBlock {
    /// The entry of the profile.
    pub source: Id,
    /// The role, or the organization when there is no role.
    pub title: String,
    /// The language of the title.
    pub language: Language,
    /// When it began and ended, or nothing.
    pub dates: String,
    /// The organization and its place, or nothing.
    pub under: String,
    /// What the person did.
    pub points: Vec<Line>,
}

/// A part of a section.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Block {
    /// A paragraph.
    Paragraph(Line),
    /// A job, a study or something similar.
    Entry(EntryBlock),
    /// Short things in one paragraph, such as skills.
    Run {
        /// The things.
        lines: Vec<Line>,
        /// What is between two of them.
        separator: &'static str,
    },
    /// Items of a list, such as certificates.
    List {
        /// The items.
        lines: Vec<Line>,
    },
}

/// A titled part of the document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Section {
    /// The title. A letter has none.
    pub heading: String,
    /// What it has.
    pub blocks: Vec<Block>,
}

/// What a document is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A CV.
    Cv,
    /// The letter of an application.
    Letter,
}

impl Kind {
    /// The word for it in the name of a file.
    #[must_use]
    pub const fn word(self, language: Language) -> &'static str {
        match (self, language) {
            (Self::Cv, _) => "CV",
            (Self::Letter, Language::Es) => "Carta de presentación",
            (Self::Letter, Language::En) => "Cover letter",
        }
    }
}

/// A whole document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Document {
    /// What it is.
    pub kind: Kind,
    /// The language of the document.
    pub language: Language,
    /// The country of the person, as two letters of ISO 3166, or nothing. It chooses the spelling rules.
    pub country: String,
    /// The letters.
    pub design: Design,
    /// The size of the page.
    pub paper: Paper,
    /// The title of the file, which is not on the page.
    pub title: String,
    /// The name of the person.
    pub name: String,
    /// How to reach the person.
    pub contacts: Vec<Contact>,
    /// The sections in order.
    pub sections: Vec<Section>,
}

/// What is between two contact details.
pub(crate) const BETWEEN_CONTACTS: &str = " | ";
/// What begins an item of a list in the plain text.
const ITEM_SIGN: &str = "- ";

impl Document {
    /// Every paragraph in order, as a person reads it. The files must have exactly these words.
    #[must_use]
    pub fn paragraphs(&self) -> Vec<String> {
        let mut all = vec![self.name.clone()];
        let contacts: Vec<&str> = self
            .contacts
            .iter()
            .map(|contact| contact.text.as_str())
            .collect();
        all.push(contacts.join(BETWEEN_CONTACTS));
        for section in &self.sections {
            all.push(section.heading.clone());
            for block in &section.blocks {
                match block {
                    Block::Paragraph(line) => all.push(line.text.clone()),
                    Block::Entry(entry) => {
                        all.push(format!("{} {}", entry.title, entry.dates));
                        all.push(entry.under.clone());
                        all.extend(entry.points.iter().map(|line| line.text.clone()));
                    }
                    Block::Run { lines, separator } => {
                        let texts: Vec<&str> =
                            lines.iter().map(|line| line.text.as_str()).collect();
                        all.push(texts.join(separator));
                    }
                    Block::List { lines } => all.extend(lines.iter().map(|line| line.text.clone())),
                }
            }
        }
        all.retain(|text| !text.trim().is_empty());
        for text in &mut all {
            text.truncate(text.trim_end().len());
        }
        all
    }

    /// Every text that comes from the profile, with the fact, entry or introduction that it belongs to.
    pub fn each_text(&self, mut see: impl FnMut(Option<&Id>, &str)) {
        see(None, &self.name);
        for contact in &self.contacts {
            see(None, &contact.text);
        }
        for block in self.sections.iter().flat_map(|section| &section.blocks) {
            match block {
                Block::Paragraph(line) => see(Some(&line.source), &line.text),
                Block::Entry(entry) => {
                    see(Some(&entry.source), &entry.title);
                    see(Some(&entry.source), &entry.under);
                    for line in &entry.points {
                        see(Some(&line.source), &line.text);
                    }
                }
                Block::Run { lines, .. } | Block::List { lines } => {
                    for line in lines {
                        see(Some(&line.source), &line.text);
                    }
                }
            }
        }
    }

    /// A short name of this content. Two documents that say the same and look the same have the same one, also after the
    /// app starts again. A new version of the app or of its page gives another one, because the files can be different.
    ///
    /// # Errors
    ///
    /// Fails if the content cannot be written as JSON.
    pub fn revision(&self) -> Result<String, DocumentError> {
        let content =
            serde_json::to_vec(self).map_err(|error| DocumentError::Write(error.to_string()))?;
        let mut hasher = Sha256::new();
        for part in [
            env!("CARGO_PKG_VERSION").as_bytes(),
            PAGE.as_bytes(),
            &content,
        ] {
            // The length keeps the end of one part apart from the start of the next one.
            hasher.update(part.len().to_le_bytes());
            hasher.update(part);
        }
        let mut name = String::new();
        for byte in hasher.finalize().iter().take(REVISION_BYTES) {
            write!(name, "{byte:02x}").map_err(|error| DocumentError::Write(error.to_string()))?;
        }
        Ok(name)
    }

    /// The plain text, for a field that asks for the text of a CV: the name, how to reach the person, and the rest. Without sizes or bold letters, blank lines and the
    /// signs of the lists show where each job begins.
    #[must_use]
    pub fn plain_text(&self) -> String {
        let contacts: Vec<&str> = self
            .contacts
            .iter()
            .map(|contact| contact.text.as_str())
            .collect();
        let mut head = vec![self.name.clone(), contacts.join(BETWEEN_CONTACTS)];
        head.retain(|line| !line.is_empty());
        let parts = [head.join("\n"), self.body_text()];
        let parts = parts.iter().filter(|part| !part.is_empty());
        parts.map(String::as_str).collect::<Vec<_>>().join("\n\n")
    }

    /// The plain text without the name and how to reach the person, for a field of a form that has them in other fields.
    #[must_use]
    pub fn body_text(&self) -> String {
        let mut groups = Vec::new();
        let item = |line: &Line| format!("{ITEM_SIGN}{}", line.text);
        for section in &self.sections {
            // The title goes with the first block.
            let mut group = vec![section.heading.clone()];
            for (index, block) in section.blocks.iter().enumerate() {
                if index > 0 {
                    groups.push(std::mem::take(&mut group));
                }
                match block {
                    Block::Paragraph(line) => group.push(line.text.clone()),
                    Block::Entry(entry) => {
                        let names = [entry.title.as_str(), entry.dates.as_str()];
                        let names: Vec<&str> =
                            names.into_iter().filter(|text| !text.is_empty()).collect();
                        group.push(names.join(BETWEEN_CONTACTS));
                        group.push(entry.under.clone());
                        group.extend(entry.points.iter().map(item));
                    }
                    Block::Run { lines, separator } => {
                        let texts: Vec<&str> =
                            lines.iter().map(|line| line.text.as_str()).collect();
                        group.push(texts.join(separator));
                    }
                    Block::List { lines } => group.extend(lines.iter().map(item)),
                }
            }
            groups.push(group);
        }
        let groups: Vec<String> = groups
            .into_iter()
            .map(|mut group| {
                group.retain(|line| !line.trim().is_empty());
                group.join("\n")
            })
            .filter(|group| !group.is_empty())
            .collect();
        groups.join("\n\n")
    }
}

/// Writes a text on one line, with single spaces and without signs that a file cannot have. A letter and its accent
/// become one sign, because some files have them apart.
pub(crate) fn clean(text: &str) -> String {
    let visible: String = text
        .nfc()
        .map(|sign| if sign.is_whitespace() { ' ' } else { sign })
        .filter(|sign| {
            !sign.is_control()
                && !is_invisible(*sign)
                && !matches!(sign, '\u{fffe}' | '\u{ffff}' | '\u{ad}')
        })
        .collect();
    visible.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_loses_only_what_a_file_cannot_have() {
        assert_eq!(
            clean(" Atención\n a\t\u{0}clientes "),
            "Atención a clientes"
        );
        assert_eq!(clean("#set page() & <b>"), "#set page() & <b>");
        assert_eq!(clean("Jose\u{301}"), "José");
        assert_eq!(clean("a\u{200b}b \u{202e}c\u{202c}\u{e0041}"), "ab c");
    }

    #[test]
    fn the_paper_follows_the_country() {
        assert_eq!(Paper::of("MX"), Paper::Letter);
        assert_eq!(Paper::of("ES"), Paper::A4);
        assert_eq!(Paper::of(""), Paper::A4);
    }
}
