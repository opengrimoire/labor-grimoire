//! Files on their way into the profile, with the reader in its own process. All people and files are invented.

use std::path::PathBuf;

use lg_app::{App, AppError, ImportError, Reader, ReaderError};

const CV: &str = "Inés Robledo\n\
    ines@example.com | 33 5550 0118\n\n\
    EXPERIENCIA\n\
    Cajera, Tienda Roble, 2018 - 2021\n\
    • Cobré a 200 clientes al día\n";

async fn app() -> App {
    App::temporary(None)
        .await
        .expect("an app")
        .reading_with(Reader::new(PathBuf::from(env!("CARGO_BIN_EXE_lg-reader"))))
}

/// Why a file is refused. The profile has to stay as it was.
async fn refusal(bytes: &[u8]) -> ImportError {
    let app = app().await;
    let error = app.receive("cv.pdf", bytes).await.expect_err("a bad file");
    assert!(!app.profile().await.steps.can_undo);
    app.receive("cv.txt", CV.as_bytes())
        .await
        .expect("the next file");
    match error {
        AppError::Reader(ReaderError::File(error)) => error,
        other => panic!("{other} is not about the file"),
    }
}

/// Writes a PDF with these objects, where the first one is the catalog.
fn pdf(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut bytes = b"%PDF-1.4\n".to_vec();
    let mut places = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        places.push(bytes.len());
        bytes.extend(format!("{} 0 obj\n", index + 1).bytes());
        bytes.extend(object);
        bytes.extend(b"\nendobj\n");
    }
    let table = bytes.len();
    let count = objects.len() + 1;
    bytes.extend(format!("xref\n0 {count}\n0000000000 65535 f \n").bytes());
    for place in places {
        bytes.extend(format!("{place:010} 00000 n \n").bytes());
    }
    bytes.extend(
        format!("trailer\n<</Size {count}/Root 1 0 R>>\nstartxref\n{table}\n%%EOF").bytes(),
    );
    bytes
}

/// A page with this content.
fn page(keys: &str, content: &[u8]) -> Vec<u8> {
    let mut stream = format!("<<{keys}/Length {}>>\nstream\n", content.len()).into_bytes();
    stream.extend(content);
    stream.extend(b"\nendstream");
    pdf(&[
        b"<</Type/Catalog/Pages 2 0 R>>".to_vec(),
        b"<</Type/Pages/Kids[3 0 R]/Count 1>>".to_vec(),
        b"<</Type/Page/Parent 2 0 R/MediaBox[0 0 612 792]/Contents 4 0 R/Resources\
          <</Font<</F 5 0 R>>>>>>"
            .to_vec(),
        stream,
        b"<</Type/Font/Subtype/Type1/BaseFont/Helvetica/Encoding/WinAnsiEncoding>>".to_vec(),
    ])
}

/// Compressed bytes that are about 158 times larger when they are unpacked. They repeat one byte.
fn bomb(packed: usize) -> Vec<u8> {
    let mut bits: Vec<bool> = Vec::new();
    // The last block, with the fixed codes.
    bits.extend([true, true, false]);
    // One byte that is a zero.
    bits.extend([false, false, true, true, false, false, false, false]);
    // "Repeat the last byte 258 times": eight bits for the length and five for the distance.
    let repeat = [
        true, true, false, false, false, true, false, true, false, false, false, false, false,
    ];
    while bits.len() < packed * 8 {
        bits.extend(repeat);
    }
    let mut bytes = vec![0x78, 0x01];
    bytes.extend(bits.chunks(8).map(|bits| {
        bits.iter()
            .enumerate()
            .fold(0_u8, |byte, (place, bit)| byte | (u8::from(*bit) << place))
    }));
    bytes
}

#[tokio::test]
async fn a_file_becomes_drafts_in_one_step() {
    let app = app().await;
    let received = app.receive("cv.txt", CV.as_bytes()).await.expect("a file");
    let dossier = received.view.dossier;
    let review = &dossier.reviews[0];
    assert_eq!(received.review.as_ref(), Some(&review.id));
    assert_eq!(review.name, "cv.txt");
    assert_eq!(
        dossier.profile.entries[0].organization, "Tienda Roble",
        "the text crosses the process with its accents and signs"
    );
    assert_eq!(
        dossier.profile.person.name, "",
        "contact details wait for the person"
    );
    assert!(dossier.profile.confirmed().entries.is_empty());

    let again = app.receive("cv.txt", CV.as_bytes()).await.expect("a file");
    assert_eq!(again.review, None);
    assert_eq!(again.view.dossier, dossier);

    let undone = app.undo().await.expect("one step");
    assert!(!undone.view.steps.can_undo && undone.view.dossier.profile.entries.is_empty());
}

#[tokio::test]
async fn a_page_of_a_pdf_has_its_text() {
    let app = app().await;
    let file = page("", b"BT /F 12 Tf 50 700 Td (Work experience) Tj ET");
    let received = app.receive("cv.pdf", &file).await.expect("a page");
    assert_eq!(
        received.view.dossier.reviews.len(),
        0,
        "a title has no facts"
    );
}

#[tokio::test]
async fn files_that_are_not_a_cv_say_why() {
    assert_eq!(refusal(b"").await, ImportError::NoText);
    assert_eq!(refusal(b"{\\rtf1 text}").await, ImportError::Unsupported);
    assert_eq!(refusal(b"GIF89a\0\0").await, ImportError::Unsupported);
    assert_eq!(refusal(b"%PDF-1.7 and no more").await, ImportError::Damaged);
    assert_eq!(refusal(b"PK\x03\x04 cut").await, ImportError::Damaged);
    assert_eq!(refusal(&page("", b"0 0 m")).await, ImportError::NoText);
    assert_eq!(refusal(&[b'a'; 500_000]).await, ImportError::TooLong);
    let large = vec![b'a'; 21 * 1024 * 1024];
    assert_eq!(refusal(&large).await, ImportError::TooLarge);
}

#[tokio::test]
async fn a_file_that_unpacks_to_gigabytes_does_not_reach_the_app() {
    let file = page("/Filter/FlateDecode", &bomb(12 * 1024 * 1024));
    let error = refusal(&file).await;
    assert!(matches!(error, ImportError::Damaged | ImportError::TooLong));
}

#[tokio::test]
async fn a_file_with_endless_depth_does_not_reach_the_app() {
    let mut content = vec![b'['; 4 * 1024 * 1024];
    content.extend(b" 0 Tj");
    let in_page = page("", &content);
    let in_object = pdf(&[content]);
    for file in [in_page, in_object] {
        let error = refusal(&file).await;
        assert!(matches!(
            error,
            ImportError::Damaged | ImportError::TooLong | ImportError::NoText
        ));
    }
}

#[tokio::test]
async fn a_file_that_is_read_while_everything_is_deleted_does_not_come_back() {
    let app = app().await;
    let (received, left) = tokio::join!(
        app.receive("cv.txt", CV.as_bytes()),
        app.delete_everything()
    );
    assert_eq!(left.expect("the end"), []);
    received.expect("a file");
    assert!(app.profile().await.dossier.reviews.is_empty());
}
