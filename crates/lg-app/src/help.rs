//! Help from a model with words. A request has the exact text that leaves the device. What comes back is a proposal for
//! each line, and a line goes in the profile, a letter or an answer only when the person uses it and a confirmed fact
//! supports all of it. Requests live only in memory.

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::fmt;
use std::ops::Range;

use lg_ai::{
    Draft, Drafts, Evidence, Hidden, Input, Job as ForJob, Kind as MarkKind, Known, Languages,
    MOST_FACTS, Moment, Posting, Quote, Request, Task, Unread, known, marks,
};
use lg_core::change::{Change, ChangeError, LONGEST_TEXT};
use lg_core::dossier::{Detail, Matter, Review};
use lg_core::incoming::{Arrangement, Incoming, IncomingDetail};
use lg_core::language::Language;
use lg_core::letter::{LetterChange, Place};
use lg_core::profile::{Confirmed, FactKind, Id, Person, Profile};
use lg_core::text::words;
use lg_forms::answer::Value;
use lg_forms::kind::{Asks, Input as FieldInput, Kind, Question};
use lg_forms::plan::{Field, State};
use lg_import::arranged;
use lg_jobs::job::JobChange;
use lg_jobs::requirement::Weight;
use lg_store::{SavedJob, Write};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::sync::oneshot;

use crate::answers::{Application, Reply, Target};
use crate::cv::spawn;
use crate::session::Session;
use crate::{App, AppError, Moved, PartFrom, ProfileView, new_id};

/// The most requests that wait for an answer. An older one is forgotten.
const MOST_REQUESTS: usize = 20;

/// What the person wants help with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "task", rename_all = "snake_case", deny_unknown_fields)]
pub enum HelpAsk {
    /// Read the lines of a file again.
    Cv {
        /// The review of the file.
        review: Id,
    },
    /// Find what a posting asks.
    Requirements {
        /// The job.
        job: Id,
    },
    /// Say facts with other words for a job.
    Reword {
        /// The job.
        job: Id,
        /// The facts. Without any, all the ones of its CV.
        facts: Vec<Id>,
    },
    /// Say facts in another language.
    Translate {
        /// The language.
        language: Language,
        /// The facts and the introductions.
        facts: Vec<Id>,
    },
    /// Draft the letter for a job.
    Letter {
        /// The job.
        job: Id,
    },
    /// Draft the answer to an open question of a form.
    Answer {
        /// The job.
        job: Id,
        /// The name of the question inside the form.
        key: String,
    },
}

impl HelpAsk {
    fn job(&self) -> Option<&Id> {
        match self {
            Self::Requirements { job }
            | Self::Reword { job, .. }
            | Self::Letter { job }
            | Self::Answer { job, .. } => Some(job),
            Self::Cv { .. } | Self::Translate { .. } => None,
        }
    }
}

/// A request that is ready to leave.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Help {
    /// Its name.
    pub id: Id,
    /// What it asks for.
    pub task: Task,
    /// All that leaves the device, letter by letter.
    pub text: String,
    /// Something did not fit in it.
    pub is_cut: bool,
}

/// Where a proposal goes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Spot {
    /// The words of a fact or an introduction, in one language.
    Fact {
        /// The fact.
        id: Id,
        /// The language.
        language: Language,
    },
    /// A part of the letter.
    Letter {
        /// Which one.
        place: Place,
    },
    /// The answer to a question.
    Answer {
        /// The question.
        key: String,
    },
    /// A requirement in the posting.
    Requirement {
        /// Where it starts, in units of UTF-16.
        start: usize,
        /// Where it ends.
        end: usize,
        /// The posting asks for it. If not, it is an advantage.
        required: bool,
    },
    /// The whole review of a file.
    Cv {
        /// How many jobs, studies and similar the new reading finds.
        entries: usize,
        /// How many facts.
        facts: usize,
        /// How many texts are left without a place.
        unplaced: usize,
    },
}

/// A part of a proposal that no confirmed fact supports.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct HelpMark {
    /// Where it starts, in units of UTF-16.
    pub start: usize,
    /// Where it ends.
    pub end: usize,
    /// What it is about.
    pub kind: MarkKind,
}

/// One line that a model proposes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Proposal {
    /// Where it goes.
    pub spot: Spot,
    /// What is there now.
    pub before: String,
    /// What the model proposes.
    pub after: String,
    /// What no fact supports. The line cannot be used while there is one.
    pub marks: Vec<HelpMark>,
    /// The facts that it names.
    pub facts: Vec<Id>,
}

/// What happened with a line that the person wants to use.
#[derive(Clone, Debug, Serialize)]
pub struct HelpStep {
    /// What still has no fact. With one, nothing was used.
    pub marks: Vec<HelpMark>,
    /// What changed.
    pub moved: Option<Moved>,
}

/// Something that the person says is true, so it becomes a fact.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewTruth {
    /// The job, the course or the project that it belongs to, or nothing for the person.
    pub entry: Option<Id>,
    /// What it is.
    pub fact: FactKind,
    /// The words of the person.
    pub text: String,
}

/// Why help is not possible.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HelpProblem {
    /// The person did not turn it on.
    #[error("the help is off")]
    Off,
    /// The app does not have the request any more.
    #[error("the request is gone")]
    Gone,
    /// The facts, the question or the file changed after the request.
    #[error("what the request says is old")]
    Old,
    /// There is no confirmed fact to work with.
    #[error("there are no facts for it")]
    NoFacts,
    /// Only the person answers this question.
    #[error("no model gets this question")]
    NotForHelp,
    /// The answer has no text.
    #[error("the answer is empty")]
    Empty,
    /// The answer is longer than any real one.
    #[error("the answer is too long")]
    TooLong,
    /// The answer has only words around, or it is another part of the chat.
    #[error("the answer has no part that the app can read")]
    NoObject,
    /// The end of the answer is missing.
    #[error("the end of the answer is missing")]
    Unfinished,
    /// The answer belongs to another request.
    #[error("the answer belongs to another request")]
    OtherRequest,
    /// The answer has another form.
    #[error("the answer has another form")]
    WrongForm,
    /// The answer proposes nothing that can be used.
    #[error("the answer proposes nothing")]
    Nothing,
    /// The model says that the facts do not answer the question.
    #[error("the facts do not answer the question")]
    NotEnough,
}

impl HelpProblem {
    /// The answer is there, but the app cannot read it.
    pub(crate) fn is_unread(self) -> bool {
        match self {
            Self::Empty
            | Self::TooLong
            | Self::NoObject
            | Self::Unfinished
            | Self::OtherRequest
            | Self::WrongForm
            | Self::Nothing
            | Self::NotEnough => true,
            Self::Off | Self::Gone | Self::Old | Self::NoFacts | Self::NotForHelp => false,
        }
    }
}

impl From<Unread> for HelpProblem {
    fn from(unread: Unread) -> Self {
        match unread {
            Unread::Empty => Self::Empty,
            Unread::TooLong => Self::TooLong,
            Unread::NoObject => Self::NoObject,
            Unread::Unfinished => Self::Unfinished,
            Unread::OtherRequest => Self::OtherRequest,
            Unread::WrongForm => Self::WrongForm,
            Unread::Nothing => Self::Nothing,
            Unread::NotEnough => Self::NotEnough,
        }
    }
}

