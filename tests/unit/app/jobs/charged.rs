use super::*;
use serde_json::json;
use time::macros::date;

fn lot(id: i64, underlying: &str, lot_size: i32, first_expiry: Date, verified: bool) -> LotSizeRow {
    LotSizeRow {
        id,
        underlying: underlying.to_string(),
        instrument_kind: InstrumentKind::IndexOption,
        lot_size,
        first_expiry,
        verified,
    }
}

#[test]
fn the_lot_size_rows_a_run_used_are_kept_with_their_values_verified_or_not() {
    let rows = [
        lot(2, "NIFTY", 75, date!(2025 - 01 - 02), false),
        lot(3, "NIFTY", 65, date!(2026 - 01 - 06), false),
        lot(9, "BANKNIFTY", 30, date!(2026 - 01 - 27), true),
    ];
    let used = BTreeSet::from([3, 9]);
    assert_eq!(
        lots_used(&rows, &used),
        Ok(json!([
            {"id": 3, "underlying": "NIFTY", "instrument_kind": "index_option", "lot_size": 65,
             "first_expiry": "2026-01-06", "verified": false},
            {"id": 9, "underlying": "BANKNIFTY", "instrument_kind": "index_option", "lot_size": 30,
             "first_expiry": "2026-01-27", "verified": true},
        ]))
    );
    assert_eq!(lots_used(&rows, &BTreeSet::new()), Ok(json!([])));
}
