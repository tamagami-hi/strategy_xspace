use crate::clock::Clock;
use crate::replay::alerts::Alerts;
use crate::replay::attached::{Attached, Stepper};
use crate::replay::day::{Priced, ReplayDay};
use crate::replay::grid::{MILLIS, crossed_every};
use crate::replay::history::{SharedHistory, noted, rewound};
use crate::replay::levels::{SharedLevels, kept};
use crate::replay::manual::{Manual, ManualRows};
use crate::replay::margin::{Booked, manual_book};
use crate::replay::step_day::StepDay;
use crate::replay::whatif::shelf::Shelf;
use crate::replay::{Command, Control, ControlError, Replays};
use serde_json::{Value, json};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::clock::replay::{Moved, Replay, ReplayError, Speed};
use ssp_core::view::View;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Weak};
use time::{Duration, OffsetDateTime};
use tokio::sync::{broadcast, watch};
use uuid::Uuid;

mod alerts;
mod book;
mod whatif;

use whatif::Drawing;
pub(super) use whatif::{Played, WhatIfSide};

pub(super) const PUBLISH_EVERY: Duration = Duration::milliseconds(334);

#[derive(Debug, Clone, PartialEq)]
pub struct Published {
    pub event: &'static str,
    pub data: Value,
    pub version: Option<u64>,
    pub sent: Option<u64>,
}

