//! The archive that LinkedIn gives to a person who asks for their data: a ZIP file with tables.
//!
//! The archive also has messages, contacts, searches and saved answers. The app opens only the tables in [`TABLES`], and
//! asks only for the columns that a CV can have. It never reads the birth date, the address, the postal code or the
//! maiden name.

use lg_core::dossier::Detail;
use lg_core::incoming::Incoming;
use lg_core::language::Language;
use lg_core::profile::{End, EntryKind, FactKind};

use crate::ImportError;
use crate::archive::{Archive, START};
use crate::details::is_link;
use crate::gather::{Gathering, Header, achievement, study_or_course};

/// The most rows of one table.
const ROWS: usize = 5_000;

/// Brings one row of a table.
type Reader = fn(&Row<'_>, &mut Gathering);

/// The tables that the app opens, in the order of a profile.
const TABLES: [(&str, Reader); 13] = [
    ("Profile", read_profile),
    ("Email Addresses", read_email),
    ("PhoneNumbers", read_phone),
    ("Positions", read_position),
    ("Volunteering", read_volunteering),
    ("Education", read_education),
    ("Projects", read_project),
    ("Skills", read_skill),
    ("Languages", read_language),
    ("Certifications", read_certificate),
    ("Courses", read_course),
    ("Honors", read_honor),
    ("Publications", read_publication),
];

/// The columns with text of the person, which tell the language.
const TOLD: [&str; 5] = ["Summary", "Headline", "Description", "Notes", "Title"];

/// Reads the archive, or nothing if the file is another kind of ZIP.
pub(crate) fn read(bytes: &[u8]) -> Result<Option<Incoming>, ImportError> {
    if !bytes.starts_with(START) {
        return Ok(None);
    }
    let mut archive = Archive::open(bytes)?;
    let names = archive.names();
    if names.iter().any(|name| name == "word/document.xml") {
        return Ok(None);
    }
    let mut tables = Vec::new();
    for (wanted, reader) in TABLES {
        // The archive can be inside a folder, and the first table is the one that is less deep.
        let name = names
            .iter()
            .filter(|name| is_table(name, wanted))
            .min_by_key(|name| name.matches('/').count());
        if let Some(name) = name
            && let Some(text) = archive.part(name)?
        {
            tables.push((Table::read(&text)?, reader));
        }
    }
    if tables.is_empty() {
        return Ok(None);
    }
    let told = tables.iter().flat_map(|(table, _)| {
        table
            .rows()
            .flat_map(|row| TOLD.map(|column| row.get(column).to_owned()))
    });
    let mut found = Gathering::new(Language::of(told));
    for (table, reader) in &tables {
        // The main email address goes first, and the other tables keep their order.
        let mut rows: Vec<Row<'_>> = table.rows().collect();
        rows.sort_by_key(|row| !row.get("Primary").trim().eq_ignore_ascii_case("yes"));
        for row in &rows {
            reader(row, &mut found);
        }
    }
    found.finish().map(Some)
}

/// Whether a file of the archive is a table, by its exact name.
fn is_table(name: &str, wanted: &str) -> bool {
    let file = name.rsplit('/').next().unwrap_or(name);
    file.rsplit_once('.')
        .is_some_and(|(file, kind)| kind.eq_ignore_ascii_case("csv") && key(file) == key(wanted))
}

/// A name without the signs that change between versions of the archive.
fn key(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|letter| letter.to_ascii_lowercase())
        .collect()
}

struct Table {
    columns: Vec<String>,
    rows: Vec<csv::StringRecord>,
}

impl Table {
    fn read(text: &str) -> Result<Self, ImportError> {
        let mut reader = csv::ReaderBuilder::new()
            .flexible(true)
            .from_reader(text.as_bytes());
        let columns = reader
            .headers()
            .map_err(|_| ImportError::Damaged)?
            .iter()
            .map(key)
            .collect();
        let mut rows = Vec::new();
        for row in reader.records() {
            if rows.len() == ROWS {
                return Err(ImportError::TooLong);
            }
            rows.push(row.map_err(|_| ImportError::Damaged)?);
        }
        Ok(Self { columns, rows })
    }

    fn rows(&self) -> impl Iterator<Item = Row<'_>> {
        self.rows.iter().map(|cells| Row {
            columns: &self.columns,
            cells,
        })
    }
}

struct Row<'a> {
    columns: &'a [String],
    cells: &'a csv::StringRecord,
}

impl Row<'_> {
    /// The text of a column, or an empty one if the table does not have it.
    fn get(&self, column: &str) -> &str {
        let column = key(column);
        self.columns
            .iter()
            .position(|known| *known == column)
            .and_then(|place| self.cells.get(place))
            .unwrap_or_default()
    }

    /// Keeps columns that have no field in a profile, with the name of the thing that they belong to.
    fn leave(&self, of: &str, columns: &[&str], found: &mut Gathering) {
        for column in columns {
            let label = if of.is_empty() {
                (*column).to_owned()
            } else {
                format!("{of}, {column}")
            };
            found.unplaced(&label, self.get(column));
        }
    }
}

