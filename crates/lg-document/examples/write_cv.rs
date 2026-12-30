//! Writes the PDF, the DOCX and the text of a profile in each of its languages, and prints what was measured.
//!
//! `cargo run --release -p lg-document --example write_cv -- <folder> <profile.json>...`

use std::error::Error;
use std::path::Path;
use std::time::Instant;

use lg_core::profile::Profile;
use lg_document::compose::{Content, compose};
use lg_document::{docx, pdf, read_back};
use serde_json::json;

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args().skip(1);
    let folder = arguments
        .next()
        .ok_or("usage: write_cv <folder> <profile.json>...")?;
    for path in arguments {
        let profile: Profile = serde_json::from_slice(&std::fs::read(&path)?)?;
        let profile = profile.confirmed();
        for language in &profile.languages {
            let document = compose(&profile, &Content::all(&profile), *language);
            let start = Instant::now();
            let page = pdf::write(&document)?;
            let pdf_time = start.elapsed();
            let start = Instant::now();
            let word = docx::write(&document)?;
            let docx_time = start.elapsed();
            let name = format!("{}-{language:?}", profile.id).to_lowercase();
            let place = |kind: &str| Path::new(&folder).join(format!("{name}.{kind}"));
            std::fs::write(place("pdf"), &page.bytes)?;
            std::fs::write(place("docx"), &word)?;
            std::fs::write(place("txt"), document.plain_text())?;
            let check = |file: &[u8]| match read_back::compare(&document, file) {
                Ok((_, None)) => "same".to_owned(),
                Ok((_, Some(difference))) => format!("{difference:?}"),
                Err(error) => error.to_string(),
            };
            let result = json!({
                "name": name,
                "pages": page.pages,
                "pdf_kb": page.bytes.len() / 1024,
                "pdf_ms": pdf_time.as_millis(),
                "docx_kb": word.len() / 1024,
                "docx_ms": docx_time.as_millis(),
                "pdf": check(&page.bytes),
                "docx": check(&word),
            });
            println!("{result}");
        }
    }
    Ok(())
}
