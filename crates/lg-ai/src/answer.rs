//! Reads the answer of a model. It is hostile text: nothing in it counts until it fits the request.

use std::ops::Range;

use lg_core::incoming::Arrangement;
use lg_core::letter::Place;
use lg_core::text::{is_invisible, words};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Deserializer, Value};
use thiserror::Error;

use crate::arranged;
use crate::request::{Request, Task};

/// The most bytes of an answer.
pub const LONGEST_ANSWER: usize = 400_000;
/// The most places where the object of the answer can begin. A real answer has a few words around it.
const MOST_STARTS: usize = 200;
/// The most letters of one proposal.
const LONGEST_TEXT: usize = 4_000;
/// The most requirements of a posting.
const MOST_QUOTES: usize = 200;

/// Why an answer cannot be used. Each one has something that the person can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum Unread {
    /// There is no text.
    #[error("the answer is empty")]
    Empty,
    /// It is longer than any real answer.
    #[error("the answer is too long")]
    TooLong,
    /// It has no object, so the person copied another part of the chat, or the model only talked.
    #[error("the answer has no part that the app can read")]
    NoObject,
    /// The object begins and does not end.
    #[error("the end of the answer is missing")]
    Unfinished,
    /// It answers another request.
    #[error("the answer belongs to another request")]
    OtherRequest,
    /// The object has other fields.
    #[error("the answer has another form")]
    WrongForm,
    /// It has the right form and proposes nothing that fits.
    #[error("the answer proposes nothing")]
    Nothing,
    /// The model says that the facts do not answer the question.
    #[error("the facts do not answer the question")]
    NotEnough,
}

/// A text that a model proposes, with the facts that it names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    /// The text, with the details of the person again.
    pub text: String,
    /// The places of its facts in the list of the request, from zero.
    pub facts: Vec<usize>,
}

/// Words of a posting that a model takes for a requirement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quote {
    /// Where they are in the posting, in bytes.
    pub place: Range<usize>,
    /// Whether the posting requires it, or only wants it.
    pub is_required: bool,
}

/// What an answer proposes. Nothing of it is in the profile, in a document or in a form yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Drafts {
    /// The lines of a file in their places, for the usual review.
    Cv(Arrangement),
    /// Requirements of a posting.
    Requirements(Vec<Quote>),
    /// Other words for facts. Each one names exactly its fact.
    Facts(Vec<Draft>),
    /// Parts of a letter.
    Letter(Vec<(Place, Draft)>),
    /// The answer to a question.
    Answer(Draft),
}

#[derive(Deserialize)]
struct FactLines {
    lines: Vec<FactLine>,
}

#[derive(Deserialize)]
struct FactLine {
    fact: usize,
    text: String,
}

#[derive(Deserialize)]
struct Parts {
    parts: Vec<PartLine>,
}

#[derive(Deserialize)]
struct PartLine {
    part: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    facts: Vec<usize>,
}

#[derive(Deserialize)]
struct Open {
    text: String,
    #[serde(default)]
    facts: Vec<usize>,
}

#[derive(Deserialize)]
struct Requirements {
    requirements: Vec<Wanted>,
}

#[derive(Deserialize)]
struct Wanted {
    quote: String,
    #[serde(default = "yes")]
    required: bool,
}

const fn yes() -> bool {
    true
}

pub(crate) fn read(answer: &str, request: &Request) -> Result<Drafts, Unread> {
    if answer.trim().is_empty() {
        return Err(Unread::Empty);
    }
    if answer.len() > LONGEST_ANSWER {
        return Err(Unread::TooLong);
    }
    // Some chats draw straight quotes as curved ones, and then the object is not one any more.
    let object = object(answer, request.code()).or_else(|error| {
        let straight = answer
            .replace(['\u{201c}', '\u{201d}', '\u{201e}'], "\"")
            .replace('\u{a0}', " ");
        object(&straight, request.code()).map_err(|_| error)
    })?;
    match request.task() {
        Task::Cv => arranged::arranged(form(object)?, request).map(Drafts::Cv),
        Task::Requirements => requirements(form(object)?, request),
        Task::Reword | Task::Translate => facts(form(object)?, request),
        Task::Letter => letter(form(object)?, request),
        Task::Answer => {
            let open: Open = form(object)?;
            // The request asks for an empty text when the facts are not enough.
            if open.text.trim().is_empty() {
                return Err(Unread::NotEnough);
            }
            let text = text(&open.text, request).ok_or(Unread::Nothing)?;
            Ok(Drafts::Answer(Draft {
                text,
                facts: named(&open.facts, request)?,
            }))
        }
    }
}

