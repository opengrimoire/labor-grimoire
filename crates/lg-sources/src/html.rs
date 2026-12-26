//! The text of HTML that comes from a site. Nothing of it runs, and nothing is drawn.
//!
//! It reads the marks one after another and builds no tree, so a page with a million open marks takes no more time than
//! another page of its size. A mark with very many attributes does take more, so there is a longest time.

use std::cell::RefCell;
use std::ops::Range;
use std::time::{Duration, Instant};

use html5ever::TokenizerResult;
use html5ever::tendril::StrTendril;
use html5ever::tokenizer::states::RawKind;
use html5ever::tokenizer::{
    BufferQueue, Tag, TagKind, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts,
};

/// The longest time for one text. The largest page that the app takes needs a small part of it.
const LONGEST: Duration = Duration::from_secs(5);

/// Bytes that are read between two looks at the clock.
const PIECE: usize = 16 * 1_024;

/// Letters of a part that can be a whole posting. Less is a title or a message of the page.
pub(crate) const ENOUGH: usize = 300;

/// Parts of a page that can hold the posting. More is a list.
const MOST_PARTS: usize = 20;

/// Pieces of data for search engines that are read.
const MOST_DATA: usize = 50;

/// How far the name of the letters can be from the start of a page.
const HEAD: usize = 1_024;

/// They hold no text of the page, or a text that a person writes.
const SILENT: [&str; 23] = [
    "aside", "audio", "button", "canvas", "datalist", "footer", "iframe", "meter", "nav",
    "noembed", "noframes", "noscript", "object", "progress", "script", "select", "style", "svg",
    "template", "textarea", "title", "video", "xmp",
];

const SILENT_ROLES: [&str; 7] = [
    "combobox",
    "complementary",
    "contentinfo",
    "listbox",
    "navigation",
    "search",
    "textbox",
];

/// They start on their own line.
const BLOCKS: [&str; 20] = [
    "address",
    "article",
    "blockquote",
    "body",
    "dd",
    "details",
    "div",
    "dl",
    "dt",
    "fieldset",
    "figure",
    "form",
    "header",
    "hr",
    "li",
    "main",
    "pre",
    "summary",
    "tr",
    "legend",
];

/// They have an empty line around them.
const APART: [&str; 11] = [
    "h1", "h2", "h3", "h4", "h5", "h6", "ol", "p", "section", "table", "ul",
];

/// They have no end, so they hold nothing.
const EMPTY: [&str; 14] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

/// Marks that show that a text is still HTML. Some sites write the marks of a posting twice.
const USUAL: [&str; 14] = [
    "b", "br", "div", "h1", "h2", "h3", "h4", "h5", "h6", "li", "p", "span", "strong", "ul",
];

/// A page with what can say something about its job.
#[derive(Debug, Default)]
pub(crate) struct Page {
    /// The language that the page says that it has.
    pub language: String,
    /// The first title that a person sees.
    pub heading: String,
    /// The data for search engines.
    pub data: Vec<String>,
    /// The text of the part with the job, or of the whole page when no part has enough.
    pub text: String,
    /// Whether the page asks for a password.
    pub asks_password: bool,
}

/// The text as lines, with the space between them as a page has it.
#[derive(Default)]
struct Lines {
    lines: Vec<String>,
    line: String,
    mark: &'static str,
}

impl Lines {
    fn write(&mut self, text: &str) {
        for sign in text.chars() {
            if !sign.is_whitespace() {
                self.line.push(sign);
            } else if !self.line.ends_with([' ', '\t']) {
                self.line.push(' ');
            }
        }
    }

    /// Separates two cells of a row.
    fn separate(&mut self) {
        let kept = self.line.trim_end().len();
        if kept > 0 {
            self.line.truncate(kept);
            self.line.push('\t');
        }
    }

    fn end(&mut self) {
        let line = self.line.trim();
        if !line.is_empty() {
            self.lines.push(format!("{}{line}", self.mark));
            self.mark = "";
        }
        self.line.clear();
    }

    /// Starts an item of a list.
    fn item(&mut self) {
        self.end();
        self.mark = "- ";
    }

