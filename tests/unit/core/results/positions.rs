use super::*;
use crate::results::table::{read_table, write_table};
use time::macros::date;

const NANO: i128 = 1_000_000_000;

fn known() -> Position {
    Position {
        position: 1,
        book: 0,
        legs: 2,
        entry_ts: 1_793_158_201_000,
        exit_ts: Some(1_793_180_101_000),
        entry_date: date!(2026 - 10 - 29),
        dte: Some(5),
        gross_pnl: Some(109_525),
        spread_slippage: Some(1_625),
        charges: Some(5_012_345_678_901),
        pct_slippage: Some(i128::from(i64::MAX) * NANO),
        net_pnl: Some(104_512_654_321_099),
        mae: Some(-12_000),
        mfe: Some(30_000),
        holding_seconds: Some(21_900),
    }
}

fn unknown() -> Position {
    Position {
        position: 2,
        book: 1,
        legs: 1,
        exit_ts: None,
        dte: None,
        gross_pnl: None,
        spread_slippage: None,
        charges: None,
        pct_slippage: None,
        net_pnl: None,
        mae: None,
        mfe: None,
        holding_seconds: None,
        ..known()
    }
}

#[test]
fn every_column_of_a_position_round_trips_with_its_unknowns_unknown() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(POSITIONS_FILE);
    let rows = vec![known(), unknown()];
    write_table(&path, &rows).unwrap();
    assert_eq!(read_table::<Position>(&path).unwrap(), rows);
}

#[test]
fn the_columns_are_data_model_s_in_order() {
    let names: Vec<String> = Position::fields()
        .iter()
        .map(|f| f.name().clone())
        .collect();
    assert_eq!(
        names,
        [
            "position",
            "book",
            "legs",
            "entry_ts",
            "exit_ts",
            "entry_date",
            "dte",
            "gross_pnl",
            "spread_slippage",
            "charges",
            "pct_slippage",
            "net_pnl",
            "mae",
            "mfe",
            "holding_seconds",
        ]
    );
}
