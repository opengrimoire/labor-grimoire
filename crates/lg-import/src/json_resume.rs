//! JSON Resume, the open format of `jsonresume.org`, in both directions.
//!
//! The file that the app writes says everything in the fields of the standard. Only what no field can say goes to
//! `custom`, the place that the standard has for it, under [`TOOL`]. When the app reads a file, it trusts its own part
//! as little as the rest.
//!
//! A file has one language, so a profile in two languages needs two files. It has no stars, drafts or names of
//! directions. The backup keeps those.

use std::collections::HashMap;

use lg_core::dossier::Detail;
use lg_core::language::Language;
use lg_core::profile::{Confirmed, End, Entry, EntryKind, Fact, FactKind, Level, page_address};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::ImportError;
use crate::draft::language_of;
use crate::gather::{
    Gathering, Header, achievement, clean, read_certificate, read_language, study_or_course,
};
use crate::incoming::level;

/// The largest file, in bytes. It can have an image, which the app leaves out.
const BYTES: usize = 4 * 1024 * 1024;

/// Where a tool finds the fields of the standard.
const SCHEMA: &str = "https://raw.githubusercontent.com/jsonresume/jsonresume.org/master/packages/schema/schema.json";

/// The name of the app inside `custom`.
const TOOL: &str = "laborGrimoire";

/// The framework of the levels of a language.
const FRAMEWORK: &str = "CEFR";

/// The parts of the standard. A file with none of them is another kind of file.
const PARTS: [&str; 13] = [
    "basics",
    "objective",
    "work",
    "volunteer",
    "education",
    "awards",
    "certificates",
    "publications",
    "skills",
    "languages",
    "interests",
    "references",
    "projects",
];

/// What the standard cannot say about a person.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
struct OfPerson {
    /// Every introduction after the first one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    introductions: Vec<String>,
    /// What the person did without an entry.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    statements: Vec<String>,
}

/// What the standard cannot say about an entry.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
struct OfEntry {
    /// Whether a part of `education` is a study or a course.
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<EntryKind>,
    /// The standard leaves out the end of something that goes on, and has no way to say that nobody knows it.
    #[serde(skip_serializing_if = "Option::is_none")]
    end: Option<OpenEnd>,
    /// The place of a project.
    #[serde(skip_serializing_if = "Option::is_none")]
    place: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum OpenEnd {
    Unknown,
    Current,
}

/// What a language is when its words do not tell it.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct OfLanguage {
    code: String,
    #[serde(default)]
    level: Option<Level>,
}

/// What a certificate is when its words do not tell it.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct OfCertificate {
    license: bool,
}

/// Whether a text is a file of this format. A text that a person pasted can begin with the same sign.
pub(crate) fn is_json(text: &str) -> bool {
    text.trim_start_matches('\u{feff}')
        .trim_start()
        .strip_prefix('{')
        .is_some_and(|rest| rest.trim_start().starts_with(['"', '}']))
}