fn form<T: DeserializeOwned>(object: Value) -> Result<T, Unread> {
    serde_json::from_value(object).map_err(|_| Unread::WrongForm)
}

/// The last object of this request. A chat can repeat the form of the request before its answer.
fn object(answer: &str, code: &str) -> Result<Value, Unread> {
    let mut found = None;
    let mut problem = Unread::NoObject;
    let mut end = 0;
    let starts = answer.match_indices('{').map(|(start, _)| start);
    for start in starts.take(MOST_STARTS) {
        // What is inside of an object that was read is a part of it.
        if start < end {
            continue;
        }
        let mut objects = Deserializer::from_str(&answer[start..]).into_iter::<Value>();
        match objects.next() {
            Some(Ok(object)) => {
                end = start + objects.byte_offset();
                match object.get("request") {
                    Some(name) if name == code => found = Some(object),
                    Some(_) => problem = Unread::OtherRequest,
                    None if problem == Unread::NoObject => problem = Unread::WrongForm,
                    None => {}
                }
            }
            Some(Err(error)) if error.is_eof() && problem == Unread::NoObject => {
                problem = Unread::Unfinished
            }
            _ => {}
        }
    }
    found.ok_or(problem)
}

/// A text of the answer with the real details, or nothing when it is empty, longer than any real one, or has a mark that
/// the request did not have.
pub(crate) fn text(text: &str, request: &Request) -> Option<String> {
    let clean: String = text
        .trim()
        .chars()
        .filter(|sign| !is_unseen(*sign))
        .collect();
    if request.hidden().has_unknown_mark(&clean) {
        return None;
    }
    let real = request.hidden().restore(&clean);
    (!real.is_empty() && real.chars().count() <= LONGEST_TEXT).then_some(real)
}

/// Signs that change how a text looks and that nobody sees.
fn is_unseen(sign: char) -> bool {
    (sign.is_control() && sign != '\n')
        || is_invisible(sign)
        || matches!(sign, '\u{fe00}'..='\u{fe0f}' | '\u{e0100}'..='\u{e01ef}')
}

/// The facts that a text names, from zero. A number that the request did not have means that the model made it up.
fn named(numbers: &[usize], request: &Request) -> Result<Vec<usize>, Unread> {
    let mut places = Vec::new();
    for number in numbers {
        if *number == 0 || *number > request.facts() {
            return Err(Unread::WrongForm);
        }
        if !places.contains(&(number - 1)) {
            places.push(number - 1);
        }
    }
    Ok(places)
}

fn facts(answer: FactLines, request: &Request) -> Result<Drafts, Unread> {
    let mut drafts: Vec<Draft> = Vec::new();
    for line in answer.lines {
        let facts = named(&[line.fact], request)?;
        // The first text of a fact counts.
        let is_known = drafts.iter().any(|draft| draft.facts == facts);
        if let Some(text) = text(&line.text, request)
            && !is_known
        {
            // A wording of a fact is one line.
            let text = text.split_whitespace().collect::<Vec<&str>>().join(" ");
            drafts.push(Draft { text, facts });
        }
    }
    some(drafts).map(Drafts::Facts)
}

fn letter(answer: Parts, request: &Request) -> Result<Drafts, Unread> {
    let mut parts: Vec<(Place, Draft)> = Vec::new();
    for part in answer.parts {
        // Any other part is only for the person: why this company, and the words with a name.
        let place = match part.part.as_str() {
            "opening" => Place::Opening,
            "lead" => Place::Lead,
            "closing" => Place::Closing,
            _ => continue,
        };
        let is_known = parts.iter().any(|(known, _)| *known == place);
        if let Some(text) = text(&part.text, request)
            && !is_known
        {
            parts.push((
                place,
                Draft {
                    text,
                    facts: named(&part.facts, request)?,
                },
            ));
        }
    }
    some(parts).map(Drafts::Letter)
}

fn requirements(answer: Requirements, request: &Request) -> Result<Drafts, Unread> {
    let posting = request.source().first().map_or("", String::as_str);
    let places = Places::of(posting);
    let mut quotes: Vec<Quote> = Vec::new();
    for wanted in answer.requirements.iter().take(MOST_QUOTES) {
        let found = text(&wanted.quote, request).and_then(|quote| places.find(&quote));
        // Words that the posting does not have are not a requirement of it.
        let Some(place) = found else { continue };
        let is_known = quotes
            .iter()
            .any(|quote| quote.place.start < place.end && place.start < quote.place.end);
        if !is_known {
            quotes.push(Quote {
                place,
                is_required: wanted.required,
            });
        }
    }
    quotes.sort_by_key(|quote| quote.place.start);
    some(quotes).map(Drafts::Requirements)
}

