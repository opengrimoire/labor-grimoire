//! What the app does with each question of a form. It is a pure function, so nobody has to keep it up to date.

use jiff::civil::Date;
use lg_core::country;
use lg_core::language::Language;
use lg_core::profile::{Confirmed, End, Entry, EntryKind, Id, Person};
use lg_core::text::{comparable, comparable_address};
use serde::Serialize;

use crate::answer::{Library, Saved, Value, Written, write_text};
use crate::form::{Asked, Form, Given, same_question};
use crate::kind::{Asks, Input, Kind, Question, Reuse, Yours};

/// Countries where most people have one last name.
const ONE_LAST_NAME: [&str; 6] = ["AU", "CA", "GB", "IE", "NZ", "US"];

/// Where an answer is for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "is", content = "country", rename_all = "snake_case")]
pub enum Scope {
    /// It is the same in every country.
    Everywhere,
    /// It is only for one country.
    In(String),
    /// It depends on the country, and nobody knows which one it is.
    Unknown,
}

impl Scope {
    /// The scope of a question. The country is the one that the question names, or else the one of the job.
    #[must_use]
    pub fn of(kind: Kind, question: &Question, job: Option<&str>) -> Self {
        if !kind.has_country() {
            return Self::Everywhere;
        }
        let mut named = country::named_in(&question.label);
        named.append(&mut country::named_in(&question.description));
        let country = match named.len() {
            0 => job,
            1 => named.first().copied(),
            _ => None,
        };
        country.map_or(Self::Unknown, |country| Self::In(country.to_owned()))
    }

    /// The country that an answer of the library needs, or nothing when no answer of the library is for this question.
    #[must_use]
    pub fn country(&self) -> Option<Option<&str>> {
        match self {
            Self::Everywhere => Some(None),
            Self::In(country) => Some(Some(country)),
            Self::Unknown => None,
        }
    }
}

/// Where an answer comes from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum From {
    /// The person wrote it for this application.
    Here,
    /// The profile says it.
    Profile,
    /// The library has it.
    Library {
        /// The name of the answer.
        id: Id,
        /// The question that it answered, when it has other words.
        question: Option<String>,
    },
    /// The documents of this application.
    Documents,
}

/// An answer for a field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Proposal {
    /// What goes in the field.
    pub written: Written,
    /// The same as a text that a person reads. It is empty for a file.
    pub text: String,
    /// The answer of the person behind it, to correct it. The profile and the documents have none.
    pub value: Option<Value>,
    /// Where it comes from.
    pub from: From,
}

/// A former answer that does not go in the field. The person reads it beside the question.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Before {
    /// The question that it answered.
    pub question: String,
    /// The answer.
    pub text: String,
}

/// What happens with a field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum State {
    /// The answer can go in the field.
    Ready {
        /// The answer.
        proposal: Proposal,
    },
    /// The answer goes in the field only when the person accepts it.
    Look {
        /// The answer.
        proposal: Proposal,
    },
    /// The person has to answer.
    Open {
        /// A former answer that can help.
        before: Option<Before>,
    },
    /// Only the person answers it, on the page of the form. The app keeps nothing.
    Yours {
        /// Why.
        group: Yours,
    },
    /// The app does not know what it asks, so it proposes nothing.
    Unknown,
}

/// A question of a form with what happens with it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Field {
    /// The question and what it asks.
    #[serde(flatten)]
    pub asked: Asked,
    /// Where its answer is for.
    pub scope: Scope,
    /// What happens with it.
    pub state: State,
}

impl Field {
    /// Whether the application waits for the person to answer it. Only a question that the form needs and that the app
    /// understands does that. The page shows the other ones, and they stop nothing.
    #[must_use]
    pub fn is_waiting(&self) -> bool {
        self.asked.question.is_required
            && matches!(self.asked.asks, Asks::Known(_))
            && matches!(self.state, State::Open { .. })
    }

    /// Whether a letter goes here.
    #[must_use]
    pub fn takes_letter(&self) -> bool {
        self.asked.asks == Asks::Known(Kind::LetterFile)
    }

    /// Whether the form does not go out without a letter.
    #[must_use]
    pub fn requires_letter(&self) -> bool {
        self.asked.question.is_required && self.takes_letter()
    }
}