    /// Leaves one empty line.
    fn rest(&mut self) {
        self.end();
        if self.lines.last().is_some_and(|line| !line.is_empty()) {
            self.lines.push(String::new());
        }
    }

    fn text(&self, lines: Range<usize>) -> String {
        self.lines[lines].join("\n").trim().to_owned()
    }
}

/// A mark that is open, and how many of the same name are open inside it.
struct Open {
    name: String,
    /// Lists that are open inside it.
    lists: usize,
    count: usize,
}

impl Open {
    fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            lists: 0,
            count: 1,
        }
    }

    /// Follows a mark, and tells whether it closes this one.
    fn is_closed_by(&mut self, name: &str, kind: TagKind) -> bool {
        if self.name == name {
            match kind {
                TagKind::StartTag => self.count += 1,
                TagKind::EndTag => self.count -= 1,
            }
        }
        self.count == 0
    }

    /// Whether a mark ends this one without closing it. A page does not have to close a paragraph or an item of a list.
    fn is_left_by(&mut self, name: &str, kind: TagKind) -> bool {
        let is_start = kind == TagKind::StartTag;
        match self.name.as_str() {
            "p" => (is_start || name != "p") && (APART.contains(&name) || BLOCKS.contains(&name)),
            "li" if matches!(name, "ul" | "ol") => {
                if is_start {
                    self.lists += 1;
                    return false;
                }
                // The end of the list around it.
                let is_around = self.lists == 0;
                self.lists = self.lists.saturating_sub(1);
                is_around
            }
            "li" => is_start && name == "li" && self.lists == 0,
            _ => false,
        }
    }
}

/// A part of the page that can hold the posting.
struct Part {
    open: Option<Open>,
    /// Whether the page says that this part is a job.
    is_posting: bool,
    lines: Range<usize>,
}

#[derive(Default)]
struct State {
    page: Page,
    lines: Lines,
    parts: Vec<Part>,
    silent: Option<Open>,
    /// The text of the first title, while it is open and after it.
    title: Option<(Open, String)>,
    is_data: bool,
}

/// Gets the marks of the page in their order.
#[derive(Default)]
struct Reader(RefCell<State>);

fn attribute<'tag>(tag: &'tag Tag, name: &str) -> Option<&'tag str> {
    tag.attrs
        .iter()
        .find(|one| &*one.name.local == name)
        .map(|one| &*one.value)
}

fn is_silent(tag: &Tag) -> bool {
    let name = &*tag.name;
    // A button is an action, but a button that opens a part of the page is the title of that part.
    if name == "button" && attribute(tag, "aria-expanded").is_some() {
        return false;
    }
    SILENT.contains(&name)
        || attribute(tag, "hidden").is_some()
        || attribute(tag, "aria-hidden") == Some("true")
        || attribute(tag, "role").is_some_and(|role| SILENT_ROLES.contains(&role))
        || attribute(tag, "contenteditable").is_some_and(|value| value != "false")
        || attribute(tag, "style").is_some_and(|style| {
            let style: String = style.split_whitespace().collect();
            style.to_ascii_lowercase().contains("display:none")
        })
}

impl State {
    fn write(&mut self, text: &str) {
        if self.silent.is_some() {
            return;
        }
        self.lines.write(text);
        if let Some((open, title)) = &mut self.title
            && open.count > 0
        {
            title.push_str(text);
        }
    }

    /// Puts the space of a mark, before it or after it.
    fn shape(&mut self, name: &str, kind: TagKind) {
        let is_start = kind == TagKind::StartTag;
        match name {
            "br" => self.lines.end(),
            "li" if is_start => self.lines.item(),
            "td" | "th" if is_start => self.lines.separate(),
            _ if APART.contains(&name) => self.lines.rest(),
            _ if BLOCKS.contains(&name) => self.lines.end(),
            _ => {}
        }
    }

