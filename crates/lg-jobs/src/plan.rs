//! What the person decided about the CV of a job. The app chooses the rest again each time, so a later fact or
//! correction reaches the document, and these decisions always win.

use std::collections::BTreeSet;

use lg_core::change::{ChangeError, check_ids};
use lg_core::language::Language;
use lg_core::profile::Id;
use serde::{Deserialize, Serialize};

/// The most names in one of the lists. A profile cannot have more things.
const MOST_NAMES: usize = 5_000;

/// How long the CV may be.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Length {
    /// One page.
    #[default]
    One,
    /// Two pages.
    Two,
    /// Three pages.
    Three,
}

impl Length {
    /// The number of pages.
    #[must_use]
    pub const fn pages(self) -> usize {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Three => 3,
        }
    }
}

/// What the person says about a fact, an entry or an introduction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    /// It is always in the CV.
    Keep,
    /// It is never in the CV.
    LeaveOut,
    /// The app chooses.
    Automatic,
}

/// The decisions of the person about one CV.
///
/// The names belong to the profile. One that the profile does not have now stays here and does nothing, because an undo
/// can bring its fact back.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Plan {
    /// These are always in the CV.
    pub keep: BTreeSet<Id>,
    /// These are never in the CV.
    pub leave_out: BTreeSet<Id>,
    /// The lines that the person arranged. Only the order inside a job or a section counts.
    pub order: Vec<Id>,
    /// The language of the CV, or nothing for the one of the posting.
    pub language: Option<Language>,
    /// How long it may be.
    pub length: Length,
}

impl Plan {
    pub(crate) fn decide(&mut self, id: &Id, decision: Decision) {
        self.keep.remove(id);
        self.leave_out.remove(id);
        match decision {
            Decision::Keep => {
                self.keep.insert(id.clone());
            }
            Decision::LeaveOut => {
                self.leave_out.insert(id.clone());
            }
            Decision::Automatic => {}
        }
    }

    /// Remembers the order of the lines of one job or section. Lines of other places keep theirs.
    pub(crate) fn arrange(&mut self, ids: &[Id]) -> Result<(), ChangeError> {
        check_ids(ids.iter())?;
        let moved: BTreeSet<&Id> = ids.iter().collect();
        self.order.retain(|id| !moved.contains(id));
        self.order.extend_from_slice(ids);
        Ok(())
    }

    pub(crate) fn check(&self) -> Result<(), ChangeError> {
        check_ids(self.keep.iter().chain(&self.leave_out))?;
        let most = self.order.len().max(self.keep.len() + self.leave_out.len());
        if most > MOST_NAMES {
            return Err(ChangeError::TooMany);
        }
        Ok(())
    }
}
