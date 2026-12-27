use crate::auth::login::unix_ms;
use crate::clock::Clock;
use crate::jobs::hold::hold_at;
use crate::replay::attached::{Attached, Stepper};
use crate::replay::day::{Priced, ReplayDay};
use crate::replay::manual::Manual;
use crate::replay::session::{Held, Outlets, PUBLISH_EVERY, Session, Thread};
use crate::replay::step_day::StepDay;
use crate::replay::whatif::shelf::Shelf;
use crate::replay::whatif::side::{Played, WhatIfSide};
use crate::replay::{Command, Replays};
use serde_json::json;
use ssp_core::clock::replay::Replay;
use ssp_core::view::View;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Weak};
use std::time::Duration as Wait;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

const NO_MINUTES: &str = "a candle day's strategy needs its minutes run's day (SIM-28)";
const POLL: Wait = Wait::from_millis(10);
pub(super) const IDLE_AFTER: Duration = Duration::minutes(30);
fn held_at(attached: &Attached, switched_on: bool, now: OffsetDateTime) -> Held {
    let hold = hold_at(now, switched_on, &attached.sessions, &attached.holidays);
    hold.holds_work().then(|| hold.held_until.map(unix_ms))
}

fn wall_time(elapsed: Duration) -> Wait {
    Wait::try_from(elapsed).unwrap_or_default()
}

pub(super) struct Forget {
    id: Uuid,
    what_if: Arc<Shelf>,
    replays: Weak<Replays>,
}

impl Forget {
    pub(super) fn new(id: Uuid, what_if: &Arc<Shelf>, replays: &Arc<Replays>) -> Self {
        Self {
            id,
            what_if: Arc::clone(what_if),
            replays: Arc::downgrade(replays),
        }
    }
}

impl Drop for Forget {
    fn drop(&mut self) {
        self.what_if.clear();
        if let Some(replays) = self.replays.upgrade() {
            replays.forget(self.id);
        }
    }
}

struct Driver<'a> {
    id: Uuid,
    clock: &'a dyn Clock,
    attached: Option<&'a Attached>,
    commands: Receiver<Command>,
    switched_on: &'a dyn Fn() -> bool,
    now: OffsetDateTime,
}

pub fn run(thread: Thread) {
    let Thread {
        id,
        day,
        seconds,
        clock,
        attached,
        manual,
        commands,
        state,
        events,
        levels,
        history,
        what_if,
        replays,
    } = thread;
    let switch = replays.clone();
    let switched_on = || switch.upgrade().is_some_and(|replays| replays.hold_on());
    let _forget = Forget {
        id,
        what_if: Arc::clone(&what_if),
        replays,
    };
    let outlets = Outlets {
        step: day.step_seconds(),
        seconds,
        state,
        events,
        levels,
        history,
        what_if: WhatIfSide::new(id, Played::of(&day), what_if),
    };
    let now = clock.now();
    let manual = manual.map(Manual::new);
    let driver = Driver {
        id,
        clock: clock.as_ref(),
        attached: attached.as_ref(),
        commands,
        switched_on: &switched_on,
        now,
    };
    match day {
        ReplayDay::Chain(day) => {
            let Ok(replay) = Replay::new(View::new(Arc::clone(&day))) else {
                return;
            };
            let hand = manual.map(|manual| (manual, View::new(Arc::clone(&day))));
            let stepped = attached
                .as_ref()
                .map(|attached| Stepper::open(attached, day))
                .transpose();
            drive(
                Session::started(replay, Priced::Chain, stepped, hand, outlets, now),
                driver,
            );
        }
        ReplayDay::Stock(stock) => {
            let Ok(replay) = Replay::new(View::new(stock.days())) else {
                return;
            };
            let priced = Priced::Stock { row: stock.row() };
            let hand = manual.map(|manual| (manual, View::new(stock.days())));
            let stepped = attached
                .as_ref()
                .map(|attached| Stepper::open(attached, stock.days()))
                .transpose();
            drive(
                Session::started(replay, priced, stepped, hand, outlets, now),
                driver,
            );
        }
        ReplayDay::Candles(candles) => {
            let Ok(replay) = Replay::new(View::new(candles.days())) else {
                return;
            };
            let priced = Priced::of_candles(&candles);
            let hand = manual.map(|manual| (manual, View::new(candles.days())));
            let stepped = attached
                .as_ref()
                .map(|attached| match &attached.candle {
                    Some(candle) => Stepper::open(attached, Arc::clone(&candle.day)),
                    None => Err(NO_MINUTES.to_string()),
                })
                .transpose();
            drive(
                Session::started(replay, priced, stepped, hand, outlets, now),
                driver,
            );
        }
    }
}

