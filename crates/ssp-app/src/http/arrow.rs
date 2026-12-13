use crate::auth::login::detail;
use crate::http::error::{ApiError, Detail};
use arrow::array::{ArrayRef, BooleanArray, Int64Array, StringArray};
use arrow::datatypes::{DataType, Field, Schema, SchemaRef};
use arrow::ipc::writer::StreamWriter;
use arrow::record_batch::RecordBatch;
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

pub const ARROW_TYPE: &str = "application/vnd.apache.arrow.stream";
const JSON: &str = "json";
const ARROW: &str = "arrow";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Json,
    Arrow,
}

pub fn format_of(asked: Option<&str>, problems: &mut Vec<Detail>) -> Format {
    match asked {
        None | Some(JSON) => Format::Json,
        Some(ARROW) => Format::Arrow,
        Some(_) => {
            problems.push(detail("format", "json or arrow"));
            Format::Json
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cell {
    Whole,
    Text,
    Flag,
    Object,
}

pub type Column = (&'static str, Cell);

pub const DAY_COLUMNS: [Column; 27] = [
    ("date", Cell::Text),
    ("status", Cell::Text),
    ("trades", Cell::Whole),
    ("gross_pnl_paise", Cell::Whole),
    ("spread_slippage_paise", Cell::Whole),
    ("charges_paise", Cell::Whole),
    ("net_pnl_paise", Cell::Whole),
    ("max_open_profit_paise", Cell::Whole),
    ("max_open_loss_paise", Cell::Whole),
    ("max_profit_ts", Cell::Whole),
    ("max_loss_ts", Cell::Whole),
    ("dte_nearest", Cell::Whole),
    ("weekday", Cell::Text),
    ("first_entry_ts", Cell::Whole),
    ("vix_open_x100", Cell::Whole),
    ("vix_entry_x100", Cell::Whole),
    ("vix_close_x100", Cell::Whole),
    ("regime_labels", Cell::Object),
    ("spot_open_paise", Cell::Whole),
    ("spot_close_paise", Cell::Whole),
    ("gaps", Cell::Whole),
    ("data_source", Cell::Text),
    ("kept", Cell::Flag),
    ("removed_by", Cell::Text),
    ("pct_slippage_paise", Cell::Whole),
    ("unknown", Cell::Object),
    ("left_out", Cell::Object),
];

pub const POINT_COLUMNS: [Column; 6] = [
    ("ts", Cell::Whole),
    ("date", Cell::Text),
    ("realised_paise", Cell::Whole),
    ("unrealised_paise", Cell::Whole),
    ("equity_paise", Cell::Whole),
    ("open_positions", Cell::Whole),
];

pub const DAY_CURVE_COLUMNS: [Column; 2] = [("date", Cell::Text), ("equity_paise", Cell::Whole)];

impl Cell {
    fn data_type(self) -> DataType {
        match self {
            Self::Whole => DataType::Int64,
            Self::Text | Self::Object => DataType::Utf8,
            Self::Flag => DataType::Boolean,
        }
    }

    fn array(self, rows: &[Value], name: &str) -> ArrayRef {
        let cells = rows.iter().map(|row| &row[name]);
        match self {
            Self::Whole => Arc::new(cells.map(Value::as_i64).collect::<Int64Array>()),
            Self::Text => Arc::new(cells.map(Value::as_str).collect::<StringArray>()),
            Self::Flag => Arc::new(cells.map(Value::as_bool).collect::<BooleanArray>()),
            Self::Object => Arc::new(
                cells
                    .map(|cell| (!cell.is_null()).then(|| cell.to_string()))
                    .collect::<StringArray>(),
            ),
        }
    }
}

pub fn rows_reply(
    columns: &[Column],
    rows: &[Value],
    tags: &[(&str, String)],
) -> Result<Response, ApiError> {
    let fields: Vec<Field> = columns
        .iter()
        .map(|(name, cell)| Field::new(*name, cell.data_type(), true))
        .collect();
    let arrays: Vec<ArrayRef> = columns
        .iter()
        .map(|(name, cell)| cell.array(rows, name))
        .collect();
    let metadata: HashMap<String, String> = tags
        .iter()
        .map(|(key, value)| (key.to_string(), value.clone()))
        .collect();
    let schema = Arc::new(Schema::new_with_metadata(fields, metadata));
    let batch = RecordBatch::try_new(schema.clone(), arrays).map_err(ApiError::internal)?;
    stream_reply(&schema, &[batch])
}

pub fn stream_reply(schema: &SchemaRef, batches: &[RecordBatch]) -> Result<Response, ApiError> {
    let mut bytes = Vec::new();
    let mut writer = StreamWriter::try_new(&mut bytes, schema).map_err(ApiError::internal)?;
    for batch in batches {
        writer.write(batch).map_err(ApiError::internal)?;
    }
    writer.finish().map_err(ApiError::internal)?;
    drop(writer);
    Ok(([(CONTENT_TYPE, ARROW_TYPE)], bytes).into_response())
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/http/arrow.rs"]
mod tests;
