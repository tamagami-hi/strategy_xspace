use super::*;
use crate::http::rows;
use arrow::array::{Array, AsArray};
use arrow::datatypes::Int64Type;
use arrow::ipc::reader::StreamReader;
use axum::body::to_bytes;
use serde_json::json;
use ssp_core::results::equity::EquityPoint;
use std::io::Cursor;
use time::macros::date;

async fn decoded(reply: Response) -> (SchemaRef, Vec<RecordBatch>) {
    assert_eq!(reply.headers()[CONTENT_TYPE], ARROW_TYPE);
    let bytes = to_bytes(reply.into_body(), usize::MAX).await.unwrap();
    let reader = StreamReader::try_new(Cursor::new(bytes.to_vec()), None).unwrap();
    let schema = reader.schema();
    (schema, reader.map(Result::unwrap).collect())
}

#[test]
fn a_format_is_json_by_default_arrow_when_asked_and_refused_otherwise() {
    let mut problems = Vec::new();
    assert_eq!(format_of(None, &mut problems), Format::Json);
    assert_eq!(format_of(Some("json"), &mut problems), Format::Json);
    assert_eq!(format_of(Some("arrow"), &mut problems), Format::Arrow);
    assert!(problems.is_empty());
    format_of(Some("parquet"), &mut problems);
    assert_eq!(problems.len(), 1);
}

#[test]
fn the_point_columns_are_every_key_of_a_json_point_in_its_own_spelling() {
    let point = rows::point(&EquityPoint {
        ts: 1,
        date: date!(2026 - 10 - 29),
        realised: 2,
        unrealised: 3,
        equity: 5,
        open_positions: 1,
    });
    let mut keys: Vec<&str> = point
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    let mut names: Vec<&str> = POINT_COLUMNS.iter().map(|(name, _)| *name).collect();
    keys.sort_unstable();
    names.sort_unstable();
    assert_eq!(keys, names);
}

#[tokio::test]
async fn a_row_s_values_and_its_nulls_arrive_as_the_json_gave_them() {
    let rows = [
        json!({"date": "2026-10-29", "net": 5, "kept": true, "labels": {"vix": "mid"}}),
        json!({"date": "2026-10-30", "net": null, "kept": false, "labels": {}}),
    ];
    let columns = [
        ("date", Cell::Text),
        ("net", Cell::Whole),
        ("kept", Cell::Flag),
        ("labels", Cell::Object),
    ];
    let tags = [("view", "base".to_string())];
    let (schema, batches) = decoded(rows_reply(&columns, &rows, &tags).unwrap()).await;
    assert_eq!(schema.metadata()["view"], "base");
    let batch = &batches[0];
    assert_eq!(batch.num_rows(), 2);
    assert_eq!(batch.column(0).as_string::<i32>().value(1), "2026-10-30");
    let net = batch.column(1).as_primitive::<Int64Type>();
    assert_eq!(net.value(0), 5);
    assert!(net.is_null(1));
    assert!(batch.column(2).as_boolean().value(0));
    assert_eq!(
        batch.column(3).as_string::<i32>().value(0),
        r#"{"vix":"mid"}"#
    );
}

#[tokio::test]
async fn no_rows_still_send_the_schema() {
    let (schema, batches) = decoded(rows_reply(&POINT_COLUMNS, &[], &[]).unwrap()).await;
    assert_eq!(schema.fields().len(), POINT_COLUMNS.len());
    assert_eq!(batches.iter().map(RecordBatch::num_rows).sum::<usize>(), 0);
}
