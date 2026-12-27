use crate::db::tables::{self, TablesError};
use crate::live::desk::{Live, index_exchange};
use crate::replay::whatif::installed::{Installed, Rows};
use sqlx::PgPool;
use ssp_core::archive::layout::Underlying;
use ssp_core::candles::replay_day::CandleReplayDay;
use ssp_core::clock::unix_second;
use ssp_core::live::candles::RunningCandles;
use ssp_core::live::day::RunningDay;
use ssp_core::tables::{Segment, SessionRow, session_in_force};
use ssp_core::whatif::days::Index;
use ssp_core::whatif::spot::Hours;
use ssp_core::whatif::start::{NoStart, Start};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use time::Date;

const SEEDS_OF_A_DAY: u64 = Index::ALL.len() as u64;

#[derive(Debug, Clone)]
pub struct Followed {
    pub running: Arc<RunningDay>,
    pub candles: Arc<CandleReplayDay>,
}

#[derive(Default)]
struct Held {
    followed: Option<Followed>,
    candles: RunningCandles,
    refused: Option<&'static str>,
}

pub struct Board {
    pub underlying: Underlying,
    pub date: Date,
    pub hours: Hours,
    live: Arc<Live>,
    held: Mutex<Held>,
    start: tokio::sync::Mutex<Option<Arc<Start>>>,
}

#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error(transparent)]
    Tables(#[from] TablesError),
    #[error("the start's reading ended: {0}")]
    Ended(#[from] tokio::task::JoinError),
    #[error(transparent)]
    Refused(#[from] NoStart),
}

fn cash_hours(sessions: &[SessionRow], underlying: Underlying, date: Date) -> Option<Hours> {
    let row = session_in_force(sessions, index_exchange(underlying)?, Segment::Cm, date)?;
    Some(Hours {
        open: unix_second(date, row.open),
        close: unix_second(date, row.close),
    })
}

impl Board {
    pub fn new(live: Arc<Live>, (underlying, date): (Underlying, Date), hours: Hours) -> Self {
        Self {
            underlying,
            date,
            hours,
            live,
            held: Mutex::default(),
            start: tokio::sync::Mutex::default(),
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn follow(&self) -> Option<Followed> {
        let newest = self.live.day(self.underlying);
        let newest = newest.filter(|day| day.of().date == self.date);
        let mut held = self.held();
        let is_held = |day: &Arc<RunningDay>| {
            let followed = held.followed.as_ref();
            followed.is_some_and(|followed| Arc::ptr_eq(&followed.running, day))
        };
        if let Some(running) = newest.filter(|day| !is_held(day)) {
            let candles = held.candles.day(&running, self.hours.close);
            held.followed = Some(Followed {
                running,
                candles: Arc::new(candles),
            });
        }
        held.followed.clone()
    }

    pub fn candles(&self) -> Option<Arc<CandleReplayDay>> {
        let followed = self.follow()?;
        (!followed.candles.is_empty()).then_some(followed.candles)
    }

    pub fn seed(&self) -> u64 {
        let index = Index::ALL.iter();
        let mut index = index
            .zip(0..)
            .filter(|(index, _)| index.name() == self.underlying.name());
        let at = index.next().map_or(0, |(_, at)| at);
        u64::from(self.date.to_julian_day().unsigned_abs()) * SEEDS_OF_A_DAY + at
    }

    pub fn refused(&self) -> Option<&'static str> {
        self.held().refused
    }

    pub async fn start(
        &self,
        pool: &PgPool,
        installed: &Arc<Installed>,
        expiry: Date,
    ) -> Result<Arc<Start>, StartError> {
        let mut held = self.start.lock().await;
        if let Some(start) = held.as_ref() {
            return Ok(Arc::clone(start));
        }
        let rows = Rows::read(pool).await?;
        let (installed, date) = (Arc::clone(installed), self.date);
        let made = tokio::task::spawn_blocking(move || installed.start(&rows, date, expiry));
        let made = made.await?;
        self.held().refused = made.as_ref().err().map(NoStart::name);
        let start = Arc::new(made?);
        *held = Some(Arc::clone(&start));
        Ok(start)
    }
}

#[derive(Default)]
pub struct Boards(Mutex<BTreeMap<Underlying, Arc<Board>>>);

impl Boards {
    fn held(&self) -> MutexGuard<'_, BTreeMap<Underlying, Arc<Board>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn of(&self, underlying: Underlying) -> Option<Arc<Board>> {
        self.held().get(&underlying).cloned()
    }

    pub async fn on(
        &self,
        (pool, live): (&PgPool, &Arc<Live>),
        (underlying, date): (Underlying, Date),
    ) -> Result<Option<Arc<Board>>, TablesError> {
        let is_its = |board: &Arc<Board>| board.date == date;
        if let Some(board) = self.of(underlying).filter(is_its) {
            return Ok(Some(board));
        }
        let sessions = tables::sessions(pool).await?;
        let Some(hours) = cash_hours(&sessions, underlying, date) else {
            return Ok(None);
        };
        let mut held = self.held();
        if let Some(board) = held.get(&underlying).filter(|board| is_its(board)) {
            return Ok(Some(Arc::clone(board)));
        }
        let board = Arc::new(Board::new(Arc::clone(live), (underlying, date), hours));
        held.insert(underlying, Arc::clone(&board));
        Ok(Some(board))
    }
}
