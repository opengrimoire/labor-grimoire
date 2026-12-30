//! The profile together with the files that the person still reviews. It changes as one thing, so that undo and
//! storage never see a half.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::date::PartialDate;
use crate::language::Language;
use crate::profile::{End, Id, Level, Profile};

/// A field that tells how to reach the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Detail {
    /// The whole name.
    Name,
    /// Email address.
    Email,
    /// Phone number.
    Phone,
    /// City and state.
    Place,
    /// Country as two letters of ISO 3166.
    Country,
    /// A page of the person. A person has several, so a new one never replaces another.
    Link,
}

/// What a file says about an entry or a language that the profile already has.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "field", rename_all = "snake_case", deny_unknown_fields)]
pub enum Difference {
    /// Other dates. A side where the file says nothing new is empty.
    Dates {
        /// When it began.
        start: Option<PartialDate>,
        /// When it ended.
        end: End,
    },
    /// Another place.
    Place {
        /// City and state.
        text: String,
    },
    /// Another position, in one language.
    Role {
        /// Language of the text.
        language: Language,
        /// The position.
        text: String,
    },
    /// Another level of a language.
    Level {
        /// The level.
        level: Level,
    },
    /// Who gave a certificate, or when. A field where the file says nothing new is empty.
    Certificate {
        /// Who gave it.
        organization: String,
        /// When it was given.
        date: Option<PartialDate>,
    },
    /// The wording of a fact in a language that the profile does not have.
    Words {
        /// Language of the text.
        language: Language,
        /// The text.
        text: String,
    },
}

/// Something in a file that waits for a decision of the person.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Matter {
    /// A contact detail. It is not in the profile until the person accepts it.
    Detail {
        /// Which one.
        detail: Detail,
        /// What the file says.
        text: String,
    },
    /// A text that the reader could not place.
    Unplaced {
        /// The text.
        text: String,
    },
    /// The profile says something else.
    Differs {
        /// The entry or the fact of the profile.
        of: Id,
        /// What the file says.
        difference: Difference,
    },
}

/// One matter of a review.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenMatter {
    /// Name inside the review.
    pub id: Id,
    /// What it is about.
    #[serde(flatten)]
    pub matter: Matter,
    /// Lines of the file that say it.
    #[serde(default)]
    pub lines: Vec<usize>,
}

/// A file that was read into the profile, until the person ends its review.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Review {
    /// Name inside the dossier.
    pub id: Id,
    /// Name of the file. It is empty for a text that was pasted.
    pub name: String,
    /// Language of the file.
    pub language: Language,
    /// The text of the file, line by line.
    pub lines: Vec<String>,
    /// The lines that each fact, entry and introduction comes from.
    #[serde(default)]
    pub sources: BTreeMap<Id, Vec<usize>>,
    /// Entries where nothing in the file proves which name is the organization and which is the role.
    #[serde(default)]
    pub unsure_names: Vec<Id>,
    /// What still waits for the person.
    #[serde(default)]
    pub open: Vec<OpenMatter>,
}

/// Everything that a change can touch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Dossier {
    /// What the app knows about the person.
    pub profile: Profile,
    /// Files that are not reviewed yet, the newest last.
    pub reviews: Vec<Review>,
}