/// Everything that decides an answer.
#[derive(Clone, Copy, Debug)]
pub struct Sources<'a> {
    /// The person.
    pub profile: &'a Confirmed,
    /// The answers that the person gave before.
    pub library: &'a Library,
    /// The country of the job, when somebody knows it.
    pub country: Option<&'a str>,
    /// The language of the form.
    pub language: Language,
    /// The present day.
    pub today: Date,
    /// The text of the letter of this application, when it is ready.
    pub letter: Option<&'a str>,
}

/// Decides what happens with each question of a form.
#[must_use]
pub fn plan(form: &Form, sources: &Sources) -> Vec<Field> {
    let home = sources.profile.person.country.as_str();
    let abroad = sources
        .country
        .filter(|country| !home.is_empty() && *country != home);
    let asked = form.asked(sources.language, abroad);
    let has_second_name = asked
        .iter()
        .any(|asked| asked.asks == Asks::Known(Kind::SecondLastName));
    asked
        .into_iter()
        .map(|asked| {
            let scope = match asked.asks {
                Asks::Known(kind) => Scope::of(kind, &asked.question, sources.country),
                _ => Scope::Everywhere,
            };
            let field = Reading {
                sources,
                question: &asked.question,
                scope: &scope,
                has_second_name,
            };
            let state = field.state(asked.asks, form.answers.given.get(&asked.key));
            Field {
                asked,
                scope,
                state,
            }
        })
        .collect()
}

/// The text of the profile that an answer is a part of. When the person changes it, the answer is old: a first name
/// belongs to one whole name, and a street to one city.
#[must_use]
pub fn part_of(kind: Kind, profile: &Confirmed) -> Option<String> {
    let person = &profile.person;
    let text = match kind {
        Kind::FirstName
        | Kind::LastName
        | Kind::SecondLastName
        | Kind::PreferredName
        | Kind::FullName => person.name.clone(),
        Kind::City
        | Kind::State
        | Kind::PostalCode
        | Kind::StreetAddress
        | Kind::Location
        | Kind::Country => format!("{}\n{}", person.place, person.country),
        Kind::Email => person.email.clone(),
        Kind::Phone => person.phone.clone(),
        Kind::Linkedin => linkedin(person).unwrap_or_default().to_owned(),
        Kind::CurrentEmployer | Kind::CurrentTitle => current_job(profile)
            .map(|entry| entry.id.clone())
            .unwrap_or_default(),
        _ => String::new(),
    };
    (!text.trim().is_empty()).then_some(text)
}

fn linkedin(person: &Person) -> Option<&str> {
    person
        .links
        .iter()
        .map(|link| link.url.as_str())
        .find(|url| is_linkedin(url))
}

fn is_linkedin(url: &str) -> bool {
    let address = comparable_address(url);
    let host = address.split('/').next().unwrap_or_default();
    host == "linkedin.com" || host.ends_with(".linkedin.com")
}

/// The job that the person has now. With two of them, nobody knows which one a form means.
fn current_job(profile: &Confirmed) -> Option<&Entry> {
    let mut current = profile
        .entries
        .iter()
        .filter(|entry| entry.kind == EntryKind::Job && entry.end == End::Current);
    current.next().filter(|_| current.next().is_none())
}

/// The first names and the last names of a whole name. Two last names are usual in most of the countries of the first
/// people that the app serves, and the person looks at the result.
fn parts(person: &Person) -> Option<(String, Vec<String>)> {
    let words: Vec<&str> = person.name.split_whitespace().collect();
    let last = match words.len() {
        0 | 1 => return None,
        2 => 1,
        _ if ONE_LAST_NAME.contains(&person.country.as_str()) => 1,
        _ => 2,
    };
    let (first, last) = words.split_at(words.len() - last);
    Some((
        first.join(" "),
        last.iter().map(|&word| word.to_owned()).collect(),
    ))
}

/// One question while the plan decides it.
struct Reading<'a> {
    sources: &'a Sources<'a>,
    question: &'a Question,
    scope: &'a Scope,
    /// The form asks for the second last name in another field.
    has_second_name: bool,
}

