use std::io::{Cursor, Write};

use lg_core::dossier::{Difference, Dossier, Matter};
use lg_core::profile::Level;
use zip::write::SimpleFileOptions;

use super::*;
use crate::bring;

/// A text that is only in tables and columns that the app must not read.
const SECRET: &str = "zanahoria";

const POSITIONS: &str = "\u{feff}Company Name,Title,Description,Location,Started On,Finished On\n\
    Hotel Mar,Receptionist,\"Checked in 40 guests a day, in two languages.\n\n\
    • Trained \"\"new\"\" people\n- Closed the desk\",\"Mérida, Yucatán, Mexico\",Sep 2021,\n\
    Casa Lima,Assistant,,,Jan 2019,Aug 2021\n";

const PROFILE: &str = "First Name,Last Name,Maiden Name,Address,Birth Date,Headline,Summary,Industry,Zip Code,\
    Geo Location,Twitter Handles,Websites,Instant Messengers\n\
    Noa,Ferrer,zanahoria,zanahoria,zanahoria,Front desk,I work with guests and love the sea.,Hospitality,\
    zanahoria,\"Mérida, Yucatán, Mexico\",[noaferrer],\
    \"[PORTFOLIO:https://example.org/noa],[OTHER:example.net]\",zanahoria\n";

fn archive(files: &[(&str, &str)]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in files {
        writer
            .start_file(*name, SimpleFileOptions::default())
            .expect("a part");
        writer.write_all(content.as_bytes()).expect("its content");
    }
    writer.finish().expect("an archive").into_inner()
}

/// An invented archive, inside a folder, with tables that are not of a CV.
fn complete(positions: &str) -> Vec<u8> {
    archive(&[
        ("Export/messages.csv", "FROM,CONTENT\nEli,zanahoria\n"),
        (
            "Export/Connections.csv",
            "Notes:\n\"zanahoria\"\n\nFirst Name,Last Name\nEli,zanahoria\n",
        ),
        (
            "Export/Jobs/Saved Answers.csv",
            "Question,Answer\nzanahoria,zanahoria\n",
        ),
        ("Export/Old/Positions.csv", "Company Name\nzanahoria\n"),
        ("Export/Profile.csv", PROFILE),
        ("Export/Positions.csv", positions),
        (
            "Export/Email Addresses.csv",
            "Email Address,Confirmed,Primary,Updated On\n\
             old@example.com,Yes,No,1/2/20\nnoa@example.com,Yes,Yes,1/2/24\n",
        ),
        (
            "Export/PhoneNumbers.csv",
            "Extension,Number,Type\n,+52 55 5550 0142,Mobile\n",
        ),
        // The order of the columns changes, and one is new.
        (
            "Export/Education.csv",
            "Degree Name,New Column,School Name,End Date,Start Date,Notes,Activities\n\
             Bachelor of Tourism,zanahoria,Colegio Norte,2018,2014,,Choir\n",
        ),
        ("Export/Skills.csv", "Name\nOpera PMS\nopera pms\nExcel\n"),
        (
            "Export/Languages.csv",
            "Name,Proficiency\nSpanish,Native or bilingual proficiency\nEnglish,Full professional proficiency\n",
        ),
        (
            "Export/Certifications.csv",
            "Name,Url,Authority,Started On,Finished On,License Number\n\
             First aid,https://example.org/c,Cruz Azul,Mar 2023,Mar 2025,A-17\n",
        ),
        ("Export/Courses.csv", "Name,Number\nWine service,W2\n"),
        (
            "Export/Volunteering.csv",
            "Company Name,Role,Cause,Started On,Finished On,Description\n\
             Comedor Luz,Cook,Poverty,Feb 2020,Mar 2020,\n",
        ),
        (
            "Export/Projects.csv",
            "Title,Description,Url,Started On,Finished On\nBeach map,Drew a map,,2022,2022\n",
        ),
        (
            "Export/Honors.csv",
            "Title,Description,_,Issued On\nBest desk,Out of 9 hotels,,Dec 2022\n",
        ),
        (
            "Export/Publications.csv",
            "Name,Published On,Description,Publisher,Url\nGuests at sea,\"May 5, 2021\",,Local Paper,\n",
        ),
    ])
}

fn texts(entry: &lg_core::incoming::IncomingEntry) -> Vec<&str> {
    entry.facts.iter().map(|fact| fact.text.as_str()).collect()
}

