//! The CV for one job. It is made again each time from the profile, the requirements that count and the decisions of
//! the person, so it is never older than they are.

use std::sync::Arc;

use lg_core::date::PartialDate;
use lg_core::design::Look;
use lg_core::dossier::Dossier;
use lg_core::letter::Letter;
use lg_core::profile::Confirmed;
use lg_document::compose::{Content, compose};
use lg_document::model::Document;
use lg_document::{DocumentError, page};
use lg_forms::form::Form;
use lg_jobs::job::Job;
use lg_jobs::plan::Plan;
use lg_match::cover::{Coverage, cover};
use lg_match::select::{Choice, Limits, Selection, rank};
use lg_store::SavedJob;
use serde::Serialize;

use crate::answers::Application;
use crate::letter::Progress;
use crate::session::Session;
use crate::{App, AppError};

/// A CV with the reasons for everything that it has.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Cv {
    /// What it says.
    pub document: Document,
    /// How many pages it has.
    pub pages: usize,
    /// It needs more pages than the person allows, because of what the person keeps or of what every CV has.
    pub is_longer: bool,
    /// Why each introduction, entry and fact is here.
    pub choices: Vec<Choice>,
    /// What the whole profile answers to each requirement that counts.
    pub coverage: Vec<Coverage>,
    /// What the person decided.
    pub plan: Plan,
}

/// Chooses what answers a job and fits in its pages.
///
/// The space is measured without the decisions of the person. So a line that the person leaves out does not bring
/// another one in, and a line that the person keeps changes nothing when it is already there.
pub(crate) fn cv(
    profile: &Confirmed,
    posting: &str,
    job: &Job,
    look: Look,
    today: PartialDate,
) -> Result<Cv, DocumentError> {
    let allowed = job.plan.length.pages();
    let language = job.plan.language.unwrap_or(job.about.language);
    let limits = Limits::of(allowed);
    let ranking = rank(
        profile,
        posting,
        &job.requirements,
        &job.plan,
        limits,
        today,
    );
    let document =
        |selection: &Selection| compose(profile, &content(selection), language).looking(look);
    let fits = |selection: &Selection| Ok(page::count(&document(selection))? <= allowed);

    let space = most(ranking.most(), |count| fits(&ranking.undecided(count)))?;
    let lines = most(space, |count| fits(&ranking.best(count)))?;
    let selection = ranking.best(lines);
    let document = document(&selection);
    let pages = page::count(&document)?;
    let Selection {
        introduction,
        entries,
        facts,
    } = selection;
    Ok(Cv {
        document,
        pages,
        is_longer: pages > allowed,
        choices: introduction
            .into_iter()
            .chain(entries)
            .chain(facts)
            .collect(),
        coverage: cover(profile, posting, &job.requirements),
        plan: job.plan.clone(),
    })
}

fn content(selection: &Selection) -> Content {
    let names = |choices: &[Choice]| choices.iter().map(|choice| choice.id.clone()).collect();
    Content {
        introduction: selection
            .introduction
            .as_ref()
            .map(|choice| choice.id.clone()),
        entries: names(&selection.entries),
        facts: names(&selection.facts),
    }
}

/// The highest number up to `limit` that fits, or 0 when none does. If a number fits, each lower one does too.
fn most(
    limit: usize,
    fits: impl Fn(usize) -> Result<bool, DocumentError>,
) -> Result<usize, DocumentError> {
    // Often everything fits, or the space is already known.
    if limit == 0 || fits(limit)? {
        return Ok(limit);
    }
    let (mut fitting, mut too_many) = (0, limit);
    while too_many - fitting > 1 {
        let middle = usize::midpoint(fitting, too_many);
        if fits(middle)? {
            fitting = middle;
        } else {
            too_many = middle;
        }
    }
    Ok(fitting)
}

/// Everything that the documents of one job need, taken at one moment.
#[derive(PartialEq, Eq)]
pub(crate) struct Maker {
    dossier: Arc<Dossier>,
    pub(crate) saved: SavedJob,
    look: Look,
    today: PartialDate,
    /// The letter, when it is ready. One that the person still writes does not make the documents again.
    pub(crate) letter: Option<Document>,
}

impl Maker {
    pub(crate) fn confirmed(&self) -> Confirmed {
        self.dossier.profile.confirmed()
    }

    pub(crate) fn cv(&self) -> Result<Cv, DocumentError> {
        cv(
            &self.confirmed(),
            &self.saved.posting,
            &self.saved.job,
            self.look,
            self.today,
        )
    }
}

