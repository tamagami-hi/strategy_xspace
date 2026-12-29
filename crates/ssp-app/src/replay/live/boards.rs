use crate::db::tables::{self, TablesError};
use crate::live::desk::Live;
use crate::replay::live::board::{Board, cash_hours};
use crate::replay::live::record::{Compared, Record};
use serde_json::Value;
use sqlx::PgPool;
use ssp_core::archive::layout::Underlying;
use ssp_core::live::archived::archived_day;
use ssp_core::live::day::RunningDay;
use ssp_core::live::followed::Followed;
use ssp_core::live::recorder::Asked;
use ssp_core::whatif::spot::Hours;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use time::Date;

const FOLDER: &str = "live";

struct Stands {
    record: Record,
    board: Option<Arc<Board>>,
}

#[derive(Default)]
struct Held {
    running: BTreeMap<Underlying, Arc<Board>>,
    standing: BTreeMap<Underlying, Stands>,
}

#[derive(Default)]
pub struct Boards {
    folder: Option<PathBuf>,
    held: Mutex<Held>,
}

type Used = Option<Arc<RunningDay>>;

pub struct Prices {
    pub running: Option<PathBuf>,
    pub archive: Option<PathBuf>,
    pub now: u64,
}

fn read_again(prices: &Prices, record: &Record, hours: Hours) -> Result<RunningDay, String> {
    let its = (record.underlying, record.date);
    let asked = Asked {
        underlying: its.0,
        date: its.1,
        open: hours.open,
        close: hours.close,
    };
    let of_the_recorder = |running: &PathBuf| {
        let mut followed = Followed::of(Some(running.clone()), asked);
        followed.take_in(prices.now, false).ok()?;
        followed.day().cloned()
    };
    if let Some(day) = prices.running.as_ref().and_then(of_the_recorder) {
        return Ok(day);
    }
    let archive = prices.archive.as_deref();
    let archive = archive.ok_or("neither the recorder's folder nor the archive is there")?;
    archived_day(archive, its, hours).map_err(|error| error.to_string())
}

impl Boards {
    pub fn reading(app_data: Option<&Path>) -> Self {
        let folder = app_data.map(|data| data.join(FOLDER));
        let records = folder.as_deref().map(Record::read_all).unwrap_or_default();
        let stands = records.into_iter().map(|record| {
            let board = None;
            (record.underlying, Stands { record, board })
        });
        Self {
            folder,
            held: Mutex::new(Held {
                running: BTreeMap::new(),
                standing: stands.collect(),
            }),
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn of(&self, underlying: Underlying) -> Option<Arc<Board>> {
        self.held().running.get(&underlying).cloned()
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
        if let Some(board) = held.running.get(&underlying).filter(|board| is_its(board)) {
            return Ok(Some(Arc::clone(board)));
        }
        let board = Arc::new(Board::new(Arc::clone(live), (underlying, date), hours));
        held.running.insert(underlying, Arc::clone(&board));
        Ok(Some(board))
    }

    pub fn drawn(&self, board: &Arc<Board>, day: &RunningDay, second: u64) {
        let mut held = self.held();
        let before = held
            .standing
            .get(&board.underlying)
            .map(|held| &held.record);
        if before.is_some_and(|record| (record.date, record.last) >= (board.date, second)) {
            return;
        }
        let its = before.filter(|record| record.date == board.date);
        let first = its.map_or(second, |record| record.first);
        let record = Record::of(day, board.hours, (first, second));
        self.write(&record);
        let stands = Stands {
            record,
            board: Some(Arc::clone(board)),
        };
        held.standing.insert(board.underlying, stands);
    }

    fn write(&self, record: &Record) {
        let Some(folder) = &self.folder else {
            return;
        };
        if let Err(error) = record.write(folder) {
            let name = record.underlying.name();
            tracing::warn!("{name}'s last live picture is not kept: {error}");
        }
    }

    pub fn snapshots(&self) -> Vec<Value> {
        let held = self.held();
        held.standing
            .values()
            .map(|held| held.record.view())
            .collect()
    }

    pub fn snapshot(&self, underlying: Underlying, date: Date) -> Option<Record> {
        let held = self.held();
        let stands = held.standing.get(&underlying)?;
        (stands.record.date == date).then(|| stands.record.clone())
    }

    fn standing_board(&self, record: &Record) -> Option<Arc<Board>> {
        let held = self.held();
        let stands = held.standing.get(&record.underlying)?;
        let board = stands.board.as_ref()?;
        let is_its = board.date == record.date && board.follow().is_some();
        is_its.then(|| Arc::clone(board))
    }

    pub async fn on_a_snapshot(
        &self,
        (pool, live): (&PgPool, &Arc<Live>),
        record: &Record,
        prices: Prices,
    ) -> Result<Option<Arc<Board>>, TablesError> {
        if let Some(board) = self.standing_board(record) {
            return Ok(Some(board));
        }
        let sessions = tables::sessions(pool).await?;
        let Some(hours) = cash_hours(&sessions, record.underlying, record.date) else {
            return Ok(None);
        };
        let its = record.clone();
        let read = tokio::task::spawn_blocking(move || read_again(&prices, &its, hours));
        let day = match read.await.map_err(|error| error.to_string()).flatten() {
            Ok(day) => day,
            Err(why) => {
                let name = record.underlying.name();
                tracing::warn!("{name}'s last live picture cannot be drawn again: {why}");
                return Ok(None);
            }
        };
        let board = Board::new(Arc::clone(live), (record.underlying, record.date), hours);
        let board = Arc::new(board.with_its_day(day));
        if let Some(stands) = self.held().standing.get_mut(&record.underlying)
            && stands.record.date == record.date
        {
            stands.board = Some(Arc::clone(&board));
        }
        Ok(Some(board))
    }

    pub fn day_used(&self, record: &Record, running: Option<PathBuf>, now: u64) -> Used {
        if let Some(followed) = self.standing_board(record).and_then(|board| board.follow()) {
            return Some(followed.running);
        }
        let prices = Prices {
            running,
            archive: None,
            now,
        };
        read_again(&prices, record, record.hours())
            .ok()
            .map(Arc::new)
    }

    pub fn not_compared(&self) -> Vec<Record> {
        let held = self.held();
        let records = held.standing.values().map(|held| &held.record);
        let records = records.filter(|record| record.archive.is_none());
        records.cloned().collect()
    }

    pub fn compared(&self, record: &Record, found: Compared) {
        let mut held = self.held();
        let stands = held.standing.get_mut(&record.underlying);
        if let Some(stands) = stands.filter(|stands| stands.record == *record) {
            stands.record.archive = Some(found);
            self.write(&stands.record);
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/app/replay/live_boards.rs"]
mod tests;
