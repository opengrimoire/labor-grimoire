//! All jobs as a table for a spreadsheet. The texts in it come from strangers, so no cell can start a formula.

use std::io;
use std::path::{Path, PathBuf};

use csv::{QuoteStyle, Terminator, WriterBuilder};
use jiff::civil::Date;
use lg_core::journal::{Contact, Journal};
use lg_core::language::Language;
use lg_core::life::{Outcome, Shown};
use lg_core::text::is_invisible;

use crate::cv::spawn;
use crate::cv_file::write_named;
use crate::{App, AppError, JobRow};

/// Spreadsheets take a file without this mark for one in an old alphabet, and break its accents.
const UTF_8_MARK: &str = "\u{feff}";

/// The table as a file.
#[derive(Clone, PartialEq, Eq)]
pub struct TableFile {
    /// The suggested name, with the day.
    pub name: String,
    /// The content.
    pub bytes: Vec<u8>,
}

impl TableFile {
    /// The end of the file name, without the dot.
    pub const EXTENSION: &str = "csv";

    /// Writes the file, and returns where it is, as [`CvFile::save`](crate::CvFile::save) does.
    ///
    /// # Errors
    ///
    /// Fails if the folder cannot be written, the disk is full or another program holds the file.
    pub fn save(&self, path: &Path) -> Result<PathBuf, AppError> {
        write_named(path, &self.bytes, Self::EXTENSION).map_err(AppError::Save)
    }

    fn of(jobs: &[(JobRow, Journal)], language: Language, today: Date) -> io::Result<Self> {
        let mut bytes = UTF_8_MARK.as_bytes().to_vec();
        let mut writer = WriterBuilder::new()
            .quote_style(QuoteStyle::Always)
            .terminator(Terminator::CRLF)
            .from_writer(&mut bytes);
        writer.write_record(headings(language))?;
        for (row, journal) in jobs {
            writer.write_record(cells(row, journal, language).map(|cell| harmless(&cell)))?;
        }
        writer.flush()?;
        drop(writer);
        let word = match language {
            Language::Es => "Vacantes",
            Language::En => "Jobs",
        };
        Ok(Self {
            name: format!("{word} {today}.{}", Self::EXTENSION),
            bytes,
        })
    }
}

/// The names of the columns, in the order of [`cells`]. They are the words of the interface.
const fn headings(language: Language) -> [&'static str; 13] {
    match language {
        Language::Es => [
            "Vacante",
            "Empresa",
            "Lugar",
            "Sueldo",
            "Tipo de contrato",
            "Estado",
            "Guardada el",
            "Enviada el",
            "Terminada el",
            "Seguimiento",
            "Dónde te postulas",
            "Contactos",
            "Notas",
        ],
        Language::En => [
            "Job",
            "Company",
            "Place",
            "Salary",
            "Contract type",
            "Status",
            "Saved on",
            "Sent on",
            "Ended on",
            "Follow up",
            "Where you apply",
            "Contacts",
            "Notes",
        ],
    }
}

fn cells(row: &JobRow, journal: &Journal, language: Language) -> [String; 13] {
    let day = |day: Option<Date>| day.map(|day| day.to_string()).unwrap_or_default();
    let about = &row.about;
    // A job without a title has its first words in the list, so the row says which job it is.
    let title = if about.title.is_empty() {
        &row.opening
    } else {
        &about.title
    };
    let state = row.closed.map_or_else(
        || state(row.state, language),
        |end| ended(end.outcome, language),
    );
    [
        title.clone(),
        about.company.clone(),
        about.place.clone(),
        about.salary.clone(),
        about.contract.clone(),
        state.to_owned(),
        row.added.to_string(),
        day(row.sent),
        day(row.closed.map(|end| end.on)),
        day(row.next),
        about.address.clone(),
        contacts(&journal.contacts),
        journal.notes.clone(),
    ]
}

/// One line for each contact that says something.
fn contacts(contacts: &[Contact]) -> String {
    let lines: Vec<String> = contacts
        .iter()
        .map(|contact| {
            [&contact.name, &contact.role, &contact.email, &contact.phone]
                .into_iter()
                .filter(|text| !text.trim().is_empty())
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        })
        .filter(|line| !line.is_empty())
        .collect();
    lines.join("\n")
}