impl Published {
    pub fn told(event: &'static str, data: Value) -> Self {
        Self {
            event,
            data,
            version: None,
            sent: None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Through {
    pub levels: u64,
    pub history: u64,
}

pub fn held_already(published: &Published, through: Through) -> bool {
    let levels = published
        .version
        .is_some_and(|version| version <= through.levels);
    let history = published.sent.is_some_and(|sent| sent <= through.history);
    levels || history
}

pub struct Thread {
    pub id: Uuid,
    pub day: ReplayDay,
    pub seconds: Vec<u64>,
    pub clock: Arc<dyn Clock>,
    pub attached: Option<Attached>,
    pub manual: Option<ManualRows>,
    pub commands: Receiver<Command>,
    pub state: watch::Sender<Value>,
    pub events: broadcast::Sender<Published>,
    pub levels: SharedLevels,
    pub history: SharedHistory,
    pub what_if: Arc<Shelf>,
    pub replays: Weak<Replays>,
}

pub(super) struct Session<'r, D: StepDay> {
    pub(super) replay: Replay<D>,
    priced: Priced,
    stepper: Option<Stepper<'r, D>>,
    manual: Option<Manual>,
    watch: Option<View<D>>,
    quotes: Option<View<Arc<DayColumns>>>,
    alerts: Alerts,
    seconds: Vec<u64>,
    step: u64,
    state: watch::Sender<Value>,
    events: broadcast::Sender<Published>,
    levels: SharedLevels,
    history: SharedHistory,
    what_if: WhatIfSide,
    drawing: Option<Drawing>,
    rewound: Option<u64>,
    pub(super) charted: u64,
    chain_version: u64,
    ended: bool,
    pub(super) sent_at: OffsetDateTime,
}

fn outside(error: ReplayError) -> ControlError {
    match error {
        ReplayError::Playing => ControlError::Conflict(error.to_string()),
        _ => ControlError::Refused(error.to_string()),
    }
}

impl<D: StepDay> Session<'_, D> {
    fn send(&self, event: &'static str, data: Value) {
        let sent = noted(&self.history, event, &data);
        self.publish_one(Published {
            sent,
            ..Published::told(event, data)
        });
    }

    fn publish_one(&self, published: Published) {
        let event = published.event;
        if self.events.send(published).is_err() {
            tracing::trace!("replay: no listener for {event}");
        }
    }

    fn state_view(&mut self) -> Value {
        self.charted = self.replay.second().max(self.charted);
        let (spot, vix) = self.priced.spot_and_vix(self.replay.view());
        let held = self.figures();
        let what_if = self.what_if_view(spot);
        json!({
            "ts": self.replay.second() * MILLIS,
            "speed": self.replay.speed().multiplier(),
            "playing": self.replay.is_playing(),
            "spot_paise": spot,
            "vix_x100": vix,
            "positions": held.positions,
            "closed": held.closed,
            "pnl": held.pnl,
            "book": held.book,
            "alerts": self.alerts_held(),
            "chain_version": self.chain_version,
            "what_if": what_if,
        })
    }

    pub(super) fn margin_book(&self) -> Result<Booked, String> {
        let second = self.replay.second();
        match (&self.stepper, &self.manual) {
            (Some(stepper), _) => stepper.margin_book(second).map(Booked::Book),
            (None, Some(manual)) => manual_book(manual, second).map(Booked::Book),
            (None, None) => Ok(Booked::NoStrategy(second)),
        }
    }

    pub(super) fn fail(&mut self, code: &str, message: &str, details: Value) {
        self.replay.pause();
        let error = json!({"code": code, "message": message, "details": details});
        self.send("error", json!({ "error": error }));
    }

    fn stepped(&mut self, moved: Option<Moved>) {
        let Some(stepper) = self.stepper.as_mut() else {
            return;
        };
        let second = self.replay.second();
        let went = match moved {
            Some(moved) if moved.backwards() => stepper.restart(second),
            _ => stepper.step_to(second),
        };
        if let Err(message) = went {
            self.fail("strategy_failed", &message, json!([]));
        }
    }

    fn send_news(&mut self) {
        let Some(stepper) = self.stepper.as_mut() else {
            return;
        };
        let (fills, events) = (stepper.take_fills(), stepper.take_events());
        let since = stepper.take_levels();
        for fill in fills {
            self.send("fill", fill);
        }
        for event in events {
            self.send("event", event);
        }
        let rewound = self.rewound.take();
        if let Some(since) = since {
            kept(&self.levels, since, rewound, |data, version| {
                self.publish_one(Published {
                    version: Some(version),
                    ..Published::told("levels", data)
                });
            });
        }
    }

    fn ended(&mut self) -> Value {
        let Some(stepper) = self.stepper.as_mut() else {
            return json!({ "summary": null });
        };
        match stepper.finish() {
            Ok(ended) => ended,
            Err(message) => {
                self.fail("strategy_failed", &message, json!([]));
                json!({ "summary": null })
            }
        }
    }

    fn close_the_day(&mut self) {
        let Some(stepper) = self.stepper.as_mut() else {
            return;
        };
        if let Err(message) = stepper.step_to(u64::MAX) {
            self.fail("strategy_failed", &message, json!([]));
        }
    }

    pub(super) fn moved(&mut self, moved: Moved) {
        self.chain_version += 1;
        self.stepped(Some(moved));
        self.advance_book();
        self.alerts_moved(moved);
        self.draw_on(moved.backwards());
        if moved.backwards() {
            rewound(&self.history, moved.to());
            self.rewound = Some(moved.to());
            self.charted = moved.to();
            self.ended = false;
            return;
        }
        let crossed = crossed_every(&self.seconds, moved.from(), moved.to(), self.step);
        for (from, to) in crossed {
            self.send(
                "gap",
                json!({"from_ts": from * MILLIS, "to_ts": to * MILLIS}),
            );
        }
    }

    pub(super) fn publish(&mut self, now: OffsetDateTime) -> Value {
        let ending = self.replay.second() == self.replay.last() && !self.ended;
        let ended = ending.then(|| {
            self.close_the_day();
            self.ended()
        });
        self.send_news();
        self.advance_book();
        let state = self.state_view();
        self.state.send_replace(state.clone());
        self.send("state", state.clone());
        self.sent_at = now;
        if let Some(ended) = ended {
            self.ended = true;
            self.send("end", ended);
        }
        state
    }

    pub(super) fn control(&mut self, control: Control, held: Held) -> Result<(), ControlError> {
        let moves = matches!(control, Control::Play | Control::Seek(_) | Control::Step(_));
        if let Some(closes) = held.filter(|_| moves) {
            return Err(ControlError::MarketOpen(closes));
        }
        match control {
            Control::Play => self.replay.play(),
            Control::Pause => self.replay.pause(),
            Control::Speed(multiplier) => {
                let speed = Speed::try_from(multiplier).map_err(outside)?;
                self.replay.set_speed(speed);
            }
            Control::Seek(second) => {
                let moved = self.replay.seek(second).map_err(outside)?;
                self.moved(moved);
            }
            Control::Step(seconds) => {
                for _ in 0..seconds {
                    if let Some(moved) = self.replay.step().map_err(outside)? {
                        self.moved(moved);
                    }
                }
            }
        }
        Ok(())
    }
}

fn no_pnl() -> Value {
    json!({
        "realised_paise": null,
        "unrealised_paise": null,
        "charges_paise": null,
        "slippage_paise": null,
        "slippage_pct_paise": null,
    })
}

pub(super) type Held = Option<Option<i64>>;

pub(super) struct Outlets {
    pub(super) seconds: Vec<u64>,
    pub(super) step: u64,
    pub(super) state: watch::Sender<Value>,
    pub(super) events: broadcast::Sender<Published>,
    pub(super) levels: SharedLevels,
    pub(super) history: SharedHistory,
    pub(super) what_if: WhatIfSide,
}

pub(super) type Stepped<'r, D> = Result<Option<Stepper<'r, D>>, String>;

pub(super) type Hand<'r, D> = (Manual, View<D>);

impl<'r, D: StepDay> Session<'r, D> {
    pub(super) fn started(
        replay: Replay<D>,
        priced: Priced,
        stepped: Stepped<'r, D>,
        hand: Option<Hand<'r, D>>,
        outlets: Outlets,
        now: OffsetDateTime,
    ) -> Self {
        let (stepper, refused) = match stepped {
            Ok(stepper) => (stepper, None),
            Err(message) => (None, Some(message)),
        };
        let Outlets {
            seconds,
            step,
            state,
            events,
            levels,
            history,
            what_if,
        } = outlets;
        let (manual, mut watch) = hand.unzip();
        if let Some(watch) = watch.as_mut() {
            watch.advance(replay.first());
        }
        let mut session = Session {
            charted: replay.first(),
            replay,
            priced,
            stepper,
            manual,
            watch,
            quotes: None,
            alerts: Alerts::default(),
            seconds,
            step,
            state,
            events,
            levels,
            history,
            what_if,
            drawing: None,
            rewound: None,
            chain_version: 0,
            ended: false,
            sent_at: now,
        };
        if let Some(message) = refused {
            session.fail("strategy_failed", &message, json!([]));
        }
        session.stepped(None);
        session.publish(now);
        session
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/published.rs"]
mod tests;