impl Reading<'_> {
    fn state(&self, asks: Asks, given: Option<&Given>) -> State {
        let kind = match asks {
            Asks::Yours(group) => return State::Yours { group },
            Asks::Known(kind) => Some(kind),
            Asks::FollowUp | Asks::Unknown => None,
        };
        if let Some(state) = given.and_then(|given| self.given(kind, given)) {
            return state;
        }
        kind.map_or(State::Unknown, |kind| self.known(kind))
    }

    /// What the person answered in this application. A choice is compared with the options each time, because the form
    /// can have other ones now.
    fn given(&self, kind: Option<Kind>, given: &Given) -> Option<State> {
        let (value, country, from, label) = match given {
            Given::Here { value, country } => {
                (value, country, From::Here, self.question.label.clone())
            }
            Given::Library { id } => {
                let saved = self.sources.library.get(id)?;
                if !self.is_fresh(saved) {
                    return None;
                }
                (
                    &saved.value,
                    &saved.country,
                    self.library(saved),
                    saved.question.label.clone(),
                )
            }
        };
        // The country of the job can change after the answer. A salary or a permission of another country is only
        // something to read then. An answer from before anybody knew the country was already for this job.
        let is_elsewhere = kind.is_some_and(Kind::has_country)
            && country.is_some()
            && self.scope.country().flatten() != country.as_deref();
        let proposal = (!is_elsewhere && !self.is_over(kind, value))
            .then(|| self.proposal(value, from))
            .flatten();
        Some(match (proposal, kind) {
            (Some(proposal), _) => State::Ready { proposal },
            (None, Some(_)) => State::Open {
                before: Some(Before {
                    question: label,
                    text: value.text(self.sources.language),
                }),
            },
            (None, None) => State::Unknown,
        })
    }

    fn known(&self, kind: Kind) -> State {
        match kind {
            Kind::CvFile => return self.document(Written::Cv, ""),
            Kind::LetterFile => {
                let open = State::Open { before: None };
                let letter = self.sources.letter;
                return letter.map_or(open, |text| self.document(Written::Letter, text));
            }
            _ => {}
        }
        match kind.reuse() {
            Reuse::Fills => self.fills(kind),
            Reuse::Proposes => self.proposes(kind),
            Reuse::Nothing => self.same(kind).map_or_else(
                || State::Open {
                    before: self.former(kind),
                },
                |proposal| State::Look { proposal },
            ),
        }
    }

    /// A document goes in a field for files. A field for text gets its text, when there is one.
    fn document(&self, file: Written, text: &str) -> State {
        let (written, text) = match self.question.input {
            Input::File => (file, ""),
            Input::LongText if !text.is_empty() => (
                Written::Text {
                    text: text.to_owned(),
                },
                text,
            ),
            _ => return State::Open { before: None },
        };
        State::Ready {
            proposal: Proposal {
                written,
                text: text.to_owned(),
                value: None,
                from: From::Documents,
            },
        }
    }

    /// How to reach the person. The profile says it, or the person said once which part of the profile it is.
    fn fills(&self, kind: Kind) -> State {
        if let Some(proposal) = self.contact(kind) {
            return State::Ready { proposal };
        }
        if let Some(proposal) = self.same(kind) {
            return State::Ready { proposal };
        }
        let other = self.other(kind).or_else(|| self.part(kind));
        match other {
            // "Last name" can be one or both of them, and an address can be a street or all of it.
            Some(proposal)
                if matches!(proposal.from, From::Library { .. })
                    && !matches!(kind, Kind::LastName | Kind::StreetAddress) =>
            {
                State::Ready { proposal }
            }
            Some(proposal) => State::Look { proposal },
            None => State::Open { before: None },
        }
    }

    fn proposes(&self, kind: Kind) -> State {
        self.same(kind)
            .or_else(|| self.other(kind))
            .or_else(|| self.work(kind))
            .map_or_else(
                || State::Open {
                    before: self.former(kind),
                },
                |proposal| State::Look { proposal },
            )
    }

    /// The answer that the library has for exactly this question. A description of oneself is for one job, so the
    /// person always starts from the old text.
    fn same(&self, kind: Kind) -> Option<Proposal> {
        if !kind.is_shared() || kind == Kind::AboutYou {
            return None;
        }
        let country = self.scope.country()?;
        let saved = self.sources.library.same(kind, country, self.question)?;
        self.saved(kind, saved)
    }

    /// The newest answer to another question of the kind that says the same with other words around it. The questions
    /// about the permission to work ask opposite things ("Do you need a visa?", "Can you work here?") and the
    /// nationality, so a text for one of them says nothing about the next one.
    fn other(&self, kind: Kind) -> Option<Proposal> {
        if kind == Kind::WorkPermission {
            return None;
        }
        self.former_answers(kind)
            .filter(|saved| saved.value.stands_alone())
            .find_map(|saved| self.saved(kind, saved))
    }

    fn former_answers(&self, kind: Kind) -> impl Iterator<Item = &Saved> {
        let country = self.scope.country().filter(|_| kind.is_shared());
        country
            .into_iter()
            .flat_map(move |country| self.sources.library.others(kind, country))
            .filter(|saved| self.is_fresh(saved))
    }

    /// The newest answer of the kind, to read it. What depends on a skill or a place helps nobody in another question.
    fn former(&self, kind: Kind) -> Option<Before> {
        if kind.reuse() == Reuse::Nothing && kind != Kind::AboutYou {
            return None;
        }
        self.former_answers(kind).next().map(|saved| Before {
            question: saved.question.label.clone(),
            text: saved.value.text(self.sources.language),
        })
    }

    fn saved(&self, kind: Kind, saved: &Saved) -> Option<Proposal> {
        if !self.is_fresh(saved) || self.is_over(Some(kind), &saved.value) {
            return None;
        }
        self.proposal(&saved.value, self.library(saved))
    }

    fn library(&self, saved: &Saved) -> From {
        let is_same = same_question(&saved.question) == same_question(self.question);
        From::Library {
            id: saved.id.clone(),
            question: (!is_same).then(|| saved.question.label.clone()),
        }
    }

    /// Whether the profile still says what it said when the person answered.
    fn is_fresh(&self, saved: &Saved) -> bool {
        saved.part_of.is_none() || saved.part_of == part_of(saved.kind, self.sources.profile)
    }

    /// Whether it is a first day that has passed.
    fn is_over(&self, kind: Option<Kind>, value: &Value) -> bool {
        kind == Some(Kind::StartDate)
            && matches!(value, Value::Day { day } if *day < self.sources.today)
    }

    fn proposal(&self, value: &Value, from: From) -> Option<Proposal> {
        let language = self.sources.language;
        Some(Proposal {
            written: value.write(self.question, language)?,
            text: value.text(language),
            value: Some(value.clone()),
            from,
        })
    }

    /// A text of the profile for this field.
    fn profile(&self, text: String) -> Option<Proposal> {
        if text.trim().is_empty()
            || matches!(
                self.question.input,
                Input::File | Input::Checkbox | Input::Date
            )
        {
            return None;
        }
        Some(Proposal {
            written: write_text(&text, self.question)?,
            text,
            value: None,
            from: From::Profile,
        })
    }

    /// What the profile says with the same meaning as the question.
    fn contact(&self, kind: Kind) -> Option<Proposal> {
        let person = &self.sources.profile.person;
        let country = country::name(&person.country, self.sources.language);
        match kind {
            Kind::FullName => self.profile(person.name.clone()),
            Kind::Email => self.profile(person.email.clone()),
            Kind::Phone => self.profile(person.phone.clone()),
            Kind::Linkedin => self.profile(linkedin(person)?.to_owned()),
            Kind::Country if self.question.options.is_empty() => self.profile(country?.to_owned()),
            Kind::Country => {
                // A list can use any of the names, such as "USA".
                country::names(&person.country).find_map(|name| self.profile(name.to_owned()))
            }
            Kind::Location if person.place.trim().is_empty() => None,
            Kind::Location => {
                let place = person.place.trim();
                self.profile(match country {
                    Some(country) if !comparable(place).ends_with(&comparable(country)) => {
                        format!("{place}, {country}")
                    }
                    _ => place.to_owned(),
                })
            }
            _ => None,
        }
    }

    /// A part of what the profile says. The person looks at it once.
    fn part(&self, kind: Kind) -> Option<Proposal> {
        let person = &self.sources.profile.person;
        let mut place = person.place.split(',').map(str::trim);
        let text = match kind {
            Kind::FirstName => parts(person)?.0,
            Kind::LastName if self.has_second_name => parts(person)?.1.swap_remove(0),
            Kind::LastName => parts(person)?.1.join(" "),
            Kind::SecondLastName => parts(person)?.1.into_iter().nth(1)?,
            Kind::City => place.next()?.to_owned(),
            Kind::State => place.nth(1)?.to_owned(),
            _ => return None,
        };
        self.profile(text)
    }

    /// What the profile says about the present work and the pages of the person.
    fn work(&self, kind: Kind) -> Option<Proposal> {
        let profile = self.sources.profile;
        let text = match kind {
            Kind::CurrentEmployer => current_job(profile)?.organization.clone(),
            Kind::CurrentTitle => current_job(profile)?
                .role
                .get(self.sources.language)?
                .to_owned(),
            Kind::Website => profile
                .person
                .links
                .iter()
                .find(|link| !is_linkedin(&link.url))?
                .url
                .clone(),
            _ => return None,
        };
        self.profile(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::answer::{Basis, Period};
    use crate::form::Source;
    use lg_core::language::Words;
    use lg_core::profile::{Link, Profile};

    const TODAY: Date = Date::constant(2026, 6, 1);

    fn profile() -> Profile {
        Profile {
            person: Person {
                name: "Laura Inés Campos Rivera".to_owned(),
                email: "laura@example.com".to_owned(),
                phone: "81 5555 0101".to_owned(),
                place: "Monterrey, Nuevo León".to_owned(),
                country: "MX".to_owned(),
                links: vec![
                    Link {
                        label: "LinkedIn".to_owned(),
                        url: "www.linkedin.com/in/laura-example".to_owned(),
                    },
                    Link {
                        label: "Portfolio".to_owned(),
                        url: "https://laura.example.com".to_owned(),
                    },
                ],
            },
            ..Profile::default()
        }
    }

    fn question(label: &str, options: &[&str]) -> Question {
        Question {
            label: label.to_owned(),
            options: options.iter().map(|&option| option.to_owned()).collect(),
            input: if options.is_empty() {
                Input::Text
            } else {
                Input::Choice
            },
            ..Question::default()
        }
    }

    fn form(questions: Vec<Question>) -> Form {
        let mut form = Form::default();
        form.replace(Source::Page, questions).unwrap();
        form
    }

    /// What one case is about. The rest is the same in every test.
    struct Case {
        profile: Profile,
        library: Library,
        country: Option<&'static str>,
        language: Language,
        letter: Option<&'static str>,
    }

    impl Default for Case {
        fn default() -> Self {
            Self {
                profile: profile(),
                library: Library::default(),
                country: Some("MX"),
                language: Language::En,
                letter: None,
            }
        }
    }

    impl Case {
        fn plan(&self, form: &Form) -> Vec<Field> {
            plan(
                form,
                &Sources {
                    profile: &self.profile.confirmed(),
                    library: &self.library,
                    country: self.country,
                    language: self.language,
                    today: TODAY,
                    letter: self.letter,
                },
            )
        }

        fn state(&self, question: Question) -> State {
            self.plan(&form(vec![question])).remove(0).state
        }

        fn keep(&mut self, kind: Kind, country: Option<&str>, question: Question, value: Value) {
            let part_of = part_of(kind, &self.profile.confirmed());
            self.library
                .keep(Saved {
                    id: format!("a{}", self.library.answers.len()),
                    kind,
                    country: country.map(str::to_owned),
                    question,
                    value,
                    on: TODAY,
                    part_of,
                })
                .unwrap();
        }
    }

    #[test]
    fn a_ready_letter_goes_in_a_file_or_in_a_long_field() {
        let field = |input, is_required| Question {
            label: "Cover letter".to_owned(),
            input,
            is_required,
            ..Question::default()
        };
        let without = Case::default();
        let with = Case {
            letter: Some("Dear hiring team"),
            ..Case::default()
        };
        for (input, written) in [
            (Input::File, Written::Letter),
            (
                Input::LongText,
                Written::Text {
                    text: "Dear hiring team".to_owned(),
                },
            ),
        ] {
            for is_required in [true, false] {
                let form = form(vec![field(input, is_required)]);
                let missing = without.plan(&form).remove(0);
                assert_eq!(missing.state, State::Open { before: None });
                assert_eq!(missing.is_waiting(), is_required);
                assert_eq!(missing.requires_letter(), is_required);
                let State::Ready { proposal } = with.plan(&form).remove(0).state else {
                    panic!("the letter is ready");
                };
                assert_eq!(proposal.written, written);
                assert_eq!(proposal.from, From::Documents);
            }
        }
    }

    fn text(text: &str) -> Value {
        Value::Text {
            text: text.to_owned(),
        }
    }

    fn option(text: &str) -> Value {
        Value::Options {
            options: vec![text.to_owned()],
        }
    }

    fn salary() -> Value {
        Value::Salary {
            cents: 2_500_000,
            currency: "MXN".to_owned(),
            period: Period::Month,
            basis: Basis::Net,
        }
    }

    /// The state in one word, and the text that it shows.
    fn short(state: &State) -> (&'static str, &str) {
        match state {
            State::Ready { proposal } => ("ready", &proposal.text),
            State::Look { proposal } => ("look", &proposal.text),
            State::Open { before } => (
                "open",
                before.as_ref().map_or("", |before| before.text.as_str()),
            ),
            State::Yours { .. } => ("yours", ""),
            State::Unknown => ("unknown", ""),
        }
    }

    #[test]
    fn the_profile_fills_how_to_reach_the_person() {
        let case = Case::default();
        for (label, options, expected) in [
            ("Full name", &[][..], ("ready", "Laura Inés Campos Rivera")),
            ("Email", &[], ("ready", "laura@example.com")),
            ("Phone", &[], ("ready", "81 5555 0101")),
            (
                "Current location",
                &[],
                ("ready", "Monterrey, Nuevo León, Mexico"),
            ),
            (
                "LinkedIn",
                &[],
                ("ready", "www.linkedin.com/in/laura-example"),
            ),
            ("Country", &["Canada", "México"], ("ready", "México")),
            ("Country", &["Canada", "Peru"], ("open", "")),
            ("First name", &[], ("look", "Laura Inés")),
            ("Last name", &[], ("look", "Campos Rivera")),
            ("City", &[], ("look", "Monterrey")),
            ("Street address", &[], ("open", "")),
            ("Website", &[], ("look", "https://laura.example.com")),
        ] {
            let state = case.state(question(label, options));
            assert_eq!(short(&state), expected, "{label} {options:?}");
        }
    }

    #[test]
    fn two_fields_for_the_last_names_get_one_each() {
        let fields = Case::default().plan(&form(vec![
            question("Apellido paterno", &[]),
            question("Apellido materno", &[]),
        ]));
        let texts: Vec<_> = fields.iter().map(|field| short(&field.state)).collect();
        assert_eq!(texts, [("look", "Campos"), ("look", "Rivera")]);
    }

    #[test]
    fn an_accepted_part_fills_until_the_profile_changes() {
        let mut case = Case::default();
        case.keep(
            Kind::FirstName,
            None,
            question("First name", &[]),
            text("Laura"),
        );
        let state = |case: &Case, label: &str| {
            let state = case.state(question(label, &[]));
            let (is, text) = short(&state);
            (is, text.to_owned())
        };
        assert_eq!(state(&case, "First name"), ("ready", "Laura".to_owned()));
        assert_eq!(state(&case, "Given name"), ("ready", "Laura".to_owned()));
        case.profile.person.name = "Inés Campos".to_owned();
        assert_eq!(state(&case, "First name"), ("look", "Inés".to_owned()));
    }

    #[test]
    fn a_typed_answer_is_a_proposal_for_other_words_and_only_in_its_country() {
        let mut case = Case::default();
        let asked = question("Expected salary", &[]);
        case.keep(Kind::ExpectedSalary, Some("MX"), asked.clone(), salary());
        let expected = ("look", "25,000 MXN per month, net");
        assert_eq!(short(&case.state(asked.clone())), expected);
        let other = question("Desired salary", &[]);
        let state = case.state(other.clone());
        assert_eq!(short(&state), expected);
        let State::Look { proposal } = state else {
            unreachable!()
        };
        assert_eq!(
            proposal.from,
            From::Library {
                id: "a0".to_owned(),
                question: Some("Expected salary".to_owned())
            }
        );
        for country in [Some("US"), None] {
            case.country = country;
            assert_eq!(short(&case.state(other.clone())), ("open", ""));
        }
    }

    #[test]
    fn a_yes_never_goes_to_a_question_with_other_words() {
        let mut case = Case::default();
        let options = ["Yes", "No"];
        let authorized = question("Are you authorized to work in Mexico?", &options);
        case.keep(
            Kind::WorkPermission,
            Some("MX"),
            authorized.clone(),
            option("Yes"),
        );
        assert_eq!(short(&case.state(authorized)), ("look", "Yes"));
        let sponsor = question("Will you need sponsorship to work in Mexico?", &options);
        assert_eq!(short(&case.state(sponsor)), ("open", "Yes"));
        let abroad = question("Are you authorized to work in the US?", &options);
        assert_eq!(short(&case.state(abroad)), ("open", ""));
    }

    #[test]
    fn what_belongs_to_one_company_does_not_leave_its_job() {
        let mut case = Case::default();
        let heard = question("How did you hear about us?", &[]);
        case.keep(Kind::HeardFrom, None, heard.clone(), text("A friend"));
        assert_eq!(short(&case.state(heard)), ("open", ""));
    }

    #[test]
    fn a_description_of_oneself_is_only_a_start() {
        let mut case = Case::default();
        let why = question("Why do you want to work here?", &[]);
        case.keep(Kind::AboutYou, None, why.clone(), text("I like maps."));
        assert_eq!(short(&case.state(why)), ("open", "I like maps."));
    }

    #[test]
    fn a_day_that_has_passed_is_not_proposed() {
        let mut case = Case::default();
        let start = question("When can you start?", &[]);
        let on = |day| Value::Day { day };
        case.keep(
            Kind::StartDate,
            None,
            start.clone(),
            on(Date::constant(2026, 5, 31)),
        );
        assert_eq!(short(&case.state(start.clone())), ("open", "May 31, 2026"));
        case.keep(Kind::StartDate, None, start.clone(), on(TODAY));
        assert_eq!(short(&case.state(start)), ("look", "June 1, 2026"));
    }

    #[test]
    fn what_the_person_gave_here_wins_and_follows_the_library() {
        let mut case = Case::default();
        let asked = question("Expected salary", &[]);
        case.keep(Kind::ExpectedSalary, Some("MX"), asked.clone(), salary());
        let mut form = form(vec![asked.clone(), question("Zorp blim?", &["A", "B"])]);
        let keys: Vec<String> = case
            .plan(&form)
            .into_iter()
            .map(|field| field.asked.key)
            .collect();
        let give =
            |form: &mut Form, key: &str, given| form.answers.given.insert(key.to_owned(), given);
        let states = |case: &Case, form: &Form| -> Vec<(&'static str, String)> {
            let fields = case.plan(form);
            fields
                .iter()
                .map(|field| short(&field.state))
                .map(|(is, text)| (is, text.to_owned()))
                .collect()
        };
        give(
            &mut form,
            &keys[0],
            Given::Library {
                id: "a0".to_owned(),
            },
        );
        give(
            &mut form,
            &keys[1],
            Given::Here {
                value: option("B"),
                country: None,
            },
        );
        assert_eq!(
            states(&case, &form),
            [
                ("ready", "25,000 MXN per month, net".to_owned()),
                ("ready", "B".to_owned())
            ]
        );
        case.keep(Kind::ExpectedSalary, Some("MX"), asked, text("To discuss"));
        assert_eq!(states(&case, &form)[0], ("ready", "To discuss".to_owned()));
        case.library.forget("a0");
        assert_eq!(states(&case, &form)[0], ("open", String::new()));
        give(
            &mut form,
            &keys[1],
            Given::Here {
                value: option("C"),
                country: None,
            },
        );
        assert_eq!(states(&case, &form)[1], ("unknown", String::new()));
    }

    #[test]
    fn an_answer_for_one_country_opens_again_when_the_job_is_in_another() {
        let mut case = Case::default();
        let asked = question("Expected salary", &[]);
        case.keep(Kind::ExpectedSalary, Some("MX"), asked.clone(), salary());
        let mut form = form(vec![asked]);
        let key = case.plan(&form).remove(0).asked.key;
        let library = Given::Library {
            id: "a0".to_owned(),
        };
        let here = |country: Option<&str>| Given::Here {
            value: salary(),
            country: country.map(str::to_owned),
        };
        let amount = "25,000 MXN per month, net";
        for (given, country, expected) in [
            (library.clone(), Some("MX"), "ready"),
            (library.clone(), Some("US"), "open"),
            (library, None, "open"),
            (here(Some("MX")), Some("MX"), "ready"),
            (here(Some("MX")), Some("US"), "open"),
            (here(None), Some("US"), "ready"),
        ] {
            case.country = country;
            form.answers.given.insert(key.clone(), given.clone());
            let field = case.plan(&form).remove(0);
            assert_eq!(
                short(&field.state),
                (expected, amount),
                "{given:?} in {country:?}"
            );
        }
    }

    #[test]
    fn a_text_about_the_permission_to_work_stays_with_its_question() {
        let mut case = Case::default();
        let visa = question("Do you need visa sponsorship?", &[]);
        case.keep(Kind::WorkPermission, Some("MX"), visa.clone(), text("No"));
        assert_eq!(short(&case.state(visa)), ("look", "No"));
        for other in ["Are you authorized to work in Mexico?", "Nacionalidad"] {
            assert_eq!(short(&case.state(question(other, &[]))), ("open", "No"));
        }
    }

    #[test]
    fn a_private_question_takes_no_answer() {
        let case = Case::default();
        let mut form = form(vec![question("Date of birth", &[])]);
        let key = case.plan(&form).remove(0).asked.key;
        form.answers.given.insert(
            key,
            Given::Here {
                value: text("1990-01-01"),
                country: None,
            },
        );
        assert_eq!(
            case.plan(&form)[0].state,
            State::Yours { group: Yours::Age }
        );
    }

    #[test]
    fn only_a_needed_question_that_is_understood_waits() {
        let optional = Question {
            is_required: false,
            ..question("Expected salary", &[])
        };
        let fields = Case::default().plan(&form(vec![
            question("Expected salary", &[]),
            optional,
            question("Zorp blim?", &[]),
            question("Date of birth", &[]),
            question("First name", &[]),
        ]));
        let waiting: Vec<bool> = fields.iter().map(Field::is_waiting).collect();
        assert_eq!(waiting, [true, false, false, false, false]);
    }

    #[test]
    fn the_usual_questions_ask_for_a_permission_only_abroad() {
        let permission = |country| {
            let case = Case {
                country,
                ..Case::default()
            };
            case.plan(&Form::default())
                .into_iter()
                .any(|field| field.asked.asks == Asks::Known(Kind::WorkPermission))
        };
        assert!(permission(Some("US")));
        assert!(!permission(Some("MX")));
        assert!(!permission(None));
    }

    #[test]
    fn the_present_job_is_a_proposal_when_there_is_only_one() {
        let job = |id: &str| Entry {
            id: id.to_owned(),
            kind: EntryKind::Job,
            organization: "Talleres Alba".to_owned(),
            role: Words::one(Language::Es, "Encargada de turno"),
            place: String::new(),
            start: None,
            end: End::Current,
            facts: vec![],
            state: lg_core::profile::State::Confirmed,
            origin: lg_core::profile::Origin::Typed,
        };
        let mut case = Case::default();
        case.profile.entries = vec![job("e1")];
        let employer = question("Current employer", &[]);
        assert_eq!(
            short(&case.state(employer.clone())),
            ("look", "Talleres Alba")
        );
        // The title has no text in the language of the form.
        assert_eq!(
            short(&case.state(question("Current job title", &[]))),
            ("open", "")
        );
        case.profile.entries.push(job("e2"));
        assert_eq!(short(&case.state(employer)), ("open", ""));
    }
}
