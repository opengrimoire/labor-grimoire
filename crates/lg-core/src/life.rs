//! The life of an application, from a saved job to its result. [`Life::next`] is the only function that changes it.

use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::profile::Id;

/// Why the files of an application could not be made. The person can repair it and prepare again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Failed {
    /// A text has a sign that the PDF cannot show.
    Signs,
    /// The document cannot be made, for another reason.
    Document,
    /// The disk has no space.
    Full,
    /// A file cannot be written, for example because another program has it open.
    File,
}

/// What was sent, and when.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sending {
    /// The day.
    pub on: Date,
    /// The exact copy of what was sent. It never changes.
    pub copy: Id,
}

/// How far an application is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "stage", rename_all = "snake_case", deny_unknown_fields)]
pub enum Stage {
    /// The job is in the list, and nothing else happened.
    #[default]
    Saved,
    /// The app makes the documents, or will as soon as it can.
    Preparing,
    /// The app did its part. The person looks at it, answers what is open and sends it.
    Prepared {
        /// Why the files are not there.
        #[serde(default)]
        failed: Option<Failed>,
    },
    /// The person sent it.
    Sent(Sending),
    /// The employer answered.
    Talking(Sending),
}

/// How an application ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// The person has the job.
    OfferAccepted,
    /// The person said no to an offer.
    OfferDeclined,
    /// The employer said no.
    Rejected,
    /// The person does not want to go on.
    Withdrawn,
    /// Nobody answered.
    NoAnswer,
}

/// The end of an application.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Closed {
    /// How it ended.
    pub outcome: Outcome,
    /// The day.
    pub on: Date,
}

/// Where an application is. An end does not replace the stage, so it can be taken back, and the copy of what was sent
/// is always known.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Life {
    /// How far it went.
    pub stage: Stage,
    /// Its end, if it has one.
    #[serde(default)]
    pub closed: Option<Closed>,
}

/// Something that happens to an application.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// The person wants the documents.
    Prepare,
    /// The app finished them, or could not.
    Finish(Option<Failed>),
    /// The person sent it. They can send it with open questions, because they can answer on the page of the employer.
    Send(Sending),
    /// It was sent on another day. The copy stays the same.
    Correct(Date),
    /// The employer answered.
    Talk,
    /// It ended.
    Close(Closed),
    /// The last event was a mistake.
    Back,
}

/// What the person can say about an application. The other events are of the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// [`Event::Prepare`].
    Prepare,
    /// [`Event::Send`].
    Send,
    /// [`Event::Talk`].
    Talk,
    /// [`Event::Close`].
    Close,
    /// [`Event::Back`].
    Back,
}

/// An event that is not possible now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[error("the application cannot do this now")]
pub struct Impossible;

/// Where an application is, in the words of the interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Shown {
    /// Something is open, and only the person can answer it.
    NeedsYou,
    /// Everything that the app can know is there.
    Ready,
    /// The app works on it.
    Preparing,
    /// The job is in the list.
    Saved,
    /// The employer answered.
    Talking,
    /// The person sent it.
    Sent,
    /// It ended.
    Closed,
}

impl Life {
    /// Whether the app did its part and the person did not send it or close it yet.
    #[must_use]
    pub fn is_prepared(&self) -> bool {
        self.closed.is_none() && matches!(self.stage, Stage::Prepared { .. })
    }

