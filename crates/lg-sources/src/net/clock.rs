//! When a service may be asked again. Each service gets one request at a time.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::sync::Notify;
use tokio::time::{Instant, sleep_until};

use super::Asker;

/// The shortest time between the starts of two requests to a service.
const PAUSE: Duration = Duration::from_secs(1);

/// The waits after failures in a row, when the service does not say one.
const WAITS: [Duration; 3] = [
    Duration::from_secs(60),
    Duration::from_secs(5 * 60),
    Duration::from_secs(30 * 60),
];

/// The longest wait that a service can ask for.
const LONGEST_WAIT: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// What is known about a service.
#[derive(Default)]
struct Service {
    is_busy: bool,
    /// The next start.
    next: Option<Instant>,
    /// The service wants no request before this moment.
    closed_until: Option<Instant>,
    failures: usize,
    /// How many requests of the person wait. The others let them pass.
    people: usize,
}

/// The turns of all the services.
#[derive(Default)]
pub(super) struct Clock {
    services: Mutex<HashMap<String, Service>>,
    changed: Notify,
}

/// The permission to ask a service now. The next one waits until it ends.
pub(super) struct Turn<'clock> {
    clock: &'clock Clock,
    service: String,
}

/// A person who waits. They stop counting when they get their turn, and also when they give up.
struct Waiting<'clock> {
    clock: &'clock Clock,
    service: &'clock str,
}

/// What a request finds when it looks at a service.
enum Look {
    Go,
    Until(Instant),
    /// Another request has to end first.
    Later,
    Closed(Duration),
}

impl Clock {
    fn services(&self) -> MutexGuard<'_, HashMap<String, Service>> {
        // Every change is one assignment, so the data is whole also after a panic of another thread.
        self.services.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change<T>(&self, service: &str, change: impl FnOnce(&mut Service) -> T) -> T {
        let result = change(self.services().entry(service.to_owned()).or_default());
        self.changed.notify_waiters();
        result
    }

    fn look(&self, service: &str, asker: Asker) -> Look {
        let mut services = self.services();
        let one = services.entry(service.to_owned()).or_default();
        let now = Instant::now();
        if let Some(until) = one.closed_until.filter(|until| *until > now) {
            return Look::Closed(until - now);
        }
        if one.is_busy || (asker == Asker::App && one.people > 0) {
            return Look::Later;
        }
        if let Some(next) = one.next.filter(|next| *next > now) {
            return Look::Until(next);
        }
        one.is_busy = true;
        one.next = Some(now + PAUSE);
        Look::Go
    }

    /// Waits for the turn of a request. When the service wants no requests now, it says for how long.
    pub(super) async fn turn(&self, service: &str, asker: Asker) -> Result<Turn<'_>, Duration> {
        let _waiting = (asker == Asker::Person).then(|| {
            self.change(service, |one| one.people += 1);
            Waiting {
                clock: self,
                service,
            }
        });
        loop {
            // It listens before it looks, so a change between both is not lost.
            let changed = self.changed.notified();
            tokio::pin!(changed);
            changed.as_mut().enable();
            match self.look(service, asker) {
                Look::Go => {
                    return Ok(Turn {
                        clock: self,
                        service: service.to_owned(),
                    });
                }
                Look::Closed(wait) => return Err(wait),
                Look::Until(next) => tokio::select! {
                    () = sleep_until(next) => {}
                    () = changed => {}
                },
                Look::Later => changed.await,
            }
        }
    }
}

impl Turn<'_> {
    /// The service answered as it should.
    pub(super) fn went_well(&self) {
        self.clock.change(&self.service, |one| one.failures = 0);
    }

    /// The service wants fewer requests or has a fault. Returns how long it is left alone.
    pub(super) fn went_wrong(&self, asked: Option<Duration>) -> Duration {
        self.clock.change(&self.service, |one| {
            let usual = WAITS[one.failures.min(WAITS.len() - 1)];
            let wait = asked.map_or(usual, |asked| asked.clamp(PAUSE, LONGEST_WAIT));
            one.failures += 1;
            one.closed_until = Some(Instant::now() + wait);
            wait
        })
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.clock.change(&self.service, |one| one.is_busy = false);
    }
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        self.clock.change(self.service, |one| one.people -= 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_service_is_asked_once_a_second_and_one_at_a_time() {
        let clock = Clock::default();
        let start = Instant::now();
        let first = clock.turn("a", Asker::App).await.ok();
        assert!(first.is_some());
        // Another service does not wait.
        assert!(clock.turn("b", Asker::App).await.is_ok());
        assert_eq!(start.elapsed(), Duration::ZERO);
        let second = async {
            let _turn = clock.turn("a", Asker::App).await;
            start.elapsed()
        };
        let end = async {
            tokio::time::sleep(Duration::from_secs(5)).await;
            drop(first);
        };
        let (waited, ()) = tokio::join!(second, end);
        assert_eq!(waited, Duration::from_secs(5));
        let _third = clock.turn("a", Asker::App).await;
        assert_eq!(start.elapsed(), Duration::from_secs(6));
    }

    #[tokio::test(start_paused = true)]
    async fn the_person_goes_before_the_app() {
        let clock = Clock::default();
        let order = Mutex::new(Vec::new());
        let note = |who| order.lock().map(|mut order| order.push(who)).ok();
        let first = clock.turn("a", Asker::App).await;
        let app = async {
            let _turn = clock.turn("a", Asker::App).await;
            note("app");
        };
        let person = async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            let _turn = clock.turn("a", Asker::Person).await;
            note("person");
        };
        let end = async {
            tokio::time::sleep(Duration::from_millis(200)).await;
            drop(first);
        };
        tokio::join!(app, person, end);
        assert_eq!(order.into_inner().ok(), Some(vec!["person", "app"]));
    }

    #[tokio::test(start_paused = true)]
    async fn a_person_who_gives_up_does_not_stop_the_app() {
        let clock = Clock::default();
        let first = clock.turn("a", Asker::App).await;
        let gave_up =
            tokio::time::timeout(Duration::from_millis(50), clock.turn("a", Asker::Person));
        assert!(gave_up.await.is_err());
        drop(first);
        assert!(clock.turn("a", Asker::App).await.is_ok());
    }

    #[tokio::test(start_paused = true)]
    async fn a_service_that_wants_a_pause_gets_it() {
        let clock = Clock::default();
        let wrong = async |asked| match clock.turn("a", Asker::Person).await {
            Ok(turn) => turn.went_wrong(asked),
            Err(wait) => wait,
        };
        let minutes = |count: u64| Duration::from_secs(60 * count);
        assert_eq!(wrong(None).await, minutes(1));
        assert_eq!(clock.turn("a", Asker::Person).await.err(), Some(minutes(1)));
        tokio::time::advance(minutes(1)).await;
        assert_eq!(wrong(None).await, minutes(5));
        tokio::time::advance(minutes(5)).await;
        // What the service says is never made shorter.
        assert_eq!(wrong(Some(minutes(600))).await, minutes(600));
        tokio::time::advance(minutes(600)).await;
        if let Ok(turn) = clock.turn("a", Asker::App).await {
            turn.went_well();
        }
        assert_eq!(wrong(None).await, minutes(1));
        tokio::time::advance(minutes(1)).await;
        assert_eq!(wrong(Some(Duration::MAX)).await, LONGEST_WAIT);
    }
}
