use crate::candles::calendar::chain_expiries;
use crate::exchange::UnderlyingKind;
use crate::whatif::days::{FreeDay, Index, free_days};
use crate::whatif::held::{NotRead, Tables, days_of};
use crate::whatif::lock::Permit;
use crate::whatif::measure::LeftOut;
use crate::whatif::shares::{MoverMinute, WeightLists, closes_of, minutes_of};
use crate::whatif::spot::Hours;
use crate::whatif::threads::spread;
use std::collections::BTreeMap;
use std::path::Path;
use time::Date;

const NO_HOURS: &str = "no_session";

pub type Names = BTreeMap<String, String>;
type OfADay = BTreeMap<String, Vec<MoverMinute>>;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ShareDays {
    pub days: Vec<Date>,
    pub left_out: LeftOut,
    pub movers: OfADay,
}

fn read(
    root: &Path,
    day: &FreeDay,
    tables: Tables<'_>,
    (lists, names): (&WeightLists, &Names),
    movers: Vec<String>,
) -> Result<OfADay, String> {
    let date = day.date();
    let hours = Hours::of(tables.sessions, day.index(), date).ok_or(NO_HOURS)?;
    let closes = closes_of(root, day, names).map_err(|error| error.kind().to_string())?;
    let weights = lists.on(date);
    let of = |mover: String| {
        let minutes = minutes_of(&mover, (date, hours), weights, &closes);
        (mover, minutes)
    };
    Ok(movers.into_iter().map(of).collect())
}

pub fn read_mover(
    root: &Path,
    day: &FreeDay,
    tables: Tables<'_>,
    given: (&WeightLists, &Names),
    mover: &str,
) -> Result<Vec<MoverMinute>, String> {
    let read = read(root, day, tables, given, vec![mover.to_string()])?;
    Ok(read.into_values().flatten().collect())
}

pub fn share_days(
    (root, index): (&Path, Index),
    tables: Tables<'_>,
    given: (&WeightLists, &Names),
    threads: usize,
) -> Result<ShareDays, NotRead> {
    let (calendar, trading) = days_of(root, index, tables.holidays)?;
    let listing = free_days(index, &calendar, &trading, |dates| {
        chain_expiries(root, UnderlyingKind::Index, index.name(), dates)
    });
    let every = spread(threads, &listing.days, |day| {
        read(root, day, tables, given, given.0.movers())
    });
    let mut found = ShareDays::default();
    for (day, read) in listing.days.iter().zip(every) {
        match read {
            Ok(movers) => {
                found.days.push(day.date());
                for (mover, minutes) in movers {
                    found.movers.entry(mover).or_default().extend(minutes);
                }
            }
            Err(why) => found.left_out.push((day.date(), why)),
        }
    }
    Ok(found)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/share_days.rs"]
pub(crate) mod tests;
