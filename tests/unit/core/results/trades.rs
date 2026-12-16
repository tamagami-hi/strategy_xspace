use super::*;
use crate::results::support::{MM_CALL, key, key_column, open_trade, trade};
use crate::results::table::{read_table, write_table};

#[test]
fn every_column_of_a_trade_round_trips() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(TRADES_FILE);
    let rows = vec![trade(1), open_trade(2)];
    write_table(&path, &rows).unwrap();
    assert_eq!(read_table::<Trade>(&path).unwrap(), rows);
}

#[test]
fn a_fill_trade_and_event_key_is_written_as_text_and_read_back() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(TRADES_FILE);
    let rows = vec![Trade {
        key: key(MM_CALL),
        ..trade(1)
    }];
    write_table(&path, &rows).unwrap();
    assert_eq!(key_column(&path), [Some(MM_CALL.to_string())]);
    assert_eq!(read_table::<Trade>(&path).unwrap(), rows);
}

#[test]
fn the_columns_are_data_model_s_with_vix_at_entry_last() {
    let names: Vec<String> = Trade::trade_fields()
        .iter()
        .map(|f| f.name().clone())
        .collect();
    assert_eq!(
        names,
        [
            "trade_id",
            "leg",
            "key",
            "underlying",
            "option_type",
            "strike",
            "expiry",
            "dte",
            "entry_ts",
            "exit_ts",
            "entry_date",
            "weekday",
            "side",
            "quantity",
            "entry_price",
            "exit_price",
            "gross_pnl",
            "spread_slippage",
            "charges",
            "net_pnl",
            "mae",
            "mfe",
            "holding_seconds",
            "exit_reason",
            "re_entry_count",
            "entry_fill_id",
            "exit_fill_id",
            "vix_entry",
        ]
    );
}

#[test]
fn option_types_are_ce_and_pe() {
    assert_eq!(OptionType::Ce.name(), "CE");
    assert_eq!(OptionType::from_name("PE"), Some(OptionType::Pe));
    assert_eq!(OptionType::from_name("pe"), None);
}
