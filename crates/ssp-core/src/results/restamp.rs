use super::{ResultsError, SSP_SCHEMA};
use crate::results::table::SCHEMA_KEY;
use arrow::datatypes::Schema;
use parquet::arrow::ArrowWriter;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::basic::{Compression, ZstdLevel};
use parquet::file::metadata::KeyValue;
use parquet::file::properties::WriterProperties;
use std::fs::{self, File};
use std::path::Path;
use std::sync::Arc;

pub fn schema_of(path: &Path) -> Result<Option<String>, ResultsError> {
    let builder = ParquetRecordBatchReaderBuilder::try_new(File::open(path)?)?;
    Ok(builder
        .metadata()
        .file_metadata()
        .key_value_metadata()
        .and_then(|entries| entries.iter().find(|entry| entry.key == SCHEMA_KEY))
        .and_then(|entry| entry.value.clone()))
}

pub fn restamp(path: &Path) -> Result<bool, ResultsError> {
    stamped(path, SSP_SCHEMA)
}

pub fn stamped(path: &Path, version: u32) -> Result<bool, ResultsError> {
    if schema_of(path)? == Some(version.to_string()) {
        return Ok(false);
    }
    let builder = ParquetRecordBatchReaderBuilder::try_new(File::open(path)?)?;
    let schema = Arc::new(Schema::new(builder.schema().fields().clone()));
    let properties = WriterProperties::builder()
        .set_compression(Compression::ZSTD(ZstdLevel::default()))
        .set_key_value_metadata(Some(vec![KeyValue::new(
            SCHEMA_KEY.to_string(),
            version.to_string(),
        )]))
        .build();
    let mut partial = path.as_os_str().to_owned();
    partial.push(".partial");
    let partial = Path::new(&partial);
    let mut writer =
        ArrowWriter::try_new(File::create(partial)?, schema.clone(), Some(properties))?;
    for batch in builder.build()? {
        writer.write(&batch?.with_schema(schema.clone())?)?;
    }
    writer.close()?;
    fs::rename(partial, path)?;
    Ok(true)
}
