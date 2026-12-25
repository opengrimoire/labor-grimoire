//! Every invented person, in each of their languages, written and read again.

use lg_core::language::{Language, Words};
use lg_core::profile::Profile;
use lg_document::compose::{Content, compose};
use lg_document::model::Document;
use lg_document::{DocumentError, docx, pdf, read_back};

/// The largest PDF that the product promises.
const LARGEST_PDF: usize = 200 * 1024;

fn people() -> Vec<Profile> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/people");
    let mut paths: Vec<_> = std::fs::read_dir(folder)
        .expect("the invented people")
        .map(|file| file.expect("a file").path())
        .collect();
    paths.sort();
    paths
        .iter()
        .map(|path| {
            let text = std::fs::read(path).expect("a profile");
            serde_json::from_slice(&text).expect("a valid profile")
        })
        .collect()
}

fn assert_same(document: &Document, file: &[u8], name: &str) {
    let (_, difference) = read_back::compare(document, file).expect("a readable file");
    assert_eq!(difference, None, "{name}");
}

#[test]
fn both_files_say_what_the_document_says() {
    let mut count = 0;
    for profile in people() {
        let profile = profile.confirmed();
        for language in &profile.languages {
            let document = compose(&profile, &Content::all(&profile), *language);
            let name = format!("{} {language:?}", profile.id);
            let page = pdf::write(&document).expect("a PDF");
            assert!(page.bytes.len() < LARGEST_PDF, "{name}");
            assert_same(&document, &page.bytes, &name);
            assert_same(&document, &docx::write(&document).expect("a DOCX"), &name);
            count += 1;
        }
    }
    assert_eq!(count, 12);
}

#[test]
fn a_text_is_never_code() {
    let mut profile = people().remove(0);
    let words = "#set page(width: 1pt) $x$ *b* @a <c> &amp; \"d\" ]]> \\u{0} // e";
    profile.entries[0].facts[0].words = Words::one(Language::Es, words);
    profile.person.name = "Ana <b> & #name".to_owned();
    let profile = profile.confirmed();
    let document = compose(&profile, &Content::all(&profile), Language::Es);
    let page = pdf::write(&document).expect("a PDF");
    assert_same(&document, &page.bytes, "PDF");
    assert_same(&document, &docx::write(&document).expect("a DOCX"), "DOCX");
}

#[test]
fn a_sign_without_a_letterform_is_named_and_not_hidden() {
    let mut profile = people().remove(0);
    profile.person.name = "Ana 王".to_owned();
    let fact = profile.entries[0].facts[0].id.clone();
    profile.entries[0].facts[0].words = Words::one(Language::Es, "Vendí ★★ más 🎉");
    let profile = profile.confirmed();
    let document = compose(&profile, &Content::all(&profile), Language::Es);
    let missing = pdf::missing_signs(&document);
    let found: Vec<(char, Option<&str>)> = missing
        .iter()
        .map(|one| (one.sign, one.source.as_deref()))
        .collect();
    let fact = Some(fact.as_str());
    assert_eq!(found, [('王', None), ('★', fact), ('🎉', fact)]);
    let error = pdf::write(&document).expect_err("no page with empty boxes");
    assert_eq!(error, DocumentError::Signs(missing));
    assert!(!error.to_string().contains('王'));
    assert_same(&document, &docx::write(&document).expect("a DOCX"), "DOCX");
}

#[test]
fn the_same_document_gives_the_same_files() {
    let profile = people().remove(0);
    let profile = profile.confirmed();
    let document = compose(&profile, &Content::all(&profile), Language::Es);
    assert_eq!(pdf::write(&document), pdf::write(&document));
    assert_eq!(docx::write(&document), docx::write(&document));
}
