use super::*;
use crate::results::support::{MM_CALL, NANO, charges, fill, key, key_column, unknown_fill};
use crate::results::table::{read_table, write_table};
use arrow::array::{Array, AsArray};
use arrow::datatypes::Decimal128Type;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use std::fs::File;

#[test]
fn every_column_of_a_fill_round_trips() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(FILLS_FILE);
    let rows = vec![fill(1), unknown_fill(2)];
    write_table(&path, &rows).unwrap();
    assert_eq!(read_table::<Fill>(&path).unwrap(), rows);
}

#[test]
fn a_fill_trade_and_event_key_is_written_as_text_and_read_back() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(FILLS_FILE);
    let rows = vec![Fill {
        key: key(MM_CALL),
        ..fill(1)
    }];
    write_table(&path, &rows).unwrap();
    assert_eq!(key_column(&path), [Some(MM_CALL.to_string())]);
    assert_eq!(read_table::<Fill>(&path).unwrap(), rows);
}

#[test]
fn the_columns_are_data_model_s_in_order_and_hold_no_slippage_percentage() {
    let names: Vec<String> = Fill::fields().iter().map(|f| f.name().clone()).collect();
    assert_eq!(
        names,
        [
            "fill_id",
            "ts",
            "date",
            "decision_ts",
            "key",
            "leg",
            "side",
            "opens",
            "quantity",
            "lots",
            "lot_size",
            "lot_size_verified",
            "fill_price",
            "decision_ltp",
            "decision_bid",
            "decision_ask",
            "spread_slippage",
            "charges",
            "stt",
            "stt_on_exercise",
            "exchange_txn",
            "sebi_fee",
            "stamp_duty",
            "ipft",
            "clearing",
            "brokerage",
            "gst",
            "fill_delay_seconds",
            "filled_at_decision_touch",
            "unfilled_at_close",
            "displayed_qty",
            "exceeded_displayed_qty",
            "settlement_approximate",
            "reason",
        ]
    );
    assert!(!names.iter().any(|name| name.contains("pct")));
}

#[test]
fn the_charges_column_is_the_exact_sum_and_unknown_when_a_part_is() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(FILLS_FILE);
    write_table(&path, &[fill(1), unknown_fill(2)]).unwrap();
    let builder = ParquetRecordBatchReaderBuilder::try_new(File::open(&path).unwrap()).unwrap();
    let batch = builder.build().unwrap().next().unwrap().unwrap();
    let column = batch
        .column_by_name("charges")
        .unwrap()
        .as_primitive::<Decimal128Type>();
    let sum = 975 * NANO + 230_955_740_000 + 650_000_000 + 650_000 + 2_000 * NANO + 401_189_772_000;
    assert_eq!(charges().total(), Some(sum));
    assert_eq!(column.value(0), sum);
    assert!(column.is_null(1));
}

#[test]
fn nano_paise_past_i64_read_back_exactly() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(FILLS_FILE);
    let huge = i128::from(i64::MAX) * 1_000 + 7;
    let mut row = fill(1);
    row.charges.brokerage = Some(huge);
    row.charges.stt = Some(-huge);
    write_table(&path, &[row.clone()]).unwrap();
    let read = read_table::<Fill>(&path).unwrap();
    assert_eq!(read[0].charges.brokerage, Some(huge));
    assert_eq!(read[0].charges.stt, Some(-huge));
}

#[test]
fn sides_and_reasons_keep_their_stored_names() {
    assert_eq!(Side::Buy.sign(), 1);
    assert_eq!(Side::Sell.sign(), -1);
    assert_eq!(Side::from_sign(0), None);
    for reason in FillReason::ALL {
        assert_eq!(FillReason::from_name(reason.name()), Some(reason));
    }
    assert_eq!(FillReason::OverallSl.name(), "overall_sl");
    assert_eq!(FillReason::from_name("stop"), None);
}