    fn start(&mut self, tag: &Tag) {
        let name = &*tag.name;
        if name == "html" {
            attribute(tag, "lang")
                .unwrap_or_default()
                .clone_into(&mut self.page.language);
        }
        if name == "input" && attribute(tag, "type").is_some_and(|kind| kind == "password") {
            self.page.asks_password = true;
        }
        if name == "script" {
            self.is_data = attribute(tag, "type")
                .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("application/ld+json"))
                && self.page.data.len() < MOST_DATA;
            if self.is_data {
                self.page.data.push(String::new());
            }
        }
        let is_empty = EMPTY.contains(&name) || (name == "svg" && tag.self_closing);
        if !is_empty && is_silent(tag) {
            self.silent = Some(Open::new(name));
            return;
        }
        self.shape(name, TagKind::StartTag);
        if name == "h1"
            && self
                .title
                .as_ref()
                .is_none_or(|(_, title)| title.trim().is_empty())
        {
            self.title = Some((Open::new(name), String::new()));
        }
        let is_posting =
            attribute(tag, "itemtype").is_some_and(|kind| kind.ends_with("/JobPosting"));
        let is_main = matches!(name, "main" | "article") || attribute(tag, "role") == Some("main");
        if !is_empty && (is_posting || is_main) && self.parts.len() < MOST_PARTS {
            self.lines.end();
            let start = self.lines.lines.len();
            self.parts.push(Part {
                open: Some(Open::new(name)),
                is_posting,
                lines: start..start,
            });
        }
    }

    fn tag(&mut self, tag: &Tag) {
        let name = &*tag.name;
        if let Some(silent) = &mut self.silent {
            let is_left = silent.is_left_by(name, tag.kind);
            if is_left || silent.is_closed_by(name, tag.kind) {
                self.silent = None;
                self.is_data = false;
            }
            if !is_left {
                return;
            }
        }
        // The part and the title do not count the mark that opens them.
        for part in &mut self.parts {
            if part
                .open
                .as_mut()
                .is_some_and(|open| open.is_closed_by(name, tag.kind))
            {
                part.open = None;
                self.lines.end();
                part.lines.end = self.lines.lines.len();
            }
        }
        if let Some((open, _)) = &mut self.title
            && open.count > 0
        {
            open.is_closed_by(name, tag.kind);
        }
        match tag.kind {
            TagKind::StartTag => self.start(tag),
            TagKind::EndTag => self.shape(name, tag.kind),
        }
    }

    fn page(mut self) -> Page {
        self.lines.end();
        let all = self.lines.lines.len();
        let longest = |is_posting| {
            self.parts
                .iter()
                .filter(|part| part.is_posting == is_posting)
                .map(|part| {
                    let end = if part.open.is_some() {
                        all
                    } else {
                        part.lines.end
                    };
                    self.lines.text(part.lines.start..end)
                })
                .max_by_key(String::len)
                .filter(|text| text.chars().count() >= ENOUGH)
        };
        let text = longest(true)
            .or_else(|| longest(false))
            .unwrap_or_else(|| self.lines.text(0..all));
        let title = self.title.map(|(_, title)| title).unwrap_or_default();
        Page {
            heading: one_line(&title),
            text,
            ..self.page
        }
    }
}

impl TokenSink for Reader {
    type Handle = ();

    fn process_token(&self, token: Token, _line: u64) -> TokenSinkResult<()> {
        let mut state = self.0.borrow_mut();
        match token {
            Token::CharacterTokens(text) => {
                if state.is_data {
                    if let Some(data) = state.page.data.last_mut() {
                        data.push_str(&text);
                    }
                } else {
                    state.write(&text);
                }
            }
            Token::TagToken(tag) => {
                state.tag(&tag);
                if tag.kind == TagKind::StartTag {
                    // The reader has to know in which marks another mark is only text.
                    return match &*tag.name {
                        "script" => TokenSinkResult::RawData(RawKind::ScriptData),
                        "style" | "iframe" | "noembed" | "noframes" | "xmp" => {
                            TokenSinkResult::RawData(RawKind::Rawtext)
                        }
                        "textarea" | "title" => TokenSinkResult::RawData(RawKind::Rcdata),
                        _ => TokenSinkResult::Continue,
                    };
                }
            }
            _ => {}
        }
        TokenSinkResult::Continue
    }
}

/// Reads a page. Nothing when it takes too long.
pub(crate) fn page(html: &str) -> Option<Page> {
    Some(read(html, LONGEST)?.page())
}