/// The words of the interface for a state.
const fn state(state: Shown, language: Language) -> &'static str {
    match (state, language) {
        (Shown::NeedsYou, Language::Es) => "Con pendientes",
        (Shown::NeedsYou, Language::En) => "Needs you",
        (Shown::Ready, Language::Es) => "Lista",
        (Shown::Ready, Language::En) => "Ready",
        (Shown::Preparing, Language::Es) => "Preparando",
        (Shown::Preparing, Language::En) => "Preparing",
        (Shown::Saved, Language::Es) => "Guardada",
        (Shown::Saved, Language::En) => "Saved",
        (Shown::Talking, Language::Es) => "En contacto",
        (Shown::Talking, Language::En) => "In contact",
        (Shown::Sent, Language::Es) => "Enviada",
        (Shown::Sent, Language::En) => "Sent",
        (Shown::Closed, Language::Es) => "Terminada",
        (Shown::Closed, Language::En) => "Ended",
    }
}

/// The words of the interface for an end.
const fn ended(outcome: Outcome, language: Language) -> &'static str {
    match (outcome, language) {
        (Outcome::OfferAccepted, Language::Es) => "Oferta aceptada",
        (Outcome::OfferAccepted, Language::En) => "Offer accepted",
        (Outcome::OfferDeclined, Language::Es) => "Oferta rechazada",
        (Outcome::OfferDeclined, Language::En) => "Offer declined",
        (Outcome::Rejected, Language::Es) => "Dijeron que no",
        (Outcome::Rejected, Language::En) => "They said no",
        (Outcome::Withdrawn, Language::Es) => "La descartaste",
        (Outcome::Withdrawn, Language::En) => "You dropped it",
        (Outcome::NoAnswer, Language::Es) => "Sin respuesta",
        (Outcome::NoAnswer, Language::En) => "No reply",
    }
}

/// A text that no spreadsheet takes for a formula. An apostrophe goes before each place where one could start.
///
/// A program that expects another separator divides a cell at its semicolons, tabs and line ends, so what comes after
/// one of them counts as a start too.
fn harmless(text: &str) -> String {
    let divides = |sign: char| matches!(sign, ';' | '\t' | '\r' | '\n');
    let mut safe = String::with_capacity(text.len() + 1);
    if text.starts_with(['\t', '\r', '\n']) {
        safe.push('\'');
    }
    for part in text.split_inclusive(divides) {
        // Programs skip these before they look for a formula. A quote can be the start of an empty cell for them.
        let start = part.trim_start_matches(|sign: char| {
            sign.is_whitespace() || is_invisible(sign) || sign == '"'
        });
        if start.starts_with(['=', '+', '-', '@', '＝', '＋', '－', '＠']) {
            safe.push('\'');
        }
        safe.push_str(part);
    }
    safe
}