fn drive<D: StepDay>(mut session: Session<'_, D>, driver: Driver<'_>) {
    let Driver {
        id,
        clock,
        attached,
        commands,
        switched_on,
        now,
    } = driver;
    let (mut last, mut used) = (now, now);
    loop {
        match commands.recv_timeout(POLL) {
            Ok(Command::Touch(at)) => used = used.max(at),
            Ok(Command::Margin(reply)) => {
                if reply.send(session.margin_book()).is_err() {
                    tracing::debug!("replay {id}: the margin's caller left");
                }
            }
            Ok(Command::Book(asked, reply)) => {
                used = clock.now();
                let (changes, places) = (asked.changes(), asked.places());
                let answer = session.book(asked);
                if changes && (places || answer.is_ok()) {
                    session.publish(used);
                }
                if reply.send(answer).is_err() {
                    tracing::debug!("replay {id}: the book's caller left");
                }
            }
            Ok(Command::Alerts(asked, quotes, reply)) => {
                used = clock.now();
                let changes = asked.changes();
                let answer = session.alerts_asked(asked, quotes);
                if changes && answer.is_ok() {
                    session.publish(used);
                }
                if reply.send((answer, session.quotes_held())).is_err() {
                    tracing::debug!("replay {id}: the alerts' caller left");
                }
            }
            Ok(Command::WhatIf(asked, reply)) => {
                used = clock.now();
                let answer = session.what_if_asked(asked);
                if answer.is_ok() {
                    session.publish(used);
                }
                if reply.send(answer).is_err() {
                    tracing::debug!("replay {id}: the what-if's caller left");
                }
            }
            Ok(Command::Real(asked, reply)) => {
                if reply.send(session.real(&asked)).is_err() {
                    tracing::debug!("replay {id}: the what-if's reader left");
                }
            }
            Ok(Command::Payoff(second, reply)) => {
                if reply.send(session.payoff_book(second)).is_err() {
                    tracing::debug!("replay {id}: the payoff's caller left");
                }
            }
            Ok(Command::Close) | Err(RecvTimeoutError::Disconnected) => break,
            Ok(Command::Control(control, reply)) => {
                used = clock.now();
                let on = switched_on();
                let held = attached.and_then(|held| held_at(held, on, used));
                let answer = session
                    .control(control, held)
                    .map(|()| session.publish(used));
                if reply.send(answer).is_err() {
                    tracing::debug!("replay {id}: the control's caller left");
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
        let now = clock.now();
        let due = session.replay.is_playing() && now - session.sent_at >= PUBLISH_EVERY;
        if let Some(closes) = attached
            .filter(|_| due)
            .and_then(|held| held_at(held, switched_on(), now))
        {
            let details = json!([{ "closes_ts": closes }]);
            session.fail("market_open", "the market opened", details);
            session.publish(now);
        }
        if let Some(moved) = session.replay.tick(wall_time(now - last)) {
            session.moved(moved);
        }
        last = now;
        let playing = session.replay.is_playing();
        let unsent = session.charted < session.replay.second() || session.has_what_if_news();
        if (playing && now - session.sent_at >= PUBLISH_EVERY) || (!playing && unsent) {
            session.publish(now);
        }
        if !session.replay.is_playing() && now - used >= IDLE_AFTER {
            break;
        }
    }
}