fn read(html: &str, longest: Duration) -> Option<State> {
    let start = Instant::now();
    let reader = Tokenizer::new(Reader::default(), TokenizerOpts::default());
    let input = BufferQueue::default();
    let mut rest = html;
    while !rest.is_empty() {
        if start.elapsed() > longest {
            return None;
        }
        let (piece, after) = rest.split_at(rest.ceil_char_boundary(PIECE));
        rest = after;
        input.push_back(StrTendril::from(piece));
        // The reader stops at some marks, such as the end of a script, and wants to be called again.
        while !matches!(reader.feed(&input), TokenizerResult::Done) {}
    }
    reader.end();
    Some(reader.sink.0.into_inner())
}

/// The words of a text in one line.
pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether a text still has the usual marks of HTML.
fn has_marks(text: &str) -> bool {
    text.split('<').skip(1).any(|rest| {
        let rest = rest.strip_prefix('/').unwrap_or(rest);
        let name = rest
            .find(|sign: char| !sign.is_ascii_alphanumeric())
            .map_or(rest, |end| &rest[..end]);
        rest.contains('>') && USUAL.contains(&name.to_ascii_lowercase().as_str())
    })
}

/// The text of a piece of HTML that a site gives as data.
pub(crate) fn text(html: &str) -> String {
    let once = whole(html);
    if has_marks(&once) { whole(&once) } else { once }
}

/// All the text. A piece that takes too long gives none, as a piece without words.
fn whole(html: &str) -> String {
    let Some(mut state) = read(html, LONGEST) else {
        return String::new();
    };
    state.lines.end();
    state.lines.text(0..state.lines.lines.len())
}

/// Reads the bytes of a page with the letters that its site says. Nothing when the app does not know those letters.
pub(crate) fn letters(bytes: &[u8], charset: Option<&str>) -> Option<String> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let said = charset.map(str::to_owned).or_else(|| charset_of(bytes));
    match said.as_deref() {
        Some("utf-8" | "utf8") => Some(String::from_utf8_lossy(bytes).into_owned()),
        // A browser reads all of them as the last one.
        Some("iso-8859-1" | "latin1" | "us-ascii" | "ascii" | "windows-1252" | "cp1252") => {
            Some(bytes.iter().copied().map(western).collect())
        }
        Some(_) => None,
        None => Some(std::str::from_utf8(bytes).map_or_else(
            |_| bytes.iter().copied().map(western).collect(),
            str::to_owned,
        )),
    }
}

/// The name of the letters that a page says at its start.
fn charset_of(bytes: &[u8]) -> Option<String> {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(HEAD)]).to_ascii_lowercase();
    let (_, rest) = head.split_once("charset=")?;
    let rest = rest.trim_start_matches(['"', '\'']);
    let end =
        rest.find(|sign: char| !(sign.is_ascii_alphanumeric() || matches!(sign, '-' | '_')))?;
    (end > 0).then(|| rest[..end].to_owned())
}