#[derive(Default)]
pub(crate) struct Helps {
    /// The person wants help.
    is_on: bool,
    waiting: VecDeque<Held>,
    /// The requests that a server has now. When its sender is dropped, the sending stops.
    sending: HashMap<Id, oneshot::Sender<()>>,
}

/// Only how many there are, because they have the facts of the person.
impl fmt::Debug for Helps {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Helps({}, {})", self.is_on, self.waiting.len())
    }
}

impl Helps {
    /// Turns the help on or off. Nothing waits when it is off.
    pub(crate) fn turn(&mut self, is_on: bool) {
        self.is_on = is_on;
        if !is_on {
            self.waiting.clear();
            self.stop_all();
        }
    }

    pub(crate) fn is_on(&self) -> bool {
        self.is_on
    }

    /// The text of a request that goes to a server now, and who tells that it must stop. A second sending stops the
    /// first one.
    pub(crate) fn send(
        &mut self,
        id: &str,
    ) -> Result<(String, oneshot::Receiver<()>), HelpProblem> {
        let text = self.get(id)?.request.text().to_owned();
        let (sender, stopped) = oneshot::channel();
        self.sending.insert(id.to_owned(), sender);
        Ok((text, stopped))
    }

    /// Stops the sending of a request.
    pub(crate) fn stop(&mut self, id: &str) {
        self.sending.remove(id);
    }

    /// Stops each sending.
    pub(crate) fn stop_all(&mut self) {
        self.sending.clear();
    }

    /// The keys of the questions that a model can help with.
    pub(crate) fn questions(&self, fields: &[Field]) -> Vec<String> {
        let open = fields
            .iter()
            .filter(|field| self.is_on && is_for_help(field));
        open.map(|field| field.asked.key.clone()).collect()
    }

    fn keep(&mut self, held: Held) {
        if self.waiting.len() == MOST_REQUESTS
            && let Some(oldest) = self.waiting.pop_front()
        {
            self.stop(&oldest.id);
        }
        self.waiting.push_back(held);
    }

    fn get(&mut self, id: &str) -> Result<&mut Held, HelpProblem> {
        let held = self.waiting.iter_mut().find(|held| held.id == id);
        held.ok_or(HelpProblem::Gone)
    }
}

#[derive(Clone)]
struct Held {
    id: Id,
    ask: HelpAsk,
    request: Request,
    /// What it says about the person.
    known: Vec<Known>,
    /// The language of what comes back.
    language: Language,
    /// The question of the form, as the request says it.
    question: String,
    offers: Vec<Offer>,
}

#[derive(Clone)]
enum Offer {
    Line {
        to: To,
        /// The facts that it names, as positions in `known`.
        named: Vec<usize>,
        /// The facts that the person added for it.
        added: Vec<Id>,
        /// What its place said when the person got it.
        before: String,
    },
    Quote(Quote),
    Cv(Arrangement),
}

/// Where a line goes.
#[derive(Clone)]
enum To {
    Fact(Id),
    Letter(Place),
    Answer(String),
}

/// The place of a line.
struct Spotted {
    spot: Spot,
    /// What it says now.
    says: String,
    /// Whether the person wrote it. The app can write the usual words again.
    is_own: bool,
}

/// Whether a text says something that only the person decides to tell.
fn is_personal(text: &str, language: Language, evidence: &Evidence<'_>) -> bool {
    let text: String = text.chars().take(LONGEST_TEXT).collect();
    let mut found = marks(&text, language, evidence).into_iter();
    found.any(|mark| mark.kind == MarkKind::Personal)
}

impl Held {
    fn line(&self, index: usize) -> Result<(&To, &[usize], &[Id]), AppError> {
        match self.offers.get(index) {
            Some(Offer::Line {
                to, named, added, ..
            }) => Ok((to, named, added)),
            _ => Err(ChangeError::Unfit.into()),
        }
    }

    /// The parts of a line that nothing supports now. The facts have to say what the request said.
    fn marks(&self, index: usize, text: &str, now: &Now<'_>) -> Result<Vec<HelpMark>, AppError> {
        if text.chars().count() > LONGEST_TEXT {
            return Err(ChangeError::TooLong.into());
        }
        let (_, named, added) = self.line(index)?;
        let all = 0..self.known.len();
        let cited: Vec<usize> = if named.is_empty() {
            all.collect()
        } else {
            named.to_vec()
        };
        let mut facts = Vec::new();
        for said in cited.iter().filter_map(|at| self.known.get(*at)) {
            let ids = std::slice::from_ref(&said.id);
            let fact = known(&now.profile, ids, self.language).pop();
            facts.push(
                fact.filter(|fact| fact.said == said.said)
                    .ok_or(HelpProblem::Old)?,
            );
        }
        // A fact that an undo took away supports nothing.
        facts.extend(known(&now.profile, added, self.language));
        let evidence = Evidence {
            sources: facts.iter().map(|fact| &fact.source).collect(),
            is_cited: !named.is_empty(),
            posting: now.saved.map(|saved| Posting {
                title: &saved.job.about.title,
                company: &saved.job.about.company,
                text: &saved.posting,
            }),
            today: now.today,
        };
        Ok(marks(text, self.language, &evidence)
            .into_iter()
            .map(|mark| {
                let place = units(text, &mark.place);
                HelpMark {
                    start: place.start,
                    end: place.end,
                    kind: mark.kind,
                }
            })
            .collect())
    }
}

/// What a line is compared with.
struct Now<'a> {
    profile: Confirmed,
    saved: Option<&'a SavedJob>,
    today: Moment,
}

/// A place in bytes, in the units of UTF-16 that an interface counts.
fn units(text: &str, place: &Range<usize>) -> Range<usize> {
    let to = |end: usize| text[..end].encode_utf16().count();
    to(place.start)..to(place.end)
}

fn about(saved: &SavedJob) -> ForJob<'_> {
    ForJob {
        title: &saved.job.about.title,
        company: &saved.job.about.company,
        text: &saved.posting,
    }
}

fn push_new(ids: &mut Vec<Id>, more: impl IntoIterator<Item = Id>) {
    let mut seen: BTreeSet<Id> = ids.iter().cloned().collect();
    ids.extend(more.into_iter().filter(|id| seen.insert(id.clone())));
}

/// Whether a model can draft the answer: an open question about reasons, or about the work of the person in their words.
fn is_for_help(field: &Field) -> bool {
    let question = &field.asked.question;
    match field.asked.asks {
        Asks::Known(Kind::AboutYou) => {
            matches!(question.input, FieldInput::Text | FieldInput::LongText)
        }
        Asks::Known(Kind::Experience | Kind::Education) => question.input == FieldInput::LongText,
        _ => false,
    }
}

/// How many letters the question allows, when it says so, as in "150 words at most".
fn limit_of(question: &Question) -> Option<usize> {
    /// A word of English or Spanish with its space has about so many letters.
    const LETTERS: usize = 5;
    let limits = [&question.label, &question.description]
        .into_iter()
        .filter_map(|text| {
            let list = words(text);
            list.windows(2).find_map(|pair| {
                let count: usize = pair[0].plain.replace([',', '.'], "").parse().ok()?;
                match pair[1].plain.as_str() {
                    "characters" | "character" | "chars" | "caracteres" | "letras" | "letters" => {
                        Some(count)
                    }
                    "words" | "palabras" => count.checked_mul(LETTERS),
                    _ => None,
                }
            })
        });
    limits.filter(|&limit| limit > 0).min()
}

