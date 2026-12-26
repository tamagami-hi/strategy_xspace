use crate::catalogue::Sources;
use crate::jobs::transcode::LIMIT_BYTES;
use ssp_core::archive::chain::columns::Column;
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::archive::layout::{Underlying, chain_day_files};
use ssp_core::backtest::input::DAY_BUDGET_BYTES;
use ssp_core::clock::{ClockError, DaySource, Opens};
use ssp_core::store::day_source::{StoreAccess, StoredDaySource};
use std::path::PathBuf;
use time::Date;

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
