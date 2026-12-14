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

#[test]
fn the_freeze_rows_a_run_used_round_trip_and_a_summary_from_before_them_reads_none() {
    let rows = [
        FreezeRow {
            id: 31,
            underlying: "NIFTY".to_string(),
            instrument_kind: InstrumentKind::IndexOption,
            freeze_qty: 1_800,
            effective_from: date!(2026 - 07 - 01),
            verified: false,
        },
        FreezeRow {
            id: 32,
            underlying: "NIFTY".to_string(),
            instrument_kind: InstrumentKind::IndexOption,
            freeze_qty: 3_510,
            effective_from: date!(2026 - 10 - 05),
            verified: true,
        },
    ];
    let kept = freezes_used(&rows, &BTreeSet::from([32])).unwrap();
    assert_eq!(
        kept,
        json!([{"id": 32, "underlying": "NIFTY", "instrument_kind": "index_option",
                "freeze_qty": 3510, "effective_from": "2026-10-05", "verified": true}])
    );
    let summary = json!({ FREEZE_ROWS: kept });
    assert_eq!(freezes_of(&summary), Ok(vec![rows[1].clone()]));
    assert_eq!(freezes_of(&json!({"charge_rows": []})), Ok(Vec::new()));
}