#[test]
fn an_archive_gives_only_what_a_cv_can_have() {
    let found = bring(&complete(POSITIONS)).expect("an archive");
    let json = serde_json::to_string(&found).expect("JSON");
    assert!(!json.contains(SECRET), "{json}");

    let details: Vec<&str> = found.details.iter().map(|one| one.text.as_str()).collect();
    assert_eq!(
        details,
        [
            "Noa Ferrer",
            "Mérida, Yucatán, Mexico",
            "https://example.org/noa",
            "example.net",
            "noa@example.com",
            "+52 55 5550 0142",
        ]
    );
    assert_eq!(found.language, lg_core::language::Language::En);
    assert_eq!(
        found.introductions[0].text,
        "I work with guests and love the sea."
    );
    let entries: Vec<String> = found
        .entries
        .iter()
        .map(|entry| {
            format!(
                "{:?} {} | {} | {} | {}",
                entry.kind,
                entry.organization,
                entry.role,
                entry.start.map(|date| date.to_string()).unwrap_or_default(),
                Option::<String>::from(entry.end).unwrap_or_default()
            )
        })
        .collect();
    assert_eq!(
        entries,
        [
            "Job Hotel Mar | Receptionist | 2021-09 | current",
            "Job Casa Lima | Assistant | 2019-01 | 2021-08",
            "Volunteer Comedor Luz | Cook | 2020-02 | 2020-03",
            "Study Colegio Norte | Bachelor of Tourism | 2014 | 2018",
            "Project Beach map |  | 2022 | 2022",
        ]
    );
    assert_eq!(
        texts(&found.entries[0]),
        [
            "Checked in 40 guests a day, in two languages.",
            "Trained \"new\" people",
            "Closed the desk",
        ]
    );
    let facts: Vec<&str> = found.facts.iter().map(|fact| fact.text.as_str()).collect();
    assert_eq!(
        facts,
        [
            "Opera PMS",
            "Excel",
            "Spanish (Native or bilingual proficiency)",
            "English (Full professional proficiency)",
            "First aid",
            "Wine service",
            "Best desk, Dec 2022. Out of 9 hotels",
            "Guests at sea, Local Paper, May 5, 2021",
        ]
    );
    let left: Vec<&str> = found.unplaced.iter().map(|one| one.text.as_str()).collect();
    assert_eq!(
        left,
        [
            "Headline: Front desk",
            "Industry: Hospitality",
            "Twitter Handles: [noaferrer]",
            "Email Address: old@example.com",
            "Comedor Luz, Cause: Poverty",
            "Colegio Norte, Activities: Choir",
            "First aid, Finished On: Mar 2025",
            "First aid, License Number: A-17",
            "First aid, Url: https://example.org/c",
            "Wine service, Number: W2",
        ]
    );
}

#[test]
fn native_or_bilingual_is_not_a_first_language() {
    let found = bring(&complete(POSITIONS)).expect("an archive");
    let levels: Vec<Option<Level>> = found
        .facts
        .iter()
        .filter_map(|fact| match &fact.kind {
            FactKind::Language { level, .. } => Some(*level),
            _ => None,
        })
        .collect();
    assert_eq!(levels, [None, None]);
}

#[test]
fn a_newer_archive_asks_only_about_what_changed() {
    let first = bring(&complete(POSITIONS)).expect("an archive");
    let home = Dossier::default().received("r1", "archive.zip", &first);
    let home = home.expect("a valid file").expect("something new");
    let again = home.received("r2", "archive.zip", &first);
    assert_eq!(again.expect("a valid file"), None);

    let ended = POSITIONS.replace("Sep 2021,\n", "Sep 2021,Nov 2025\n");
    let newer = bring(&complete(&ended)).expect("an archive");
    let home = home.received("r2", "archive.zip", &newer);
    let home = home.expect("a valid file").expect("a question");
    let review = home
        .reviews
        .iter()
        .find(|review| review.id == "r2")
        .expect("the new review");
    let matters: Vec<&Matter> = review.open.iter().map(|open| &open.matter).collect();
    assert!(
        matches!(
            matters.as_slice(),
            [Matter::Differs {
                difference: Difference::Dates { .. },
                ..
            }]
        ),
        "{matters:?}"
    );
}

#[test]
fn an_archive_in_spanish_keeps_its_language() {
    let positions = "Company Name,Title,Description,Location,Started On,Finished On\n\
        Hotel Mar,Recepcionista,Atendí a los huéspedes del hotel y la caja,,sept. 2021,\n";
    let found = bring(&archive(&[("Positions.csv", positions)])).expect("an archive");
    assert_eq!(found.language, lg_core::language::Language::Es);
    assert_eq!(
        found.entries[0]
            .start
            .map(|date| date.to_string())
            .as_deref(),
        Some("2021-09")
    );
}

#[test]
fn a_hostile_archive_ends_in_an_error() {
    let refused = |files: &[(&str, &str)]| bring(&archive(files)).err();
    assert_eq!(
        refused(&[("photos/one.txt", "sea")]),
        Some(ImportError::Unsupported)
    );
    assert_eq!(
        refused(&[("messages.csv", "FROM\nEli\n")]),
        Some(ImportError::Unsupported)
    );
    assert_eq!(
        refused(&[("Skills.csv", "Name\n")]),
        Some(ImportError::NoText)
    );
    let many = format!("Name\n{}", "Excel\n".repeat(ROWS + 1));
    assert_eq!(
        refused(&[("Skills.csv", &many)]),
        Some(ImportError::TooLong)
    );
    let bytes = usize::try_from(crate::archive::BYTES).expect("a limit");
    let large = format!("Name\n{}", "a".repeat(bytes));
    assert_eq!(
        refused(&[("Skills.csv", &large)]),
        Some(ImportError::TooLarge)
    );
    assert_eq!(
        bring(b"PK\x03\x04 broken").err(),
        Some(ImportError::Damaged)
    );
    // A row with fewer or more cells than columns is only a row.
    let odd = "Name,Proficiency\nSpanish\nEnglish,B2,more\n";
    let found = bring(&archive(&[("Languages.csv", odd)])).expect("an archive");
    assert_eq!(found.facts.len(), 2);
}
