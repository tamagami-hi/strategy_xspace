use crate::candles::calendar::chain_expiries;
use crate::exchange::UnderlyingKind;
use crate::market_table::rows::MarketError;
use crate::results::table::read_table;
use crate::whatif::days::{FreeDay, Index, free_days};
use crate::whatif::held::{Tables, days_of};
use crate::whatif::lock::Permit;
use crate::whatif::measure::LeftOut;
use crate::whatif::past_days::NotAdded;
use crate::whatif::past_file::replace;
use crate::whatif::share_days::{Names, read_mover};
use crate::whatif::shares::{BANKS, MoverMinute, WeightLists, is_a_bank};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use time::Date;

const THE_SAME: f64 = 1e-12;
const SHARES_FOLDER: &str = "whatif/shares";

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SharesAdded {
    pub movers: Vec<String>,
    pub added: BTreeMap<String, Vec<Date>>,
    pub last_day: Option<Date>,
    pub left_out: LeftOut,
}

pub fn shares_folder(data: &Path) -> PathBuf {
    data.join(SHARES_FOLDER)
}

pub fn mover_file(folder: &Path, mover: &str) -> PathBuf {
    folder.join(format!("{mover}.parquet"))
}

fn its_names(mover: &str, names: &Names) -> Names {
    let is_its = |name: &str| match mover == BANKS {
        true => is_a_bank(name),
        false => name == mover,
    };
    let its = names.iter().filter(|(name, _)| is_its(name));
    its.map(|(name, held)| (name.clone(), held.clone()))
        .collect()
}

struct Held<'a> {
    mover: &'a str,
    weights: BTreeMap<Date, Option<f64>>,
}

impl Held<'_> {
    fn is_whole(&self, date: Date, lists: &WeightLists) -> bool {
        let Some(written) = self.weights.get(&date) else {
            return false;
        };
        match (written, lists.weight_of(self.mover, date)) {
            (Some(written), Some(now)) => (written - now).abs() < THE_SAME,
            (None, Some(_)) => self.mover == BANKS,
            (written, None) => written.is_none(),
        }
    }
}

pub fn add_share_days(
    folder: &Path,
    (root, index): (&Path, Index),
    tables: Tables<'_>,
    (lists, names): (&WeightLists, &Names),
    stopped: &dyn Fn() -> bool,
) -> Result<SharesAdded, NotAdded> {
    let (calendar, trading) = days_of(root, index, tables.holidays)?;
    let listing = free_days(index, &calendar, &trading, |dates| {
        chain_expiries(root, UnderlyingKind::Index, index.name(), dates)
    });
    let mut found = SharesAdded {
        movers: lists.movers(),
        ..SharesAdded::default()
    };
    for mover in found.movers.clone() {
        let file = mover_file(folder, &mover);
        let mut rows = match file.exists() {
            true => read_table::<MoverMinute>(&file)
                .map_err(|error| MarketError::Table(file.clone(), error))?,
            false => Vec::new(),
        };
        let weights = rows.iter().map(|row| (row.date, row.weight)).collect();
        let held = Held {
            mover: &mover,
            weights,
        };
        let lacks = |day: &&FreeDay| !held.is_whole(day.date(), lists);
        let lacking: Vec<&FreeDay> = listing.days.iter().filter(lacks).collect();
        let its_names = its_names(&mover, names);
        let mut added = Vec::new();
        for day in lacking {
            if stopped() {
                break;
            }
            match read_mover(root, day, tables, (lists, &its_names), &mover) {
                Ok(minutes) => {
                    rows.retain(|row| row.date != day.date());
                    rows.extend(minutes);
                    added.push(day.date());
                }
                Err(why) => found.left_out.push((day.date(), why)),
            }
        }
        if !added.is_empty() {
            rows.sort_by_key(|row| (row.date, row.minute));
            replace(&file, &rows)?;
        }
        let last = rows.last().map(|row| row.date);
        found.last_day = found.last_day.max(last);
        found.added.insert(mover, added);
    }
    found.left_out.sort();
    found.left_out.dedup();
    Ok(found)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/share_table.rs"]
mod tests;
