use super::*;
use crate::results::events::Event;
use crate::results::fills::Fill;
use crate::results::support::{fill, unknown_fill};
use arrow::array::Int64Array;
use parquet::file::reader::{FileReader, SerializedFileReader};
use std::fs;
use time::macros::date;

fn event(ts: i64) -> Event {
    Event {
        ts,
        date: date!(2026 - 10 - 29),
        kind: "order".to_string(),
        leg: Some(0),
        security_id: None,
        detail: "{}".to_string(),
    }
}

fn written_with(path: &Path, schema: Schema, metadata: Option<Vec<KeyValue>>) {
    let schema = Arc::new(schema);
    let batch = RecordBatch::try_new(
        schema.clone(),
        schema
            .fields()
            .iter()
            .map(|_| Arc::new(Int64Array::from(vec![1i64])) as ArrayRef)
            .collect(),
    )
    .unwrap();
    let properties = WriterProperties::builder()
        .set_key_value_metadata(metadata)
        .build();
    let mut writer =
        ArrowWriter::try_new(File::create(path).unwrap(), schema, Some(properties)).unwrap();
    writer.write(&batch).unwrap();
    writer.close().unwrap();
}

fn int_columns(names: &[&str]) -> Schema {
    Schema::new(
        names
            .iter()
            .map(|name| Field::new(*name, DataType::Int64, false))
            .collect::<Vec<_>>(),
    )
}

#[test]
fn a_file_carries_ssp_schema_1_in_its_key_value_metadata() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("events.parquet");
    write_table(&path, &[event(1)]).unwrap();
    let reader = SerializedFileReader::new(File::open(&path).unwrap()).unwrap();
    let entries = reader
        .metadata()
        .file_metadata()
        .key_value_metadata()
        .cloned()
        .unwrap_or_default();
    let schema = entries.iter().find(|entry| entry.key == "ssp_schema");
    assert_eq!(schema.and_then(|entry| entry.value.as_deref()), Some("1"));
}

#[test]
fn another_ssp_schema_is_refused_naming_it() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("events.parquet");
    write_table(&path, &[event(1)]).unwrap();
    let schema = Schema::new(Event::fields());
    let batch = RecordBatch::try_new(
        Arc::new(schema.clone()),
        Event::columns(&[event(1)]).unwrap(),
    )
    .unwrap();
    let properties = WriterProperties::builder()
        .set_key_value_metadata(Some(vec![KeyValue::new(
            "ssp_schema".to_string(),
            "2".to_string(),
        )]))
        .build();
    let mut writer = ArrowWriter::try_new(
        File::create(&path).unwrap(),
        Arc::new(schema),
        Some(properties),
    )
    .unwrap();
    writer.write(&batch).unwrap();
    writer.close().unwrap();
    let refused = read_table::<Event>(&path).unwrap_err();
    assert!(
        matches!(&refused, ResultsError::UnknownSchema { found } if found == "2"),
        "{refused}"
    );
}

#[test]
fn a_file_without_ssp_schema_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("plain.parquet");
    written_with(&path, int_columns(&["ts"]), None);
    let refused = read_table::<Event>(&path).unwrap_err();
    assert!(matches!(refused, ResultsError::NoSchema), "{refused}");
}

#[test]
fn columns_other_than_the_table_s_are_refused() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("other.parquet");
    written_with(
        &path,
        int_columns(&["ts", "date"]),
        Some(vec![KeyValue::new(
            "ssp_schema".to_string(),
            "1".to_string(),
        )]),
    );
    let refused = read_table::<Event>(&path).unwrap_err();
    assert!(
        matches!(&refused, ResultsError::Columns(names) if names == "ts, date"),
        "{refused}"
    );
}

#[test]
fn the_same_rows_give_byte_identical_files() {
    let folder = tempfile::tempdir().unwrap();
    let rows: Vec<Fill> = vec![fill(1), unknown_fill(2), fill(3)];
    let (first, second) = (
        folder.path().join("a.parquet"),
        folder.path().join("b.parquet"),
    );
    write_table(&first, &rows).unwrap();
    write_table(&second, &rows).unwrap();
    let (first, second) = (fs::read(first).unwrap(), fs::read(second).unwrap());
    assert!(!first.is_empty());
    assert_eq!(first, second);
}

#[test]
fn an_empty_table_round_trips_with_no_rows() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("events.parquet");
    write_table::<Event>(&path, &[]).unwrap();
    assert_eq!(read_table::<Event>(&path).unwrap(), Vec::<Event>::new());
}

#[test]
fn dates_are_days_from_the_unix_epoch() {
    assert_eq!(date_days(date!(1970 - 01 - 01)), 0);
    assert_eq!(date_days(date!(2026 - 10 - 29)), 20_755);
    assert_eq!(days_date("date", 20_755).unwrap(), date!(2026 - 10 - 29));
    assert!(matches!(
        days_date("date", i32::MAX),
        Err(ResultsError::Value { column: "date", .. })
    ));
}
