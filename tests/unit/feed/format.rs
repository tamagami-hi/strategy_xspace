use super::*;
use arrow::array::Array;
use arrow::ipc::reader::StreamReader;
use std::io::Cursor;

fn table() -> Table {
    Table {
        time_column: "ts",
        columns: vec![
            ("ltp".to_string(), ColumnKind::Signed),
            ("volume".to_string(), ColumnKind::Unsigned),
            ("depth".to_string(), ColumnKind::Text),
        ],
        rows: vec![
            TableRow {
                ts_ms: 1_793_245_500_500,
                security_id: Some(7),
                key: "IDX:NSE:NIFTY".to_string(),
                cells: vec![
                    Cell::Signed(100),
                    Cell::Unsigned(0),
                    Cell::Text("[{\"bid_qty\":1}]".to_string()),
                ],
            },
            TableRow {
                ts_ms: 1_793_245_501_500,
                security_id: None,
                key: "IDX:NSE:NIFTY".to_string(),
                cells: vec![Cell::Absent, Cell::Unsigned(3), Cell::Absent],
            },
        ],
    }
}

#[test]
fn json_omits_what_is_absent_and_keeps_a_zero_quantity() {
    let rows = serde_json::to_value(table().json_rows()).unwrap();
    assert_eq!(rows[0]["ts"], 1_793_245_500_500u64);
    assert_eq!(rows[0]["security_id"], 7);
    assert_eq!(rows[0]["ltp"], 100);
    assert_eq!(rows[0]["volume"], 0);
    assert_eq!(rows[0]["depth"][0]["bid_qty"], 1);
    assert!(rows[1].get("ltp").is_none());
    assert!(rows[1].get("security_id").is_none());
    assert!(rows[1].get("depth").is_none());
}

#[test]
fn csv_has_a_header_ist_beside_unix_ms_and_empty_for_absent() {
    let text = table().csv();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "ts,ist,security_id,key,ltp,volume,depth");
    assert!(
        lines[1].starts_with("1793245500500,2026-10-29T09:15:00.5+05:30,7,IDX:NSE:NIFTY,100,0,")
    );
    assert!(lines[1].ends_with("\"[{\"\"bid_qty\"\":1}]\""));
    assert_eq!(
        lines[2],
        "1793245501500,2026-10-29T09:15:01.5+05:30,,IDX:NSE:NIFTY,,3,"
    );
}

#[test]
fn arrow_carries_the_same_values_with_null_for_absent() {
    let bytes = table().arrow().unwrap();
    let mut reader = StreamReader::try_new(Cursor::new(bytes), None).unwrap();
    let batch = reader.next().unwrap().unwrap();
    assert_eq!(batch.num_rows(), 2);
    let ltp = batch
        .column_by_name("ltp")
        .unwrap()
        .as_any()
        .downcast_ref::<Int64Array>()
        .unwrap();
    assert_eq!(ltp.value(0), 100);
    assert!(ltp.is_null(1));
    let volume = batch
        .column_by_name("volume")
        .unwrap()
        .as_any()
        .downcast_ref::<UInt64Array>()
        .unwrap();
    assert_eq!((volume.value(0), volume.value(1)), (0, 3));
    let ids = batch
        .column_by_name("security_id")
        .unwrap()
        .as_any()
        .downcast_ref::<UInt32Array>()
        .unwrap();
    assert!(ids.is_null(1));
}

#[test]
fn a_format_is_asked_by_name_or_by_accept_and_json_otherwise() {
    let mut headers = HeaderMap::new();
    assert_eq!(Format::of(None, &headers), Ok(Format::Json));
    assert_eq!(Format::of(Some("csv"), &headers), Ok(Format::Csv));
    assert_eq!(
        Format::of(Some("nothing"), &headers).unwrap_err().code(),
        "bad_request"
    );
    headers.insert(header::ACCEPT, ARROW_TYPE.parse().unwrap());
    assert_eq!(Format::of(None, &headers), Ok(Format::Arrow));
    assert_eq!(Format::Arrow.row_limit(), ARROW_ROWS);
    assert_eq!(Format::Csv.row_limit(), JSON_ROWS);
}