/// One letter of windows-1252, the usual set of old western pages.
fn western(byte: u8) -> char {
    /// The letters from 0x80 to 0x9F. The others are the same as in Unicode.
    const SPECIAL: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    match byte {
        0x80..=0x9F => SPECIAL[usize::from(byte - 0x80)],
        _ => char::from(byte),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_posting_keeps_its_lines_and_its_lists() {
        let html = "<h2>What you do</h2><p>You bake\n bread &amp; cakes.<br>Every day.</p>\
            <ul><li><p>Two years</p></li><li>Food handling</ul>\
            <table><tr><th>Days</th><td>Monday to Friday</td></tr></table>";
        assert_eq!(
            text(html),
            "What you do\n\nYou bake bread & cakes.\nEvery day.\n\n- Two years\n\n- Food handling\n\nDays\tMonday to Friday"
        );
    }

    #[test]
    fn a_hidden_part_that_the_page_does_not_close_ends_where_it_should() {
        assert_eq!(text("<p hidden>no<b>no</b><p>Seen"), "Seen");
        assert_eq!(text("<div><p hidden>no</div>Seen"), "Seen");
        assert_eq!(
            text("<ul><li hidden>no<ul><li>no<li>no</ul><li>Seen</ul>"),
            "- Seen"
        );
        assert_eq!(text("<ul><li hidden>no</ul><p>Seen</p>"), "Seen");
    }

    #[test]
    fn marks_that_were_written_twice_are_read_twice() {
        assert_eq!(
            text("&lt;p&gt;Bread&lt;/p&gt;&lt;p&gt;Cakes&lt;/p&gt;"),
            "Bread\n\nCakes"
        );
        assert_eq!(
            text("Less than 5 &lt; 10, and a &lt;b sign"),
            "Less than 5 < 10, and a <b sign"
        );
    }

    #[test]
    fn a_hidden_or_foreign_part_gives_no_text() {
        let html = "<p>Seen</p><script>if (a < b) alert('<p>no</p>')</script><style>p{}</style>\
            <div hidden>no<div>no</div>no</div><div style='Display : none'>no</div><nav>no</nav>\
            <span aria-hidden=true>no</span><select><option>no</select><textarea><p>no</textarea>\
            <button>no</button><button aria-expanded=false>Benefits</button><svg/><p>End</p>";
        assert_eq!(text(html), "Seen\n\nBenefits\n\nEnd");
    }

    #[test]
    fn a_page_gives_the_part_with_the_job() {
        let long = "You bake bread. ".repeat(30);
        let html = format!(
            "<!doctype html><html lang='es-MX'><title>Site</title><h1> </h1><h1>Baker\n<b>at night</b></h1>\
             <p>Cookies</p><main><p>{long}</p></main><article>{long}{long}</article><p>Other jobs</p>\
             <script type='application/ld+json'>{{\"a\": \"</p>\"}}</script><script>x</script>"
        );
        let page = page(&html).expect("a page");
        assert_eq!(page.language, "es-MX");
        assert_eq!(page.heading, "Baker at night");
        assert_eq!(page.text, format!("{long}{long}").trim());
        assert_eq!(page.data, ["{\"a\": \"</p>\"}"]);
        assert!(!page.asks_password);
        let html = format!(
            "<main>{long}{long}</main><div itemtype='https://schema.org/JobPosting'><div>a</div>{long}"
        );
        let page = super::page(&html).expect("a page");
        assert_eq!(page.text, format!("a\n{long}").trim());
    }

    #[test]
    fn a_page_without_a_part_gives_all_its_text() {
        let page = page("<main>Short</main><p>Text<input type=password>").expect("a page");
        assert_eq!(page.text, "Short\n\nText");
        assert!(page.asks_password);
    }

    #[test]
    fn a_page_made_to_be_slow_is_not() {
        let start = std::time::Instant::now();
        for piece in [
            "<div>",
            "<b>",
            "<div hidden>",
            "<main>",
            "<table><td>",
            "&lt;p",
            "<",
            "<!--",
        ] {
            page(&piece.repeat(400_000 / piece.len()));
            text(&piece.repeat(400_000 / piece.len()));
        }
        assert!(start.elapsed().as_secs() < 30, "{:?}", start.elapsed());
    }

    #[test]
    fn a_mark_with_attributes_without_end_is_left() {
        let attributes: String = (0..400_000).map(|number| format!(" a{number:x}")).collect();
        let start = Instant::now();
        let hostile = format!("<p{attributes}>Baker");
        assert!(read(&hostile, Duration::from_millis(100)).is_none());
        assert!(start.elapsed() < LONGEST, "{:?}", start.elapsed());
    }

    #[test]
    fn old_letters_are_read() {
        assert_eq!(
            letters(b"Dise\xF1o \x80", Some("iso-8859-1")).as_deref(),
            Some("Diseño €")
        );
        assert_eq!(
            letters("Diseño".as_bytes(), None).as_deref(),
            Some("Diseño")
        );
        assert_eq!(letters(b"Dise\xF1o", None).as_deref(), Some("Diseño"));
        let page = b"<meta charset=\"windows-1252\"><p>A\xF1o";
        assert_eq!(
            letters(page, None).as_deref(),
            Some("<meta charset=\"windows-1252\"><p>Año")
        );
        assert_eq!(letters(b"a", Some("shift_jis")), None);
    }
}
