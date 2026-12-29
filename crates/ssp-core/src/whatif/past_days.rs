use crate::candles::calendar::chain_expiries;
use crate::exchange::UnderlyingKind;
use crate::market_table::rows::MarketError;
use crate::whatif::cut::Prices;
use crate::whatif::days::{FreeDay, Index, free_days};
use crate::whatif::held::{NotRead, Tables, days_of};
use crate::whatif::judge::{Life, Missed, NoDay, add_missed, refused};
use crate::whatif::lock::{ChainPermit, Permit, chain_of, vix_of};
use crate::whatif::past::DayHeld;
use crate::whatif::past_file::{Added, ReadDay, STOPPED, add_days};
use crate::whatif::spot::{MINUTE, Minutes};
use std::path::Path;
use time::Date;

const MILLIS: u64 = 1000;

#[derive(Debug, thiserror::Error)]
pub enum NotAdded {
    #[error(transparent)]
    NotRead(#[from] NotRead),
    #[error(transparent)]
    Table(#[from] MarketError),
}

pub fn add_free_days(
    path: &Path,
    (root, index): (&Path, Index),
    tables: Tables<'_>,
    again: impl Fn(Date) -> bool,
    (threads, stopped): (usize, &(dyn Fn() -> bool + Sync)),
) -> Result<Added, NotAdded> {
    let (calendar, trading) = days_of(root, index, tables.holidays)?;
    let listing = free_days(index, &calendar, &trading, |dates| {
        chain_expiries(root, UnderlyingKind::Index, index.name(), dates)
    });
    let days: Vec<(Date, FreeDay)> = listing
        .days
        .into_iter()
        .map(|day| (day.date(), day))
        .collect();
    let mut found = add_days(path, &days, again, threads, |day| match stopped() {
        true => Err(STOPPED.to_string()),
        false => read_day(root, day, tables),
    })?;
    let unlisted = listing.left_out.into_iter();
    found
        .left_out
        .extend(unlisted.map(|(date, reason)| (date, reason.name().to_string())));
    found.left_out.sort();
    Ok(found)
}

pub fn read_day(root: &Path, permit: &impl ChainPermit, tables: Tables<'_>) -> ReadDay {
    let day = permit.day();
    let read = chain_of(root, permit).map_err(|error| error.kind().to_string())?;
    let life = Life::of(*day, permit.index(), tables.sessions, tables.rates);
    let life = life.map_err(|reason| reason.name().to_string())?;
    let frames = &read.reading.frames;
    let index = Minutes::of_chain(frames);
    if !life.hours.are_mostly_held(&index) {
        return Err(NoDay::ShortSession.name().to_string());
    }
    let mut missed = refused("frame", &read.reading);
    let vix = match vix_of(root, permit) {
        Ok(vix) => {
            add_missed(&mut missed, &refused("vix_frame", &vix.reading));
            Minutes::of_candles(&vix)
        }
        Err(error) => {
            add_missed(
                &mut missed,
                &Missed::from([(format!("vix_{}", error.kind()), 1)]),
            );
            Minutes::default()
        }
    };
    let chain = frames.iter().map(|frame| {
        let closes = frame.timestamp_ms / MILLIS + MINUTE;
        (closes, Prices::traded(frame))
    });
    let held = DayHeld {
        day,
        life,
        index: &index,
        vix: &vix,
        chain: &chain.collect(),
    };
    let rows = held.rows(&mut missed);
    Ok((rows, missed))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/past_days.rs"]
mod tests;
