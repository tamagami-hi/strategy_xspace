use super::plain_rows;
use arrow::array::{ArrayRef, BooleanArray, Date32Array, Float64Array, Int64Array, ListArray};
use arrow::array::{RecordBatch, StringArray};
use arrow::datatypes::Int64Type;
use parquet::arrow::ArrowWriter;
use serde_json::json;
use std::fs::File;
use std::sync::Arc;

#[test]
fn every_row_of_a_table_it_never_saw_reads_with_its_columns_named() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("any.parquet");
    let columns: Vec<(&str, ArrayRef)> = vec![
        ("n", Arc::new(Int64Array::from(vec![Some(7), None]))),
        ("x", Arc::new(Float64Array::from(vec![0.5, f64::NAN]))),
        ("name", Arc::new(StringArray::from(vec!["a", "b"]))),
        ("kept", Arc::new(BooleanArray::from(vec![true, false]))),
        ("day", Arc::new(Date32Array::from(vec![20_000, 20_001]))),
        (
            "list",
            Arc::new(ListArray::from_iter_primitive::<Int64Type, _, _>(vec![
                Some(vec![Some(1), Some(2)]),
                Some(vec![]),
            ])),
        ),
    ];
    let batch = RecordBatch::try_from_iter(columns).unwrap();
    let mut writer =
        ArrowWriter::try_new(File::create(&path).unwrap(), batch.schema(), None).unwrap();
    writer.write(&batch).unwrap();
    writer.close().unwrap();

    let rows = plain_rows(&path).unwrap();

    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["n"], 7);
    assert_eq!(rows[0]["x"], 0.5);
    assert_eq!(rows[0]["name"], "a");
    assert_eq!(rows[0]["kept"], true);
    assert_eq!(rows[0]["list"], json!([1, 2]));
    assert!(rows[0]["day"].as_str().unwrap().starts_with("2024-10-"));
    assert_eq!(rows[1]["n"], json!(null));
    assert_eq!(rows[1]["x"], json!(null));
    assert_eq!(rows[1]["list"], json!([]));
}

#[test]
fn a_missing_file_is_an_error_not_an_empty_table() {
    let folder = tempfile::tempdir().unwrap();
    assert!(plain_rows(&folder.path().join("gone.parquet")).is_err());
}