/// What the answer to a question says now.
fn answer_of(field: &Field) -> String {
    match &field.state {
        State::Ready { proposal } | State::Look { proposal } => proposal.text.clone(),
        State::Open { .. } | State::Yours { .. } | State::Unknown => String::new(),
    }
}

/// The contact details that the lines of a file have, as the profile or the open questions know them. Nobody has to
/// find a place for them.
fn details(person: &Person, review: &Review) -> Vec<IncomingDetail> {
    let asked = review.open.iter().filter_map(|open| match &open.matter {
        Matter::Detail { detail, text } => Some(IncomingDetail {
            detail: *detail,
            text: text.clone(),
            lines: open.lines.clone(),
        }),
        _ => None,
    });
    let links = person.links.iter().map(|link| (Detail::Link, &link.url));
    let known = [
        (Detail::Name, &person.name),
        (Detail::Email, &person.email),
        (Detail::Phone, &person.phone),
        (Detail::Place, &person.place),
    ];
    let known = known.into_iter().chain(links).filter_map(|(detail, text)| {
        let wanted: Vec<String> = words(text).into_iter().map(|word| word.plain).collect();
        if wanted.is_empty() {
            return None;
        }
        let line = review.lines.iter().position(|line| {
            let line: Vec<String> = words(line).into_iter().map(|word| word.plain).collect();
            line.windows(wanted.len()).any(|window| window == wanted)
        })?;
        Some(IncomingDetail {
            detail,
            text: text.clone(),
            lines: vec![line],
        })
    });
    asked.chain(known).collect()
}

/// The person with the details that a file has and the profile does not have yet, so a request hides both.
fn with_details(person: &Person, details: &[IncomingDetail]) -> Person {
    let mut person = person.clone();
    for detail in details {
        if detail.detail == Detail::Name {
            person.name = format!("{} {}", person.name, detail.text);
        }
    }
    person
}

fn read_again(profile: &Profile, review: &Review, arrangement: &Arrangement) -> Incoming {
    let first = Incoming {
        language: review.language,
        lines: review.lines.clone(),
        details: details(&profile.person, review),
        introductions: Vec::new(),
        entries: Vec::new(),
        facts: Vec::new(),
        unplaced: Vec::new(),
    };
    arranged(&first, arrangement)
}

impl App {
    /// Writes a request for a model. Nothing leaves the device here.
    ///
    /// # Errors
    ///
    /// Fails if what it is about does not exist, if there is no confirmed fact for it, or if only the person answers
    /// the question.
    pub async fn ask_help(&self, ask: HelpAsk, language: Language) -> Result<Help, AppError> {
        let mut session = self.session.lock().await;
        if !session.helps.is_on {
            return Err(HelpProblem::Off.into());
        }
        let profile = session.profile.profile.confirmed();
        let saved = match ask.job() {
            Some(job) => Some(self.saved_job(job).await?),
            None => None,
        };
        let wanted = match (&ask, &saved) {
            (HelpAsk::Translate { language, .. }, _) => *language,
            (_, Some(saved)) => Application::from(saved).language(),
            _ => language,
        };
        let ids = self.facts_for(&session, &ask, saved.as_ref()).await?;
        let mut facts = known(&profile, &ids, wanted);
        let is_cut = facts.len() > MOST_FACTS;
        facts.truncate(MOST_FACTS);
        let needs_facts = !matches!(ask, HelpAsk::Cv { .. } | HelpAsk::Requirements { .. });
        if needs_facts && facts.is_empty() {
            return Err(HelpProblem::NoFacts.into());
        }

        let id = new_id('h')?;
        // A short part of a random name is enough, because it only tells two requests of one person apart.
        let code = &id[id.len() - 6..];
        let languages = Languages {
            request: language,
            answer: wanted,
        };
        let mut question = String::new();
        let hidden = Hidden::of(&profile.person);
        let request = match (&ask, &saved) {
            (HelpAsk::Cv { review }, _) => {
                let review = session.review(review)?;
                let details = details(&profile.person, review);
                let hidden = Hidden::of(&with_details(&profile.person, &details));
                Request::new(code, &Input::Cv(&review.lines), languages, hidden)
            }
            (HelpAsk::Translate { .. }, _) => {
                Request::new(code, &Input::Translate(&facts), languages, hidden)
            }
            (HelpAsk::Requirements { .. }, Some(saved)) => Request::new(
                code,
                &Input::Requirements(&saved.posting),
                languages,
                hidden,
            ),
            (HelpAsk::Reword { .. }, Some(saved)) => Request::new(
                code,
                &Input::Reword(&facts, about(saved)),
                languages,
                hidden,
            ),
            (HelpAsk::Letter { .. }, Some(saved)) => Request::new(
                code,
                &Input::Letter(&facts, about(saved)),
                languages,
                hidden,
            ),
            (HelpAsk::Answer { key, .. }, Some(saved)) => {
                let field = self.answering(&session).field(saved, key)?;
                if !is_for_help(&field) {
                    return Err(HelpProblem::NotForHelp.into());
                }
                question.clone_from(&field.asked.question.label);
                let limit = limit_of(&field.asked.question);
                let input = Input::Answer(&question, limit, &facts, about(saved));
                Request::new(code, &input, languages, hidden)
            }
            (_, None) => return Err(ChangeError::Unfit.into()),
        };
        let help = Help {
            id: id.clone(),
            task: request.task(),
            text: request.text().to_owned(),
            is_cut: is_cut || request.is_cut(),
        };
        session.helps.keep(Held {
            id,
            ask,
            request,
            known: facts,
            language: wanted,
            question,
            offers: Vec::new(),
        });
        Ok(help)
    }

    /// The facts that a request needs, the most important first.
    async fn facts_for(
        &self,
        session: &Session,
        ask: &HelpAsk,
        saved: Option<&SavedJob>,
    ) -> Result<Vec<Id>, AppError> {
        let mut ids = match ask {
            HelpAsk::Cv { .. } | HelpAsk::Requirements { .. } => return Ok(Vec::new()),
            HelpAsk::Translate { facts, .. } => return Ok(facts.clone()),
            HelpAsk::Reword { facts, .. } if !facts.is_empty() => return Ok(facts.clone()),
            HelpAsk::Reword { .. } | HelpAsk::Answer { .. } => Vec::new(),
            HelpAsk::Letter { .. } => match saved {
                Some(saved) => {
                    let view = self.letter_view(session, saved).await?;
                    view.facts.into_iter().map(|fact| fact.id).collect()
                }
                None => Vec::new(),
            },
        };
        if let Some(saved) = saved {
            let maker = self.maker_now(session, &saved.id).await?;
            let profile = maker.confirmed();
            let cv = spawn(move || maker.cv()).await?;
            let chosen = cv.choices.into_iter().map(|choice| choice.id);
            // A fact says its entry, so an entry alone adds nothing.
            let is_text = |id: &Id| profile.entries.iter().all(|entry| entry.id != *id);
            push_new(&mut ids, chosen.filter(is_text));
        }
        Ok(ids)
    }