/// Runs work that takes time without stopping the others.
pub(crate) async fn spawn<T, E>(
    work: impl FnOnce() -> Result<T, E> + Send + 'static,
) -> Result<T, AppError>
where
    T: Send + 'static,
    E: Send + 'static,
    AppError: From<E>,
{
    Ok(tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| DocumentError::Layout(error.to_string()))??)
}

impl App {
    pub(crate) async fn cv_maker(&self, id: &str) -> Result<Maker, AppError> {
        let session = self.session.lock().await;
        self.maker_now(&session, id).await
    }

    /// Needs the session, so nothing changes while it reads.
    pub(crate) async fn maker_now(&self, session: &Session, id: &str) -> Result<Maker, AppError> {
        let saved = self.saved_job(id).await?;
        let look = self.settings().await?.look();
        let letter = match self.answering(session).letter(&Application::from(&saved)) {
            Progress::Ready(letter) => Some(letter.looking(look)),
            Progress::Absent | Progress::Unfinished => None,
        };
        Ok(Maker {
            // The answers of the form change nothing in a document, so an answer does not make it again.
            saved: SavedJob {
                form: Form::default(),
                letter: Letter::default(),
                ..saved
            },
            dossier: session.profile.clone(),
            look,
            today: PartialDate::Day(self.now().date()),
            letter,
        })
    }