fn some<T>(list: Vec<T>) -> Result<Vec<T>, Unread> {
    if list.is_empty() {
        Err(Unread::Nothing)
    } else {
        Ok(list)
    }
}

/// The words of a text that an answer has to quote.
pub(crate) struct Places {
    words: Vec<(String, Range<usize>)>,
}

impl Places {
    pub(crate) fn of(text: &str) -> Self {
        Self {
            words: words(text)
                .into_iter()
                .map(|word| (word.plain, word.place))
                .collect(),
        }
    }

    /// Where the same words are, one after the other. Capitals, accents and signs can differ.
    pub(crate) fn find(&self, quote: &str) -> Option<Range<usize>> {
        let quote: Vec<String> = words(quote).into_iter().map(|word| word.plain).collect();
        if quote.is_empty() {
            return None;
        }
        let mut windows = self.words.windows(quote.len());
        let found = windows.find(|window| {
            window
                .iter()
                .zip(&quote)
                .all(|((word, _), wanted)| word == wanted)
        })?;
        Some(found.first()?.1.start..found.last()?.1.end)
    }
}

#[cfg(test)]
mod tests {
    use lg_core::language::Language;
    use lg_core::profile::Person;
    use proptest::prelude::*;

    use super::*;
    use crate::request::{Input, Job, Languages};
    use crate::{Hidden, Known, Source};

    const POSTING: &str =
        "Buscamos auxiliar contable.\n- Experiencia de 2 años en conciliaciones\n- Deseable: Excel";
    const LANGUAGES: Languages = Languages {
        request: Language::Es,
        answer: Language::Es,
    };

    fn ana() -> Hidden {
        Hidden::of(&Person {
            name: "Ana Robles".into(),
            email: "ana@example.com".into(),
            ..Person::default()
        })
    }

    fn facts() -> Vec<Known> {
        ["Concilié 40 cuentas al mes", "Usé Excel en ana@example.com"]
            .iter()
            .enumerate()
            .map(|(id, said)| Known {
                id: format!("fact-{id}"),
                said: (*said).into(),
                source: Source {
                    texts: vec![(*said).into()],
                    entry: None,
                },
            })
            .collect()
    }

