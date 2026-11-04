pub mod attach;
pub mod attached;
pub mod grid;
pub mod session;

use crate::catalogue::Sources;
use crate::clock::Clock;
use crate::replay::attached::Attached;
use crate::replay::grid::grid_view;
use crate::replay::session::{Published, Thread, run};
use serde_json::Value;
use ssp_core::archive::chain::columns::Column;
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::archive::layout::{Underlying, chain_day_files};
use ssp_core::backtest::input::DAY_BUDGET_BYTES;
use ssp_core::clock::{ClockError, DaySource, Opens};
use ssp_core::registry::table::Registry;
use ssp_core::store::day_source::{StoreAccess, StoredDaySource};
use std::collections::HashMap;
use std::path::PathBuf;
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
    Close,
}

pub struct Handle {
    pub id: Uuid,
    pub owner: Uuid,
    pub underlying: Underlying,
    pub first_second: u64,
    commands: Sender<Command>,
    state: watch::Receiver<Value>,
    events: broadcast::Sender<Published>,
}

impl Handle {
    pub fn state(&self) -> Value {
        self.state.borrow().clone()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Published> {
        self.events.subscribe()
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

    fn close(&self) {
        if self.commands.send(Command::Close).is_err() {
            tracing::debug!("replay {}: already closed", self.id);
        }
    }
}

pub struct NewSession {
    pub owner: Uuid,
    pub most: usize,
    pub underlying: Underlying,
    pub day: DayColumns,
    pub registry: Registry,
    pub clock: Arc<dyn Clock>,
    pub attached: Option<Attached>,
}

pub struct Opened {
    pub handle: Arc<Handle>,
    pub grid: Value,
    pub closed: Vec<Uuid>,
}

#[derive(Default)]
pub struct Replays {
    sessions: Mutex<HashMap<Uuid, Arc<Handle>>>,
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

    pub fn of(&self, id: Uuid, owner: Uuid) -> Option<Arc<Handle>> {
        let found = self.held().get(&id).cloned()?;
        (found.owner == owner).then_some(found)
    }

    pub fn close(&self, id: Uuid) {
        if let Some(handle) = self.held().remove(&id) {
            handle.close();
        }
    }

    fn forget(&self, id: Uuid) {
        self.held().remove(&id);
    }

    fn close_older(&self, owner: Uuid, most: usize) -> Vec<Uuid> {
        let mut mine: Vec<Uuid> = {
            let held = self.held();
            let owned = held.values().filter(|handle| handle.owner == owner);
            owned.map(|handle| handle.id).collect()
        };
        mine.sort_unstable();
        let extra = (mine.len() + 1).saturating_sub(most);
        mine.truncate(extra);
        mine.iter().for_each(|id| self.close(*id));
        mine
    }

    pub fn open(self: &Arc<Self>, asked: NewSession) -> Opened {
        let NewSession {
            owner,
            most,
            underlying,
            day,
            registry,
            clock,
            attached,
        } = asked;
        let closed = self.close_older(owner, most);
        let id = Uuid::now_v7();
        let seconds: Vec<u64> = (0..day.len()).map(|frame| day.second(frame)).collect();
        let grid = grid_view(&seconds);
        let (commands, receiver) = mpsc::channel();
        let (state, watching) = watch::channel(Value::Null);
        let (events, _) = broadcast::channel(EVENTS_HELD);
        let handle = Arc::new(Handle {
            id,
            owner,
            underlying,
            first_second: seconds.first().copied().unwrap_or_default(),
            commands,
            state: watching,
            events: events.clone(),
        });
        let thread = Thread {
            id,
            day: Arc::new(day),
            seconds,
            registry,
            clock,
            attached,
            commands: receiver,
            state,
            events,
            replays: Arc::downgrade(self) as Weak<Replays>,
        };
        self.held().insert(id, handle.clone());
        std::thread::spawn(move || run(thread));
        Opened {
            handle,
            grid,
            closed,
        }
    }
}
