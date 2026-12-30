//! What the model gets to know about a person: numbered things that the person confirmed.

use lg_core::date::PartialDate;
use lg_core::language::Language;
use lg_core::profile::{self, Confirmed, End, EntryKind, FactKind, Id};

use crate::guard::{Entry, Moment, Source};

/// A confirmed thing of a profile, ready to leave the device and to support what comes back.
#[derive(Clone, Debug)]
pub struct Known {
    /// Its name inside the profile.
    pub id: Id,
    /// What the request says about it. When the profile says something else, the answer is for an old text.
    pub said: String,
    /// What supports a line that names it.
    pub source: Source,
}

/// The things with these names, in the same order. A name that the profile does not have, or only as a draft, gives
/// nothing.
#[must_use]
pub fn known(profile: &Confirmed, ids: &[Id], language: Language) -> Vec<Known> {
    ids.iter()
        .filter_map(|id| thing(profile, id, language))
        .collect()
}

fn thing(profile: &Confirmed, id: &Id, language: Language) -> Option<Known> {
    if let Some((entry, fact)) = profile.all_facts().find(|(_, fact)| fact.id == *id) {
        let more = more(&fact.kind);
        let text = with(fact.words.best(language)?.1, &more);
        return Some(Known {
            id: id.clone(),
            said: with(
                &text,
                &entry
                    .map(|entry| about(entry, language))
                    .unwrap_or_default(),
            ),
            source: Source {
                texts: fact
                    .words
                    .iter()
                    .map(|(_, text)| with(text, &more))
                    .collect(),
                entry: entry.map(support),
            },
        });
    }
    if let Some(entry) = profile.entries.iter().find(|entry| entry.id == *id) {
        return Some(Known {
            id: id.clone(),
            said: about(entry, language),
            source: Source {
                texts: names(entry),
                entry: Some(support(entry)),
            },
        });
    }
    let introduction = profile.introductions.iter().find(|one| one.id == *id)?;
    Some(Known {
        id: id.clone(),
        said: introduction.words.best(language)?.1.to_owned(),
        source: Source {
            texts: introduction
                .words
                .iter()
                .map(|(_, text)| text.to_owned())
                .collect(),
            entry: None,
        },
    })
}

fn with(text: &str, more: &str) -> String {
    if more.is_empty() {
        text.to_owned()
    } else {
        format!("{text} ({more})")
    }
}

/// What a fact says besides its text.
fn more(kind: &FactKind) -> String {
    match kind {
        // "nativo, native" is in both languages, because the text can be in any.
        FactKind::Language {
            level: Some(level), ..
        } => level.code().unwrap_or("nativo, native").to_owned(),
        FactKind::Certificate { organization, date } => {
            let date = date.as_ref().map(ToString::to_string).unwrap_or_default();
            joined([organization.as_str(), &date])
        }
        FactKind::Language { level: None, .. }
        | FactKind::Statement
        | FactKind::Skill
        | FactKind::License => String::new(),
    }
}

fn joined<'a>(parts: impl IntoIterator<Item = &'a str>) -> String {
    let parts: Vec<&str> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    parts.join(", ")
}

/// The line of a job or a course, as "Cashier, Hotel Sol, Puebla, 2018-03 to 2021-02".
fn about(entry: &profile::Entry, language: Language) -> String {
    let start = entry
        .start
        .as_ref()
        .map(ToString::to_string)
        .unwrap_or_default();
    let (to, now) = match language {
        Language::Es => ("a", "hoy"),
        Language::En => ("to", "today"),
    };
    let end = match &entry.end {
        End::Unknown => String::new(),
        End::Current => format!("{to} {now}"),
        End::On(date) => format!("{to} {date}"),
    };
    let dates = [start, end].join(" ");
    let role = entry.role.best(language).map_or("", |(_, role)| role);
    joined([role, &entry.organization, &entry.place, dates.trim()])
}

fn names(entry: &profile::Entry) -> Vec<String> {
    let roles = entry.role.iter().map(|(_, role)| role);
    let all = roles.chain([entry.organization.as_str(), entry.place.as_str()]);
    all.filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

fn support(entry: &profile::Entry) -> Entry {
    Entry {
        names: names(entry),
        start: entry.start.as_ref().map(moment),
        end: match &entry.end {
            End::On(date) => Some(moment(date)),
            End::Unknown | End::Current => None,
        },
        is_open: entry.end == End::Current,
        is_job: entry.kind == EntryKind::Job,
    }
}

fn moment(date: &PartialDate) -> Moment {
    match date {
        PartialDate::Year(year) => Moment {
            year: *year,
            month: None,
        },
        PartialDate::Month(year, month) => Moment {
            year: *year,
            month: Some(*month),
        },
        PartialDate::Day(day) => Moment {
            year: day.year(),
            month: Some(day.month()),
        },
    }
}

#[cfg(test)]
mod tests {
    use lg_core::profile::Profile;

    use super::*;

    fn profile() -> Confirmed {
        let profile: Profile = serde_json::from_str(
            r#"{
              "introductions": [{ "id": "i1", "direction": "", "words": { "es": "Cajera con paciencia" } }],
              "entries": [
                { "id": "e1", "kind": "job", "organization": "Hotel Sol", "role": { "es": "Cajera", "en": "Cashier" },
                  "place": "Puebla", "start": "2018-03", "end": "2021-02",
                  "facts": [{ "id": "f1", "words": { "es": "Cobré a 120 clientes" } },
                            { "id": "f2", "words": { "es": "Vendí" }, "state": "draft" }] }
              ],
              "facts": [{ "id": "s1", "kind": "language", "language": "en", "level": "B2", "words": { "es": "Inglés" } }]
            }"#,
        )
        .expect("a profile");
        profile.confirmed()
    }

    #[test]
    fn each_thing_says_where_it_belongs() {
        let ids = ["f1", "e1", "s1", "i1"].map(str::to_owned);
        let said: Vec<String> = known(&profile(), &ids, Language::En)
            .into_iter()
            .map(|one| one.said)
            .collect();
        assert_eq!(
            said,
            [
                "Cobré a 120 clientes (Cashier, Hotel Sol, Puebla, 2018-03 to 2021-02)",
                "Cashier, Hotel Sol, Puebla, 2018-03 to 2021-02",
                "Inglés (B2)",
                "Cajera con paciencia",
            ]
        );
    }

    #[test]
    fn a_draft_never_leaves() {
        assert!(known(&profile(), &["f2".to_owned(), "x".to_owned()], Language::Es).is_empty());
    }
}