/// The columns of one kind of entry.
struct EntryTable {
    kind: EntryKind,
    organization: &'static str,
    role: &'static str,
    place: &'static str,
    dates: [&'static str; 2],
    without_end: End,
    statements: &'static str,
    left: &'static [&'static str],
}

fn read_entry(row: &Row<'_>, table: &EntryTable, found: &mut Gathering) {
    let (organization, role) = (row.get(table.organization), row.get(table.role));
    let of = if organization.trim().is_empty() {
        role
    } else {
        organization
    };
    if of.trim().is_empty() {
        let columns = [
            table.place,
            table.dates[0],
            table.dates[1],
            table.statements,
        ];
        row.leave("", &columns, found);
        row.leave("", table.left, found);
        return;
    }
    let entry = found.entry(&Header {
        kind: table.kind,
        organization,
        role,
        place: row.get(table.place),
        start: row.get(table.dates[0]),
        end: row.get(table.dates[1]),
        without_end: table.without_end,
    });
    found.statements(Some(entry), row.get(table.statements));
    row.leave(of, table.left, found);
}

fn read_profile(row: &Row<'_>, found: &mut Gathering) {
    let name = format!("{} {}", row.get("First Name"), row.get("Last Name"));
    found.detail(Detail::Name, "Name", &name);
    found.detail(Detail::Place, "Geo Location", row.get("Geo Location"));
    found.introduction(row.get("Summary"));
    // "[COMPANY:https://example.org],[PORTFOLIO:https://example.com]"
    for part in row.get("Websites").split(['[', ']']) {
        let part = part.trim_matches([',', ' ']);
        let address = match part.split_once(':') {
            Some((_, address)) if !address.starts_with("//") => address,
            _ => part,
        };
        if is_link(address) {
            found.detail(Detail::Link, "Websites", address);
        } else {
            found.unplaced("Websites", part);
        }
    }
    row.leave("", &["Headline", "Industry", "Twitter Handles"], found);
}

fn read_email(row: &Row<'_>, found: &mut Gathering) {
    found.detail(Detail::Email, "Email Address", row.get("Email Address"));
}

fn read_phone(row: &Row<'_>, found: &mut Gathering) {
    found.detail(Detail::Phone, "Number", row.get("Number"));
    row.leave("", &["Extension"], found);
}

fn read_position(row: &Row<'_>, found: &mut Gathering) {
    let table = EntryTable {
        kind: EntryKind::Job,
        organization: "Company Name",
        role: "Title",
        place: "Location",
        dates: ["Started On", "Finished On"],
        without_end: End::Current,
        statements: "Description",
        left: &[],
    };
    read_entry(row, &table, found);
}

fn read_volunteering(row: &Row<'_>, found: &mut Gathering) {
    let table = EntryTable {
        kind: EntryKind::Volunteer,
        organization: "Company Name",
        role: "Role",
        place: "Location",
        dates: ["Started On", "Finished On"],
        without_end: End::Current,
        statements: "Description",
        left: &["Cause"],
    };
    read_entry(row, &table, found);
}

fn read_education(row: &Row<'_>, found: &mut Gathering) {
    let table = EntryTable {
        kind: study_or_course(row.get("Degree Name")),
        organization: "School Name",
        role: "Degree Name",
        place: "Location",
        dates: ["Start Date", "End Date"],
        // Many people write only the year when a study began.
        without_end: End::Unknown,
        statements: "Notes",
        left: &["Activities"],
    };
    read_entry(row, &table, found);
}

fn read_project(row: &Row<'_>, found: &mut Gathering) {
    let table = EntryTable {
        kind: EntryKind::Project,
        organization: "Title",
        role: "Role",
        place: "Location",
        dates: ["Started On", "Finished On"],
        without_end: End::Current,
        statements: "Description",
        left: &["Url"],
    };
    read_entry(row, &table, found);
}

fn read_skill(row: &Row<'_>, found: &mut Gathering) {
    let name = row.get("Name");
    found.fact(None, FactKind::Skill, name, name);
}

fn read_language(row: &Row<'_>, found: &mut Gathering) {
    found.language(row.get("Name"), row.get("Proficiency"), None);
}

fn read_certificate(row: &Row<'_>, found: &mut Gathering) {
    let name = row.get("Name");
    found.certificate(name, row.get("Authority"), row.get("Started On"), None);
    row.leave(name, &["Finished On", "License Number", "Url"], found);
}

fn read_course(row: &Row<'_>, found: &mut Gathering) {
    let name = row.get("Name");
    let kind = FactKind::Certificate {
        organization: String::new(),
        date: None,
    };
    found.fact(None, kind, name, name);
    row.leave(name, &["Number"], found);
}

fn read_honor(row: &Row<'_>, found: &mut Gathering) {
    let title = row.get("Title");
    let text = achievement(title, &[row.get("Issued On")], row.get("Description"));
    found.fact(None, FactKind::Statement, &text, &text);
}

fn read_publication(row: &Row<'_>, found: &mut Gathering) {
    let name = row.get("Name");
    let parts = [row.get("Publisher"), row.get("Published On")];
    let text = achievement(name, &parts, row.get("Description"));
    found.fact(None, FactKind::Statement, &text, &text);
    row.leave(name, &["Url"], found);
}

#[cfg(test)]
mod tests;
