//! Every invented person, in each of their languages, written and read again.

use std::collections::BTreeMap;

use lg_core::design::{Design, Paper};
use lg_core::language::{Language, Words};
use lg_core::letter::Place;
use lg_core::profile::{EntryKind, Link, Profile};
use lg_document::compose::{Content, compose};
use lg_document::image::Area;
use lg_document::letter::{self, usual};
use lg_document::model::{Block, Document};
use lg_document::{DocumentError, docx, image, page, pdf, read_back};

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
            for design in Design::ALL {
                for paper in [Paper::Letter, Paper::A4] {
                    let document = Document {
                        design,
                        paper,
                        ..compose(&profile, &Content::all(&profile), *language)
                    };
                    let name = format!("{} {language:?} {design:?} {paper:?}", profile.id);
                    let page = pdf::write(&document).expect("a PDF");
                    assert!(page.bytes.len() < LARGEST_PDF, "{name}");
                    assert_same(&document, &page.bytes, &name);
                    assert_same(&document, &docx::write(&document).expect("a DOCX"), &name);
                    count += 1;
                }
            }
        }
    }
    assert_eq!(count, 12 * 6);
}

/// The areas of every text of the profile stay between the margins of the page.
fn assert_inside(document: &Document, name: &str) {
    const MARGIN: f64 = 0.75 * 72.0;
    for image in image::draw(document).expect("the pages") {
        for area in image.places.iter().flat_map(|place| &place.areas) {
            let right = area.x + area.width;
            assert!(area.x > MARGIN - 1.0, "{name}: {area:?}");
            assert!(right < image.width - MARGIN + 1.0, "{name}: {area:?}");
        }
    }
}

#[test]
fn long_names_stay_on_the_page() {
    let mut profile = people().remove(0);
    profile.person.name = "María Fernanda de los Ángeles Villaseñor-Etcheverría ".repeat(3);
    profile.person.links.push(Link {
        label: String::new(),
        url: format!(
            "https://example.org/{}",
            "portafolio-de-proyectos/".repeat(6)
        ),
    });
    let entry = &mut profile.entries[0];
    entry.role = Words::one(
        Language::Es,
        "Coordinadora de atención a clientes y proveedores ".repeat(4),
    );
    entry.organization = "Cooperativa de Servicios Integrales del Occidente ".repeat(4);
    let profile = profile.confirmed();
    for design in Design::ALL {
        let document = Document {
            design,
            ..compose(&profile, &Content::all(&profile), Language::Es)
        };
        let name = format!("{design:?}");
        assert_inside(&document, &name);
        assert_same(
            &document,
            &pdf::write(&document).expect("a PDF").bytes,
            &name,
        );
        assert_same(&document, &docx::write(&document).expect("a DOCX"), &name);
    }
}