    /// Reads what a model answered. An answer replaces the one before it.
    ///
    /// # Errors
    ///
    /// Fails if the request is gone or old, or if the text is not its answer. The reason tells what to do.
    pub async fn read_help(&self, id: &str, answer: &str) -> Result<Vec<Proposal>, AppError> {
        let mut session = self.session.lock().await;
        let mut held = session.helps.get(id)?.clone();
        let drafts = held.request.read(answer).map_err(HelpProblem::from)?;
        held.offers.clear();
        let line = |to: To, draft: Draft| {
            let offer = Offer::Line {
                to,
                named: draft.facts,
                added: Vec::new(),
                before: String::new(),
            };
            (offer, draft.text)
        };
        let lines: Vec<(Offer, String)> = match drafts {
            Drafts::Cv(arrangement) => vec![(Offer::Cv(arrangement), String::new())],
            Drafts::Requirements(quotes) => quotes
                .into_iter()
                .map(|quote| (Offer::Quote(quote), String::new()))
                .collect(),
            Drafts::Facts(drafts) => drafts
                .into_iter()
                .filter_map(|draft| {
                    let fact = held.known.get(*draft.facts.first()?)?;
                    Some(line(To::Fact(fact.id.clone()), draft))
                })
                .collect(),
            Drafts::Letter(parts) => parts
                .into_iter()
                .map(|(place, draft)| line(To::Letter(place), draft))
                .collect(),
            Drafts::Answer(draft) => match &held.ask {
                HelpAsk::Answer { key, .. } => vec![line(To::Answer(key.clone()), draft)],
                _ => Vec::new(),
            },
        };
        let saved = self.job_of(&held).await?;
        let mut proposals = Vec::new();
        for (offer, text) in lines {
            held.offers.push(offer);
            let index = held.offers.len() - 1;
            match self
                .proposal_of(&session, &held, index, text, saved.as_ref())
                .await?
            {
                Some(proposal) => {
                    if let Some(Offer::Line { before, .. }) = held.offers.last_mut() {
                        before.clone_from(&proposal.before);
                    }
                    proposals.push(proposal);
                }
                // The person has it already, so it takes no number.
                None => {
                    held.offers.pop();
                }
            }
        }
        if proposals.is_empty() {
            return Err(HelpProblem::Nothing.into());
        }
        session.helps.get(id)?.offers = held.offers;
        Ok(proposals)
    }

    async fn job_of(&self, held: &Held) -> Result<Option<SavedJob>, AppError> {
        match held.ask.job() {
            Some(job) => Ok(Some(self.saved_job(job).await?)),
            None => Ok(None),
        }
    }

