use super::ResultsError;
use super::table::{Columns, Table, at, field, optional, read_table, values};
use arrow::array::ArrayRef;
use arrow::datatypes::{DataType, Field, Float64Type, Int64Type, UInt32Type};
use std::path::Path;

pub const ENTRY_IV_FILE: &str = "entry_iv.parquet";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EntryIv {
    pub fill_id: u32,
    pub ts: i64,
    pub atm_iv: Option<f64>,
}

impl Eq for EntryIv {}

impl Table for EntryIv {
    fn fields() -> Vec<Field> {
        vec![
            field("fill_id", DataType::UInt32, false),
            field("ts", DataType::Int64, false),
            field("atm_iv", DataType::Float64, true),
        ]
    }

    fn columns(rows: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        Ok(vec![
            values::<UInt32Type, _>(rows.iter().map(|row| row.fill_id)),
            values::<Int64Type, _>(rows.iter().map(|row| row.ts)),
            optional::<Float64Type, _>(rows.iter().map(|row| row.atm_iv)),
        ])
    }

    fn rows(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        let (fill_id, ts) = (columns.u32(), columns.i64());
        let atm_iv = columns.primitive::<Float64Type>();
        Ok((0..fill_id.len())
            .map(|row| Self {
                fill_id: fill_id.value(row),
                ts: ts.value(row),
                atm_iv: at(atm_iv, row),
            })
            .collect())
    }
}

pub fn read_entry_ivs(folder: &Path) -> Result<Vec<EntryIv>, ResultsError> {
    let path = folder.join(ENTRY_IV_FILE);
    match path.is_file() {
        true => read_table(&path),
        false => Ok(Vec::new()),
    }
}