#[test]
fn a_cv_can_have_one_page_or_three() {
    let profile = people().remove(0);
    let short = profile.clone().confirmed();
    let document = compose(&short, &Content::all(&short), Language::Es);
    assert_eq!(pdf::write(&document).expect("a PDF").pages, 1);

    let mut long = profile;
    let entries = long.entries.clone();
    while long.entries.len() < 22 {
        long.entries.extend(entries.iter().cloned());
    }
    for (number, entry) in long.entries.iter_mut().enumerate() {
        entry.id = format!("entry-{number}");
        for (place, fact) in entry.facts.iter_mut().enumerate() {
            fact.id = format!("fact-{number}-{place}");
        }
    }
    let long = long.confirmed();
    for design in Design::ALL {
        let document = Document {
            design,
            ..compose(&long, &Content::all(&long), Language::Es)
        };
        let page = pdf::write(&document).expect("a PDF");
        assert_eq!(page.pages, 3, "{design:?}");
        assert_same(&document, &page.bytes, "three pages");
        assert_inside(&document, "three pages");
    }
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
    let missing = page::missing_signs(&document);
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

#[test]
fn each_fact_has_its_own_place_on_the_image() {
    for profile in people() {
        let profile = profile.confirmed();
        for language in &profile.languages {
            let document = compose(&profile, &Content::all(&profile), *language);
            let name = format!("{} {language:?}", profile.id);
            let mut expected = std::collections::BTreeSet::new();
            for block in document.sections.iter().flat_map(|section| &section.blocks) {
                let lines = match block {
                    Block::Paragraph(line) => std::slice::from_ref(line),
                    Block::Entry(entry) => {
                        expected.insert(entry.source.clone());
                        &entry.points
                    }
                    Block::Run { lines, .. } | Block::List { lines } => lines,
                };
                expected.extend(lines.iter().map(|line| line.source.clone()));
            }
            let images = image::draw(&document).expect("the pages");
            assert_eq!(images.len(), page::count(&document).expect("a page"));
            let mut found = std::collections::BTreeSet::new();
            for one in &images {
                let areas: Vec<Area> = one
                    .places
                    .iter()
                    .flat_map(|place| place.areas.iter().copied())
                    .collect();
                for (index, area) in areas.iter().enumerate() {
                    assert!(area.x > 0.0 && area.x + area.width < one.width, "{name}");
                    assert!(area.y > 0.0 && area.y + area.height < one.height, "{name}");
                    let is_shared = areas[index + 1..].iter().any(|other| {
                        let middle = (other.x + other.width / 2.0, other.y + other.height / 2.0);
                        (area.x..area.x + area.width).contains(&middle.0)
                            && (area.y..area.y + area.height).contains(&middle.1)
                    });
                    assert!(!is_shared, "{name}: two facts in one place");
                }
                found.extend(one.places.iter().map(|place| place.source.clone()));
            }
            assert_eq!(found, expected, "{name}");
        }
    }
}

#[test]
fn a_word_with_a_hyphen_is_the_same_word_at_the_end_of_a_line() {
    let mut profile = people().remove(0);
    let confirmed = profile.clone().confirmed();
    for length in 1..40 {
        let text = format!("{} teórico-práctico y socio-económico", "a".repeat(length));
        let words = [text.as_str()].repeat(6).join(" ");
        profile.entries[0].facts[0].words = Words::one(Language::Es, &words);
        let content = Content::all(&confirmed);
        let document = compose(&profile.confirmed(), &content, Language::Es);
        let page = pdf::write(&document).expect("a PDF");
        assert_same(&document, &page.bytes, &format!("{length} letters"));
    }
}

#[test]
fn a_person_without_jobs_starts_with_studies_and_projects() {
    let person = people()
        .into_iter()
        .find(|person| {
            person
                .entries
                .iter()
                .all(|entry| entry.kind != EntryKind::Job)
        })
        .expect("a person without jobs")
        .confirmed();
    let document = compose(&person, &Content::all(&person), Language::Es);
    let headings: Vec<&str> = document
        .sections
        .iter()
        .map(|section| section.heading.as_str())
        .collect();
    assert_eq!(
        headings[..3],
        ["Perfil profesional", "Educación", "Proyectos"]
    );
}

#[test]
fn a_letter_says_the_same_in_both_files() {
    const WHY: &str = "Conozco su tienda desde niña.\nQuiero aprender del equipo que la abrió.";
    for profile in people() {
        let profile = profile.confirmed();
        for language in &profile.languages {
            let facts = profile.all_facts().take(3);
            let facts: Vec<_> = facts.map(|(_, fact)| fact.id.clone()).collect();
            let mut parts: BTreeMap<Place, String> = Place::ALL
                .into_iter()
                .filter_map(|place| {
                    let text = usual(place, "Cajera", "Tienda Sol", *language)?;
                    Some((place, text))
                })
                .collect();
            parts.insert(Place::Why, WHY.to_owned());
            for design in Design::ALL {
                let document = Document {
                    design,
                    ..letter::compose(&profile, &parts, &facts, *language)
                };
                let name = format!("{} {language:?} {design:?}", profile.id);
                let page = pdf::write(&document).expect("a PDF");
                assert_eq!(page.pages, 1, "{name}");
                assert_same(&document, &page.bytes, &name);
                assert_same(&document, &docx::write(&document).expect("a DOCX"), &name);
                assert_inside(&document, &name);
            }
        }
    }
}
