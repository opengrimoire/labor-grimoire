//! Paragraphs of a DOCX, with the style that the file gives them.

use std::borrow::Cow;
use std::collections::HashMap;
use std::io::{Cursor, Read};

use lg_core::language::Language;
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use zip::ZipArchive;

use crate::ImportError;
use crate::dates;
use crate::sheet::{Line, Sheet, Span, has_letters, push, take_bullet, tidy, usual};

/// The most files inside a DOCX.
const PARTS: usize = 2_000;
/// The most bytes of all parts with text after they are decompressed. A CV has less than one million.
const BYTES: u64 = 16 * 1024 * 1024;
/// How deep a table or a text box can be inside another one.
const DEPTH: usize = 16;
/// The most lines of all parts.
const LINES: usize = 20_000;
/// The size of letters when no style tells it, in points.
const USUAL_SIZE: f32 = 10.0;
/// How deep a style can build on another one.
const STYLES: usize = 16;

/// Reads the text of a DOCX.
pub(crate) fn read(bytes: &[u8]) -> Result<Sheet, ImportError> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|_| ImportError::Damaged)?;
    if archive.len() > PARTS {
        return Err(ImportError::TooLarge);
    }
    // The parts with text have plain names, so a name that cannot be read is not one of them.
    let mut names: Vec<String> = archive
        .file_names()
        .filter_map(Result::ok)
        .map(Cow::into_owned)
        .collect();
    names.sort();
    if !names.iter().any(|name| name == "word/document.xml") {
        return Err(ImportError::Unsupported);
    }
    let mut left = Left {
        bytes: BYTES,
        lines: LINES,
    };
    let styles = match left.part(&mut archive, "word/styles.xml")? {
        Some(text) => Styles::read(&text)?,
        None => Styles::default(),
    };
    let mut blocks = Vec::new();
    let repeated = |kind: &str| {
        let start = format!("word/{kind}");
        names
            .iter()
            .filter(move |name| name.starts_with(&start))
            .cloned()
            .collect::<Vec<_>>()
    };
    let headers = repeated("header");
    let body = vec!["word/document.xml".to_owned()];
    let footers = repeated("footer");
    for (names, is_furniture) in [(headers, false), (body, false), (footers, true)] {
        for name in names {
            let Some(text) = left.part(&mut archive, &name)? else {
                continue;
            };
            let mut found = Parser::new(&text, &styles, &mut left.lines).container("", 0)?;
            for line in found.iter_mut().flatten() {
                line.furniture = is_furniture;
            }
            // The first page and the other pages can have the same header.
            found.retain(|block| !blocks.contains(block));
            blocks.extend(found);
        }
    }
    let mut lines = Vec::new();
    for (number, block) in blocks.into_iter().enumerate() {
        lines.extend(block.into_iter().map(|line| Line {
            block: number,
            ..line
        }));
    }
    let usual = usual(lines.iter().map(|line| line.above).collect(), 1.0);
    for line in &mut lines {
        line.above /= usual;
    }
    if lines.is_empty() {
        return Err(ImportError::NoText);
    }
    Ok(Sheet { lines })
}

/// What the file can still use. All parts share it, because a file can have many headers.
struct Left {
    bytes: u64,
    lines: usize,
}

impl Left {
    /// Reads one part. The size that the archive declares is not trusted.
    fn part(
        &mut self,
        archive: &mut ZipArchive<Cursor<&[u8]>>,
        name: &str,
    ) -> Result<Option<String>, ImportError> {
        let file = match archive.by_name(name) {
            Ok(file) => file,
            Err(zip::result::ZipError::FileNotFound) => return Ok(None),
            Err(_) => return Err(ImportError::Damaged),
        };
        let mut bytes = Vec::new();
        file.take(self.bytes + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| ImportError::Damaged)?;
        self.bytes = self
            .bytes
            .checked_sub(bytes.len() as u64)
            .ok_or(ImportError::TooLarge)?;
        Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
    }
}

/// What a style or a paragraph says about itself. What it does not say comes from the style that it builds on.
#[derive(Clone, Debug, Default)]
struct Look {
    base: Option<String>,
    bold: Option<bool>,
    italic: Option<bool>,
    size: Option<f32>,
    listed: Option<bool>,
    heading: Option<bool>,
    before: Option<f32>,
    after: Option<f32>,
    left: Option<f32>,
}

