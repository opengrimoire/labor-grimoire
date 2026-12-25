//! The questions that Greenhouse publishes for a job. They come before the person opens the form.

use serde::Deserialize;

use crate::form::{FormError, MOST_QUESTIONS};
use crate::kind::{Input, Question};

/// The most bytes of an answer of the service.
pub const LONGEST_DATA: usize = 2 * 1024 * 1024;
/// The title that the page writes above the questions that the law of the United States asks for.
const COMPLIANCE: &str = "Voluntary Self-Identification";

/// The parts of the answer that have questions. The service can add others at any time, so nothing else is read, and
/// each part can be missing.
#[derive(Deserialize)]
struct Posting {
    questions: Option<Vec<Item>>,
    location_questions: Option<Vec<Item>>,
    compliance: Option<Vec<Group>>,
    demographic_questions: Option<Group>,
}

#[derive(Deserialize)]
struct Group {
    header: Option<String>,
    questions: Option<Vec<Item>>,
}

#[derive(Deserialize)]
struct Item {
    label: Option<String>,
    description: Option<String>,
    required: Option<bool>,
    fields: Option<Vec<Field>>,
    #[serde(rename = "type")]
    kind: Option<String>,
    answer_options: Option<Vec<Choice>>,
}

#[derive(Deserialize)]
struct Field {
    #[serde(rename = "type")]
    kind: Option<String>,
    values: Option<Vec<Choice>>,
}

#[derive(Deserialize)]
struct Choice {
    label: Option<String>,
}

/// Reads the questions of a job in the order of the page. The text is the answer of the public service for one job with
/// its questions.
///
/// # Errors
///
/// Fails if the text is too long, is not the data of a job, or has too many questions.
pub fn read(json: &str) -> Result<Vec<Question>, FormError> {
    if json.len() > LONGEST_DATA {
        return Err(FormError::Unreadable);
    }
    let posting: Posting = serde_json::from_str(json).map_err(|_| FormError::Unreadable)?;
    // Without this part it is the answer to another request, and not a form without questions.
    let Some(own) = posting.questions else {
        return Err(FormError::Unreadable);
    };
    let compliance = posting
        .compliance
        .unwrap_or_default()
        .into_iter()
        .map(|group| (COMPLIANCE.to_owned(), group.questions));
    let demographic = posting
        .demographic_questions
        .into_iter()
        .map(|group| (plain(&group.header.unwrap_or_default()), group.questions));
    let groups = [
        (String::new(), Some(own)),
        (String::new(), posting.location_questions),
    ];
    let found: Vec<Question> = groups
        .into_iter()
        .chain(compliance)
        .chain(demographic)
        .flat_map(|(section, items)| {
            items
                .unwrap_or_default()
                .into_iter()
                .filter_map(move |item| item.read(&section))
        })
        .take(MOST_QUESTIONS + 1)
        .collect();
    if found.len() > MOST_QUESTIONS {
        return Err(FormError::TooMany);
    }
    Ok(found)
}

impl Item {
    /// Gives nothing for a question that the page does not show.
    fn read(self, section: &str) -> Option<Question> {
        let (kind, choices) = match self.fields {
            // A CV can be a file or a text. The page shows the file first.
            Some(fields) => fields
                .into_iter()
                .map(|field| (field.kind.unwrap_or_default(), field.values))
                .find(|(kind, _)| kind != "input_hidden")?,
            None => (self.kind.unwrap_or_default(), self.answer_options),
        };
        Some(Question {
            section: section.to_owned(),
            label: plain(&self.label.unwrap_or_default()),
            description: plain(&self.description.unwrap_or_default()),
            options: choices
                .unwrap_or_default()
                .into_iter()
                .filter_map(|choice| choice.label)
                .map(|label| plain(&label))
                .collect(),
            input: match kind.as_str() {
                "input_file" => Input::File,
                "textarea" => Input::LongText,
                "multi_value_single_select" => Input::Choice,
                "multi_value_multi_select" => Input::Choices,
                _ => Input::Text,
            },
            is_required: self.required.unwrap_or(false),
            is_cut: false,
        })
    }
}

/// The words of a text that can have HTML. Some parts of the service write it with its signs encoded.
fn plain(text: &str) -> String {
    let text = decoded(&without_tags(&decoded(text)));
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Puts a space in the place of each tag. A sign that does not start a tag stays.
fn without_tags(text: &str) -> String {
    let mut words = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        let (before, tag) = rest.split_at(start);
        words.push_str(before);
        let is_tag =
            tag[1..].starts_with(|next: char| next.is_ascii_alphabetic() || "/!".contains(next));
        match tag.find('>') {
            Some(end) if is_tag => {
                words.push(' ');
                rest = &tag[end + 1..];
            }
            _ => {
                words.push('<');
                rest = &tag[1..];
            }
        }
    }
    words.push_str(rest);
    words
}

