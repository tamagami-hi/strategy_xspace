use crate::market_table::rows::{MarketError, folder_of};
use crate::results::ResultsError;
use crate::results::table::{Table, read_table, write_table};
use crate::whatif::days::Index;
use crate::whatif::judge::{Missed, add_missed};
use crate::whatif::measure::LeftOut;
use crate::whatif::past::PastMinute;
use crate::whatif::threads::spread;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use time::Date;

pub const PAST_FOLDER: &str = "whatif/minutes";

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Added {
    pub held: usize,
    pub added: Vec<Date>,
    pub left_out: LeftOut,
    pub missed: Missed,
    pub made_anew: Option<String>,
}

pub fn past_file(data: &Path, index: Index) -> PathBuf {
    data.join(PAST_FOLDER)
        .join(format!("{}.parquet", index.name()))
}

pub fn read_past(path: &Path) -> Result<Vec<PastMinute>, ResultsError> {
    let mut rows = read_table::<PastMinute>(path)?;
    rows.sort_by_key(|row| (row.date, row.minute));
    Ok(rows)
}

pub type ReadDay = Result<(Vec<PastMinute>, Missed), String>;

pub fn add_days<D: Sync>(
    path: &Path,
    days: &[(Date, D)],
    again: impl Fn(Date) -> bool,
    threads: usize,
    read: impl Fn(&D) -> ReadDay + Sync,
) -> Result<Added, MarketError> {
    let mut found = Added::default();
    let mut rows = match path.exists().then(|| read_past(path)) {
        None => Vec::new(),
        Some(Ok(rows)) => rows,
        Some(Err(error)) => {
            found.made_anew = Some(error.to_string());
            Vec::new()
        }
    };
    let before = rows.len();
    rows.retain(|row| !again(row.date));
    let forgotten = rows.len() < before;
    let held: BTreeSet<Date> = rows.iter().map(|row| row.date).collect();
    let lacking = days.iter().filter(|(date, _)| !held.contains(date));
    let lacking: Vec<&(Date, D)> = lacking.collect();
    let new = spread(threads, &lacking, |(_, day)| read(day));
    for ((date, _), new) in lacking.into_iter().zip(new) {
        match new {
            Ok((new, missed)) => {
                add_missed(&mut found.missed, &missed);
                found.added.push(*date);
                rows.extend(new);
            }
            Err(reason) => found.left_out.push((*date, reason)),
        }
    }
    found.held = held.len() + found.added.len();
    rows.sort_by_key(|row| (row.date, row.minute));
    if forgotten || !found.added.is_empty() || found.made_anew.is_some() {
        replace(path, &rows)?;
    }
    Ok(found)
}

pub(super) fn replace<T: Table>(path: &Path, rows: &[T]) -> Result<(), MarketError> {
    let folder = folder_of(path)?;
    let unwritten = |path: &Path| {
        let path = path.to_path_buf();
        move |error| MarketError::Io(path, error)
    };
    fs::create_dir_all(folder).map_err(unwritten(folder))?;
    let partial = path.with_extension("parquet.partial");
    write_table(&partial, rows).map_err(|error| MarketError::Table(partial.clone(), error))?;
    fs::rename(&partial, path).map_err(unwritten(path))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/past_file.rs"]
mod tests;
