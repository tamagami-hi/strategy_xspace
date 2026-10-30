use super::*;
use crate::results::support::{day, gap_day};
use crate::results::table::{read_table, write_table};

#[test]
fn every_column_of_a_day_round_trips_with_its_regime_labels() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(DAILY_FILE);
    let rows = vec![day(), gap_day()];
    write_table(&path, &rows).unwrap();
    let read = read_table::<DailyRow>(&path).unwrap();
    assert_eq!(read, rows);
    assert_eq!(read[0].regime_labels["vix_bucket"], "mid");
    assert!(read[1].regime_labels.is_empty());
}

#[test]
fn the_columns_are_data_model_s_in_order() {
    let names: Vec<String> = DailyRow::daily_fields()
        .iter()
        .map(|f| f.name().clone())
        .collect();
    assert_eq!(
        names,
        [
            "date",
            "status",
            "trades",
            "gross_pnl",
            "spread_slippage",
            "charges",
            "net_pnl",
            "max_open_profit",
            "max_open_loss",
            "max_profit_ts",
            "max_loss_ts",
            "dte_nearest",
            "weekday",
            "first_entry_ts",
            "vix_open",
            "vix_entry",
            "vix_close",
            "regime_labels",
            "spot_open",
            "spot_close",
            "gaps",
            "data_source",
        ]
    );
}

#[test]
fn statuses_are_named_as_stored_and_only_gaps_leave_the_series() {
    let names: Vec<&str> = DayStatus::ALL.iter().map(|s| s.name()).collect();
    assert_eq!(
        names,
        [
            "traded",
            "no_trade",
            "no_data",
            "axis_untrusted",
            "filtered"
        ]
    );
    let gaps: Vec<DayStatus> = DayStatus::ALL.into_iter().filter(|s| s.is_gap()).collect();
    assert_eq!(gaps, [DayStatus::NoData, DayStatus::AxisUntrusted]);
    assert_eq!(DayStatus::from_name("held"), None);
    assert_eq!(DataSource::from_name("store"), Some(DataSource::Store));
    assert_eq!(DataSource::from_name("live"), None);
}
