use crate::envelope::{Meta, answer};
use arrow::array::{ArrayRef, Int64Array, StringArray, UInt32Array, UInt64Array};
use arrow::datatypes::{DataType, Field as ArrowField, Schema};
use arrow::ipc::writer::StreamWriter;
use arrow::record_batch::RecordBatch;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use ssp_core::archive::chain::header::IST;
use ssp_core::feed::FeedError;
use std::sync::Arc;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

pub const ARROW_TYPE: &str = "application/vnd.apache.arrow.stream";
pub const JSON_ROWS: usize = 100_000;
pub const ARROW_ROWS: usize = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Json,
    Csv,
    Arrow,
}

impl Format {
    pub fn of(asked: Option<&str>, headers: &HeaderMap) -> Result<Self, FeedError> {
        match asked {
            Some("json") => Ok(Self::Json),
            Some("csv") => Ok(Self::Csv),
            Some("arrow") => Ok(Self::Arrow),
            Some(other) => Err(FeedError::BadRequest(format!("{other} is not a format"))),
            None => {
                let accepts = headers
                    .get(header::ACCEPT)
                    .and_then(|value| value.to_str().ok())
                    .is_some_and(|accept| accept.contains(ARROW_TYPE));
                Ok(if accepts { Self::Arrow } else { Self::Json })
            }
        }
    }

    pub fn row_limit(self) -> usize {
        match self {
            Self::Arrow => ARROW_ROWS,
            Self::Json | Self::Csv => JSON_ROWS,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cell {
    Absent,
    Signed(i64),
    Unsigned(u64),
    Text(String),
}

impl Cell {
    fn json(&self) -> Option<Value> {
        match self {
            Self::Absent => None,
            Self::Signed(value) => Some(json!(value)),
            Self::Unsigned(value) => Some(json!(value)),
            Self::Text(value) => Some(serde_json::from_str(value).unwrap_or_else(|_| json!(value))),
        }
    }

    fn csv(&self) -> String {
        match self {
            Self::Absent => String::new(),
            Self::Signed(value) => value.to_string(),
            Self::Unsigned(value) => value.to_string(),
            Self::Text(value) => format!("\"{}\"", value.replace('"', "\"\"")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnKind {
    Signed,
    Unsigned,
    Text,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRow {
    pub ts_ms: u64,
    pub security_id: Option<u32>,
    pub key: String,
    pub cells: Vec<Cell>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Table {
    pub time_column: &'static str,
    pub columns: Vec<(String, ColumnKind)>,
    pub rows: Vec<TableRow>,
}

fn ist_text(ts_ms: u64) -> String {
    i64::try_from(ts_ms)
        .ok()
        .and_then(|ms| OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000).ok())
        .and_then(|moment| moment.to_offset(IST).format(&Rfc3339).ok())
        .unwrap_or_default()
}

impl Table {
    pub fn json_rows(&self) -> Value {
        let rows = self.rows.iter().map(|row| {
            let mut object = json!({ self.time_column: row.ts_ms, "key": row.key });
            if let Some(id) = row.security_id {
                object["security_id"] = json!(id);
            }
            for ((name, _), cell) in self.columns.iter().zip(&row.cells) {
                if let Some(value) = cell.json() {
                    object[name] = value;
                }
            }
            object
        });
        Value::Array(rows.collect())
    }

    fn csv(&self) -> String {
        let names: Vec<&str> = self.columns.iter().map(|(name, _)| name.as_str()).collect();
        let mut text = format!(
            "{},ist,security_id,key,{}\n",
            self.time_column,
            names.join(",")
        );
        for row in &self.rows {
            let cells: Vec<String> = row.cells.iter().map(Cell::csv).collect();
            let id = row.security_id.map(|id| id.to_string()).unwrap_or_default();
            text.push_str(&format!(
                "{},{},{id},{},{}\n",
                row.ts_ms,
                ist_text(row.ts_ms),
                row.key,
                cells.join(",")
            ));
        }
        text
    }

    fn column(&self, at: usize, kind: ColumnKind) -> ArrayRef {
        let cells = self.rows.iter().map(|row| &row.cells[at]);
        match kind {
            ColumnKind::Signed => Arc::new(Int64Array::from_iter(cells.map(|cell| match cell {
                Cell::Signed(value) => Some(*value),
                _ => None,
            }))),
            ColumnKind::Unsigned => {
                Arc::new(UInt64Array::from_iter(cells.map(|cell| match cell {
                    Cell::Unsigned(value) => Some(*value),
                    _ => None,
                })))
            }
            ColumnKind::Text => Arc::new(StringArray::from_iter(cells.map(|cell| match cell {
                Cell::Text(value) => Some(value.clone()),
                _ => None,
            }))),
        }
    }

    fn arrow(&self) -> Result<Vec<u8>, FeedError> {
        let failed = |error: arrow::error::ArrowError| FeedError::Internal(error.to_string());
        let mut fields = vec![
            ArrowField::new(self.time_column, DataType::UInt64, false),
            ArrowField::new("security_id", DataType::UInt32, true),
            ArrowField::new("key", DataType::Utf8, false),
        ];
        let mut arrays: Vec<ArrayRef> = vec![
            Arc::new(UInt64Array::from_iter_values(
                self.rows.iter().map(|row| row.ts_ms),
            )),
            Arc::new(UInt32Array::from_iter(
                self.rows.iter().map(|row| row.security_id),
            )),
            Arc::new(StringArray::from_iter_values(
                self.rows.iter().map(|row| row.key.as_str()),
            )),
        ];
        for (at, (name, kind)) in self.columns.iter().enumerate() {
            let data_type = match kind {
                ColumnKind::Signed => DataType::Int64,
                ColumnKind::Unsigned => DataType::UInt64,
                ColumnKind::Text => DataType::Utf8,
            };
            fields.push(ArrowField::new(name, data_type, true));
            arrays.push(self.column(at, *kind));
        }
        let schema = Arc::new(Schema::new(fields));
        let batch = RecordBatch::try_new(schema.clone(), arrays).map_err(failed)?;
        let mut bytes = Vec::new();
        let mut writer = StreamWriter::try_new(&mut bytes, &schema).map_err(failed)?;
        writer.write(&batch).map_err(failed)?;
        writer.finish().map_err(failed)?;
        drop(writer);
        Ok(bytes)
    }

    pub fn response(&self, format: Format, meta: &Meta) -> Result<Response, FeedError> {
        Ok(match format {
            Format::Json => answer(self.json_rows(), meta),
            Format::Csv => (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "text/csv; charset=utf-8")],
                self.csv(),
            )
                .into_response(),
            Format::Arrow => (
                StatusCode::OK,
                [(header::CONTENT_TYPE, ARROW_TYPE)],
                self.arrow()?,
            )
                .into_response(),
        })
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/feed/format.rs"]
mod tests;