/// Reads a JSON Resume. What has no field in a profile waits as a text.
pub(crate) fn read(text: &str) -> Result<lg_core::incoming::Incoming, ImportError> {
    if text.len() > BYTES {
        return Err(ImportError::TooLarge);
    }
    let text = text.trim_start_matches('\u{feff}');
    let Value::Object(resume) = serde_json::from_str(text).map_err(|_| ImportError::Damaged)?
    else {
        return Err(ImportError::Unsupported);
    };
    if !PARTS.iter().any(|part| resume.contains_key(*part)) {
        return Err(ImportError::Unsupported);
    }
    let mut resume = Fields(resume);
    resume.0.remove("$schema");
    let named = resume
        .object("meta")
        .map(|mut meta| meta.text("language").to_lowercase());
    let language = match named.as_deref().and_then(|name| name.get(..2)) {
        Some("es") => Language::Es,
        Some("en") => Language::En,
        _ => language_of([text.to_owned()]),
    };
    let mut found = Gathering::new(language);
    if let Some(basics) = resume.object("basics") {
        read_basics(basics, &mut found);
    }
    let skills = resume.skill_names();
    for part in &ENTRIES {
        for item in resume.items(part.key, &mut found) {
            read_entry(part, item, &skills, &mut found);
        }
    }
    for item in resume.items("skills", &mut found) {
        read_skill(item, None, "skills", &mut found);
    }
    for item in resume.items("languages", &mut found) {
        read_spoken(item, &mut found);
    }
    for mut item in resume.items("certificates", &mut found) {
        let name = item.text("name");
        if clean(&name).is_empty() {
            item.whole("certificates", &mut found);
            continue;
        }
        let own: Option<OfCertificate> = item.own();
        let (issuer, date) = (item.text("issuer"), item.text("date"));
        let is_license = own.map(|own| own.license);
        found.certificate(&name, &issuer, &date, is_license);
        item.rest(&name, &mut found);
    }
    for (part, title, from, date) in [
        ("awards", "title", "awarder", "date"),
        ("publications", "name", "publisher", "releaseDate"),
    ] {
        for mut item in resume.items(part, &mut found) {
            let title = item.text(title);
            if clean(&title).is_empty() {
                item.whole(part, &mut found);
                continue;
            }
            let parts = [item.text(from), item.text(date)];
            let text = achievement(&title, &[&parts[0], &parts[1]], &item.text("summary"));
            found.fact(None, FactKind::Statement, &text, &text);
            item.rest(&title, &mut found);
        }
    }
    resume.rest("", &mut found);
    found.finish()
}