impl Look {
    fn over(self, under: Self) -> Self {
        Self {
            base: self.base,
            bold: self.bold.or(under.bold),
            italic: self.italic.or(under.italic),
            size: self.size.or(under.size),
            listed: self.listed.or(under.listed),
            heading: self.heading.or(under.heading),
            before: self.before.or(under.before),
            after: self.after.or(under.after),
            left: self.left.or(under.left),
        }
    }

    /// Reads one property of a paragraph or of letters.
    fn take(&mut self, name: &str, tag: &BytesStart<'_>) {
        let on = || {
            !matches!(
                value(tag, "val").as_deref(),
                Some("0" | "false" | "none" | "off")
            )
        };
        let twentieths = |key: &str| {
            value(tag, key)
                .and_then(|text| text.parse::<f32>().ok())
                .filter(|number| number.is_finite())
                .map(|number| number / 20.0)
        };
        match name {
            "b" => self.bold = Some(on()),
            "i" => self.italic = Some(on()),
            "sz" => self.size = twentieths("val").map(|size| (size * 10.0).clamp(1.0, 200.0)),
            "numId" => self.listed = Some(value(tag, "val").as_deref() != Some("0")),
            "outlineLvl" => {
                self.heading = Some(value(tag, "val").as_deref() != Some("9"));
            }
            "spacing" => {
                self.before = twentieths("before").or(self.before);
                self.after = twentieths("after").or(self.after);
            }
            "ind" => {
                self.left = twentieths("left")
                    .or_else(|| twentieths("start"))
                    .or(self.left)
            }
            _ => {}
        }
    }
}

fn value(tag: &BytesStart<'_>, key: &str) -> Option<String> {
    tag.attributes()
        .flatten()
        .find(|attribute| attribute.key.local_name().as_ref() == key)
        .map(|attribute| attribute.value.into_owned())
}

#[derive(Debug, Default)]
struct Styles {
    usual: Look,
    named: HashMap<String, Look>,
    /// The style of a paragraph that names none.
    first: Option<String>,
}

impl Styles {
    fn read(text: &str) -> Result<Self, ImportError> {
        let mut styles = Self::default();
        let mut reader = reader(text);
        let mut open: Option<(String, Look)> = None;
        loop {
            match reader.read_event().map_err(|_| ImportError::Damaged)? {
                Event::Eof => return Ok(styles),
                Event::Start(tag) => match (tag.local_name().as_ref(), &mut open) {
                    ("style", _) => {
                        let id = value(&tag, "styleId").unwrap_or_default();
                        if value(&tag, "default").as_deref() == Some("1")
                            && value(&tag, "type").as_deref() == Some("paragraph")
                        {
                            styles.first = Some(id.clone());
                        }
                        open = Some((id, Look::default()));
                    }
                    ("basedOn", Some((_, look))) => look.base = value(&tag, "val"),
                    ("name", Some((_, look))) => {
                        let name = value(&tag, "val").unwrap_or_default().to_lowercase();
                        if name.starts_with("heading ") {
                            look.heading = Some(true);
                        }
                    }
                    // The looks of the parts of a table are not those of the style.
                    ("tblStylePr", _) => {
                        reader
                            .read_to_end(tag.name())
                            .map_err(|_| ImportError::Damaged)?;
                    }
                    (name, Some((_, look))) => look.take(name, &tag),
                    (name, None) => styles.usual.take(name, &tag),
                },
                Event::End(tag) if tag.local_name().as_ref() == "style" => {
                    if let Some((id, look)) = open.take() {
                        styles.named.insert(id, look);
                    }
                }
                _ => {}
            }
        }
    }

    /// The whole look of a style, with those that it builds on.
    fn whole(&self, name: Option<&str>) -> Look {
        let mut look = Look::default();
        let mut next = name.map(str::to_owned).or_else(|| self.first.clone());
        for _ in 0..STYLES {
            let Some(style) = next.take().and_then(|name| self.named.get(&name)) else {
                break;
            };
            next = style.base.clone();
            look = look.over(style.clone());
        }
        look
    }
}