    /// The life after an event.
    ///
    /// # Errors
    ///
    /// Fails if the event is not possible now. An event that comes twice is not possible the second time.
    pub fn next(&self, event: Event) -> Result<Self, Impossible> {
        let stage = match (&self.stage, self.closed, event) {
            (stage, Some(_), Event::Back) => stage.clone(),
            (_, Some(_), _) | (Stage::Saved, None, Event::Back) => return Err(Impossible),
            (stage, None, Event::Close(closed)) => {
                return Ok(Self {
                    // Nobody needs the documents of a job that ended.
                    stage: match stage {
                        Stage::Preparing => Stage::Saved,
                        stage => stage.clone(),
                    },
                    closed: Some(closed),
                });
            }
            (Stage::Saved | Stage::Prepared { .. }, None, Event::Prepare) => Stage::Preparing,
            // The files of a prepared application are made again after a change.
            (Stage::Preparing | Stage::Prepared { .. }, None, Event::Finish(failed)) => {
                Stage::Prepared { failed }
            }
            (Stage::Saved | Stage::Prepared { .. }, None, Event::Send(sending)) => {
                Stage::Sent(sending)
            }
            (Stage::Sent(sending), None, Event::Correct(on)) => Stage::Sent(Sending {
                on,
                copy: sending.copy.clone(),
            }),
            (Stage::Talking(sending), None, Event::Correct(on)) => Stage::Talking(Sending {
                on,
                copy: sending.copy.clone(),
            }),
            (Stage::Sent(sending), None, Event::Talk) => Stage::Talking(sending.clone()),
            (Stage::Talking(sending), None, Event::Back) => Stage::Sent(sending.clone()),
            (Stage::Sent(_), None, Event::Back) => Stage::Prepared { failed: None },
            (Stage::Preparing | Stage::Prepared { .. }, None, Event::Back) => Stage::Saved,
            (_, None, _) => return Err(Impossible),
        };
        Ok(Self {
            stage,
            closed: None,
        })
    }

    /// What the person can say now. It asks [`Life::next`], so it can never differ from it.
    #[must_use]
    pub fn can(&self) -> Vec<Action> {
        let on = Date::ZERO;
        let sending = Sending {
            on,
            copy: Id::new(),
        };
        let closed = Closed {
            outcome: Outcome::NoAnswer,
            on,
        };
        [
            (Action::Prepare, Event::Prepare),
            (Action::Send, Event::Send(sending)),
            (Action::Talk, Event::Talk),
            (Action::Close, Event::Close(closed)),
            (Action::Back, Event::Back),
        ]
        .into_iter()
        .filter_map(|(action, event)| self.next(event).is_ok().then_some(action))
        .collect()
    }

    /// What was sent, also after the end.
    #[must_use]
    pub fn sending(&self) -> Option<&Sending> {
        match &self.stage {
            Stage::Sent(sending) | Stage::Talking(sending) => Some(sending),
            Stage::Saved | Stage::Preparing | Stage::Prepared { .. } => None,
        }
    }

