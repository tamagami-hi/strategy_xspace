pub mod candles;
pub mod daily;
pub mod entry_iv;
pub mod equity;
pub mod events;
pub mod fills;
pub mod floors;
pub mod folder;
pub mod json;
pub mod lost;
pub mod orders;
pub mod path;
pub mod plain;
pub mod positions;
pub mod restamp;
pub mod settings;
pub mod summary;
#[cfg(test)]
#[path = "../../../../tests/unit/core/results/support.rs"]
pub(crate) mod support;
pub mod table;
pub mod trades;
pub mod view;

pub const SSP_SCHEMA: u32 = 2;

#[derive(Debug, thiserror::Error)]
pub enum ResultsError {
    #[error("the file could not be read or written: {0}")]
    Io(#[from] std::io::Error),
    #[error("parquet: {0}")]
    Parquet(#[from] parquet::errors::ParquetError),
    #[error("arrow: {0}")]
    Arrow(#[from] arrow::error::ArrowError),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("the file carries no ssp_schema")]
    NoSchema,
    #[error("the file is ssp_schema {found}; this release reads {expected}")]
    UnknownSchema { found: String, expected: u32 },
    #[error("the file's columns are not ssp_schema {expected}'s: {names}")]
    Columns { names: String, expected: u32 },
    #[error("{column} holds {value}, which no row can")]
    Value { column: &'static str, value: String },
    #[error("a JSON file of results must be an object")]
    NotAnObject,
}
