use crate::market_table::rows::{MarketError, folder_of};
use crate::results::ResultsError;
use crate::results::table::{Table, read_table, write_table};
use crate::whatif::days::Index;
use crate::whatif::judge::{Missed, add_missed};
use crate::whatif::measure::LeftOut;
use crate::whatif::past::PastMinute;
use crate::whatif::past_table::PastTable;
use crate::whatif::threads::spread;
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use time::Date;

pub const PAST_FOLDER: &str = "whatif/minutes";
pub const STOPPED: &str = "stopped";
const YEAR_FILE: &str = "parquet";
const GONE_THROUGH: &str = "years.json";
const NOT_GONE_THROUGH: &str = "no scan has gone through all years of the past's minutes yet";

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Added {
    pub held: usize,
    pub added: Vec<Date>,
    pub left_out: LeftOut,
    pub missed: Missed,
    pub made_anew: Vec<String>,
}

pub fn past_folder(data: &Path, index: Index) -> PathBuf {
    data.join(PAST_FOLDER).join(index.name())
}

fn year_file(folder: &Path, year: i32) -> PathBuf {
    folder.join(year.to_string()).with_extension(YEAR_FILE)
}

fn years_held(folder: &Path) -> io::Result<BTreeSet<i32>> {
    let mut years = BTreeSet::new();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        let is_a_year = path.extension().is_some_and(|kind| kind == YEAR_FILE);
        let stem = path.file_stem().filter(|_| is_a_year);
        years.extend(stem.and_then(|year| year.to_str()?.parse::<i32>().ok()));
    }
    Ok(years)
}

pub fn past_files(path: &Path) -> io::Result<Vec<PathBuf>> {
    if path.is_file() {
        return Ok(vec![path.to_path_buf()]);
    }
    let (held, gone_through) = (years_held(path)?, years_gone_through(path)?);
    if held.is_empty() || !gone_through.is_subset(&held) {
        let missing = gone_through.difference(&held).map(i32::to_string);
        let missing: Vec<String> = missing.collect();
        let why = format!("the past's minutes lack years: {}", missing.join(", "));
        return Err(io::Error::other(why));
    }
    Ok(held.iter().map(|year| year_file(path, *year)).collect())
}

fn years_gone_through(folder: &Path) -> io::Result<BTreeSet<i32>> {
    let path = folder.join(GONE_THROUGH);
    let bytes = fs::read(&path).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => io::Error::other(NOT_GONE_THROUGH),
        _ => error,
    })?;
    serde_json::from_slice(&bytes).map_err(io::Error::other)
}

fn write_years(folder: &Path) -> io::Result<()> {
    let held = match years_held(folder) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        held => held?,
    };
    if years_gone_through(folder).is_ok_and(|years| years == held) {
        return Ok(());
    }
    let path = folder.join(GONE_THROUGH);
    let partial = path.with_extension("json.partial");
    fs::write(&partial, serde_json::to_vec(&held)?)?;
    fs::rename(&partial, &path)
}

fn read_file(path: &Path) -> Result<Vec<PastMinute>, ResultsError> {
    let mut rows = read_table::<PastMinute>(path)?;
    rows.sort_by_key(|row| (row.date, row.minute));
    Ok(rows)
}

pub fn read_past(path: &Path) -> Result<Vec<PastMinute>, ResultsError> {
    let mut rows = Vec::new();
    for file in past_files(path)? {
        rows.extend(read_file(&file)?);
    }
    Ok(rows)
}

pub fn read_table_of(path: &Path) -> Result<PastTable, ResultsError> {
    let mut table = PastTable::default();
    for file in past_files(path)? {
        table.add(&read_file(&file)?);
    }
    Ok(table)
}

pub type ReadDay = Result<(Vec<PastMinute>, Missed), String>;

pub fn add_days<D: Sync>(
    folder: &Path,
    days: &[(Date, D)],
    again: impl Fn(Date) -> bool,
    threads: usize,
    read: impl Fn(&D) -> ReadDay + Sync,
) -> Result<Added, MarketError> {
    let mut years = match years_held(folder) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => BTreeSet::new(),
        held => held.map_err(|error| MarketError::Io(folder.to_path_buf(), error))?,
    };
    years.extend(days.iter().map(|(date, _)| date.year()));
    let mut found = Added::default();
    for year in years {
        let days = days.iter().filter(|(date, _)| date.year() == year);
        let days: Vec<&(Date, D)> = days.collect();
        let work = (threads, &read);
        add_a_year((folder, year), &days, &again, work, &mut found)?;
    }
    if found.left_out.iter().all(|(_, why)| why != STOPPED) {
        write_years(folder).map_err(|error| MarketError::Io(folder.to_path_buf(), error))?;
    }
    Ok(found)
}

fn add_a_year<D: Sync>(
    (folder, year): (&Path, i32),
    days: &[&(Date, D)],
    again: &impl Fn(Date) -> bool,
    (threads, read): (usize, &(impl Fn(&D) -> ReadDay + Sync)),
    found: &mut Added,
) -> Result<(), MarketError> {
    let path = year_file(folder, year);
    let mut made_anew = false;
    let mut rows = match path.exists().then(|| read_file(&path)) {
        None => Vec::new(),
        Some(Ok(rows)) => rows,
        Some(Err(error)) => {
            made_anew = true;
            found.made_anew.push(format!("{year}: {error}"));
            Vec::new()
        }
    };
    let before = rows.len();
    rows.retain(|row| !again(row.date));
    let forgotten = rows.len() < before;
    let held: BTreeSet<Date> = rows.iter().map(|row| row.date).collect();
    let lacking = days.iter().filter(|(date, _)| !held.contains(date));
    let lacking: Vec<&(Date, D)> = lacking.copied().collect();
    let new = spread(threads, &lacking, |(_, day)| read(day));
    let mut added = 0;
    for ((date, _), new) in lacking.into_iter().zip(new) {
        match new {
            Ok((new, missed)) => {
                add_missed(&mut found.missed, &missed);
                found.added.push(*date);
                rows.extend(new);
                added += 1;
            }
            Err(reason) => found.left_out.push((*date, reason)),
        }
    }
    found.held += held.len() + added;
    if !forgotten && added == 0 && !made_anew {
        return Ok(());
    }
    rows.sort_by_key(|row| (row.date, row.minute));
    replace(&path, &rows)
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
