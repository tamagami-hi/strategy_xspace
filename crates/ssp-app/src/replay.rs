pub mod alert_market;
pub mod alerts;
pub mod attach;
pub mod attach_candles;
pub mod attach_stock;
pub mod attached;
pub mod book;
pub mod book_charges;
pub mod book_trades;
pub mod book_view;
pub mod candle_bars;
pub mod candle_future;
pub mod candle_lines;
pub mod candle_series;
pub mod day;
pub mod drive;
pub mod ended;
pub mod futures;
pub mod grid;
pub mod history;
pub mod iv;
pub mod keyed;
pub mod levels;
pub mod manual;
pub mod margin;
pub mod payoff;
pub mod payoff_market;
pub mod payoff_view;
pub mod refusal;
pub mod refused;
pub mod rules;
pub mod series;
pub mod session;
pub(crate) mod shown_shares;
pub mod step_day;
pub mod stock;
pub(crate) mod stood_in;
pub mod vwap;

use crate::catalogue::Sources;
use crate::clock::Clock;
use crate::config::resources::MOST_REPLAYS;
use crate::replay::alerts::{AlertAsked, Quotes};
use crate::replay::attached::Attached;
use crate::replay::day::{HeldDay, ReplayDay, Watched};
use crate::replay::drive::run;
use crate::replay::history::{Kept, SharedHistory, kept_of};
use crate::replay::levels::{Copied, SharedLevels, listened};
use crate::replay::manual::{BookAsked, ManualRows};
use crate::replay::margin::Booked;
use crate::replay::payoff::PayoffBook;
use crate::replay::refusal::Refusal;
use crate::replay::session::{Published, Thread};
use serde_json::Value;
use ssp_core::archive::chain::columns::Column;
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::archive::layout::{Underlying, chain_day_files};
use ssp_core::backtest::input::DAY_BUDGET_BYTES;
use ssp_core::clock::{ClockError, DaySource, Opens};
use ssp_core::store::day_source::{StoreAccess, StoredDaySource};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use time::{Date, OffsetDateTime};
use tokio::sync::{broadcast, oneshot, watch};
use uuid::Uuid;