impl App {
    /// All jobs as a file for a spreadsheet, the last one that was saved first.
    ///
    /// # Errors
    ///
    /// Fails if the jobs cannot be read.
    pub async fn table(&self, language: Language) -> Result<TableFile, AppError> {
        let session = self.session.lock().await;
        let (jobs, journals): (Vec<_>, Vec<_>) =
            self.store.jobs_with_journals().await?.into_iter().unzip();
        let rows = self.rows(&session, jobs).await?;
        drop(session);
        let today = self.now().date();
        let jobs: Vec<_> = rows.into_iter().zip(journals).collect();
        spawn(move || TableFile::of(&jobs, language, today).map_err(AppError::Save)).await
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use jiff::tz::TimeZone;
    use lg_core::journal::{ContactField, JournalChange};
    use lg_jobs::job::{Field, JobChange};

    use super::*;
    use crate::Happened;

    /// The app on a fixed day, with one job.
    async fn app() -> (App, String) {
        let app = App::temporary(None)
            .await
            .expect("an app")
            .at(date(2026, 3, 10)
                .at(12, 0, 0, 0)
                .to_zoned_datetime(TimeZone::UTC)
                .expect("a moment"));
        let added = app
            .add_job("Cocinera\nEmpresa: Casa Nube\n\nRequisitos:\n- 2 años de experiencia")
            .await
            .expect("a job");
        (app, added.view.row.id)
    }

    async fn write(app: &App, id: &str, field: Field, text: &str) {
        let text = text.to_owned();
        app.change_job(id, &[JobChange::Write { field, text }], None)
            .await
            .expect("a change");
    }

    async fn journal(app: &App, id: &str, change: JournalChange) {
        app.change_journal(id, change, None)
            .await
            .expect("a change");
    }

    async fn contact(app: &App, id: &str, name: &str, fields: &[(ContactField, &str)]) {
        let contact = name.to_owned();
        journal(app, id, JournalChange::AddContact { id: contact }).await;
        for (field, text) in fields {
            let change = JournalChange::WriteContact {
                id: name.to_owned(),
                field: *field,
                text: (*text).to_owned(),
            };
            journal(app, id, change).await;
        }
    }

    async fn read(app: &App, language: Language) -> Vec<Vec<String>> {
        let table = app.table(language).await.expect("a table");
        let text = String::from_utf8(table.bytes).expect("a text");
        let text = text.strip_prefix(UTF_8_MARK).expect("the mark");
        csv::ReaderBuilder::new()
            .has_headers(false)
            .from_reader(text.as_bytes())
            .records()
            .map(|record| record.expect("a row").iter().map(str::to_owned).collect())
            .collect()
    }

    #[tokio::test]
    async fn the_table_has_every_job_and_what_happened_to_it() {
        let (app, id) = app().await;
        write(&app, &id, Field::Salary, "$12,000 \"libres\"").await;
        contact(
            &app,
            &id,
            "c1",
            &[
                (ContactField::Name, "Rosa Nieto"),
                (ContactField::Phone, "222 555 0100"),
            ],
        )
        .await;
        contact(&app, &id, "c2", &[]).await;
        let notes = "Entrevista el lunes\nPreguntar por el horario".to_owned();
        journal(&app, &id, JournalChange::WriteNotes { text: notes }).await;
        let ids = [id];
        for happened in [
            Happened::Send { on: None },
            Happened::Close {
                outcome: Outcome::Rejected,
                on: None,
            },
        ] {
            app.happen(&ids, happened).await.expect("a step");
        }
        app.add_job("Mesera\nEmpresa: Casa Nube")
            .await
            .expect("a job");

        let rows = read(&app, Language::Es).await;
        assert_eq!(rows[0], headings(Language::Es));
        assert_eq!(rows[1][0], "Mesera");
        assert_eq!(rows[1][5..10], ["Guardada", "2026-03-10", "", "", ""]);
        assert_eq!(rows[2][..2], ["Cocinera", "Casa Nube"]);
        assert_eq!(rows[2][3], "$12,000 \"libres\"");
        assert_eq!(
            rows[2][5..10],
            [
                "Dijeron que no",
                "2026-03-10",
                "2026-03-10",
                "2026-03-10",
                ""
            ]
        );
        assert_eq!(rows[2][11], "Rosa Nieto, 222 555 0100");
        assert_eq!(rows[2][12], "Entrevista el lunes\nPreguntar por el horario");
        assert_eq!(rows.len(), 3);
        assert_eq!(read(&app, Language::En).await[2][5], "They said no");
    }

    #[tokio::test]
    async fn a_program_reads_the_file_with_its_accents_and_lines() {
        let (app, _) = app().await;
        let table = app.table(Language::Es).await.expect("a table");
        assert_eq!(table.name, "Vacantes 2026-03-10.csv");
        assert!(
            table
                .bytes
                .starts_with(b"\xef\xbb\xbf\"Vacante\",\"Empresa\",")
        );
        assert!(table.bytes.ends_with(b"\"\r\n"));
        let table = app.table(Language::En).await.expect("a table");
        assert_eq!(table.name, "Jobs 2026-03-10.csv");
    }

    #[tokio::test]
    async fn no_text_of_a_stranger_is_a_formula() {
        const FORMULA: &str = "=HYPERLINK(\"https://example.com\")";
        let (app, id) = app().await;
        write(&app, &id, Field::Title, FORMULA).await;
        write(&app, &id, Field::Company, "@SUM(1;=1+1)").await;
        let text = format!("Nota\n{FORMULA}");
        journal(&app, &id, JournalChange::WriteNotes { text }).await;
        let phone = [(ContactField::Phone, "+52 222 555 0100")];
        contact(&app, &id, "c1", &phone).await;

        let rows = read(&app, Language::Es).await;
        assert_eq!(rows[1][0], format!("'{FORMULA}"));
        assert_eq!(rows[1][1], "'@SUM(1;'=1+1)");
        assert_eq!(rows[1][11], "'+52 222 555 0100");
        assert_eq!(rows[1][12], format!("Nota\n'{FORMULA}"));
    }

    #[test]
    fn a_formula_cannot_hide_behind_other_signs() {
        for (text, safe) in [
            ("=1+1", "'=1+1"),
            ("  \u{200b}=1+1", "'  \u{200b}=1+1"),
            ("\u{a0}-1", "'\u{a0}-1"),
            ("＝1+1", "'＝1+1"),
            ("\t1", "'\t1"),
            ("\n1", "'\n1"),
            ("x;=1+1", "x;'=1+1"),
            ("x; \"=1+1", "x;' \"=1+1"),
            ("x\t@A1", "x\t'@A1"),
            ("x\r\n+1", "x\r\n'+1"),
            ("a - b = c", "a - b = c"),
            ("ana@example.com", "ana@example.com"),
            ("", ""),
        ] {
            assert_eq!(harmless(text), safe, "{text:?}");
        }
    }
}
