use crate::auth::login::unix_ms;
use crate::clock::Clock;
use crate::jobs::hold::hold_at;
use crate::replay::attached::{Attached, Stepper};
use crate::replay::day::{Priced, ReplayDay};
use crate::replay::grid::{MILLIS, MOST_CHART_POINTS, crossed, passed, thinned};
use crate::replay::step_day::StepDay;
use crate::replay::{Command, Control, ControlError, Replays};
use serde_json::{Value, json};
use ssp_core::clock::replay::{Moved, Replay, ReplayError, Speed};
use ssp_core::registry::table::Registry;
use ssp_core::view::View;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Weak};
use std::time::Duration as Wait;
use time::{Duration, OffsetDateTime};
use tokio::sync::{broadcast, watch};
use uuid::Uuid;

const POLL: Wait = Wait::from_millis(10);
const PUBLISH_EVERY: Duration = Duration::milliseconds(334);
const IDLE_AFTER: Duration = Duration::minutes(30);

#[derive(Debug, Clone, PartialEq)]
pub struct Published {
    pub event: &'static str,
    pub data: Value,
}

pub struct Thread {
    pub id: Uuid,
    pub day: ReplayDay,
    pub seconds: Vec<u64>,
    pub registry: Registry,
    pub clock: Arc<dyn Clock>,
    pub attached: Option<Attached>,
    pub commands: Receiver<Command>,
    pub state: watch::Sender<Value>,
    pub events: broadcast::Sender<Published>,
    pub replays: Weak<Replays>,
}

struct Session<'r, D: StepDay> {
    replay: Replay<'r, D>,
    priced: Priced,
    stepper: Option<Stepper<'r, D>>,
    seconds: Vec<u64>,
    state: watch::Sender<Value>,
    events: broadcast::Sender<Published>,
    charted: u64,
    chain_version: u64,
    ended: bool,
    sent_at: OffsetDateTime,
}

fn outside(error: ReplayError) -> ControlError {
    match error {
        ReplayError::Playing => ControlError::Conflict(error.to_string()),
        _ => ControlError::Refused(error.to_string()),
    }
}