const EVENTS_HELD: usize = 256;
const LIMIT_BYTES: usize = crate::jobs::transcode::LIMIT_BYTES;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Play,
    Pause,
    Seek(u64),
    Speed(u8),
    Step(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlError {
    Refused(String),
    Conflict(String),
    MarketOpen(Option<i64>),
    Closed,
}

pub enum Command {
    Control(Control, oneshot::Sender<Result<Value, ControlError>>),
    Touch(OffsetDateTime),
    Margin(oneshot::Sender<Result<Booked, String>>),
    Book(BookAsked, oneshot::Sender<Result<Value, Refusal>>),
    Payoff(u64, oneshot::Sender<Result<PayoffBook, Refusal>>),
    Alerts(
        AlertAsked,
        Quotes,
        oneshot::Sender<(Result<Value, Refusal>, bool)>,
    ),
    Close,
}

pub struct Handle {
    pub id: Uuid,
    pub owner: Uuid,
    pub watched: Watched,
    pub first_second: u64,
    pub day: HeldDay,
    commands: Sender<Command>,
    state: watch::Receiver<Value>,
    events: broadcast::Sender<Published>,
    levels: SharedLevels,
    history: SharedHistory,
    quotes_kept: AtomicBool,
}

impl Handle {
    pub fn quotes_kept(&self) -> bool {
        self.quotes_kept.load(Ordering::Acquire)
    }

    pub fn keep_quotes(&self) {
        self.quotes_kept.store(true, Ordering::Release);
    }

    pub fn listen(&self) -> Copied<broadcast::Receiver<Published>> {
        listened(&self.levels, || self.events.subscribe())
    }

    pub fn history(&self, missed: u64) -> Kept {
        kept_of(&self.history, missed)
    }

    pub fn levels(&self) -> (Option<Value>, u64) {
        let ((), whole, version) = listened(&self.levels, || ());
        (whole, version)
    }

    pub async fn state(&self) -> Result<Value, ControlError> {
        let mut watching = self.state.clone();
        let first = watching.wait_for(|state| !state.is_null()).await;
        first
            .map(|state| state.clone())
            .map_err(|_| ControlError::Closed)
    }

    pub fn is_closed(&self) -> bool {
        self.state.has_changed().is_err()
    }

    pub fn touch(&self, at: OffsetDateTime) {
        if self.commands.send(Command::Touch(at)).is_err() {
            tracing::debug!("replay {}: already closed", self.id);
        }
    }

    pub async fn control(&self, control: Control) -> Result<Value, ControlError> {
        let (reply, answer) = oneshot::channel();
        let sent = self.commands.send(Command::Control(control, reply));
        sent.map_err(|_| ControlError::Closed)?;
        answer.await.map_err(|_| ControlError::Closed)?
    }

    pub async fn margin_book(&self) -> Result<Result<Booked, String>, ControlError> {
        let (reply, answer) = oneshot::channel();
        let sent = self.commands.send(Command::Margin(reply));
        sent.map_err(|_| ControlError::Closed)?;
        answer.await.map_err(|_| ControlError::Closed)
    }

    pub async fn book(&self, asked: BookAsked) -> Result<Result<Value, Refusal>, ControlError> {
        let (reply, answer) = oneshot::channel();
        let sent = self.commands.send(Command::Book(asked, reply));
        sent.map_err(|_| ControlError::Closed)?;
        answer.await.map_err(|_| ControlError::Closed)
    }

    pub async fn payoff_book(
        &self,
        second: u64,
    ) -> Result<Result<PayoffBook, Refusal>, ControlError> {
        let (reply, answer) = oneshot::channel();
        let sent = self.commands.send(Command::Payoff(second, reply));
        sent.map_err(|_| ControlError::Closed)?;
        answer.await.map_err(|_| ControlError::Closed)
    }

    pub async fn alerts(
        &self,
        asked: AlertAsked,
        quotes: Quotes,
    ) -> Result<Result<Value, Refusal>, ControlError> {
        let (reply, answer) = oneshot::channel();
        let sent = self.commands.send(Command::Alerts(asked, quotes, reply));
        sent.map_err(|_| ControlError::Closed)?;
        let (answer, kept) = answer.await.map_err(|_| ControlError::Closed)?;
        if kept {
            self.quotes_kept.store(true, Ordering::Release);
        }
        Ok(answer)
    }

    fn close(&self) {
        if self.commands.send(Command::Close).is_err() {
            tracing::debug!("replay {}: already closed", self.id);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Full;

pub struct NewSession {
    pub owner: Uuid,
    pub most: usize,
    pub watched: Watched,
    pub day: ReplayDay,
    pub clock: Arc<dyn Clock>,
    pub attached: Option<Attached>,
    pub manual: Option<ManualRows>,
}

pub struct Opened {
    pub handle: Arc<Handle>,
    pub grid: Value,
    pub chain: Value,
    pub closed: Vec<Uuid>,
}

#[derive(Default)]
pub struct Replays {
    sessions: Mutex<HashMap<Uuid, Arc<Handle>>>,
    hold_on: AtomicBool,
}

pub fn open_day(
    sources: &Sources,
    cache: Option<PathBuf>,
    underlying: Underlying,
    date: Date,
    columns: Vec<Column>,
) -> Result<Option<DayColumns>, ClockError> {
    let listed = chain_day_files(&sources.archive, underlying, date);
    if !matches!(listed, Ok(Some(_))) {
        return Ok(None);
    }
    let source = DaySource {
        archive: sources.archive.clone(),
        underlying,
        columns,
        day_budget_bytes: DAY_BUDGET_BYTES,
    };
    let day = match cache {
        Some(cache) => {
            let store = StoreAccess {
                cache,
                limit: LIMIT_BYTES,
                allow_untrusted: false,
            };
            StoredDaySource { source, store }.open(date)?
        }
        None => source.open(date)?,
    };
    Ok(Some(day))
}

impl Replays {
    fn held(&self) -> std::sync::MutexGuard<'_, HashMap<Uuid, Arc<Handle>>> {
        self.sessions.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn hold_switched(&self, on: bool) {
        self.hold_on.store(on, Ordering::SeqCst);
    }

    pub fn hold_on(&self) -> bool {
        self.hold_on.load(Ordering::SeqCst)
    }

    pub fn of(&self, id: Uuid, owner: Uuid) -> Option<Arc<Handle>> {
        let found = self.held().get(&id).cloned()?;
        (found.owner == owner).then_some(found)
    }

    pub fn close(&self, id: Uuid) {
        if let Some(handle) = self.held().remove(&id) {
            handle.close();
        }
    }

    pub(crate) fn forget(&self, id: Uuid) {
        self.held().remove(&id);
    }

    fn admitted(&self, handle: &Arc<Handle>, most: usize) -> Result<Vec<Arc<Handle>>, Full> {
        let mut held = self.held();
        let owned = held.values().filter(|one| one.owner == handle.owner);
        let mut mine: Vec<Uuid> = owned.map(|one| one.id).collect();
        mine.sort_unstable();
        let extra = (mine.len() + 1).saturating_sub(most);
        mine.truncate(extra);
        if held.len() + 1 - mine.len() > MOST_REPLAYS {
            return Err(Full);
        }
        let closing = mine.iter().filter_map(|id| held.remove(id)).collect();
        held.insert(handle.id, handle.clone());
        Ok(closing)
    }

    pub fn open(self: &Arc<Self>, asked: NewSession) -> Result<Opened, Full> {
        let NewSession {
            owner,
            most,
            watched,
            day,
            clock,
            attached,
            manual,
        } = asked;
        let id = Uuid::now_v7();
        let seconds = day.seconds();
        let (grid, chain) = (day.grid_view(&seconds), day.chain_view());
        let (commands, receiver) = mpsc::channel();
        let (state, watching) = watch::channel(Value::Null);
        let (events, _) = broadcast::channel(EVENTS_HELD);
        let levels = SharedLevels::default();
        let history = SharedHistory::default();
        let handle = Arc::new(Handle {
            id,
            owner,
            watched,
            first_second: seconds.first().copied().unwrap_or_default(),
            day: day.held(),
            commands,
            state: watching,
            events: events.clone(),
            levels: Arc::clone(&levels),
            history: Arc::clone(&history),
            quotes_kept: AtomicBool::new(false),
        });
        let thread = Thread {
            id,
            day,
            seconds,
            clock,
            attached,
            manual,
            commands: receiver,
            state,
            events,
            levels,
            history,
            replays: Arc::downgrade(self) as Weak<Replays>,
        };
        let closing = self.admitted(&handle, most)?;
        closing.iter().for_each(|older| older.close());
        std::thread::spawn(move || run(thread));
        let closed = closing.iter().map(|older| older.id).collect();
        Ok(Opened {
            handle,
            grid,
            chain,
            closed,
        })
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/app/replay/limits.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../tests/unit/app/replay/first_state.rs"]
mod first_state;

#[cfg(test)]
#[path = "../../../tests/unit/app/replay/alert_quotes.rs"]
mod alert_quotes;
