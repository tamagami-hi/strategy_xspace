use crate::backtest::input::RunFields;
use crate::backtest::ohlc_support::{
    OhlcBench, THURSDAY, candles, entering_on, ohlc_fields, run_week,
};
use crate::backtest::support::read_only;
use crate::candles::path::PathOrder;
use crate::clock::unix_second;
use crate::results::fills::{FILLS_FILE, Fill, FillReason};
use crate::results::table::read_table;
use crate::spec::series::BarTimeframe;
use time::macros::time;

fn entries(condition: &str, fields: RunFields) -> Vec<i64> {
    let root = run_week();
    let document = read_only(&entering_on(condition));
    let run = candles(&root, PathOrder::Adverse);
    let (folder, result) = OhlcBench::new().run(&document, fields, &run);
    result.unwrap();
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    fills
        .iter()
        .filter(|fill| fill.reason == FillReason::Entry)
        .map(|fill| fill.ts)
        .collect()
}

fn ms(clock: time::Time) -> i64 {
    (unix_second(THURSDAY, clock) * 1_000) as i64
}

#[test]
fn a_five_minute_bar_read_on_one_minute_candles_is_seen_from_its_closing_frame() {
    let fields = ohlc_fields(THURSDAY, THURSDAY);
    let entered = entries(r#"bar(spot, "5m").close > 0"#, fields);
    assert_eq!(entered, [ms(time!(09:20:15))]);
    let later = entries(r#"bar(spot, "15m").close > 0"#, fields);
    assert_eq!(later, [ms(time!(09:30:15))]);
}

#[test]
fn a_vwap_of_a_bar_of_an_option_runs_on_candles() {
    let fields = ohlc_fields(THURSDAY, THURSDAY);
    let call = r#"option("strike:25000", "CE")"#;
    let above = format!(r#"{call} > vwap(bar({call}, "1m"))"#);
    let below = format!(r#"{call} < vwap(bar({call}, "1m"))"#);
    assert_eq!(entries(&above, fields), [ms(time!(09:20:45))]);
    assert_eq!(entries(&below, fields), [ms(time!(09:20:00))]);
}

#[test]
fn a_bar_that_is_no_whole_number_of_the_runs_bars_is_refused_at_the_run() {
    let root = run_week();
    let document = read_only(&entering_on(r#"bar(spot, "3m").close > 0"#));
    let fields = RunFields {
        bar_timeframe: Some(BarTimeframe::M5),
        ..ohlc_fields(THURSDAY, THURSDAY)
    };
    let run = candles(&root, PathOrder::Adverse);
    let (_folder, result) = OhlcBench::new().run(&document, fields, &run);
    let refused = format!("{:?}", result.unwrap_err());
    assert!(refused.contains("E_SERIES_FOR_MODE"), "{refused}");
    assert!(
        refused.contains("is not a whole number of an ohlc run's 5m bars"),
        "{refused}"
    );
}

#[test]
fn an_option_bars_volume_runs_on_candles_from_the_minute_volumes_at_1m_and_at_5m() {
    let volume = r#"bar(option("strike:25000", "CE"), "5m").volume > 0"#;
    let fields = ohlc_fields(THURSDAY, THURSDAY);
    assert_eq!(entries(volume, fields), [ms(time!(09:20:15))]);
    let five = RunFields {
        bar_timeframe: Some(BarTimeframe::M5),
        ..fields
    };
    assert_eq!(entries(volume, five), [ms(time!(09:21:15))]);
}

fn first_entry(session_start: &str, bar: BarTimeframe) -> Vec<(i64, i64)> {
    let root = run_week();
    let mut json = entering_on("spot > 0");
    json["session"]["start"] = serde_json::json!(session_start);
    json["timing"]["entry"] = serde_json::json!({ "between": [session_start, "15:00:00"] });
    let document = read_only(&json);
    let run = candles(&root, PathOrder::Adverse);
    let fields = RunFields {
        bar_timeframe: Some(bar),
        ..ohlc_fields(THURSDAY, THURSDAY)
    };
    let (folder, result) = OhlcBench::new().run(&document, fields, &run);
    result.unwrap();
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    fills
        .iter()
        .filter(|fill| fill.reason == FillReason::Entry)
        .map(|fill| (fill.decision_ts, fill.ts))
        .collect()
}

#[test]
fn a_condition_already_true_at_the_first_frame_enters_at_the_next_frame_where_it_still_holds() {
    assert_eq!(
        first_entry("09:15:00", BarTimeframe::M1),
        [(ms(time!(09:15:15)), ms(time!(09:15:30)))]
    );
    assert_eq!(
        first_entry("09:20:00", BarTimeframe::M1),
        [(ms(time!(09:20:00)), ms(time!(09:20:15)))]
    );
    assert_eq!(
        first_entry("09:15:00", BarTimeframe::M5),
        [(ms(time!(09:16:15)), ms(time!(09:17:30)))]
    );
}
