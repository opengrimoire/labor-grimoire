//! Optional help from a model with the words of a person.
//!
//! A [`Request`] has the exact text that leaves the device. The person takes it to a chat, or a server of their choice
//! gets it. Either way the answer comes back as text, [`Request::read`] takes only what fits, and [`marks`] says what no
//! confirmed fact supports. Nothing here writes in a profile, opens a file or uses a network.

mod answer;
mod arranged;
mod counted;
mod guard;
mod hidden;
mod known;
mod lexicon;
mod number;
mod rated;
mod request;

pub use answer::{Draft, Drafts, LONGEST_ANSWER, Quote, Unread};
pub use guard::{Entry, Evidence, Kind, Mark, Moment, Posting, Source, marks};
pub use hidden::Hidden;
pub use known::{Known, known};
pub use request::{Input, Job, Languages, MOST_FACTS, MOST_LINES, Request, Task};