fn reader(text: &str) -> Reader<&[u8]> {
    let mut reader = Reader::from_str(text);
    // An empty element is then a start and an end, as any other.
    reader.config_mut().expand_empty_elements = true;
    reader
}

/// Lines that are read one after another: the body, a cell or a text box.
type Block = Vec<Line>;

struct Parser<'a> {
    reader: Reader<&'a [u8]>,
    styles: &'a Styles,
    /// The lines that the file can still have.
    lines_left: &'a mut usize,
    /// The space below the last paragraph, in points.
    after: f32,
}

impl<'a> Parser<'a> {
    fn new(text: &'a str, styles: &'a Styles, lines_left: &'a mut usize) -> Self {
        Self {
            reader: reader(text),
            styles,
            lines_left,
            after: 0.0,
        }
    }

    fn next(&mut self) -> Result<Event<'a>, ImportError> {
        self.reader.read_event().map_err(|_| ImportError::Damaged)
    }

    fn skip(&mut self, tag: &BytesStart<'_>) -> Result<(), ImportError> {
        self.reader
            .read_to_end(tag.name())
            .map(|_| ())
            .map_err(|_| ImportError::Damaged)
    }

    /// Reads paragraphs and tables until the end of the element that holds them.
    fn container(&mut self, end: &str, depth: usize) -> Result<Vec<Block>, ImportError> {
        if depth > DEPTH {
            return Err(ImportError::TooLarge);
        }
        let mut blocks: Vec<Block> = Vec::new();
        let mut current = Block::new();
        // A text box stands beside the text, so it does not cut the text in two.
        let mut beside: Vec<Block> = Vec::new();
        loop {
            match self.next()? {
                Event::Eof => break,
                Event::End(tag) if tag.local_name().as_ref() == end => break,
                Event::Start(tag) => match tag.local_name().as_ref() {
                    "p" => {
                        let (lines, boxes) = self.paragraph(depth)?;
                        current.extend(lines);
                        beside.extend(boxes);
                    }
                    "tbl" => {
                        for (block, goes_on) in self.table(depth + 1)? {
                            if !goes_on {
                                blocks.push(std::mem::take(&mut current));
                            }
                            current.extend(block);
                        }
                        blocks.push(std::mem::take(&mut current));
                    }
                    // The same content again, for old programs.
                    "Fallback" | "moveFrom" | "sectPr" | "sdtPr" => self.skip(&tag)?,
                    _ => {}
                },
                _ => {}
            }
        }
        blocks.push(current);
        blocks.extend(beside);
        blocks.retain(|block| !block.is_empty());
        Ok(blocks)
    }

    /// Reads a table. Each cell is a block, except in a row that is only one line, such as a date beside a job. Tells
    /// for each block whether it goes on from the one before.
    fn table(&mut self, depth: usize) -> Result<Vec<(Block, bool)>, ImportError> {
        let mut blocks: Vec<(Block, bool)> = Vec::new();
        let mut cells: Vec<Vec<Block>> = Vec::new();
        // A row that is one line goes on from the text above the table.
        let mut goes_on = true;
        loop {
            match self.next()? {
                Event::Eof => break,
                Event::Start(tag) => match tag.local_name().as_ref() {
                    "tr" => cells.clear(),
                    "tc" => cells.push(self.container("tc", depth)?),
                    "Fallback" | "moveFrom" | "sdtPr" => self.skip(&tag)?,
                    _ => {}
                },
                Event::End(tag) => match tag.local_name().as_ref() {
                    "tr" => {
                        let mut row = std::mem::take(&mut cells);
                        row.retain(|cell| !cell.is_empty());
                        if is_one_line(&row) {
                            blocks.push((one_line(row), goes_on));
                            goes_on = true;
                        } else {
                            blocks.extend(row.into_iter().flatten().map(|block| (block, false)));
                            goes_on = false;
                        }
                    }
                    "tbl" => break,
                    _ => {}
                },
                _ => {}
            }
        }
        Ok(blocks)
    }

    /// Reads a paragraph. A line break inside of it begins a new line. The text boxes that hang on it come apart.
    fn paragraph(&mut self, depth: usize) -> Result<(Vec<Line>, Vec<Block>), ImportError> {
        let mut own = Look::default();
        let mut style = None;
        let mut letters: Option<Look> = None;
        let mut rows: Vec<Vec<Span>> = vec![Vec::new()];
        let mut size: f32 = 0.0;
        let mut boxes = Vec::new();
        let mut in_text = false;
        loop {
            let event = self.next()?;
            let base = self
                .styles
                .whole(style.as_deref())
                .over(self.styles.usual.clone());
            let look = letters.clone().unwrap_or_default();
            let bold = look.bold.or(base.bold).unwrap_or(false);
            let italic = look.italic.or(base.italic).unwrap_or(false);
            let row = rows.last_mut().ok_or(ImportError::Damaged)?;
            match event {
                Event::Eof => break,
                Event::Start(tag) => match tag.local_name().as_ref() {
                    "pPr" => style = self.properties("pPr", &mut own)?,
                    "r" => letters = Some(Look::default()),
                    "rPr" => {
                        let mut look = Look::default();
                        let named = self.properties("rPr", &mut look)?;
                        let named = named
                            .map(|name| self.styles.whole(Some(&name)))
                            .unwrap_or_default();
                        letters = Some(look.over(named));
                    }
                    "t" => {
                        in_text = true;
                        size = size.max(look.size.or(base.size).unwrap_or(USUAL_SIZE));
                    }
                    "tab" | "ptab" => push(row, "\t", bold, italic),
                    "br" | "cr" => rows.push(Vec::new()),
                    "noBreakHyphen" => push(row, "-", bold, italic),
                    "txbxContent" => boxes.extend(self.container("txbxContent", depth + 1)?),
                    "Fallback" | "moveFrom" | "sdtPr" => self.skip(&tag)?,
                    _ => {}
                },
                Event::Text(text) if in_text => push(row, &text.xml10_content(), bold, italic),
                Event::CData(text) if in_text => push(row, &text.xml10_content(), bold, italic),
                Event::GeneralRef(name) if in_text => {
                    let known =
                        name.resolve_char_ref()
                            .ok()
                            .flatten()
                            .or(match &*name.xml10_content() {
                                "amp" => Some('&'),
                                "lt" => Some('<'),
                                "gt" => Some('>'),
                                "quot" => Some('"'),
                                "apos" => Some('\''),
                                _ => None,
                            });
                    push(
                        row,
                        known.unwrap_or(' ').encode_utf8(&mut [0; 4]),
                        bold,
                        italic,
                    );
                }
                Event::End(tag) => match tag.local_name().as_ref() {
                    "t" => in_text = false,
                    "r" => letters = None,
                    "p" => break,
                    _ => {}
                },
                _ => {}
            }
        }
        let look = own
            .over(self.styles.whole(style.as_deref()))
            .over(self.styles.usual.clone());
        Ok((self.lines_of(rows, &look, size)?, boxes))
    }

    /// Turns the rows of a paragraph into lines.
    fn lines_of(
        &mut self,
        rows: Vec<Vec<Span>>,
        look: &Look,
        size: f32,
    ) -> Result<Vec<Line>, ImportError> {
        let mut lines = Vec::new();
        let height = size.max(1.0) * 1.2;
        let mut above = (self.after + look.before.unwrap_or(0.0)) / height + 1.0;
        for mut spans in rows {
            tidy(&mut spans);
            let bullet = take_bullet(&mut spans);
            if spans.is_empty() {
                above += 1.0;
                continue;
            }
            *self.lines_left = self.lines_left.checked_sub(1).ok_or(ImportError::TooLong)?;
            lines.push(Line {
                page: 0,
                block: 0,
                x: look.left.unwrap_or(0.0),
                size,
                above,
                spans,
                bullet: bullet || (lines.is_empty() && look.listed.unwrap_or(false)),
                heading: look.heading.unwrap_or(false),
                furniture: false,
            });
            above = 1.0;
        }
        self.after = if lines.is_empty() {
            // An empty paragraph is the space that many people use between two parts.
            self.after + USUAL_SIZE * 1.2
        } else {
            look.after.unwrap_or(0.0)
        };
        Ok(lines)
    }

    /// Reads the properties of a paragraph or of letters, and tells the name of the style.
    fn properties(&mut self, end: &str, look: &mut Look) -> Result<Option<String>, ImportError> {
        let mut style = None;
        loop {
            match self.next()? {
                Event::Eof => return Ok(style),
                Event::End(tag) if tag.local_name().as_ref() == end => return Ok(style),
                Event::Start(tag) => match tag.local_name().as_ref() {
                    "pStyle" | "rStyle" => style = value(&tag, "val"),
                    // Those of the sign at the end of the paragraph, and what the paragraph was before a change.
                    "rPr" | "pPrChange" | "rPrChange" => self.skip(&tag)?,
                    name => look.take(name, &tag),
                },
                _ => {}
            }
        }
    }
}

