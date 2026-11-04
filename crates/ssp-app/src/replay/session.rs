use crate::clock::Clock;
use crate::replay::grid::{MILLIS, MOST_CHART_POINTS, crossed, passed, thinned};
use crate::replay::{Command, Control, ControlError, Replays};
use serde_json::{Value, json};
use ssp_core::archive::chain::day::DayColumns;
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
    pub day: Arc<DayColumns>,
    pub seconds: Vec<u64>,
    pub registry: Registry,
    pub clock: Arc<dyn Clock>,
    pub commands: Receiver<Command>,
    pub state: watch::Sender<Value>,
    pub events: broadcast::Sender<Published>,
    pub replays: Weak<Replays>,
}

struct Session<'r> {
    replay: Replay<'r>,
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

impl Session<'_> {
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
        let view = self.replay.view();
        let price = |second: u64| view.at(second).and_then(|snapshot| snapshot.spot());
        let point = |second: &u64| json!({"ts": second * MILLIS, "price_paise": price(*second)});
        kept.iter().map(point).collect()
    }

    fn state_view(&mut self) -> Value {
        let chart_points = self.chart_points();
        let latest = self.replay.view().latest();
        let (spot, vix) = (
            latest.and_then(|snapshot| snapshot.spot()),
            latest.and_then(|snapshot| snapshot.vix()),
        );
        json!({
            "ts": self.replay.second() * MILLIS,
            "speed": self.replay.speed().multiplier(),
            "playing": self.replay.is_playing(),
            "spot_paise": spot,
            "vix_x100": vix,
            "chart_points": chart_points,
            "positions": [],
            "pnl": {
                "realised_paise": null,
                "unrealised_paise": null,
                "charges_paise": null,
                "slippage_paise": null,
            },
            "chain_version": self.chain_version,
        })
    }

    fn moved(&mut self, moved: Moved) {
        self.chain_version += 1;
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
        let state = self.state_view();
        self.state.send_replace(state.clone());
        self.send("state", state.clone());
        self.sent_at = now;
        if self.replay.second() == self.replay.last() && !self.ended {
            self.ended = true;
            self.send("end", json!({"summary": null}));
        }
        state
    }

    fn control(&mut self, control: Control) -> Result<(), ControlError> {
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

fn wall_time(elapsed: Duration) -> Wait {
    Wait::try_from(elapsed).unwrap_or_default()
}

pub fn run(thread: Thread) {
    let Thread {
        id,
        day,
        seconds,
        registry,
        clock,
        commands,
        state,
        events,
        replays,
    } = thread;
    let Ok(replay) = Replay::new(View::new(day, &registry)) else {
        return;
    };
    let now = clock.now();
    let mut session = Session {
        charted: replay.first(),
        replay,
        seconds,
        state,
        events,
        chain_version: 0,
        ended: false,
        sent_at: now,
    };
    session.publish(now);
    let (mut last, mut used) = (now, now);
    loop {
        match commands.recv_timeout(POLL) {
            Ok(Command::Touch(at)) => used = used.max(at),
            Ok(Command::Close) | Err(RecvTimeoutError::Disconnected) => break,
            Ok(Command::Control(control, reply)) => {
                used = clock.now();
                let answer = session.control(control).map(|()| session.publish(used));
                if reply.send(answer).is_err() {
                    tracing::debug!("replay {id}: the control's caller left");
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
        let now = clock.now();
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
    if let Some(replays) = replays.upgrade() {
        replays.forget(id);
    }
}
