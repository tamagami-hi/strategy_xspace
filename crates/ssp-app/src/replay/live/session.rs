use crate::clock::Clock;
use crate::replay::drive::{Forget, IDLE_AFTER};
use crate::replay::grid::MILLIS;
use crate::replay::live::board::Board;
use crate::replay::live::boards::Boards;
use crate::replay::margin::Booked;
use crate::replay::refusal::Refusal;
use crate::replay::session::{Published, no_pnl};
use crate::replay::whatif::side::{Played, WhatIfSide};
use crate::replay::whatif::{NotSet, WhatIfAsked};
use crate::replay::{Command, ControlError};
use serde_json::{Value, json};
use ssp_core::live::day::RunningDay;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;
use time::OffsetDateTime;
use tokio::sync::{broadcast, watch};

const POLL: Duration = Duration::from_millis(100);
const SPEED: u8 = 1;
const PAISE: f64 = 100.0;

pub struct Thread {
    pub board: Arc<Board>,
    pub boards: Arc<Boards>,
    pub stands_at: Option<u64>,
    pub clock: Arc<dyn Clock>,
    pub commands: Receiver<Command>,
    pub state: watch::Sender<Value>,
    pub events: broadcast::Sender<Published>,
    pub what_if: WhatIfSide,
    pub(in crate::replay) forget: Forget,
}

struct Session {
    board: Arc<Board>,
    boards: Arc<Boards>,
    stands_at: Option<u64>,
    state: watch::Sender<Value>,
    events: broadcast::Sender<Published>,
    what_if: WhatIfSide,
    running: Option<Arc<RunningDay>>,
    second: u64,
    ts: u64,
    spot: Option<i64>,
    vix: Option<i64>,
    is_open: bool,
    chain_version: u64,
}

fn unix(now: OffsetDateTime) -> u64 {
    now.unix_timestamp().try_into().unwrap_or_default()
}

fn answered<T>(reply: tokio::sync::oneshot::Sender<T>, answer: T) {
    if reply.send(answer).is_err() {
        tracing::debug!("a live what-if: the caller left");
    }
}

fn paise(rupees: Option<f64>) -> Option<i64> {
    rupees.map(|rupees| (rupees * PAISE).round() as i64)
}

impl Session {
    fn follow(&mut self, now: OffsetDateTime) -> bool {
        let has_a_minute = self.follow_the_minutes(now);
        self.follow_the_seconds() || has_a_minute
    }

    fn follow_the_seconds(&mut self) -> bool {
        let newest = self.board.newest().filter(|newest| newest.second > self.ts);
        let Some(newest) = newest else {
            return false;
        };
        self.ts = newest.second;
        self.spot = paise(newest.closes.index);
        self.vix = paise(newest.closes.vix);
        true
    }

    fn follow_the_minutes(&mut self, now: OffsetDateTime) -> bool {
        let is_open = unix(now) < self.board.hours.close;
        let has_closed = std::mem::replace(&mut self.is_open, is_open) != is_open;
        let newer = self.board.follow().filter(|followed| {
            let held = self.running.as_ref();
            !held.is_some_and(|held| Arc::ptr_eq(held, &followed.running))
        });
        let Some(followed) = newer else {
            return has_closed;
        };
        let (running, candles) = (followed.running, followed.candles);
        self.what_if.play(Played::Running(Arc::clone(&running)));
        self.running = Some(running);
        let Some(last) = candles.len().checked_sub(1) else {
            return has_closed;
        };
        let second = candles.second(last);
        let is_later = second > self.second;
        self.second = second;
        if second >= self.ts {
            self.ts = second;
            self.spot = candles.spot(last).close();
            self.vix = candles.vix(last).close();
        }
        self.chain_version += 1;
        if is_later {
            self.what_if.go_on(second, false);
        }
        true
    }

    fn view(&mut self) -> Value {
        json!({
            "ts": self.ts * MILLIS,
            "speed": SPEED,
            "playing": self.is_open,
            "spot_paise": self.spot,
            "vix_x100": self.vix,
            "positions": [],
            "closed": [],
            "pnl": no_pnl(),
            "book": null,
            "alerts": null,
            "chain_version": self.chain_version,
            "what_if": self.what_if.view(self.ts, self.spot),
        })
    }

    fn keep_the_last(&self) {
        let (Some(running), Some(drawn)) = (&self.running, self.what_if.drawn_at()) else {
            return;
        };
        self.boards.drawn(&self.board, running, drawn);
    }

    fn publish(&mut self) {
        self.keep_the_last();
        let state = self.view();
        self.state.send_replace(state.clone());
        if self.events.send(Published::told("state", state)).is_err() {
            tracing::trace!("a live what-if: no listener");
        }
    }

    fn asked(&mut self, asked: WhatIfAsked) -> Result<u64, NotSet> {
        let WhatIfAsked::Set { asked, drawer } = asked else {
            self.what_if.put_down();
            return Ok(0);
        };
        let number = match self.what_if.with_line(&asked) {
            Some(number) => number,
            None => {
                let second = self.stands_at.unwrap_or(self.second);
                self.what_if.set((asked, drawer), second)?
            }
        };
        self.publish();
        Ok(number)
    }

    fn serve(&mut self, command: Command) {
        match command {
            Command::Control(_, reply) => answered(reply, Err(ControlError::LiveHasNoClock)),
            Command::Margin(reply) => answered(reply, Ok(Booked::NoStrategy(self.second))),
            Command::Book(_, reply) => answered(reply, Err(Refusal::WhatIfAttached)),
            Command::Payoff(_, reply) => answered(reply, Err(Refusal::WhatIfAttached)),
            Command::Alerts(_, _, reply) => {
                answered(reply, (Err(Refusal::WhatIfAttached), false));
            }
            Command::WhatIf(asked, reply) => {
                let answer = self.asked(asked);
                answered(reply, answer);
            }
            Command::Real(asked, reply) => {
                answered(reply, self.what_if.real(&asked, self.second));
            }
            Command::Touch(_) | Command::Close => {}
        }
    }
}

pub fn run(thread: Thread) {
    let Thread {
        board,
        boards,
        stands_at,
        clock,
        commands,
        state,
        events,
        what_if,
        forget: _forget,
    } = thread;
    let mut used = clock.now();
    let mut session = Session {
        second: board.hours.open,
        ts: board.hours.open,
        board,
        boards,
        stands_at,
        state,
        events,
        what_if,
        running: None,
        spot: None,
        vix: None,
        is_open: true,
        chain_version: 0,
    };
    session.follow(used);
    session.publish();
    loop {
        match commands.recv_timeout(POLL) {
            Ok(Command::Close) | Err(RecvTimeoutError::Disconnected) => break,
            Ok(Command::Touch(at)) => used = used.max(at),
            Ok(command) => {
                used = clock.now();
                session.serve(command);
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
        let now = clock.now();
        if session.follow(now) || session.what_if.has_news() {
            session.publish();
        }
        if session.events.receiver_count() == 0 && now - used >= IDLE_AFTER {
            break;
        }
    }
}