/// Whether the cells of a row belong together: all have one line, or the first one has only dates.
fn is_one_line(row: &[Vec<Block>]) -> bool {
    let count = |cell: &Vec<Block>| cell.iter().map(Vec::len).sum::<usize>();
    if row.len() < 2 {
        return false;
    }
    let first_is_dates = row[0].iter().flatten().all(|line| {
        let text = line.text();
        [Language::Es, Language::En].iter().any(|language| {
            dates::find(&text, *language).is_some_and(|period| period.at.len() * 2 > text.len())
        })
    });
    row.iter().all(|cell| count(cell) == 1) || (first_is_dates && count(&row[0]) == 1)
}

/// Joins the first lines of all cells with wide gaps, and leaves the other lines below.
fn one_line(row: Vec<Vec<Block>>) -> Block {
    let mut lines = row
        .into_iter()
        .map(|cell| cell.into_iter().flatten().collect::<Block>());
    let mut joined = lines.next().unwrap_or_default();
    let mut below = Block::new();
    for cell in lines {
        let mut cell = cell.into_iter();
        if let (Some(first), Some(next)) = (joined.first_mut(), cell.next()) {
            push(&mut first.spans, "\t", false, false);
            for span in next
                .spans
                .iter()
                .filter(|span| has_letters(&span.text) || !span.text.is_empty())
            {
                push(&mut first.spans, &span.text, span.bold, span.italic);
            }
        }
        below.extend(cell);
    }
    joined.extend(below);
    joined
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use zip::write::SimpleFileOptions;

    use super::*;

    fn file(parts: &[(&str, &str)]) -> Vec<u8> {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, content) in parts {
            writer
                .start_file(*name, SimpleFileOptions::default())
                .expect("a part");
            writer.write_all(content.as_bytes()).expect("its content");
        }
        writer.finish().expect("an archive").into_inner()
    }

    fn body(content: &str) -> Vec<u8> {
        file(&[(
            "word/document.xml",
            &format!("<w:document><w:body>{content}</w:body></w:document>"),
        )])
    }

    fn paragraph(text: &str) -> String {
        format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>")
    }

    fn texts(bytes: &[u8]) -> Vec<String> {
        read(bytes)
            .expect("a document")
            .lines
            .iter()
            .map(Line::text)
            .collect()
    }

    #[test]
    fn tabs_breaks_links_and_signs_are_kept() {
        let bytes = body(
            "<w:p><w:hyperlink><w:r><w:t>Hotel</w:t></w:r></w:hyperlink><w:r><w:t xml:space=\"preserve\"> A &amp; B</w:t>\
             <w:tab/><w:t>2020</w:t><w:br/><w:t>Front desk</w:t></w:r></w:p>",
        );
        assert_eq!(texts(&bytes), ["Hotel A & B\t2020", "Front desk"]);
    }

    #[test]
    fn deleted_text_and_the_copy_for_old_programs_are_left_out() {
        let shape = |text: &str| format!("<w:txbxContent>{}</w:txbxContent>", paragraph(text));
        let bytes = body(&format!(
            "<w:p><w:r><mc:AlternateContent><mc:Choice>{}</mc:Choice><mc:Fallback>{}</mc:Fallback>\
             </mc:AlternateContent><w:t>Hotel</w:t></w:r><w:del><w:r><w:delText>Old</w:delText></w:r></w:del></w:p>",
            shape("Skills"),
            shape("Skills")
        ));
        assert_eq!(texts(&bytes), ["Hotel", "Skills"]);
    }

    #[test]
    fn a_cell_is_a_block_and_a_date_beside_a_job_is_one_line() {
        let cell = |content: &str| format!("<w:tc>{content}</w:tc>");
        let two = format!(
            "<w:tbl><w:tr>{}{}</w:tr></w:tbl>",
            cell(&(paragraph("Skills") + &paragraph("Opera PMS"))),
            cell(&(paragraph("Jobs") + &paragraph("Hotel Mirador")))
        );
        let sheet = read(&body(&two)).expect("a document");
        let blocks: Vec<usize> = sheet.lines.iter().map(|line| line.block).collect();
        assert_eq!(blocks, [0, 0, 1, 1]);

        let row = |dates: &str, job: &str| {
            format!(
                "<w:tr>{}{}</w:tr>",
                cell(&paragraph(dates)),
                cell(&(paragraph(job) + &paragraph("Front desk")))
            )
        };
        let dated = format!(
            "{}<w:tbl>{}{}</w:tbl>",
            paragraph("Jobs"),
            row("2020 - 2022", "Hotel Mirador"),
            row("2018 - 2020", "Hotel Jacaranda")
        );
        let sheet = read(&body(&dated)).expect("a document");
        assert!(sheet.lines.iter().all(|line| line.block == 0));
        assert_eq!(sheet.lines[1].text(), "2020 - 2022\tHotel Mirador");
        assert_eq!(sheet.lines[2].text(), "Front desk");
    }

    #[test]
    fn a_look_comes_from_the_styles() {
        let styles = "<w:styles>\
            <w:style w:type=\"paragraph\" w:styleId=\"Base\"><w:rPr><w:b/><w:sz w:val=\"28\"/></w:rPr></w:style>\
            <w:style w:type=\"paragraph\" w:styleId=\"Two\"><w:name w:val=\"heading 2\"/><w:basedOn w:val=\"Base\"/></w:style>\
            <w:style w:type=\"paragraph\" w:styleId=\"Item\"><w:pPr><w:numPr><w:numId w:val=\"3\"/></w:numPr></w:pPr></w:style>\
            </w:styles>";
        let styled = |style: &str, text: &str| {
            format!(
                "<w:p><w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"
            )
        };
        let document = format!(
            "<w:document><w:body>{}{}</w:body></w:document>",
            styled("Two", "Jobs"),
            styled("Item", "Closed the desk")
        );
        let sheet = read(&file(&[
            ("word/styles.xml", styles),
            ("word/document.xml", &document),
        ]))
        .expect("a document");
        let (title, item) = (&sheet.lines[0], &sheet.lines[1]);
        assert!(title.heading && title.bold() && !title.bullet);
        assert!((title.size - 14.0).abs() < 0.01);
        assert!(item.bullet && !item.heading && !item.bold());
    }

    #[test]
    fn a_hostile_file_ends_in_an_error() {
        let deep = "<w:tbl><w:tr><w:tc>".repeat(200);
        assert_eq!(read(&body(&deep)), Err(ImportError::TooLarge));
        assert_eq!(read(&body("")), Err(ImportError::NoText));
        assert_eq!(
            read(&file(&[("xl/workbook.xml", "")])),
            Err(ImportError::Unsupported)
        );
        assert_eq!(read(b"PK\x03\x04 broken"), Err(ImportError::Damaged));
        let limit = usize::try_from(BYTES).expect("a limit");
        assert_eq!(read(&body(&" ".repeat(limit))), Err(ImportError::TooLarge));
    }

    #[test]
    fn many_headers_share_the_limits_of_one_file() {
        let with_headers = |header: &str| {
            let names: Vec<String> = (0..4).map(|one| format!("word/header{one}.xml")).collect();
            let document = format!(
                "<w:document><w:body>{}</w:body></w:document>",
                paragraph("Hotel")
            );
            let mut parts = vec![("word/document.xml", document.as_str())];
            parts.extend(names.iter().map(|name| (name.as_str(), header)));
            read(&file(&parts))
        };
        let lines = paragraph("a").repeat(LINES / 3);
        assert_eq!(with_headers(&lines), Err(ImportError::TooLong));
        let bytes = " ".repeat(usize::try_from(BYTES / 3).expect("a limit"));
        assert_eq!(with_headers(&bytes), Err(ImportError::TooLarge));
    }
}
