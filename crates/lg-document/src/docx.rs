//! A document to DOCX. It has only paragraphs, styles, one list and links, so this writes the few parts of the file
//! itself. The person can edit it: every look comes from a style of Word with its usual name.

use std::fmt::Write as _;
use std::io::{Cursor, Write as _};

use lg_core::design::{Design, Paper};
use quick_xml::escape::escape;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::DocumentError;
use crate::model::{BETWEEN_CONTACTS, Block, Document, EntryBlock, Kind, Line};
use crate::{names, page};

/// Every part of the file begins with this.
const START: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const MAIN: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const RELATIONS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE: &str = "http://schemas.openxmlformats.org/package/2006";
const INK: &str = "1F2328";
const QUIET: &str = "4A5058";
/// The size of the title of a section, in half points.
const HEADING: u32 = 23;
/// The margin at the sides, in twentieths of a point.
const SIDE: u32 = 1080;
/// Word has other fonts and breaks its lines in other places than the PDF, so its page keeps a part of the room free.
const FREE_ROOM: f64 = 0.25;

/// The look of a design, with fonts that Word has on every system.
struct Look {
    text: &'static str,
    heading: &'static str,
    /// The sizes are in half points.
    size: u32,
    name: u32,
    is_name_bold: bool,
}

impl Look {
    const fn of(design: Design) -> Self {
        const SANS: &str = "Calibri";
        const SERIF: &str = "Cambria";
        match design {
            Design::Sans => Self {
                text: SANS,
                heading: SANS,
                size: 20,
                name: 44,
                is_name_bold: true,
            },
            Design::Serif => Self {
                text: SERIF,
                heading: SERIF,
                size: 19,
                name: 44,
                is_name_bold: false,
            },
            Design::Mixed => Self {
                text: SANS,
                heading: SERIF,
                size: 20,
                name: 46,
                is_name_bold: false,
            },
        }
    }
}

/// The space between the parts, in twentieths of a point. It grows with the room of the page, as in the PDF.
struct Space {
    margin: u32,
    /// The height of a line, in parts of 240.
    line: u32,
    contact: u32,
    section: u32,
    heading: u32,
    entry: u32,
    letter: u32,
}

impl Space {
    fn of(room: f64) -> Self {
        let room = (room - FREE_ROOM).max(0.0);
        let between = |narrow: u32, wide: u32| {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a small number between two small ones"
            )]
            let more = (f64::from(wide - narrow) * room).round() as u32;
            narrow + more
        };
        Self {
            margin: between(864, 1080),
            line: between(228, 264),
            contact: between(0, 40),
            section: between(130, 240),
            heading: between(60, 90),
            entry: between(100, 170),
            letter: between(120, 200),
        }
    }
}

/// Writes a document as DOCX.
///
/// # Errors
///
/// Fails if the page cannot be laid out or the archive cannot be written.
pub fn write(document: &Document) -> Result<Vec<u8>, DocumentError> {
    let mut body = Body::new(document);
    body.write(document);
    let space = Space::of(page::room(document)?);
    let locale = names::locale(document.language, &document.country);
    let parts = [
        ("[Content_Types].xml", content_types()),
        ("_rels/.rels", package_links()),
        ("docProps/core.xml", properties(document, &locale)),
        ("docProps/app.xml", program()),
        (
            "word/document.xml",
            body.finish(document.paper, space.margin),
        ),
        ("word/styles.xml", styles(document, &space, &locale)),
        ("word/numbering.xml", numbering()),
        ("word/settings.xml", settings()),
        ("word/_rels/document.xml.rels", links(&body.addresses)),
    ];
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    let failed = |error: &dyn std::fmt::Display| DocumentError::Write(error.to_string());
    for (name, text) in parts {
        archive
            .start_file(name, SimpleFileOptions::default())
            .map_err(|error| failed(&error))?;
        archive
            .write_all(text.as_bytes())
            .map_err(|error| failed(&error))?;
    }
    archive
        .finish()
        .map(Cursor::into_inner)
        .map_err(|error| failed(&error))
}