    fn job() -> Job<'static> {
        Job {
            title: "Auxiliar contable",
            company: "Grupo Encino",
            text: POSTING,
        }
    }

    fn letter_request() -> Request {
        Request::new("k7f2", &Input::Letter(&facts(), job()), LANGUAGES, ana())
    }

    fn reword_request() -> Request {
        Request::new("k7f2", &Input::Reword(&facts(), job()), LANGUAGES, ana())
    }

    #[test]
    fn an_answer_is_read_with_the_words_of_a_chat_around_it() {
        let answer = "¡Claro! Aquí está {tu respuesta}:\n```json\n{\"request\":\"k7f2\",\"lines\":[{\"fact\":2,\"text\":\"Usé Excel a diario\"}]}\n```\n¿Quieres otra cosa?";
        let drafts = reword_request().read(answer);
        assert_eq!(
            drafts,
            Ok(Drafts::Facts(vec![Draft {
                text: "Usé Excel a diario".into(),
                facts: vec![1]
            }]))
        );
    }

    #[test]
    fn curved_quotes_do_not_break_an_answer() {
        let answer = "{“request”:“k7f2”,“lines”:[{“fact”:1,“text”:“Concilié 40 cuentas”}]}";
        assert!(reword_request().read(answer).is_ok());
    }

    #[test]
    fn the_last_answer_counts() {
        let answer = r#"{"request":"k7f2","lines":[{"fact":1,"text":"Una"}]} mejor: {"request":"k7f2","lines":[{"fact":1,"text":"Otra"}]}"#;
        assert_eq!(
            reword_request().read(answer),
            Ok(Drafts::Facts(vec![Draft {
                text: "Otra".into(),
                facts: vec![0]
            }]))
        );
    }

    #[test]
    fn a_wrong_answer_says_what_is_wrong() {
        let request = reword_request();
        let problem = |answer: &str| request.read(answer).err();
        assert_eq!(problem("  \n"), Some(Unread::Empty));
        assert_eq!(problem("No puedo ayudar con eso."), Some(Unread::NoObject));
        assert_eq!(
            problem(r#"{"request":"k7f2","lines":[{"fact":1,"te"#),
            Some(Unread::Unfinished)
        );
        assert_eq!(
            problem(r#"{"request":"a111","lines":[]}"#),
            Some(Unread::OtherRequest)
        );
        assert_eq!(
            problem(r#"{"request":"k7f2","text":"Hola"}"#),
            Some(Unread::WrongForm)
        );
        assert_eq!(
            problem(r#"{"request":"k7f2","lines":[{"fact":9,"text":"Hola"}]}"#),
            Some(Unread::WrongForm)
        );
        assert_eq!(
            problem(r#"{"request":"k7f2","lines":[]}"#),
            Some(Unread::Nothing)
        );
        assert_eq!(
            problem(&"x".repeat(LONGEST_ANSWER + 1)),
            Some(Unread::TooLong)
        );
    }

    #[test]
    fn the_details_of_the_person_come_back() {
        let answer = r#"{"request":"k7f2","parts":[{"part":"closing","text":"Escríbame a [email 1].","facts":[]},{"part":"lead","text":"Llame al [number 7].","facts":[]}]}"#;
        let draft = Draft {
            text: "Escríbame a ana@example.com.".into(),
            facts: Vec::new(),
        };
        assert_eq!(
            letter_request().read(answer),
            Ok(Drafts::Letter(vec![(Place::Closing, draft)]))
        );
    }

    #[test]
    fn only_the_person_says_why_this_company() {
        let answer =
            r#"{"request":"k7f2","parts":[{"part":"why","text":"Siempre quise trabajar aquí."}]}"#;
        assert_eq!(letter_request().read(answer), Err(Unread::Nothing));
    }

    #[test]
    fn a_requirement_is_a_quote_of_the_posting() {
        let request = Request::new("k7f2", &Input::Requirements(POSTING), LANGUAGES, ana());
        let answer = r#"{"request":"k7f2","requirements":[{"quote":"excel","required":false},{"quote":"Experiencia de 2 años en conciliaciones"},{"quote":"Título universitario"}]}"#;
        let Ok(Drafts::Requirements(quotes)) = request.read(answer) else {
            panic!("it has two quotes")
        };
        let texts: Vec<(&str, bool)> = quotes
            .iter()
            .map(|quote| (&POSTING[quote.place.clone()], quote.is_required))
            .collect();
        assert_eq!(
            texts,
            [
                ("Experiencia de 2 años en conciliaciones", true),
                ("Excel", false)
            ]
        );
    }

    #[test]
    fn a_line_that_the_file_does_not_have_is_refused() {
        let lines = vec![
            "Auxiliar contable, Grupo Encino".to_owned(),
            "2019 a 2021".to_owned(),
        ];
        let request = Request::new("k7f2", &Input::Cv(&lines), LANGUAGES, ana());
        let answer = |line: usize| {
            format!(
                r#"{{"request":"k7f2","entries":[{{"kind":"job","role":"Auxiliar contable","organization":null,"lines":[{line},1]}}]}}"#
            )
        };
        let Ok(Drafts::Cv(arrangement)) = request.read(&answer(2)) else {
            panic!("both lines are in the file")
        };
        assert_eq!(arrangement.entries[0].lines, [0, 1]);
        assert_eq!(request.read(&answer(3)), Err(Unread::WrongForm));
        assert_eq!(request.read(&answer(0)), Err(Unread::WrongForm));
    }

    #[test]
    fn signs_that_nobody_sees_go_away() {
        let answer = "{\"request\":\"k7f2\",\"lines\":[{\"fact\":2,\"text\":\"Usé\u{202e} Ex\u{200b}cel\\u0007\"}]}";
        assert_eq!(
            reword_request().read(answer),
            Ok(Drafts::Facts(vec![Draft {
                text: "Usé Excel".into(),
                facts: vec![1]
            }]))
        );
    }

    #[test]
    fn many_open_objects_do_not_take_long() {
        assert!(reword_request().read(&"{\"a\":".repeat(60_000)).is_err());
    }

    proptest! {
        #[test]
        fn no_answer_breaks_the_reader(answer in r#"([{}\[\]",:]|"request"|"k7f2"|"lines"|"fact"|"text"|[0-9]|\PC){0,80}"#) {
            let _ = reword_request().read(&answer);
            let _ = letter_request().read(&answer);
        }
    }
}