    /// What the interface says. `has_open` tells whether a prepared application waits for the person. It is not stored,
    /// because one answer can finish many applications at the same time.
    #[must_use]
    pub fn shown(&self, has_open: bool) -> Shown {
        match (&self.stage, self.closed) {
            (_, Some(_)) => Shown::Closed,
            (Stage::Saved, None) => Shown::Saved,
            (Stage::Preparing, None) => Shown::Preparing,
            (Stage::Prepared { failed: None }, None) if !has_open => Shown::Ready,
            (Stage::Prepared { .. }, None) => Shown::NeedsYou,
            (Stage::Sent(_), None) => Shown::Sent,
            (Stage::Talking(_), None) => Shown::Talking,
        }
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn sending() -> Sending {
        Sending {
            on: date(2026, 3, 10),
            copy: "c1".to_owned(),
        }
    }

    fn end() -> Closed {
        Closed {
            outcome: Outcome::Rejected,
            on: date(2026, 4, 1),
        }
    }

    fn at(stage: Stage) -> Life {
        Life {
            stage,
            closed: None,
        }
    }

    fn stages() -> [Stage; 6] {
        [
            Stage::Saved,
            Stage::Preparing,
            Stage::Prepared { failed: None },
            Stage::Prepared {
                failed: Some(Failed::Full),
            },
            Stage::Sent(sending()),
            Stage::Talking(sending()),
        ]
    }

    /// Every event at every stage of [`stages`]. Nothing means that it is not possible.
    #[test]
    fn each_event_does_one_thing_or_is_refused() {
        let ready = || Some(Stage::Prepared { failed: None });
        let failed = Some(Failed::Signs);
        let other = Sending {
            on: date(2026, 3, 8),
            ..sending()
        };
        let table: [(Event, [Option<Stage>; 6]); 7] = [
            (
                Event::Correct(other.on),
                [
                    None,
                    None,
                    None,
                    None,
                    Some(Stage::Sent(other.clone())),
                    Some(Stage::Talking(other)),
                ],
            ),
            (
                Event::Prepare,
                [
                    Some(Stage::Preparing),
                    None,
                    Some(Stage::Preparing),
                    Some(Stage::Preparing),
                    None,
                    None,
                ],
            ),
            (
                Event::Finish(None),
                [None, ready(), ready(), ready(), None, None],
            ),
            (
                Event::Finish(failed),
                [
                    None,
                    Some(Stage::Prepared { failed }),
                    Some(Stage::Prepared { failed }),
                    Some(Stage::Prepared { failed }),
                    None,
                    None,
                ],
            ),
            (
                Event::Send(sending()),
                [
                    Some(Stage::Sent(sending())),
                    None,
                    Some(Stage::Sent(sending())),
                    Some(Stage::Sent(sending())),
                    None,
                    None,
                ],
            ),
            (
                Event::Talk,
                [
                    None,
                    None,
                    None,
                    None,
                    Some(Stage::Talking(sending())),
                    None,
                ],
            ),
            (
                Event::Back,
                [
                    None,
                    Some(Stage::Saved),
                    Some(Stage::Saved),
                    Some(Stage::Saved),
                    ready(),
                    Some(Stage::Sent(sending())),
                ],
            ),
        ];
        for (event, expected) in table {
            for (stage, expected) in stages().into_iter().zip(expected) {
                let life = at(stage);
                assert_eq!(
                    life.next(event.clone()).ok(),
                    expected.map(at),
                    "{event:?} at {life:?}"
                );
            }
        }
    }

    #[test]
    fn an_end_keeps_the_stage_and_can_only_be_taken_back() {
        for stage in stages() {
            let life = at(stage);
            let closed = life.next(Event::Close(end())).expect("an end");
            assert_eq!(closed.sending(), life.sending());
            assert_eq!(closed.shown(true), Shown::Closed);
            for event in [
                Event::Prepare,
                Event::Finish(None),
                Event::Send(sending()),
                Event::Correct(date(2026, 3, 8)),
                Event::Talk,
                Event::Close(end()),
            ] {
                assert_eq!(closed.next(event), Err(Impossible));
            }
            let open = closed.next(Event::Back).expect("the stage before");
            // The app does not begin its work again without a word of the person.
            let expected = if life.stage == Stage::Preparing {
                at(Stage::Saved)
            } else {
                life
            };
            assert_eq!(open, expected);
        }
    }

    #[test]
    fn the_person_can_do_only_what_is_possible_now() {
        use Action::{Back, Close, Prepare, Send, Talk};
        let prepared = vec![Prepare, Send, Close, Back];
        assert_eq!(
            stages().map(|stage| at(stage).can()),
            [
                vec![Prepare, Send, Close],
                vec![Close, Back],
                prepared.clone(),
                prepared,
                vec![Talk, Close, Back],
                vec![Close, Back],
            ]
        );
        for stage in stages() {
            let closed = at(stage).next(Event::Close(end())).expect("an end");
            assert_eq!(closed.can(), [Back]);
        }
    }

    #[test]
    fn only_a_prepared_application_can_wait_for_the_person() {
        let shown = |has_open| stages().map(|stage| at(stage).shown(has_open));
        assert_eq!(
            shown(true),
            [
                Shown::Saved,
                Shown::Preparing,
                Shown::NeedsYou,
                Shown::NeedsYou,
                Shown::Sent,
                Shown::Talking
            ]
        );
        assert_eq!(shown(false)[2..4], [Shown::Ready, Shown::NeedsYou]);
    }

    #[test]
    fn a_life_comes_back_as_it_was_stored() {
        for stage in stages() {
            for closed in [None, Some(end())] {
                let life = Life {
                    stage: stage.clone(),
                    closed,
                };
                let text = serde_json::to_string(&life).expect("JSON");
                assert_eq!(serde_json::from_str::<Life>(&text).expect("a life"), life);
            }
        }
    }
}