    fn compared<'a>(&self, session: &Session, saved: Option<&'a SavedJob>) -> Now<'a> {
        let today = self.now().date();
        Now {
            profile: session.profile.profile.confirmed(),
            saved,
            today: Moment {
                year: today.year(),
                month: Some(today.month()),
            },
        }
    }

    async fn proposal_of(
        &self,
        session: &Session,
        held: &Held,
        index: usize,
        after: String,
        saved: Option<&SavedJob>,
    ) -> Result<Option<Proposal>, AppError> {
        let plain = |spot: Spot, after: String| Proposal {
            spot,
            before: String::new(),
            after,
            marks: Vec::new(),
            facts: Vec::new(),
        };
        let (to, named) = match held.offers.get(index) {
            None => return Ok(None),
            Some(Offer::Cv(arrangement)) => {
                let HelpAsk::Cv { review } = &held.ask else {
                    return Ok(None);
                };
                let review = session.review(review)?;
                let read = read_again(&session.profile.profile, review, arrangement);
                let of_entries = read.entries.iter().map(|entry| entry.facts.len());
                let spot = Spot::Cv {
                    entries: read.entries.len(),
                    facts: read.facts.len() + of_entries.sum::<usize>(),
                    unplaced: read.unplaced.len(),
                };
                return Ok(Some(plain(spot, String::new())));
            }
            Some(Offer::Quote(quote)) => {
                let Some(saved) = saved else {
                    return Ok(None);
                };
                let is_known = saved.job.requirements.iter().any(|asked| {
                    let place = &asked.requirement.place;
                    asked.relevant
                        && place.start <= quote.place.start
                        && quote.place.end <= place.end
                });
                let words = saved.posting.get(quote.place.clone());
                let (false, Some(words)) = (is_known, words) else {
                    return Ok(None);
                };
                let place = units(&saved.posting, &quote.place);
                let spot = Spot::Requirement {
                    start: place.start,
                    end: place.end,
                    required: quote.is_required,
                };
                return Ok(Some(plain(spot, words.to_owned())));
            }
            Some(Offer::Line { to, named, .. }) => (to, named),
        };
        let now = self.compared(session, saved);
        let Some(Spotted { spot, says, .. }) = self.place_of(session, held, to, saved).await?
        else {
            return Ok(None);
        };
        if says == after {
            return Ok(None);
        }
        let facts = named.iter().filter_map(|at| held.known.get(*at));
        Ok(Some(Proposal {
            spot,
            before: says,
            marks: held.marks(index, &after, &now)?,
            after,
            facts: facts.map(|fact| fact.id.clone()).collect(),
        }))
    }

    /// The place of a line and what it says now, when the job still has it.
    async fn place_of(
        &self,
        session: &Session,
        held: &Held,
        to: &To,
        saved: Option<&SavedJob>,
    ) -> Result<Option<Spotted>, AppError> {
        let place = match (to, saved) {
            (To::Fact(id), _) => Spotted {
                spot: Spot::Fact {
                    id: id.clone(),
                    language: held.language,
                },
                says: words_of(&session.profile.profile.confirmed(), id, held.language),
                is_own: true,
            },
            (To::Letter(place), Some(saved)) => {
                let view = self.letter_view(session, saved).await?;
                let part = view.parts.into_iter().find(|part| part.place == *place);
                Spotted {
                    spot: Spot::Letter { place: *place },
                    is_own: part
                        .as_ref()
                        .is_some_and(|part| matches!(part.from, PartFrom::Here)),
                    says: part.map(|part| part.text).unwrap_or_default(),
                }
            }
            (To::Answer(key), Some(saved)) => {
                let field = self.question_of(session, held, saved, key)?;
                Spotted {
                    spot: Spot::Answer { key: key.clone() },
                    says: answer_of(&field),
                    is_own: true,
                }
            }
            (_, None) => return Ok(None),
        };
        Ok(Some(place))
    }

    /// The question of a request, when the form still has it with the same words.
    fn question_of(
        &self,
        session: &Session,
        held: &Held,
        saved: &SavedJob,
        key: &str,
    ) -> Result<Field, AppError> {
        let field = self.answering(session).field(saved, key)?;
        if field.asked.question.label == held.question && is_for_help(&field) {
            Ok(field)
        } else {
            Err(HelpProblem::Old.into())
        }
    }

    /// Looks again at a line that the person changed.
    ///
    /// # Errors
    ///
    /// Fails if the request is gone or old, or if the text is too long.
    pub async fn look_help(
        &self,
        id: &str,
        index: usize,
        text: &str,
    ) -> Result<Vec<HelpMark>, AppError> {
        let mut session = self.session.lock().await;
        let held = session.helps.get(id)?.clone();
        let saved = self.job_of(&held).await?;
        held.marks(index, text, &self.compared(&session, saved.as_ref()))
    }

    /// Puts a proposal in its place, with the words that the person left in it. A line with a mark is not used. It is
    /// one step of undo.
    ///
    /// # Errors
    ///
    /// Fails if the request is gone or old, or if the change is not possible. Everything is then as before.
    pub async fn use_help(&self, id: &str, index: usize, text: &str) -> Result<HelpStep, AppError> {
        let mut session = self.session.lock().await;
        let held = session.helps.get(id)?.clone();
        let mut saved = self.job_of(&held).await?;
        let offer = held.offers.get(index).ok_or(HelpProblem::Gone)?;
        let mut applications = Vec::new();
        let mut library = false;
        let mut job = None;
        match (offer, saved.as_mut()) {
            (Offer::Cv(arrangement), _) => {
                let HelpAsk::Cv { review } = &held.ask else {
                    return Err(ChangeError::Unfit.into());
                };
                let old = session.review(review)?;
                let read = read_again(&session.profile.profile, old, arrangement);
                let next = session.profile.rearranged(review, &new_id('r')?, &read)?;
                self.store.write(&[Write::Dossier(&next)]).await?;
                session.replace(next, None);
            }
            (Offer::Quote(quote), Some(saved)) => {
                let place = units(&saved.posting, &quote.place);
                let id = new_id('q')?;
                let weight = if quote.is_required {
                    Weight::Required
                } else {
                    Weight::Wanted
                };
                let changes = [
                    JobChange::AddRequirement {
                        id: id.clone(),
                        start: place.start,
                        end: place.end,
                    },
                    JobChange::Weigh { id, weight },
                ];
                self.change_job_now(&mut session, saved, &changes, None)
                    .await?;
                job = Some(saved.id.clone());
            }
            (Offer::Line { to, before, .. }, saved) => {
                let place = self
                    .place_of(&session, &held, to, saved.as_deref())
                    .await?
                    .ok_or(ChangeError::Unfit)?;
                // The person wrote other words there after the proposal, and it did not show them.
                if place.is_own && place.says != *before && place.says != text {
                    return Err(HelpProblem::Old.into());
                }
                let now = self.compared(&session, saved.as_deref());
                let marks = held.marks(index, text, &now)?;
                if !marks.is_empty() {
                    return Ok(HelpStep { marks, moved: None });
                }
                match (to, saved) {
                    (To::Fact(id), _) => {
                        let change = Change::WriteWords {
                            id: id.clone(),
                            language: held.language,
                            text: text.to_owned(),
                        };
                        let next = session.profile.changed(&[change])?;
                        if next != *session.profile {
                            self.store.write(&[Write::Dossier(&next)]).await?;
                            session.replace(next, None);
                        }
                    }
                    (To::Letter(place), Some(saved)) => {
                        let change = LetterChange::Write {
                            place: *place,
                            text: text.to_owned(),
                        };
                        self.change_letter_now(&mut session, saved, change, None)
                            .await?;
                        applications.push(saved.id.clone());
                    }
                    (To::Answer(key), Some(saved)) => {
                        let target = Target {
                            job: saved.id.clone(),
                            key: key.clone(),
                        };
                        // It is about this job, so no other form gets it.
                        let reply = Reply::Write {
                            value: Value::Text {
                                text: text.to_owned(),
                            },
                            here: true,
                        };
                        self.reply_now(&mut session, &[target], &reply, None)
                            .await?;
                        applications.push(saved.id.clone());
                        library = true;
                    }
                    (_, None) => return Err(ChangeError::Unfit.into()),
                }
            }
            (Offer::Quote(_), None) => return Err(ChangeError::Unfit.into()),
        }
        Ok(HelpStep {
            marks: Vec::new(),
            moved: Some(Moved {
                view: ProfileView::of(&session),
                job,
                applications,
                library,
                companies: false,
            }),
        })
    }

    /// Adds what the person says is true as a confirmed fact, and looks again at the line with it. It is one step of
    /// undo.
    ///
    /// # Errors
    ///
    /// Fails if the request is gone or old, or if the fact is not possible. The profile is then as before.
    pub async fn affirm_help(
        &self,
        id: &str,
        index: usize,
        text: &str,
        truth: NewTruth,
    ) -> Result<HelpStep, AppError> {
        let mut session = self.session.lock().await;
        let mut held = session.helps.get(id)?.clone();
        let saved = self.job_of(&held).await?;
        let now = self.compared(&session, saved.as_ref());
        let mut found = held.marks(index, text, &now)?.into_iter();
        let alone = Evidence {
            sources: Vec::new(),
            is_cited: false,
            posting: None,
            today: now.today,
        };
        // A consent or the private life of a person is no fact for a CV.
        let is_private = found.any(|mark| mark.kind == MarkKind::Personal)
            || is_personal(&truth.text, held.language, &alone);
        if is_private {
            return Err(ChangeError::Unfit.into());
        }
        let new = new_id('f')?;
        let add = Change::AddFact {
            id: new.clone(),
            entry: truth.entry,
            fact: truth.fact,
            language: held.language,
            text: truth.text,
            at: usize::MAX,
        };
        let next = session.profile.changed(&[add])?;
        // A job that is still a draft supports nothing.
        if next.profile.confirmed().fact(&new).is_none() {
            return Err(ChangeError::Unfit.into());
        }
        let Some(Offer::Line { added, .. }) = held.offers.get_mut(index) else {
            return Err(ChangeError::Unfit.into());
        };
        added.push(new);
        let now = Now {
            profile: next.profile.confirmed(),
            ..self.compared(&session, saved.as_ref())
        };
        let marks = held.marks(index, text, &now)?;
        self.store.write(&[Write::Dossier(&next)]).await?;
        session.replace(next, None);
        session.helps.get(id)?.offers = held.offers;
        Ok(HelpStep {
            marks,
            moved: Some(Moved {
                view: ProfileView::of(&session),
                job: None,
                applications: Vec::new(),
                library: false,
                companies: false,
            }),
        })
    }

    /// Forgets a request.
    pub async fn end_help(&self, id: &str) {
        let mut session = self.session.lock().await;
        session.helps.waiting.retain(|held| held.id != id);
        session.helps.stop(id);
    }
}

impl Session {
    fn review(&self, id: &str) -> Result<&Review, AppError> {
        let review = self.profile.reviews.iter().find(|review| review.id == id);
        review.ok_or_else(|| ChangeError::Unknown(id.to_owned()).into())
    }
}