    /// Makes the CV for a job.
    ///
    /// # Errors
    ///
    /// Fails if the job does not exist or its page cannot be laid out.
    pub async fn cv(&self, id: &str) -> Result<Cv, AppError> {
        let maker = self.cv_maker(id).await?;
        spawn(move || maker.cv()).await
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use lg_core::design::Paper;
    use lg_core::language::{Language, Words};
    use lg_core::profile::{
        End, Entry, EntryKind, Fact, FactKind, Id, Introduction, Origin, Profile, State,
    };
    use lg_document::model::Block;
    use lg_jobs::job::JobChange;
    use lg_jobs::plan::{Decision, Length};
    use proptest::prelude::*;
    use proptest::sample::{Index, select};

    use crate::Setting;

    use super::*;

    const YEAR: i16 = 2026;
    const TODAY: PartialDate = PartialDate::Year(YEAR);
    const POSTING: &str = "Encargada de cocina\n\nRequisitos:\n- Experiencia en control de inventarios\n\
        - Capacitar personal nuevo\n- Inglés intermedio\n\nDeseable:\n- Manejo de caja\n- Excel";
    /// Some answer the posting, and some do not.
    const TEXTS: [&str; 8] = [
        "Controlé el inventario de la cocina",
        "Capacité a 6 personas nuevas",
        "Hice el corte de caja cada noche",
        "Preparé informes en Excel",
        "Atendí a los clientes",
        "Organicé las entregas de los proveedores durante la temporada alta",
        "Limpié y ordené el almacén",
        "Reparé las bicicletas del taller",
    ];

    fn state() -> impl Strategy<Value = State> {
        prop_oneof![5 => Just(State::Confirmed), 1 => Just(State::Draft)]
    }

    fn a_fact(kind: impl Strategy<Value = FactKind>) -> impl Strategy<Value = Fact> {
        let text = (select(&TEXTS[..]), 1..6_usize);
        (text, kind, state(), any::<bool>()).prop_map(|((text, times), kind, state, starred)| {
            Fact {
                kind,
                words: Words::one(Language::Es, [text].repeat(times).join(", ")),
                state,
                starred,
                id: Id::new(),
                origin: Origin::Typed,
            }
        })
    }

    fn an_entry() -> impl Strategy<Value = Entry> {
        let kind = select(vec![
            EntryKind::Job,
            EntryKind::Job,
            EntryKind::Job,
            EntryKind::Study,
            EntryKind::Project,
            EntryKind::Course,
            EntryKind::Volunteer,
        ]);
        let end = prop_oneof![
            Just(End::Unknown),
            Just(End::Current),
            (0..25_i16).prop_map(|years| End::On(PartialDate::Year(YEAR - years))),
        ];
        let facts = prop::collection::vec(a_fact(Just(FactKind::Statement)), 0..7);
        (kind, end, facts, state()).prop_map(|(kind, end, facts, state)| Entry {
            kind,
            organization: "Casa Nube".to_owned(),
            role: Words::one(Language::Es, "Encargada de turno"),
            end,
            facts,
            state,
            id: Id::new(),
            place: String::new(),
            start: None,
            origin: Origin::Typed,
        })
    }

    fn an_introduction() -> impl Strategy<Value = Introduction> {
        (select(&TEXTS[..]), 1..12_usize, state()).prop_map(|(text, times, state)| Introduction {
            id: Id::new(),
            direction: "cocina".to_owned(),
            words: Words::one(Language::Es, [text].repeat(times).join(", ")),
            state,
            origin: Origin::Typed,
        })
    }

    /// A person with a name for each thing.
    fn a_profile() -> impl Strategy<Value = Profile> {
        let entries = prop::collection::vec(an_entry(), 0..9);
        let kind = prop_oneof![Just(FactKind::Skill), Just(FactKind::License)];
        let facts = prop::collection::vec(a_fact(kind), 0..16);
        let introductions = prop::collection::vec(an_introduction(), 0..3);
        (introductions, entries, facts).prop_map(|(mut introductions, mut entries, mut facts)| {
            for (number, one) in introductions.iter_mut().enumerate() {
                one.id = format!("i{number}");
            }
            for (number, entry) in entries.iter_mut().enumerate() {
                entry.id = format!("e{number}");
                for (place, fact) in entry.facts.iter_mut().enumerate() {
                    fact.id = format!("e{number}f{place}");
                }
            }
            for (number, fact) in facts.iter_mut().enumerate() {
                fact.id = format!("s{number}");
            }
            let mut profile = Profile {
                introductions,
                entries,
                facts,
                ..Profile::default()
            };
            profile.person.name = "Lucía Ferrer".to_owned();
            profile.person.country = "MX".to_owned();
            profile
        })
    }

    fn names(profile: &Profile) -> Vec<Id> {
        let entries = profile.entries.iter().map(|entry| entry.id.clone());
        let facts = profile.all_facts().map(|(_, fact)| fact.id.clone());
        let introductions = profile.introductions.iter().map(|one| one.id.clone());
        introductions.chain(entries).chain(facts).collect()
    }

    fn some(names: &[Id], places: &[Index]) -> BTreeSet<Id> {
        if names.is_empty() {
            return BTreeSet::new();
        }
        places
            .iter()
            .map(|place| place.get(names).clone())
            .collect()
    }

    fn places(most: usize) -> impl Strategy<Value = Vec<Index>> {
        prop::collection::vec(any::<Index>(), 0..most)
    }

    fn job(plan: Plan) -> Job {
        Job {
            plan,
            ..Job::read(POSTING, jiff::civil::date(YEAR, 3, 10))
        }
    }

    fn made(profile: &Profile, plan: Plan) -> Cv {
        cv(
            &profile.confirmed(),
            POSTING,
            &job(plan),
            Look::default(),
            TODAY,
        )
        .expect("a CV")
    }

    /// Each line of a document with the name of what it comes from. The text of an entry is its title.
    fn lines(document: &Document) -> Vec<(Id, String)> {
        let blocks = document.sections.iter().flat_map(|section| &section.blocks);
        let mut all = Vec::new();
        for block in blocks {
            let lines = match block {
                Block::Paragraph(line) => std::slice::from_ref(line),
                Block::Entry(entry) => {
                    all.push((entry.source.clone(), entry.title.clone()));
                    &entry.points
                }
                Block::Run { lines, .. } | Block::List { lines } => lines,
            };
            let lines = lines.iter();
            all.extend(lines.map(|line| (line.source.clone(), line.text.clone())));
        }
        all
    }

    fn sources(cv: &Cv) -> BTreeSet<Id> {
        lines(&cv.document).into_iter().map(|(id, _)| id).collect()
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 48, failure_persistence: None, ..ProptestConfig::default() })]

        #[test]
        fn a_cv_keeps_its_promises(
            profile in a_profile(),
            keep in places(5),
            leave_out in places(5),
            length in select(vec![Length::One, Length::Two, Length::Three]),
        ) {
            let all = names(&profile);
            let keep = some(&all, &keep);
            let leave_out: BTreeSet<Id> = some(&all, &leave_out).difference(&keep).cloned().collect();
            let plan = Plan { keep: keep.clone(), leave_out: leave_out.clone(), length, ..Plan::default() };
            let cv = made(&profile, plan);
            let confirmed = profile.confirmed();
            let shown = sources(&cv);

            // Every line is a wording of something confirmed, and has a reason.
            let reasons: BTreeSet<&Id> = cv.choices.iter().map(|choice| &choice.id).collect();
            for (id, text) in lines(&cv.document) {
                let entry = confirmed.entries.iter().find(|entry| entry.id == id).map(|entry| &entry.role);
                let fact = confirmed.all_facts().find(|(_, fact)| fact.id == id).map(|(_, fact)| &fact.words);
                let introduction = confirmed.introductions.iter().find(|one| one.id == id).map(|one| &one.words);
                let words = entry.or(fact).or(introduction).expect("something confirmed");
                prop_assert!(words.iter().any(|(_, known)| *known == text));
                prop_assert!(reasons.contains(&id));
            }
            prop_assert_eq!(reasons.len(), shown.len());

            // What the person keeps is there, and what the person leaves out is not.
            for id in names(&confirmed) {
                // A CV has one introduction.
                let is_second = id.starts_with('i') && shown.iter().any(|other| other.starts_with('i') && keep.contains(other));
                prop_assert!(!keep.contains(&id) || shown.contains(&id) || is_second, "{} went away", id);
            }
            for (entry, fact) in confirmed.all_facts() {
                let is_out = leave_out.contains(&fact.id) || entry.is_some_and(|entry| leave_out.contains(&entry.id));
                prop_assert!(!is_out || keep.contains(&fact.id) || !shown.contains(&fact.id), "{} came back", fact.id);
            }

            // No recent job is a gap.
            for entry in confirmed.entries.iter().filter(|entry| entry.kind == EntryKind::Job) {
                let is_old = matches!(entry.end, End::On(date) if YEAR - date.year() > 10);
                prop_assert!(is_old || leave_out.contains(&entry.id) || shown.contains(&entry.id));
            }

            // It says when it does not fit.
            prop_assert_eq!(cv.is_longer, cv.pages > length.pages());
        }

        #[test]
        fn a_decision_about_one_line_changes_only_that_line(
            profile in a_profile(),
            keep in places(4),
            place in any::<Index>(),
        ) {
            let keep = some(&names(&profile), &keep);
            let plan = Plan { keep, ..Plan::default() };
            let before = made(&profile, plan.clone());
            let shown: Vec<Id> = sources(&before).into_iter().collect();
            prop_assume!(!shown.is_empty());
            let one = place.get(&shown).clone();
            let mut kept = plan;
            kept.keep.insert(one.clone());
            prop_assert_eq!(made(&profile, kept).document, before.document);

            let whole = sources(&made(&profile, Plan::default()));
            prop_assume!(whole.contains(&one));
            let without = Plan { leave_out: BTreeSet::from([one.clone()]), ..Plan::default() };
            let without = sources(&made(&profile, without));
            let mine = |id: &Id| profile.entries.iter().any(|entry| {
                let is_line = entry.facts.iter().any(|fact| fact.id == *id);
                entry.id == *id && (one == *id || entry.facts.iter().any(|fact| fact.id == one)) || (is_line && entry.id == one)
            });
            prop_assert!(without.is_subset(&whole));
            for id in whole.difference(&without) {
                prop_assert!(*id == one || mine(id), "{} went away with {}", id, one);
            }
        }
    }

    #[tokio::test]
    async fn the_cv_of_a_job_follows_the_profile_and_the_decisions() {
        let profile: Profile =
            serde_json::from_str(include_str!("../../../fixtures/people/alicia-mendoza.json"))
                .expect("an invented person");
        let dossier = lg_core::dossier::Dossier {
            profile,
            ..Default::default()
        };
        let app = App::sample(&dossier, None).await.expect("an app");
        let id = app.add_job(POSTING).await.expect("a job").view.row.id;
        let cv = app.cv(&id).await.expect("a CV");
        assert_eq!((cv.pages, cv.is_longer), (1, false));
        assert_eq!(cv.document.language, Language::Es);

        let of_last_job = |id: &Id| {
            let mut facts = dossier.profile.entries[0].facts.iter();
            facts.any(|fact| fact.id == *id)
        };
        let fact = cv
            .choices
            .iter()
            .map(|choice| &choice.id)
            .find(|id| of_last_job(id));
        let fact = fact.expect("a line of the last job").clone();
        let changes = [
            JobChange::Decide {
                id: fact.clone(),
                decision: Decision::LeaveOut,
            },
            JobChange::ChooseCvLanguage {
                language: Some(Language::En),
            },
        ];
        app.change_job(&id, &changes, None).await.expect("a change");
        let next = app.cv(&id).await.expect("a CV");
        assert!(!sources(&next).contains(&fact));
        assert_eq!(next.document.language, Language::En);
        app.undo().await.expect("an undo");
        assert_eq!(app.cv(&id).await.expect("a CV"), cv);
    }

    #[tokio::test]
    async fn the_chosen_page_goes_before_the_usual_one_of_the_country() {
        let app = App::sample(&Dossier::default(), None)
            .await
            .expect("an app");
        let id = app.add_job(POSTING).await.expect("a job").view.row.id;
        for (choice, expected) in [
            (None, Paper::A4),
            (Some(Paper::Letter), Paper::Letter),
            (None, Paper::A4),
        ] {
            let setting = Setting::Paper(choice);
            app.save_setting(setting).await.expect("a stored choice");
            let maker = app.cv_maker(&id).await.expect("what the CV needs");
            assert_eq!(maker.cv().expect("a CV").document.paper, expected);
        }
    }
}
