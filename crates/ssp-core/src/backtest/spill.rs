use super::days::Simulated;
use super::input::RunError;
use crate::results::ResultsError;
use crate::results::daily::DailyRow;
use crate::results::fills::Fill;
use crate::results::path::Stretch;
use crate::results::table::{Columns, Table};
use crate::results::trades::Trade;
use arrow::datatypes::Schema;
use arrow::ipc::reader::StreamReader;
use arrow::ipc::writer::StreamWriter;
use arrow::record_batch::RecordBatch;
use std::fs::{self, OpenOptions};
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) const SPILL_FILE: &str = ".rows.spill";

const FILLS: u8 = 0;
const TRADES: u8 = 1;
const DAYS: u8 = 2;
const PATH: u8 = 3;

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct DayRows {
    pub(super) fills: Vec<Fill>,
    pub(super) trades: Vec<Trade>,
    pub(super) days: Vec<DailyRow>,
    pub(super) path: Vec<Stretch>,
}

impl DayRows {
    pub(super) fn taken(simulated: &mut Simulated) -> Self {
        Self {
            fills: std::mem::take(&mut simulated.fills),
            trades: std::mem::take(&mut simulated.trades),
            days: std::mem::take(&mut simulated.days),
            path: std::mem::take(&mut simulated.path),
        }
    }

    pub(super) fn into(self, simulated: &mut Simulated) {
        simulated.fills = self.fills;
        simulated.trades = self.trades;
        simulated.days = self.days;
        simulated.path = self.path;
    }
}

#[derive(Debug)]
pub(super) struct RowSpill {
    path: PathBuf,
    fills: u32,
    trades: u32,
}

impl RowSpill {
    pub(super) fn create(trial_folder: &Path) -> Result<Self, RunError> {
        let path = trial_folder.join(SPILL_FILE);
        fs::write(&path, []).map_err(ResultsError::from)?;
        Ok(Self {
            path,
            fills: 0,
            trades: 0,
        })
    }

    pub(super) fn of(trial_folder: &Path) -> Self {
        Self {
            path: trial_folder.join(SPILL_FILE),
            fills: 0,
            trades: 0,
        }
    }

    pub(super) fn append(&mut self, rows: DayRows) -> Result<(), RunError> {
        let mut file = OpenOptions::new()
            .append(true)
            .open(&self.path)
            .map_err(ResultsError::from)?;
        frame(&mut file, FILLS, &rows.fills)?;
        frame(&mut file, TRADES, &rows.trades)?;
        frame(&mut file, DAYS, &rows.days)?;
        frame(&mut file, PATH, &rows.path)?;
        self.fills += rows.fills.len() as u32;
        self.trades += rows.trades.len() as u32;
        Ok(())
    }

    pub(super) fn written(&self) -> (u32, u32) {
        (self.fills, self.trades)
    }

    pub(super) fn rows(&self) -> Result<DayRows, RunError> {
        let bytes = fs::read(&self.path).map_err(ResultsError::from)?;
        let mut rows = DayRows::default();
        let mut at = 0;
        while at < bytes.len() {
            let tag = bytes[at];
            let length = bytes
                .get(at + 1..at + 9)
                .and_then(|length| <[u8; 8]>::try_from(length).ok())
                .map(u64::from_le_bytes)
                .ok_or_else(|| torn(&self.path))?;
            let start = at + 9;
            let end = start + length as usize;
            let stream = bytes.get(start..end).ok_or_else(|| torn(&self.path))?;
            match tag {
                FILLS => rows.fills.extend(read_frame::<Fill>(stream)?),
                TRADES => rows.trades.extend(read_frame::<Trade>(stream)?),
                DAYS => rows.days.extend(read_frame::<DailyRow>(stream)?),
                PATH => rows.path.extend(read_frame::<Stretch>(stream)?),
                _ => return Err(torn(&self.path)),
            }
            at = end;
        }
        Ok(rows)
    }

    pub(super) fn read(self) -> Result<DayRows, RunError> {
        let rows = self.rows()?;
        fs::remove_file(&self.path).map_err(ResultsError::from)?;
        Ok(rows)
    }
}

fn torn(path: &Path) -> RunError {
    RunError::Unsupported(format!("{} is torn", path.display()))
}

fn frame<T: Table>(file: &mut fs::File, tag: u8, rows: &[T]) -> Result<(), RunError> {
    if rows.is_empty() {
        return Ok(());
    }
    let schema = Arc::new(Schema::new(T::fields()));
    let batch =
        RecordBatch::try_new(schema.clone(), T::columns(rows)?).map_err(ResultsError::from)?;
    let mut writer = StreamWriter::try_new(Vec::new(), &schema).map_err(ResultsError::from)?;
    writer.write(&batch).map_err(ResultsError::from)?;
    writer.finish().map_err(ResultsError::from)?;
    let stream = writer.into_inner().map_err(ResultsError::from)?;
    let mut framed = Vec::with_capacity(stream.len() + 9);
    framed.push(tag);
    framed.extend((stream.len() as u64).to_le_bytes());
    framed.extend(stream);
    file.write_all(&framed).map_err(ResultsError::from)?;
    Ok(())
}

fn read_frame<T: Table>(stream: &[u8]) -> Result<Vec<T>, RunError> {
    let reader = StreamReader::try_new(Cursor::new(stream), None).map_err(ResultsError::from)?;
    let mut rows = Vec::new();
    for batch in reader {
        let batch = batch.map_err(ResultsError::from)?;
        rows.extend(T::rows(&mut Columns::new(&batch))?);
    }
    Ok(rows)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/spill.rs"]
mod tests;