impl<D: StepDay> Session<'_, D> {
    fn send(&self, event: &'static str, data: Value) {
        if self.events.send(Published { event, data }).is_err() {
            tracing::trace!("replay: no listener for {event}");
        }
    }

    fn chart_points(&mut self) -> Vec<Value> {
        let now = self.replay.second();
        let passed = passed(&self.seconds, self.charted, now);
        let kept = thinned(passed, MOST_CHART_POINTS);
        self.charted = now.max(self.charted);
        let (view, priced) = (self.replay.view(), self.priced);
        let price = |second: u64| priced.spot_at(view, second);
        let point = |second: &u64| json!({"ts": second * MILLIS, "price_paise": price(*second)});
        kept.iter().map(point).collect()
    }

    fn state_view(&mut self) -> Value {
        let chart_points = self.chart_points();
        let (spot, vix) = self.priced.spot_and_vix(self.replay.view());
        json!({
            "ts": self.replay.second() * MILLIS,
            "speed": self.replay.speed().multiplier(),
            "playing": self.replay.is_playing(),
            "spot_paise": spot,
            "vix_x100": vix,
            "chart_points": chart_points,
            "positions": self.stepper.as_ref().map_or(json!([]), Stepper::positions),
            "closed": self.stepper.as_ref().map_or(json!([]), Stepper::closed),
            "pnl": self.stepper.as_ref().map_or_else(no_pnl, Stepper::pnl),
            "chain_version": self.chain_version,
        })
    }

    fn fail(&mut self, code: &str, message: &str, details: Value) {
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
        for fill in fills {
            self.send("fill", fill);
        }
        for event in events {
            self.send("event", event);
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

    fn moved(&mut self, moved: Moved) {
        self.chain_version += 1;
        self.stepped(Some(moved));
        if moved.backwards() {
            self.charted = moved.to();
            self.ended = false;
            return;
        }
        for (from, to) in crossed(&self.seconds, moved.from(), moved.to()) {
            self.send(
                "gap",
                json!({"from_ts": from * MILLIS, "to_ts": to * MILLIS}),
            );
        }
    }

    fn publish(&mut self, now: OffsetDateTime) -> Value {
        let ending = self.replay.second() == self.replay.last() && !self.ended;
        if ending {
            self.close_the_day();
        }
        self.send_news();
        let state = self.state_view();
        self.state.send_replace(state.clone());
        self.send("state", state.clone());
        self.sent_at = now;
        if ending {
            self.ended = true;
            let ended = self.ended();
            self.send("end", ended);
        }
        state
    }

    fn control(&mut self, control: Control, held: Held) -> Result<(), ControlError> {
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

type Held = Option<Option<i64>>;

fn held_at(attached: &Attached, switched_on: bool, now: OffsetDateTime) -> Held {
    let hold = hold_at(now, switched_on, &attached.sessions, &attached.holidays);
    hold.holds_work().then(|| hold.held_until.map(unix_ms))
}

fn wall_time(elapsed: Duration) -> Wait {
    Wait::try_from(elapsed).unwrap_or_default()
}

struct Forget {
    id: Uuid,
    replays: Weak<Replays>,
}

impl Drop for Forget {
    fn drop(&mut self) {
        if let Some(replays) = self.replays.upgrade() {
            replays.forget(self.id);
        }
    }
}

struct Outlets {
    seconds: Vec<u64>,
    state: watch::Sender<Value>,
    events: broadcast::Sender<Published>,
}

struct Driver<'a> {
    id: Uuid,
    clock: &'a dyn Clock,
    attached: Option<&'a Attached>,
    commands: Receiver<Command>,
    switched_on: &'a dyn Fn() -> bool,
    now: OffsetDateTime,
}

type Stepped<'r, D> = Result<Option<Stepper<'r, D>>, String>;

impl<'r, D: StepDay> Session<'r, D> {
    fn started(
        replay: Replay<'r, D>,
        priced: Priced,
        stepped: Stepped<'r, D>,
        outlets: Outlets,
        now: OffsetDateTime,
    ) -> Self {
        let (stepper, refused) = match stepped {
            Ok(stepper) => (stepper, None),
            Err(message) => (None, Some(message)),
        };
        let Outlets {
            seconds,
            state,
            events,
        } = outlets;
        let mut session = Session {
            charted: replay.first(),
            replay,
            priced,
            stepper,
            seconds,
            state,
            events,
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

pub fn run(thread: Thread) {
    let Thread {
        id,
        day,
        seconds,
        registry,
        clock,
        attached,
        commands,
        state,
        events,
        replays,
    } = thread;
    let switch = replays.clone();
    let switched_on = || switch.upgrade().is_some_and(|replays| replays.hold_on());
    let _forget = Forget { id, replays };
    let outlets = Outlets {
        seconds,
        state,
        events,
    };
    let now = clock.now();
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
            let Ok(replay) = Replay::new(View::new(Arc::clone(&day), &registry)) else {
                return;
            };
            let stepped = attached
                .as_ref()
                .map(|attached| Stepper::open(attached, &registry, day))
                .transpose();
            drive(
                Session::started(replay, Priced::Chain, stepped, outlets, now),
                driver,
            );
        }
        ReplayDay::Stock(stock) => {
            let Ok(replay) = Replay::new(View::new(stock.days(), &registry)) else {
                return;
            };
            let priced = Priced::Stock { row: stock.row() };
            let stepped = attached
                .as_ref()
                .map(|attached| Stepper::open(attached, &registry, stock.days()))
                .transpose();
            drive(
                Session::started(replay, priced, stepped, outlets, now),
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
        let unsent = session.charted < session.replay.second();
        if (playing && now - session.sent_at >= PUBLISH_EVERY) || (!playing && unsent) {
            session.publish(now);
        }
        if !session.replay.is_playing() && now - used >= IDLE_AFTER {
            break;
        }
    }
}