/// The signs that an editor of HTML encodes. The one for "&" is the last, so nothing is decoded twice.
fn decoded(text: &str) -> String {
    const SIGNS: [(&str, &str); 7] = [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&rsquo;", "’"),
        ("&nbsp;", " "),
        ("&amp;", "&"),
    ];
    SIGNS.iter().fold(text.to_owned(), |text, (sign, letter)| {
        text.replace(sign, letter)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::form::{Form, Source};
    use crate::kind::{Asks, Kind, Yours};
    use lg_core::language::Language;

    /// An invented job with every part that the service has.
    const JOB: &str = r#"{
        "id": 1, "title": "Line cook", "content": "&lt;p&gt;Cook.&lt;/p&gt;",
        "questions": [
            {"label": "First Name", "required": true, "description": null,
             "fields": [{"name": "first_name", "type": "input_text", "values": []}]},
            {"label": "Resume/CV", "required": true, "fields": [
                {"name": "resume", "type": "input_file", "values": []},
                {"name": "resume_text", "type": "textarea", "values": []}]},
            {"label": "Can you work on weekends?", "required": false,
             "description": "<p>Saturday &amp; Sunday,<br>from 8&nbsp;am</p>",
             "fields": [{"name": "question_1", "type": "multi_value_single_select",
                "values": [{"label": "Yes", "value": 1}, {"label": "No", "value": 0}]}]}],
        "location_questions": [
            {"label": "Location (City)", "required": true,
             "fields": [{"name": "location", "type": "input_text", "values": []}]},
            {"label": "Latitude", "required": true,
             "fields": [{"name": "latitude", "type": "input_hidden", "values": []}]}],
        "compliance": [
            {"type": "eeoc", "description": "&lt;h3&gt;Notice&lt;/h3&gt;", "questions": [
                {"label": "VeteranStatus", "required": false,
                 "fields": [{"name": "veteran_status", "type": "multi_value_single_select",
                    "values": [{"label": "I am not a protected veteran", "value": 1}]}]}]}],
        "demographic_questions": {"header": "About <b>you</b>", "description": "Optional", "questions": [
            {"id": 7, "label": "What is your gender?", "required": false, "type": "multi_value_multi_select",
             "answer_options": [{"id": 1, "label": "Woman", "free_form": false}, {"id": 2, "label": "Man"}]}]}
    }"#;

    #[test]
    fn every_visible_question_comes_in_the_order_of_the_page() {
        let questions = read(JOB).unwrap();
        let labels: Vec<&str> = questions.iter().map(|asked| asked.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "First Name",
                "Resume/CV",
                "Can you work on weekends?",
                "Location (City)",
                "VeteranStatus",
                "What is your gender?"
            ]
        );
        assert_eq!(questions[1].input, Input::File);
        assert_eq!(
            questions[2],
            Question {
                label: "Can you work on weekends?".to_owned(),
                description: "Saturday & Sunday, from 8 am".to_owned(),
                options: vec!["Yes".to_owned(), "No".to_owned()],
                input: Input::Choice,
                is_required: false,
                ..Question::default()
            }
        );
        assert_eq!(questions[5].section, "About you");
        assert_eq!(questions[5].options, ["Woman", "Man"]);

        let mut form = Form::default();
        form.replace(Source::Greenhouse, questions).unwrap();
        let asks: Vec<Asks> = form
            .asked(Language::En, None)
            .into_iter()
            .map(|asked| asked.asks)
            .collect();
        assert_eq!(
            asks,
            [
                Asks::Known(Kind::FirstName),
                Asks::Known(Kind::CvFile),
                Asks::Known(Kind::Schedule),
                Asks::Known(Kind::Location),
                Asks::Yours(Yours::Veteran),
                Asks::Yours(Yours::Gender),
            ]
        );
    }

    #[test]
    fn other_data_is_not_a_form() {
        for text in [
            "",
            "[]",
            "<html></html>",
            r#"{"status": 404}"#,
            r#"{"questions": 3}"#,
        ] {
            assert_eq!(read(text), Err(FormError::Unreadable), "{text}");
        }
        assert_eq!(
            read(&format!(
                r#"{{"questions": []{}}}"#,
                " ".repeat(LONGEST_DATA)
            )),
            Err(FormError::Unreadable)
        );
        let many = vec![r#"{"label": "Phone"}"#; MOST_QUESTIONS + 1].join(",");
        assert_eq!(
            read(&format!(r#"{{"questions": [{many}]}}"#)),
            Err(FormError::TooMany)
        );
        assert_eq!(read(r#"{"questions": []}"#), Ok(Vec::new()));
    }

    #[test]
    fn a_text_loses_its_tags_and_nothing_else() {
        for (text, words) in [
            (
                "&lt;p&gt;Años de experiencia&lt;/p&gt;",
                "Años de experiencia",
            ),
            ("Salary < 20,000 & up", "Salary < 20,000 & up"),
            ("a <b", "a <b"),
            ("<!-- note -->What&#39;s next?", "What's next?"),
        ] {
            assert_eq!(plain(text), words);
        }
    }
}