/// The width and the height of the paper, in twentieths of a point.
const fn size(paper: Paper) -> (u32, u32) {
    match paper {
        Paper::Letter => (12_240, 15_840),
        Paper::A4 => (11_906, 16_838),
    }
}

/// The width of the text, in twentieths of a point.
const fn text_width(paper: Paper) -> u32 {
    size(paper).0 - 2 * SIDE
}

/// The paragraphs, with the addresses that their links need in another part of the file.
struct Body {
    xml: String,
    addresses: Vec<String>,
    language: lg_core::language::Language,
    country: String,
    /// The style of a paragraph.
    text_style: &'static str,
}

impl Body {
    fn new(document: &Document) -> Self {
        Self {
            xml: format!(r#"{START}<w:document xmlns:w="{MAIN}" xmlns:r="{RELATIONS}"><w:body>"#),
            addresses: Vec::new(),
            language: document.language,
            country: document.country.clone(),
            text_style: match document.kind {
                Kind::Cv => "Normal",
                Kind::Letter => "BodyText",
            },
        }
    }

    fn write(&mut self, document: &Document) {
        self.paragraph("Title", &run(&document.name));
        if !document.contacts.is_empty() {
            let mut contacts = Vec::new();
            for contact in &document.contacts {
                contacts.push(match &contact.address {
                    Some(address) => self.link(address, &contact.text),
                    None => run(&contact.text),
                });
            }
            self.paragraph("Contact", &contacts.join(&run(BETWEEN_CONTACTS)));
        }
        for section in &document.sections {
            if !section.heading.is_empty() {
                self.paragraph("Heading1", &run(&section.heading));
            }
            for block in &section.blocks {
                self.block(block);
            }
        }
    }

    fn block(&mut self, block: &Block) {
        match block {
            Block::Paragraph(line) => {
                let words = self.words(line);
                self.paragraph(self.text_style, &words);
            }
            Block::Entry(entry) => self.entry(entry),
            Block::Run { lines, separator } => {
                let words: Vec<String> = lines.iter().map(|line| self.words(line)).collect();
                self.paragraph("Normal", &words.join(&run(separator)));
            }
            Block::List { lines } => self.list(lines),
        }
    }

    fn entry(&mut self, entry: &EntryBlock) {
        let mut title = self.text(&entry.title, entry.language);
        if !entry.dates.is_empty() {
            let _ = write!(
                title,
                r#"<w:r><w:rPr><w:rStyle w:val="Dates"/></w:rPr><w:tab/><w:t>{}</w:t></w:r>"#,
                escape(entry.dates.as_str())
            );
        }
        self.paragraph("Heading2", &title);
        if !entry.under.is_empty() {
            self.paragraph("Organization", &run(&entry.under));
        }
        self.list(&entry.points);
    }

    fn list(&mut self, lines: &[Line]) {
        for line in lines {
            let words = self.words(line);
            self.paragraph("ListBullet", &words);
        }
    }

    fn paragraph(&mut self, style: &str, content: &str) {
        let _ = write!(
            self.xml,
            r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr>{content}</w:p>"#
        );
    }

    fn words(&self, line: &Line) -> String {
        self.text(&line.text, line.language)
    }

    /// A text in another language than the document says so, or Word would mark every word as a mistake.
    fn text(&self, text: &str, language: lg_core::language::Language) -> String {
        if language == self.language {
            return run(text);
        }
        format!(
            r#"<w:r><w:rPr><w:lang w:val="{}"/></w:rPr>{}</w:r>"#,
            names::locale(language, &self.country),
            letters(text)
        )
    }

    fn link(&mut self, address: &str, text: &str) -> String {
        self.addresses.push(address.to_owned());
        format!(
            r#"<w:hyperlink r:id="link{}" w:history="1">{}</w:hyperlink>"#,
            self.addresses.len(),
            run(text)
        )
    }

    fn finish(&mut self, paper: Paper, margin: u32) -> String {
        let (width, height) = size(paper);
        let mut xml = std::mem::take(&mut self.xml);
        let _ = write!(
            xml,
            r#"<w:sectPr><w:pgSz w:w="{width}" w:h="{height}"/><w:pgMar w:top="{margin}" w:right="{SIDE}" w:bottom="{margin}" w:left="{SIDE}" w:header="0" w:footer="0" w:gutter="0"/></w:sectPr></w:body></w:document>"#
        );
        xml
    }
}

fn run(text: &str) -> String {
    format!("<w:r>{}</w:r>", letters(text))
}

fn letters(text: &str) -> String {
    format!(r#"<w:t xml:space="preserve">{}</w:t>"#, escape(text))
}

fn content_types() -> String {
    let word = "application/vnd.openxmlformats-officedocument.wordprocessingml";
    let mut xml = format!(
        r#"{START}<Types xmlns="{PACKAGE}/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>"#
    );
    for (name, kind) in [
        ("word/document.xml", format!("{word}.document.main+xml")),
        ("word/styles.xml", format!("{word}.styles+xml")),
        ("word/numbering.xml", format!("{word}.numbering+xml")),
        ("word/settings.xml", format!("{word}.settings+xml")),
        (
            "docProps/core.xml",
            "application/vnd.openxmlformats-package.core-properties+xml".to_owned(),
        ),
        (
            "docProps/app.xml",
            "application/vnd.openxmlformats-officedocument.extended-properties+xml".to_owned(),
        ),
    ] {
        let _ = write!(
            xml,
            r#"<Override PartName="/{name}" ContentType="{kind}"/>"#
        );
    }
    xml.push_str("</Types>");
    xml
}

fn package_links() -> String {
    format!(
        r#"{START}<Relationships xmlns="{PACKAGE}/relationships"><Relationship Id="document" Type="{RELATIONS}/officeDocument" Target="word/document.xml"/><Relationship Id="core" Type="{PACKAGE}/relationships/metadata/core-properties" Target="docProps/core.xml"/><Relationship Id="app" Type="{RELATIONS}/extended-properties" Target="docProps/app.xml"/></Relationships>"#
    )
}

fn links(addresses: &[String]) -> String {
    let mut xml = format!(
        r#"{START}<Relationships xmlns="{PACKAGE}/relationships"><Relationship Id="styles" Type="{RELATIONS}/styles" Target="styles.xml"/><Relationship Id="numbering" Type="{RELATIONS}/numbering" Target="numbering.xml"/><Relationship Id="settings" Type="{RELATIONS}/settings" Target="settings.xml"/>"#
    );
    for (number, address) in addresses.iter().enumerate() {
        let _ = write!(
            xml,
            r#"<Relationship Id="link{}" Type="{RELATIONS}/hyperlink" Target="{}" TargetMode="External"/>"#,
            number + 1,
            escape(address.as_str())
        );
    }
    xml.push_str("</Relationships>");
    xml
}

fn properties(document: &Document, locale: &str) -> String {
    format!(
        r#"{START}<cp:coreProperties xmlns:cp="{PACKAGE}/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>{}</dc:title><dc:creator>{}</dc:creator><dc:language>{locale}</dc:language></cp:coreProperties>"#,
        escape(document.title.as_str()),
        escape(document.name.as_str())
    )
}

fn program() -> String {
    format!(
        r#"{START}<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"><Application>Labor Grimoire</Application></Properties>"#
    )
}

/// The version of Word whose rules the file follows. Without it, Word opens the file in an old mode.
fn settings() -> String {
    format!(
        r#"{START}<w:settings xmlns:w="{MAIN}"><w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat></w:settings>"#
    )
}

/// One list with a round sign.
fn numbering() -> String {
    format!(
        r#"{START}<w:numbering xmlns:w="{MAIN}"><w:abstractNum w:abstractNumId="0"><w:multiLevelType w:val="hybridMultilevel"/><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/><w:pStyle w:val="ListBullet"/><w:lvlText w:val="•"/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="284" w:hanging="284"/></w:pPr></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num></w:numbering>"#
    )
}

/// A style of paragraphs. The names are the ones that Word knows, so that it shows them in the language of the person.
fn style(id: &str, name: &str, paragraph: &str, letters: &str) -> String {
    let base = if id == "Normal" {
        r#"<w:qFormat/>"#
    } else {
        r#"<w:basedOn w:val="Normal"/><w:qFormat/>"#
    };
    let origin = match id {
        "Normal" => r#" w:default="1""#,
        "Contact" | "Organization" => r#" w:customStyle="1""#,
        _ => "",
    };
    format!(
        r#"<w:style w:type="paragraph"{origin} w:styleId="{id}"><w:name w:val="{name}"/>{base}<w:pPr>{paragraph}</w:pPr><w:rPr>{letters}</w:rPr></w:style>"#
    )
}

fn fonts(name: &str) -> String {
    format!(r#"<w:rFonts w:ascii="{name}" w:hAnsi="{name}" w:eastAsia="{name}" w:cs="{name}"/>"#)
}

fn size_of_letters(half_points: u32) -> String {
    format!(r#"<w:sz w:val="{half_points}"/><w:szCs w:val="{half_points}"/>"#)
}

fn styles(document: &Document, space: &Space, locale: &str) -> String {
    let look = Look::of(document.design);
    let Space {
        line,
        contact,
        section,
        heading,
        entry,
        letter,
        ..
    } = space;
    let defaults = format!(
        r#"<w:docDefaults><w:rPrDefault><w:rPr>{}<w:color w:val="{INK}"/>{}<w:lang w:val="{locale}"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="0" w:line="{line}" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>"#,
        fonts(look.text),
        size_of_letters(look.size)
    );
    let quiet = format!(r#"<w:color w:val="{QUIET}"/>"#);
    let all = [
        style("Normal", "Normal", "", ""),
        style(
            "BodyText",
            "Body Text",
            &format!(r#"<w:spacing w:before="{letter}"/>"#),
            "",
        ),
        style(
            "Title",
            "Title",
            "<w:keepNext/>",
            &format!(
                "{}{}{}",
                fonts(look.heading),
                if look.is_name_bold { "<w:b/>" } else { "" },
                size_of_letters(look.name)
            ),
        ),
        style(
            "Contact",
            "Contact",
            &format!(r#"<w:spacing w:after="{contact}"/>"#),
            "",
        ),
        style(
            "Heading1",
            "heading 1",
            &format!(
                r#"<w:keepNext/><w:pBdr><w:bottom w:val="single" w:sz="4" w:space="1" w:color="{QUIET}"/></w:pBdr><w:spacing w:before="{section}" w:after="{heading}"/><w:outlineLvl w:val="0"/>"#
            ),
            &format!("{}<w:b/>{}", fonts(look.heading), size_of_letters(HEADING)),
        ),
        style(
            "Heading2",
            "heading 2",
            &format!(
                r#"<w:keepNext/><w:tabs><w:tab w:val="right" w:pos="{}"/></w:tabs><w:spacing w:before="{entry}"/><w:outlineLvl w:val="1"/>"#,
                text_width(document.paper)
            ),
            "<w:b/>",
        ),
        style("Organization", "Organization", "<w:keepNext/>", &quiet),
        style(
            "ListBullet",
            "List Bullet",
            r#"<w:numPr><w:numId w:val="1"/></w:numPr>"#,
            "",
        ),
    ];
    let dates = format!(
        r#"<w:style w:type="character" w:customStyle="1" w:styleId="Dates"><w:name w:val="Dates"/><w:qFormat/><w:rPr><w:b w:val="0"/>{quiet}</w:rPr></w:style>"#
    );
    format!(
        r#"{START}<w:styles xmlns:w="{MAIN}">{defaults}{}{dates}</w:styles>"#,
        all.concat()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_with_room_has_wider_spaces() {
        let (full, free) = (Space::of(0.0), Space::of(1.0));
        assert_eq!((full.margin, full.line), (864, 228));
        assert!(free.margin > full.margin && free.line > full.line);
        assert!(free.section > full.section && free.entry > full.entry);
        // Word needs a part of the room for itself.
        assert_eq!(Space::of(0.2).line, full.line);
    }
}