/// What a fact or an introduction says in a language, or nothing.
fn words_of(profile: &Confirmed, id: &str, language: Language) -> String {
    let fact = profile.fact(id).map(|fact| &fact.words);
    let introduction = || {
        let mut all = profile.introductions.iter();
        all.find(|one| one.id == id).map(|one| &one.words)
    };
    let words = fact.or_else(introduction);
    words
        .and_then(|words| words.get(language))
        .unwrap_or_default()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use lg_core::dossier::Dossier;
    use lg_core::profile::State as FactState;
    use lg_forms::kind::Question;

    use super::*;
    use crate::{FormData, Setting};

    const PERSON: &str = include_str!("../../../fixtures/people/mariana-lopez.json");
    const POSTING: &str = "Enfermera general\nEmpresa: Hospital Las Jacarandas\n\nRequisitos:\n\
        - Curación de heridas\n- Trato amable\n\nQuiénes somos\n\
        Un hospital de Puebla donde el rol se lleva en Excel.\n";
    const WHY: &str = "¿Por qué te interesa este puesto?";
    const CV: &str = "Inés Robledo\nines@example.com | 33 5550 0118\n\nEXPERIENCIA\n\
        Tienda Roble 2018 - 2021 Cajera\nCobré a 200 clientes al día\n";

    async fn app() -> App {
        let dossier = Dossier {
            profile: serde_json::from_str(PERSON).expect("an invented person"),
            ..Dossier::default()
        };
        with(&dossier).await
    }

    async fn with(dossier: &Dossier) -> App {
        let app = App::sample(dossier, None).await.expect("an app");
        let on = Setting::Help(true);
        app.save_setting(on).await.expect("a stored switch");
        app
    }

    async fn job(app: &App) -> Id {
        app.add_job(POSTING).await.expect("a job").view.row.id
    }

    async fn ask(app: &App, ask: HelpAsk) -> Help {
        app.ask_help(ask, Language::Es).await.expect("a request")
    }

    async fn reword(app: &App, job: &Id, facts: &[&str]) -> Help {
        let facts = facts.iter().map(|id| (*id).to_owned()).collect();
        let job = job.clone();
        ask(app, HelpAsk::Reword { job, facts }).await
    }

    fn code(help: &Help) -> &str {
        &help.id[help.id.len() - 6..]
    }

    /// The answer of a chat, with words around it.
    fn answer(help: &Help, rest: &str) -> String {
        let code = code(help);
        format!("Claro, aquí está:\n```json\n{{\"request\":\"{code}\",{rest}}}\n```\nSuerte.")
    }

    fn lines(help: &Help, lines: &[(usize, &str)]) -> String {
        let lines: Vec<String> = lines
            .iter()
            .map(|(fact, text)| format!(r#"{{"fact":{fact},"text":"{text}"}}"#))
            .collect();
        answer(help, &format!(r#""lines":[{}]"#, lines.join(",")))
    }

    async fn read(app: &App, help: &Help, answer: &str) -> Vec<Proposal> {
        app.read_help(&help.id, answer).await.expect("proposals")
    }

    /// Why something is refused.
    fn problem<T: fmt::Debug>(result: Result<T, AppError>) -> HelpProblem {
        match result.expect_err("a refusal") {
            AppError::Help(problem) => problem,
            other => panic!("another refusal: {other}"),
        }
    }

    async fn says(app: &App, fact: &str, language: Language) -> String {
        let session = app.session.lock().await;
        words_of(&session.profile.profile.confirmed(), fact, language)
    }

    async fn form(app: &App, job: &Id, label: &str, input: FieldInput) -> String {
        let question = Question {
            label: label.to_owned(),
            input,
            ..Question::default()
        };
        let questions = vec![question];
        let sheet = app.receive_form(job, FormData::Page { questions }).await;
        let fields = sheet.expect("a form").fields;
        fields[0].asked.key.clone()
    }

    #[tokio::test]
    async fn better_words_for_a_fact_go_in_the_profile_as_one_step() {
        let app = app().await;
        let job = job(&app).await;
        let help = reword(&app, &job, &["f4", "f3"]).await;
        assert!(help.text.contains("rol mensual de guardias"));
        let new = "Preparo en Excel el rol mensual de guardias de todo el piso.";
        let old = says(&app, "f4", Language::Es).await;
        let proposals = read(&app, &help, &lines(&help, &[(1, new)])).await;
        assert_eq!(proposals.len(), 1);
        assert_eq!(proposals[0].before, old);
        assert_eq!(proposals[0].after, new);
        assert_eq!(proposals[0].facts, ["f4"]);
        assert_eq!(proposals[0].marks, []);
        assert_eq!(says(&app, "f4", Language::Es).await, old);

        let step = app.use_help(&help.id, 0, new).await.expect("a step");
        assert!(step.moved.is_some());
        assert_eq!(says(&app, "f4", Language::Es).await, new);
        app.undo().await.expect("an undo");
        assert_eq!(says(&app, "f4", Language::Es).await, old);
    }

    #[tokio::test]
    async fn a_line_with_something_new_waits_until_the_person_removes_it_or_says_that_it_is_true() {
        let app = app().await;
        let job = job(&app).await;
        let help = reword(&app, &job, &["f4"]).await;
        let new = "Elaboro el rol mensual de guardias en Excel y Kronos para 45 personas.";
        let proposals = read(&app, &help, &lines(&help, &[(1, new)])).await;
        let marked: Vec<String> = proposals[0]
            .marks
            .iter()
            .map(|mark| {
                let units: Vec<u16> = new.encode_utf16().collect();
                String::from_utf16(&units[mark.start..mark.end]).expect("whole letters")
            })
            .collect();
        assert_eq!(marked, ["Kronos", "45"]);

        let old = says(&app, "f4", Language::Es).await;
        let step = app.use_help(&help.id, 0, new).await.expect("a look");
        assert_eq!(step.marks.len(), 2);
        assert!(step.moved.is_none());
        assert_eq!(says(&app, "f4", Language::Es).await, old);

        let less = "Elaboro el rol mensual de guardias en Excel y Kronos.";
        let marks = app.look_help(&help.id, 0, less).await.expect("a look");
        assert_eq!(marks.len(), 1);
        let truth = NewTruth {
            entry: Some("e1".to_owned()),
            fact: FactKind::Skill,
            text: "Kronos".to_owned(),
        };
        let step = app.affirm_help(&help.id, 0, less, truth).await;
        assert_eq!(step.expect("a fact").marks, []);
        let step = app.use_help(&help.id, 0, less).await.expect("a step");
        assert!(step.moved.is_some());
        assert_eq!(says(&app, "f4", Language::Es).await, less);

        // Without the new fact, the same words have no support again.
        app.undo().await.expect("an undo");
        app.undo().await.expect("an undo");
        let marks = app.look_help(&help.id, 0, less).await.expect("a look");
        assert_eq!(marks.len(), 1);
    }

    #[tokio::test]
    async fn an_answer_to_facts_that_changed_is_old() {
        let app = app().await;
        let job = job(&app).await;
        let help = reword(&app, &job, &["f4"]).await;
        let new = "Preparo en Excel el rol mensual de guardias.";
        read(&app, &help, &lines(&help, &[(1, new)])).await;
        let change = Change::WriteWords {
            id: "f4".to_owned(),
            language: Language::Es,
            text: "Elaboro el rol de guardias.".to_owned(),
        };
        app.change(&[change], None).await.expect("a change");
        assert_eq!(
            problem(app.use_help(&help.id, 0, new).await),
            HelpProblem::Old
        );
        let again = lines(&help, &[(1, new)]);
        assert_eq!(
            problem(app.read_help(&help.id, &again).await),
            HelpProblem::Old
        );
        assert_eq!(
            says(&app, "f4", Language::Es).await,
            "Elaboro el rol de guardias."
        );
    }

    #[tokio::test]
    async fn each_wrong_answer_says_what_is_wrong() {
        let app = app().await;
        let job = job(&app).await;
        let help = reword(&app, &job, &["f4"]).await;
        let other = reword(&app, &job, &["f3"]).await;
        let same = says(&app, "f4", Language::Es).await;
        for (answer, wrong) in [
            (String::new(), HelpProblem::Empty),
            ("No puedo ayudar con eso.".to_owned(), HelpProblem::NoObject),
            (
                lines(&other, &[(1, "Reviso el carro rojo.")]),
                HelpProblem::OtherRequest,
            ),
            (answer(&help, r#""text":"hola""#), HelpProblem::WrongForm),
            (lines(&help, &[(1, &same)]), HelpProblem::Nothing),
        ] {
            assert_eq!(problem(app.read_help(&help.id, &answer).await), wrong);
        }
        app.end_help(&help.id).await;
        let late = lines(&help, &[(1, "Elaboro el rol.")]);
        assert_eq!(
            problem(app.read_help(&help.id, &late).await),
            HelpProblem::Gone
        );
    }

    #[tokio::test]
    async fn a_second_answer_takes_the_place_of_the_first() {
        let app = app().await;
        let job = job(&app).await;
        let help = reword(&app, &job, &["f4", "f3"]).await;
        let first = "Preparo en Excel el rol mensual de guardias.";
        let second = "Reviso el carro rojo cada noche.";
        read(&app, &help, &lines(&help, &[(1, first)])).await;
        // A line that says the same as the profile has no number, so the next one is still the first.
        let same = says(&app, "f4", Language::Es).await;
        let both = lines(&help, &[(1, &same), (2, second)]);
        let proposals = read(&app, &help, &both).await;
        assert_eq!(proposals.len(), 1);
        app.use_help(&help.id, 0, second).await.expect("a step");
        assert_eq!(says(&app, "f3", Language::Es).await, second);
        assert_eq!(says(&app, "f4", Language::Es).await, same);
        assert_eq!(
            problem(app.use_help(&help.id, 1, second).await),
            HelpProblem::Gone
        );
    }

    #[tokio::test]
    async fn a_translation_fills_only_its_language() {
        let app = app().await;
        let empty = Change::WriteWords {
            id: "f3".to_owned(),
            language: Language::En,
            text: String::new(),
        };
        app.change(&[empty], None).await.expect("a change");
        let translate = HelpAsk::Translate {
            language: Language::En,
            facts: vec!["f3".to_owned()],
        };
        let help = ask(&app, translate).await;
        assert!(help.text.contains("carro rojo"));
        let new = "I check the crash cart every night and record what is missing.";
        let proposals = read(&app, &help, &lines(&help, &[(1, new)])).await;
        assert_eq!(proposals[0].before, "");
        assert_eq!(proposals[0].marks, []);
        let spanish = says(&app, "f3", Language::Es).await;
        app.use_help(&help.id, 0, new).await.expect("a step");
        assert_eq!(says(&app, "f3", Language::En).await, new);
        assert_eq!(says(&app, "f3", Language::Es).await, spanish);
    }

    #[tokio::test]
    async fn a_part_of_a_letter_changes_only_the_letter_of_its_job() {
        let app = app().await;
        let job = job(&app).await;
        let help = ask(&app, HelpAsk::Letter { job: job.clone() }).await;
        let opening = "Soy enfermera y me interesa el puesto de Enfermera general.";
        let parts = format!(r#""parts":[{{"part":"opening","text":"{opening}","facts":[]}}]"#);
        let proposals = read(&app, &help, &answer(&help, &parts)).await;
        assert_eq!(proposals.len(), 1);
        assert_eq!(
            proposals[0].spot,
            Spot::Letter {
                place: Place::Opening
            }
        );
        let before = app.profile().await;
        let step = app.use_help(&help.id, 0, opening).await.expect("a step");
        let moved = step.moved.expect("a change");
        assert_eq!(moved.applications, std::slice::from_ref(&job));
        let letter = app.letter(&job).await.expect("a letter");
        let mut parts = letter.parts.iter();
        let part = parts.find(|part| part.place == Place::Opening);
        assert_eq!(part.expect("an opening").text, opening);
        assert_eq!(before.dossier.profile, app.profile().await.dossier.profile);
    }

    #[tokio::test]
    async fn an_open_question_gets_a_draft_that_only_its_job_keeps() {
        let app = app().await;
        let job = job(&app).await;
        let key = form(&app, &job, WHY, FieldInput::LongText).await;
        let question = HelpAsk::Answer {
            job: job.clone(),
            key: key.clone(),
        };
        let help = ask(&app, question).await;
        assert!(help.text.contains(WHY));
        let text = "Me interesa porque trabajo en medicina interna.";
        let rest = format!(r#""text":"{text}","facts":[]"#);
        let proposals = read(&app, &help, &answer(&help, &rest)).await;
        assert_eq!(proposals[0].spot, Spot::Answer { key: key.clone() });
        assert_eq!(proposals[0].before, "");
        app.use_help(&help.id, 0, text).await.expect("a step");
        let sheet = app.sheet(&job).await.expect("the answers");
        assert_eq!(answer_of(&sheet.fields[0]), text);
        assert_eq!(app.library(Language::Es).await.answers.len(), 0);

        // The same place has another question now.
        form(&app, &job, "¿Qué te motiva?", FieldInput::LongText).await;
        assert!(app.use_help(&help.id, 0, text).await.is_err());
    }

    #[tokio::test]
    async fn newer_words_of_the_person_stay() {
        let app = app().await;
        let job = job(&app).await;
        let write = async |text: &str| {
            let change = LetterChange::Write {
                place: Place::Opening,
                text: text.to_owned(),
            };
            app.change_letter(&job, change, None).await
        };
        let help = ask(&app, HelpAsk::Letter { job: job.clone() }).await;
        let opening = "Soy enfermera y me interesa el puesto de Enfermera general.";
        let parts = format!(r#""parts":[{{"part":"opening","text":"{opening}","facts":[]}}]"#);
        read(&app, &help, &answer(&help, &parts)).await;
        write("Lo escribí yo.").await.expect("a letter");
        let refused = app.use_help(&help.id, 0, opening).await;
        assert_eq!(problem(refused), HelpProblem::Old);
        // After another look at the answer, the person sees both.
        let proposals = read(&app, &help, &answer(&help, &parts)).await;
        assert_eq!(proposals[0].before, "Lo escribí yo.");
        let step = app.use_help(&help.id, 0, opening).await.expect("a step");
        assert!(step.moved.is_some());

        let key = form(&app, &job, WHY, FieldInput::LongText).await;
        let question = HelpAsk::Answer {
            job: job.clone(),
            key: key.clone(),
        };
        let help = ask(&app, question).await;
        let text = "Me interesa porque trabajo en medicina interna.";
        let rest = format!(r#""text":"{text}","facts":[]"#);
        read(&app, &help, &answer(&help, &rest)).await;
        let target = Target {
            job: job.clone(),
            key,
        };
        let own = Reply::Write {
            value: Value::Text {
                text: "Lo escribí yo.".to_owned(),
            },
            here: true,
        };
        app.reply(&[target], &own, None).await.expect("an answer");
        let refused = app.use_help(&help.id, 0, text).await;
        assert_eq!(problem(refused), HelpProblem::Old);
        let sheet = app.sheet(&job).await.expect("the answers");
        assert_eq!(answer_of(&sheet.fields[0]), "Lo escribí yo.");
    }

    #[tokio::test]
    async fn a_private_matter_never_becomes_a_fact_through_the_help() {
        let app = app().await;
        let job = job(&app).await;
        let help = reword(&app, &job, &["f4"]).await;
        let line = "Elaboro el rol mensual de guardias en Excel y Kronos.";
        read(&app, &help, &lines(&help, &[(1, line)])).await;
        let before = app.profile().await;
        for text in ["Kronos, y estoy casada", "Tengo 34 años y uso Kronos"] {
            let truth = NewTruth {
                entry: None,
                fact: FactKind::Skill,
                text: text.to_owned(),
            };
            let refused = app.affirm_help(&help.id, 0, line, truth).await;
            assert!(
                matches!(refused, Err(AppError::Change(ChangeError::Unfit))),
                "{text}"
            );
        }
        assert_eq!(before.dossier.profile, app.profile().await.dossier.profile);
    }

    #[tokio::test]
    async fn a_model_can_say_that_the_facts_are_not_enough() {
        let app = app().await;
        let job = job(&app).await;
        let key = form(&app, &job, WHY, FieldInput::LongText).await;
        let help = ask(&app, HelpAsk::Answer { job, key }).await;
        let empty = answer(&help, r#""text":" ","facts":[]"#);
        let refused = app.read_help(&help.id, &empty).await;
        assert_eq!(problem(refused), HelpProblem::NotEnough);
    }

    #[test]
    fn a_question_can_say_how_long_its_answer_is() {
        let question = |label: &str, description: &str| Question {
            label: label.to_owned(),
            description: description.to_owned(),
            ..Question::default()
        };
        for (label, description, limit) in [
            ("Why us? (max 300 characters)", "", Some(300)),
            ("¿Por qué?", "Máximo 1,500 caracteres.", Some(1_500)),
            ("Why us?", "In 50 words or less", Some(250)),
            ("Why us, in 100 words?", "At most 400 letters", Some(400)),
            ("Tell us about 3 projects", "", None),
            ("Why? 0 words", "", None),
        ] {
            assert_eq!(limit_of(&question(label, description)), limit, "{label}");
        }
    }

    #[tokio::test]
    async fn no_model_gets_a_question_that_only_the_person_answers() {
        let app = app().await;
        let job = job(&app).await;
        for (label, input) in [
            ("¿Tienes alguna discapacidad?", FieldInput::LongText),
            ("Pretensión salarial", FieldInput::Text),
            ("¿Tienes permiso para trabajar en México?", FieldInput::Text),
            ("¿Cuándo puedes empezar?", FieldInput::Text),
            ("Xyz qwerty", FieldInput::LongText),
        ] {
            let key = form(&app, &job, label, input).await;
            let question = HelpAsk::Answer {
                job: job.clone(),
                key,
            };
            let result = app.ask_help(question, Language::Es).await;
            assert_eq!(problem(result), HelpProblem::NotForHelp, "{label}");
        }
    }

    #[tokio::test]
    async fn words_of_the_posting_become_a_requirement() {
        let app = app().await;
        let job = job(&app).await;
        let help = ask(&app, HelpAsk::Requirements { job: job.clone() }).await;
        let known = r#"{"quote":"Curación de heridas","required":true}"#;
        let new = r#"{"quote":"se lleva en Excel","required":false}"#;
        let invented = r#"{"quote":"Inglés avanzado","required":true}"#;
        let rest = format!(r#""requirements":[{known},{new},{invented}]"#);
        let proposals = read(&app, &help, &answer(&help, &rest)).await;
        assert_eq!(proposals.len(), 1);
        assert_eq!(proposals[0].after, "se lleva en Excel");
        let step = app.use_help(&help.id, 0, "").await.expect("a step");
        assert_eq!(step.moved.expect("a change").job, Some(job.clone()));
        let saved = app.saved_job(&job).await.expect("the job");
        let mut asked = saved.job.requirements.iter();
        let added =
            asked.find(|one| saved.posting[one.requirement.place.clone()] == *"se lleva en Excel");
        assert_eq!(
            added.expect("a requirement").requirement.weight,
            Weight::Wanted
        );
    }

    #[tokio::test]
    async fn another_reading_of_a_file_is_a_review_with_drafts() {
        let first = lg_import::bring(CV.as_bytes()).expect("a file");
        let dossier = Dossier::default()
            .received("r1", "cv.txt", &first)
            .expect("a review")
            .expect("something new");
        let app = with(&dossier).await;
        let review = HelpAsk::Cv {
            review: "r1".to_owned(),
        };
        let help = ask(&app, review).await;
        for hidden in ["Inés", "Robledo", "ines@example.com", "5550"] {
            assert!(!help.text.contains(hidden), "{hidden}");
        }
        let line = |words: &str| {
            let mut lines = help.text.lines();
            let line = lines.find(|line| line.contains(words)).expect("the line");
            let number = line.split(':').next().expect("a number");
            number.trim().parse::<usize>().expect("a number")
        };
        let rest = format!(
            r#""entries":[{{"kind":"job","role":"Cajera","organization":"Tienda Roble","lines":[{}],"facts":[{{"text":"Cobré a 200 clientes al día","lines":[{}]}}]}}]"#,
            line("Tienda Roble"),
            line("200 clientes"),
        );
        let proposals = read(&app, &help, &answer(&help, &rest)).await;
        let Spot::Cv { entries, facts, .. } = proposals[0].spot else {
            panic!("another proposal");
        };
        assert_eq!((entries, facts), (1, 1));
        app.use_help(&help.id, 0, "").await.expect("a step");
        let profile = app.profile().await.dossier.profile.clone();
        assert_eq!(profile.entries.len(), 1);
        assert_eq!(profile.entries[0].organization, "Tienda Roble");
        assert!(
            profile
                .entries
                .iter()
                .all(|entry| entry.state == FactState::Draft)
        );
        app.undo().await.expect("an undo");
        assert_eq!(*app.profile().await.dossier, dossier);
    }

    #[tokio::test]
    async fn a_request_never_has_the_contact_details() {
        let app = app().await;
        let job = job(&app).await;
        let mine = Change::AddFact {
            id: "x1".to_owned(),
            entry: None,
            fact: FactKind::Skill,
            language: Language::Es,
            text: "Atiendo en mariana.lopez@example.com y en el 222 555 0118".to_owned(),
            at: 0,
        };
        app.change(&[mine], None).await.expect("a change");
        for help in [
            reword(&app, &job, &["x1", "f1"]).await,
            ask(&app, HelpAsk::Letter { job: job.clone() }).await,
        ] {
            for hidden in ["Mariana", "Tecuapetla", "example.com", "555 0118"] {
                assert!(!help.text.contains(hidden), "{hidden}");
            }
        }
    }

    #[tokio::test]
    async fn only_the_newest_requests_wait() {
        let app = app().await;
        let job = job(&app).await;
        let first = reword(&app, &job, &["f4"]).await;
        for _ in 0..MOST_REQUESTS {
            reword(&app, &job, &["f3"]).await;
        }
        let late = lines(&first, &[(1, "Elaboro el rol.")]);
        assert_eq!(
            problem(app.read_help(&first.id, &late).await),
            HelpProblem::Gone
        );
    }

    #[tokio::test]
    async fn without_facts_there_is_nothing_to_ask() {
        let app = with(&Dossier::default()).await;
        let job = job(&app).await;
        let result = app.ask_help(HelpAsk::Letter { job }, Language::Es).await;
        assert_eq!(problem(result), HelpProblem::NoFacts);
    }

    #[tokio::test]
    async fn the_help_is_off_until_the_person_wants_it() {
        let app = App::sample(&Dossier::default(), None)
            .await
            .expect("an app");
        let job = job(&app).await;
        let asked = HelpAsk::Requirements { job };
        assert_eq!(
            problem(app.ask_help(asked.clone(), Language::Es).await),
            HelpProblem::Off
        );
        app.save_setting(Setting::Help(true)).await.expect("on");
        let help = ask(&app, asked).await;
        app.save_setting(Setting::Help(false)).await.expect("off");
        app.save_setting(Setting::Help(true)).await.expect("on");
        assert_eq!(
            problem(app.read_help(&help.id, "{}").await),
            HelpProblem::Gone
        );
    }
}