/// How one part of the standard names the fields of an entry.
struct EntryPart {
    key: &'static str,
    kind: EntryKind,
    /// The name of the organization. The second one is of old files.
    organization: [&'static str; 2],
    /// The position or the degree.
    role: [&'static str; 2],
    /// Texts and lists of what the person did.
    statements: [&'static str; 3],
}

const ENTRIES: [EntryPart; 4] = [
    EntryPart {
        key: "work",
        kind: EntryKind::Job,
        organization: ["name", "company"],
        role: ["position", ""],
        statements: ["summary", "highlights", ""],
    },
    EntryPart {
        key: "volunteer",
        kind: EntryKind::Volunteer,
        organization: ["organization", ""],
        role: ["position", ""],
        statements: ["summary", "highlights", ""],
    },
    EntryPart {
        key: "education",
        kind: EntryKind::Study,
        organization: ["institution", ""],
        role: ["studyType", "area"],
        statements: ["summary", "highlights", "courses"],
    },
    EntryPart {
        key: "projects",
        kind: EntryKind::Project,
        organization: ["name", ""],
        role: ["roles", ""],
        statements: ["summary", "description", "highlights"],
    },
];

fn read_entry(
    part: &EntryPart,
    mut item: Fields,
    skills: &HashMap<String, String>,
    found: &mut Gathering,
) {
    let [name, old_name] = part.organization.map(|key| item.peek(key));
    let [first, second] = part.role.map(|key| item.peek(key));
    let organization = if name.is_empty() { old_name } else { name };
    // A degree and its area often repeat each other.
    let role = if second.is_empty() || first.contains(&second) {
        first
    } else if first.is_empty() || second.contains(&first) {
        second
    } else {
        format!("{first}, {second}")
    };
    if organization.is_empty() && role.is_empty() {
        item.whole(part.key, found);
        return;
    }
    for key in part.organization.iter().chain(&part.role) {
        item.0.remove(*key);
    }
    let of = if organization.is_empty() {
        role.clone()
    } else {
        organization.clone()
    };
    let own: OfEntry = item.own().unwrap_or_default();
    let place = match item.object("location") {
        Some(location) => read_place(location, &of, found),
        None => item.text("location"),
    };
    let kind = match (part.kind, own.kind) {
        (EntryKind::Study, Some(kind @ (EntryKind::Study | EntryKind::Course))) => kind,
        (EntryKind::Study, _) => study_or_course(&role),
        (kind, _) => kind,
    };
    let entry = found.entry(&Header {
        kind,
        organization: &organization,
        role: &role,
        place: own.place.as_deref().unwrap_or(&place),
        start: &item.text("startDate"),
        end: &item.text("endDate"),
        without_end: End::Current,
    });
    if let Some(end) = own.end {
        found.open_end(
            entry,
            match end {
                OpenEnd::Unknown => End::Unknown,
                OpenEnd::Current => End::Current,
            },
        );
    }
    for key in part.statements {
        for text in item.texts(key) {
            found.statements(Some(entry), &text);
        }
    }
    for key in ["skills", "keywords"] {
        for skill in item.list(key) {
            match skill {
                Value::Object(skill) => read_skill(Fields(skill), Some(entry), &of, found),
                name => {
                    let name = flat(&name);
                    let name = skills.get(&name).unwrap_or(&name);
                    found.fact(Some(entry), FactKind::Skill, name, name);
                }
            }
        }
    }
    item.rest(&of, found);
}

/// City and region. The rest of an address waits as a text.
fn read_place(mut location: Fields, of: &str, found: &mut Gathering) -> String {
    let parts = [location.text("city"), location.text("region")];
    location.rest(of, found);
    let parts: Vec<&str> = parts
        .iter()
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
        .collect();
    parts.join(", ")
}

fn read_basics(mut basics: Fields, found: &mut Gathering) {
    basics.0.remove("image");
    for (key, detail) in [
        ("name", Detail::Name),
        ("email", Detail::Email),
        ("phone", Detail::Phone),
    ] {
        found.detail(detail, key, &basics.text(key));
    }
    if let Some(mut location) = basics.object("location") {
        let country = location.text("countryCode");
        let place = read_place(location, "location", found);
        found.detail(Detail::Place, "location", &place);
        let code = country.trim();
        if code.len() == 2 && code.bytes().all(|letter| letter.is_ascii_alphabetic()) {
            found.detail(Detail::Country, "countryCode", &code.to_uppercase());
        } else {
            found.unplaced("countryCode", code);
        }
    }
    for mut profile in basics.items("profiles", found) {
        let (network, url) = (profile.text("network"), profile.text("url"));
        let user = profile.text("username");
        if url.trim().is_empty() {
            found.unplaced(&network, &user);
        } else {
            found.detail(Detail::Link, &network, &url);
            if !url.contains(user.trim_start_matches('@')) {
                found.unplaced(&network, &user);
            }
        }
        profile.rest("profiles", found);
    }
    found.detail(Detail::Link, "url", &basics.text("url"));
    found.introduction(&basics.text("summary"));
    let own: OfPerson = basics.own().unwrap_or_default();
    for text in &own.introductions {
        found.introduction(text);
    }
    for text in &own.statements {
        found.fact(None, FactKind::Statement, text, text);
    }
    basics.rest("", found);
}

/// A skill can be a group, and then each of its words is a skill too.
fn read_skill(mut skill: Fields, entry: Option<usize>, of: &str, found: &mut Gathering) {
    skill.0.remove("id");
    let (name, level) = (skill.text("name"), skill.text("level"));
    let text = if level.trim().is_empty() || name.trim().is_empty() {
        name
    } else {
        format!("{name} ({level})")
    };
    found.fact(entry, FactKind::Skill, &text, &text);
    for word in skill.texts("keywords") {
        found.fact(entry, FactKind::Skill, &word, &word);
    }
    skill.rest(of, found);
}

fn read_spoken(mut item: Fields, found: &mut Gathering) {
    let (name, fluency) = (item.text("language"), item.text("fluency"));
    let own: Option<OfLanguage> = item.own();
    let scale = item.object("scale").and_then(|mut scale| {
        let known = level(&scale.text("level"));
        if known.is_none() {
            scale.whole(&name, found);
        }
        known
    });
    match own {
        Some(OfLanguage { code, level }) => {
            let kind = FactKind::Language {
                language: code,
                level,
            };
            found.fact(None, kind, &name, &name);
        }
        None => found.language(&name, &fluency, scale),
    }
    item.rest(&name, found);
}

/// The fields of an object. Each one leaves when the app reads it, so what is left has no place in a profile.
struct Fields(Map<String, Value>);

impl Fields {
    /// The text of a field, which stays there.
    fn peek(&self, key: &str) -> String {
        self.0.get(key).map(flat).unwrap_or_default()
    }

    /// Takes a text or a number. A field with something else stays.
    fn text(&mut self, key: &str) -> String {
        if matches!(self.0.get(key), Some(Value::Array(_) | Value::Object(_))) {
            return String::new();
        }
        self.0
            .remove(key)
            .map(|value| flat(&value))
            .unwrap_or_default()
    }

    fn object(&mut self, key: &str) -> Option<Self> {
        self.0.get(key)?.as_object()?;
        match self.0.remove(key) {
            Some(Value::Object(fields)) => Some(Self(fields)),
            _ => None,
        }
    }

    /// Takes a list. One thing alone is a list of one.
    fn list(&mut self, key: &str) -> Vec<Value> {
        match self.0.remove(key) {
            Some(Value::Array(items)) => items,
            Some(Value::Null) | None => Vec::new(),
            Some(one) => vec![one],
        }
    }

    /// The names of the skills by their identifier. An entry can name a skill with either of them.
    fn skill_names(&self) -> HashMap<String, String> {
        let skills = self.0.get("skills").and_then(Value::as_array);
        let fields = skills.into_iter().flatten().filter_map(Value::as_object);
        fields
            .filter_map(|skill| Some((flat(skill.get("id")?), flat(skill.get("name")?))))
            .collect()
    }

    fn texts(&mut self, key: &str) -> Vec<String> {
        self.list(key).iter().map(flat).collect()
    }

    /// Takes the objects of a list. A list of other things has no fields, so each one waits as a text.
    fn items(&mut self, key: &str, found: &mut Gathering) -> Vec<Self> {
        let mut items = Vec::new();
        for item in self.list(key) {
            match item {
                Value::Object(fields) => items.push(Self(fields)),
                other => found.unplaced(key, &flat(&other)),
            }
        }
        items
    }

    /// Takes what the app wrote in `custom`, if it is still in its form.
    fn own<T: DeserializeOwned>(&mut self) -> Option<T> {
        let custom = self.0.get_mut("custom")?.as_object_mut()?;
        let own = T::deserialize(custom.get(TOOL)?).ok()?;
        custom.remove(TOOL);
        Some(own)
    }

    /// Keeps every field that nothing read as a text with its name.
    fn rest(self, of: &str, found: &mut Gathering) {
        for (key, value) in self.0 {
            let label = if of.is_empty() {
                key
            } else {
                format!("{of}, {key}")
            };
            match value {
                Value::Array(items) if items.iter().any(Value::is_object) => {
                    for item in &items {
                        found.unplaced(&label, &flat(item));
                    }
                }
                value => found.unplaced(&label, &flat(&value)),
            }
        }
    }

    /// Keeps the whole object as one text.
    fn whole(self, of: &str, found: &mut Gathering) {
        found.unplaced(of, &flat(&Value::Object(self.0)));
    }
}

/// Every text of a value. The name of a thing goes first.
fn flat(value: &Value) -> String {
    let texts: Vec<String> = match value {
        Value::Null => return String::new(),
        Value::String(text) => return text.trim().to_owned(),
        Value::Bool(_) | Value::Number(_) => return value.to_string(),
        Value::Array(items) => items.iter().map(flat).collect(),
        Value::Object(fields) => {
            let mut fields: Vec<(&String, &Value)> = fields.iter().collect();
            fields.sort_by_key(|(key, _)| !matches!(key.as_str(), "name" | "title"));
            fields.into_iter().map(|(_, value)| flat(value)).collect()
        }
    };
    let texts: Vec<String> = texts.into_iter().filter(|text| !text.is_empty()).collect();
    texts.join(", ")
}

#[derive(Serialize)]
struct Resume {
    #[serde(rename = "$schema")]
    schema: &'static str,
    basics: Basics,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    work: Vec<Item>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    volunteer: Vec<Item>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    education: Vec<Item>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    projects: Vec<Item>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    certificates: Vec<Item>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    skills: Vec<Item>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    languages: Vec<Spoken>,
    meta: Meta,
}

#[derive(Serialize)]
struct Meta {
    language: Language,
}

#[derive(Serialize)]
struct Basics {
    #[serde(skip_serializing_if = "String::is_empty")]
    name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    email: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    phone: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    summary: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    location: Option<Location>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    profiles: Vec<Page>,
    #[serde(skip_serializing_if = "Option::is_none")]
    custom: Option<Custom<OfPerson>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Location {
    #[serde(skip_serializing_if = "String::is_empty")]
    city: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    region: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    country_code: String,
}

#[derive(Serialize)]
struct Page {
    #[serde(skip_serializing_if = "String::is_empty")]
    network: String,
    url: String,
}

/// An entry, a skill or a certificate. Each part of the standard uses some of the fields.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    #[serde(skip_serializing_if = "String::is_empty")]
    name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    organization: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    institution: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    position: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    area: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    roles: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    location: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    issuer: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    date: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    start_date: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    end_date: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    summary: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    highlights: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    skills: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    custom: Option<Custom<OfItem>>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum OfItem {
    Entry(OfEntry),
    Certificate(OfCertificate),
}

#[derive(Serialize)]
struct Spoken {
    language: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    fluency: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    scale: Option<Scale>,
    #[serde(skip_serializing_if = "Option::is_none")]
    custom: Option<Custom<OfLanguage>>,
}

#[derive(Serialize)]
struct Scale {
    framework: &'static str,
    level: &'static str,
}

/// The part of `custom` that is of the app.
#[derive(Serialize)]
struct Custom<T> {
    #[serde(rename = "laborGrimoire")]
    own: T,
}

/// Writes what the person confirmed, in one language. A text without a wording in it stays in the other one.
///
/// # Errors
///
/// Fails if the fields cannot be written as JSON.
pub fn write(profile: &Confirmed, language: Language) -> Result<String, serde_json::Error> {
    let words = |words: &lg_core::language::Words| {
        words
            .best(language)
            .map(|(_, text)| clean(text))
            .unwrap_or_default()
    };
    let entries = |kinds: &[EntryKind]| -> Vec<Item> {
        profile
            .entries
            .iter()
            .filter(|entry| kinds.contains(&entry.kind))
            .map(|entry| write_entry(entry, words(&entry.role), &words))
            .collect()
    };
    let mut resume = Resume {
        schema: SCHEMA,
        basics: write_basics(profile, &words),
        work: entries(&[EntryKind::Job]),
        volunteer: entries(&[EntryKind::Volunteer]),
        education: entries(&[EntryKind::Study, EntryKind::Course]),
        projects: entries(&[EntryKind::Project]),
        certificates: Vec::new(),
        skills: Vec::new(),
        languages: Vec::new(),
        meta: Meta { language },
    };
    for fact in &profile.facts {
        let text = words(&fact.words);
        match &fact.kind {
            // It is in `custom`.
            FactKind::Statement => {}
            FactKind::Skill => resume.skills.push(Item {
                name: text,
                ..Item::default()
            }),
            FactKind::Language { .. } => {
                resume
                    .languages
                    .push(write_language(&fact.kind, text, language));
            }
            FactKind::Certificate { organization, date } => {
                let read = read_certificate(&text, organization, *date);
                resume.certificates.push(Item {
                    name: text,
                    issuer: clean(organization),
                    date: date.map(|date| date.to_string()).unwrap_or_default(),
                    custom: (read == FactKind::License).then_some(Custom {
                        own: OfItem::Certificate(OfCertificate { license: false }),
                    }),
                    ..Item::default()
                });
            }
            FactKind::License => {
                let read = read_certificate(&text, "", None);
                resume.certificates.push(Item {
                    name: text,
                    custom: (read != FactKind::License).then_some(Custom {
                        own: OfItem::Certificate(OfCertificate { license: true }),
                    }),
                    ..Item::default()
                });
            }
        }
    }
    let mut text = serde_json::to_string_pretty(&resume)?;
    text.push('\n');
    Ok(text)
}

fn write_basics(
    profile: &Confirmed,
    words: &impl Fn(&lg_core::language::Words) -> String,
) -> Basics {
    let person = &profile.person;
    let place = clean(&person.place);
    let (city, region) = place.rsplit_once(", ").unwrap_or((&place, ""));
    let location = Location {
        city: city.to_owned(),
        region: region.to_owned(),
        country_code: person.country.clone(),
    };
    let mut introductions = profile.introductions.iter().map(|text| words(&text.words));
    let summary = introductions.next().unwrap_or_default();
    let own = OfPerson {
        introductions: introductions.collect(),
        statements: profile
            .facts
            .iter()
            .filter(|fact| fact.kind == FactKind::Statement)
            .map(|fact| words(&fact.words))
            .collect(),
    };
    Basics {
        name: clean(&person.name),
        email: clean(&person.email),
        phone: clean(&person.phone),
        summary,
        location: (!place.is_empty() || !person.country.is_empty()).then_some(location),
        profiles: person
            .links
            .iter()
            .filter_map(|link| {
                let url = page_address(&clean(&link.url))?;
                Some(Page {
                    network: clean(&link.label),
                    url,
                })
            })
            .collect(),
        custom: (own != OfPerson::default()).then_some(Custom { own }),
    }
}

fn write_entry(
    entry: &Entry,
    role: String,
    words: &impl Fn(&lg_core::language::Words) -> String,
) -> Item {
    let is_skill = |fact: &&Fact| fact.kind == FactKind::Skill;
    let skills = entry
        .facts
        .iter()
        .filter(is_skill)
        .map(|fact| words(&fact.words))
        .collect();
    let facts: Vec<String> = entry
        .facts
        .iter()
        .filter(|fact| !is_skill(fact))
        .map(|fact| words(&fact.words))
        .collect();
    let place = clean(&entry.place);
    let name = clean(&entry.organization);
    let mut own = OfEntry {
        end: match (entry.start, entry.end) {
            (Some(_), End::Unknown) => Some(OpenEnd::Unknown),
            (None, End::Current) => Some(OpenEnd::Current),
            _ => None,
        },
        ..OfEntry::default()
    };
    let mut item = Item {
        start_date: entry.start.map(|date| date.to_string()).unwrap_or_default(),
        end_date: match entry.end {
            End::On(date) => date.to_string(),
            End::Unknown | End::Current => String::new(),
        },
        skills,
        ..Item::default()
    };
    match entry.kind {
        EntryKind::Job => {
            (item.name, item.position) = (name, role);
            (item.location, item.highlights) = (place, facts);
        }
        EntryKind::Volunteer => {
            (item.organization, item.position) = (name, role);
            (item.location, item.highlights) = (place, facts);
        }
        EntryKind::Study | EntryKind::Course => {
            if study_or_course(&role) != entry.kind {
                own.kind = Some(entry.kind);
            }
            (item.institution, item.area) = (name, role);
            // A study has no list of what the person did.
            (item.location, item.summary) = (place, facts.join("\n"));
        }
        EntryKind::Project => {
            (item.name, item.highlights) = (name, facts);
            item.roles = (!role.is_empty()).then_some(role).into_iter().collect();
            own.place = (!place.is_empty()).then_some(place);
        }
    }
    item.custom = (own != OfEntry::default()).then_some(Custom {
        own: OfItem::Entry(own),
    });
    item
}

fn write_language(kind: &FactKind, text: String, language: Language) -> Spoken {
    let FactKind::Language {
        language: code,
        level,
    } = kind
    else {
        return Spoken {
            language: text,
            fluency: String::new(),
            scale: None,
            custom: None,
        };
    };
    let fluency = match (level, language) {
        (Some(Level::Native), _) if self::level(&text) == Some(Level::Native) => "",
        (Some(Level::Native), Language::Es) => "Nativo",
        (Some(Level::Native), Language::En) => "Native",
        _ => "",
    };
    let of_scale = level.and_then(Level::code);
    let read = read_language(&text, fluency, level.filter(|_| of_scale.is_some()));
    let is_clear = read.is_some_and(|(read, words)| read == *kind && words == text);
    Spoken {
        language: text,
        fluency: fluency.to_owned(),
        scale: of_scale.map(|level| Scale {
            framework: FRAMEWORK,
            level,
        }),
        custom: (!is_clear).then(|| Custom {
            own: OfLanguage {
                code: code.clone(),
                level: *level,
            },
        }),
    }
}
