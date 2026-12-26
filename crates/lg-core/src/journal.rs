//! What the person writes for themselves about an application: notes, and the people of the company. It goes into no
//! document and no form.

use serde::{Deserialize, Serialize};

use crate::change::{ChangeError, check_ids};
use crate::profile::Id;

/// The most letters of the notes of one application.
pub const LONGEST_NOTES: usize = 10_000;
/// The most letters of one field of a contact.
pub const LONGEST_FIELD: usize = 300;
/// The most contacts of one application.
pub const MOST_CONTACTS: usize = 20;

/// The notes and the contacts of one application.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Journal {
    /// Free text.
    pub notes: String,
    /// The people that the person wrote to or talked to, in the order in which they were added.
    pub contacts: Vec<Contact>,
}

/// A person at the company. Each field can be empty.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Contact {
    /// Its name in the data.
    pub id: Id,
    /// How the contact is called.
    pub name: String,
    /// What the contact does there.
    pub role: String,
    /// An address of email.
    pub email: String,
    /// A phone number, as the person wrote it.
    pub phone: String,
}

/// The fields of a contact.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContactField {
    /// [`Contact::name`].
    Name,
    /// [`Contact::role`].
    Role,
    /// [`Contact::email`].
    Email,
    /// [`Contact::phone`].
    Phone,
}

/// What the person does with the notes and the contacts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "change", rename_all = "snake_case", deny_unknown_fields)]
pub enum JournalChange {
    /// Writes the notes.
    WriteNotes {
        /// All of them.
        text: String,
    },
    /// Adds a contact without words at the end.
    AddContact {
        /// A name that no other contact has.
        id: Id,
    },
    /// Writes one field of a contact.
    WriteContact {
        /// The contact.
        id: Id,
        /// The field.
        field: ContactField,
        /// Its words.
        text: String,
    },
    /// Removes a contact.
    RemoveContact {
        /// The contact.
        id: Id,
    },
}

impl Contact {
    fn field(&mut self, field: ContactField) -> &mut String {
        match field {
            ContactField::Name => &mut self.name,
            ContactField::Role => &mut self.role,
            ContactField::Email => &mut self.email,
            ContactField::Phone => &mut self.phone,
        }
    }
}

impl Journal {
    /// This journal after a change.
    ///
    /// # Errors
    ///
    /// Fails if the contact does not exist, its name is taken, or something is over its limit.
    pub fn changed(&self, change: JournalChange) -> Result<Self, ChangeError> {
        let mut next = self.clone();
        match change {
            JournalChange::WriteNotes { text } => next.notes = within(&text, LONGEST_NOTES)?,
            JournalChange::AddContact { id } => {
                if next.contacts.len() >= MOST_CONTACTS {
                    return Err(ChangeError::TooMany);
                }
                next.contacts.push(Contact {
                    id,
                    ..Contact::default()
                });
                check_ids(next.contacts.iter().map(|contact| &contact.id))?;
            }
            JournalChange::WriteContact { id, field, text } => {
                let at = next.position(&id)?;
                *next.contacts[at].field(field) = within(&text, LONGEST_FIELD)?;
            }
            JournalChange::RemoveContact { id } => {
                let at = next.position(&id)?;
                next.contacts.remove(at);
            }
        }
        Ok(next)
    }

    fn position(&self, id: &str) -> Result<usize, ChangeError> {
        self.contacts
            .iter()
            .position(|contact| contact.id == id)
            .ok_or_else(|| ChangeError::Unknown(id.to_owned()))
    }
}

/// The text without space around it, when it is within the limit.
fn within(text: &str, limit: usize) -> Result<String, ChangeError> {
    let text = text.trim();
    if text.chars().count() > limit {
        return Err(ChangeError::TooLong);
    }
    Ok(text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add(id: &str) -> JournalChange {
        JournalChange::AddContact { id: id.into() }
    }

    #[test]
    fn a_contact_is_added_written_and_removed() {
        let journal = Journal::default()
            .changed(add("c1"))
            .and_then(|journal| journal.changed(add("c2")))
            .and_then(|journal| {
                journal.changed(JournalChange::WriteContact {
                    id: "c2".into(),
                    field: ContactField::Email,
                    text: " rh@example.com\n".into(),
                })
            })
            .and_then(|journal| journal.changed(JournalChange::RemoveContact { id: "c1".into() }))
            .expect("the changes");
        assert_eq!(journal.contacts.len(), 1);
        assert_eq!(journal.contacts[0].email, "rh@example.com");
        assert_eq!(
            journal.changed(JournalChange::RemoveContact { id: "c1".into() }),
            Err(ChangeError::Unknown("c1".into()))
        );
    }

    #[test]
    fn everything_has_a_limit() {
        let write = |length| JournalChange::WriteNotes {
            text: "ñ".repeat(length),
        };
        let mut journal = Journal::default();
        assert!(journal.changed(write(LONGEST_NOTES)).is_ok());
        assert_eq!(
            journal.changed(write(LONGEST_NOTES + 1)),
            Err(ChangeError::TooLong)
        );
        for at in 0..MOST_CONTACTS {
            journal = journal
                .changed(add(&format!("c{at}")))
                .expect("one more contact");
        }
        assert_eq!(journal.changed(add("more")), Err(ChangeError::TooMany));
        journal.contacts.pop();
        assert_eq!(
            journal.changed(add("c1")),
            Err(ChangeError::Name("c1".into()))
        );
        let long = JournalChange::WriteContact {
            id: "c1".into(),
            field: ContactField::Name,
            text: "a".repeat(LONGEST_FIELD + 1),
        };
        assert_eq!(journal.changed(long), Err(ChangeError::TooLong));
    }
}
