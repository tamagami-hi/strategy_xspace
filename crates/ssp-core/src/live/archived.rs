use crate::archive::chain::day::DayColumns;
use crate::archive::error::DayError;
use crate::archive::layout::Underlying;
use crate::live::day::{DayOf, RunningDay};
use crate::live::minute::{Minute, Source};
use crate::live::rows::{KEPT, Row};
use crate::whatif::spot::{Hours, MINUTE};
use std::path::Path;
use std::sync::Arc;
use time::Date;

pub fn archived_day(
    archive: &Path,
    (underlying, date): (Underlying, Date),
    hours: Hours,
) -> Result<RunningDay, DayError> {
    let columns = DayColumns::open(archive, underlying, date, &KEPT)?;
    Ok(day_of(&columns, hours))
}

fn day_of(columns: &DayColumns, hours: Hours) -> RunningDay {
    let mut day = RunningDay::begun(DayOf {
        underlying: columns.underlying(),
        date: columns.date(),
        expiry: columns.expiry_date(),
        open: hours.open,
        close: hours.close,
    });
    let mut before: Option<Row> = None;
    let mut axis: Option<Arc<[i64]>> = None;
    for ends in (hours.open + MINUTE..=hours.close).step_by(MINUTE as usize) {
        let frames = columns.first_from(ends - MINUTE)..columns.first_from(ends);
        let rows: Vec<Row> = frames
            .map(|frame| {
                let row = Row::of_columns(columns, frame, axis.as_ref());
                axis = Some(Arc::clone(&row.strikes));
                row
            })
            .collect();
        if let Some(minute) =
            Minute::of_rows(day.of(), (ends, Source::Recorder), &rows, before.as_ref())
        {
            day.add(minute);
        }
        before = rows.into_iter().next_back().or(before);
    }
    day
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/live/archived.rs"]
mod tests;
