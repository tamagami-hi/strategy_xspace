use crate::backtest::ohlc_support::{OhlcBench, candles, entering_on, ohlc_fields, put_credit};
use crate::backtest::support::read_only;
use crate::candles::path::PathOrder;
use crate::candles::support::path_week;
use crate::results::daily::{DAILY_FILE, DailyRow};
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::table::read_table;
use serde_json::{Value, json};
use std::path::Path;
use tempfile::TempDir;
use time::Date;
use time::macros::date;

const DAY: Date = date!(2026 - 09 - 02);

type Vix = (Option<i64>, Option<i64>, Option<i64>);

fn without_india_vix() -> TempDir {
    let root = tempfile::tempdir().unwrap();
    let minute = root.path().join("1MIN");
    std::fs::create_dir_all(minute.join("INDEX/NSE")).unwrap();
    std::os::unix::fs::symlink(path_week().join("1MIN/CHAIN"), minute.join("CHAIN")).unwrap();
    std::os::unix::fs::symlink(
        path_week().join("1MIN/INDEX/NSE/NIFTY"),
        minute.join("INDEX/NSE/NIFTY"),
    )
    .unwrap();
    root
}

fn filtered(origin: Value) -> Value {
    let mut document = put_credit();
    document["filters"]["vix"] =
        json!({ "op": "above", "value_x100": 0, "at": "entry", "origin": origin });
    document
}

fn run(root: &Path, document: &Value) -> (Vec<Vix>, usize) {
    let fields = ohlc_fields(DAY, DAY);
    let run = OhlcBench::new().run(
        &read_only(document),
        fields,
        &candles(root, PathOrder::Adverse),
    );
    let (folder, result) = run;
    result.unwrap();
    let daily: Vec<DailyRow> = read_table(&folder.path().join(DAILY_FILE)).unwrap();
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let vix = daily
        .iter()
        .map(|day| (day.vix_open, day.vix_entry, day.vix_close))
        .collect();
    (vix, fills.len())
}

#[test]
fn a_vix_filter_naming_another_underlying_reads_india_vix_s_own_minute_file() {
    let (vix, fills) = run(&path_week(), &filtered(json!("BANKNIFTY")));
    assert_eq!(vix, [(Some(1_300), Some(1_314), Some(1_304))]);
    assert!(fills > 0);
    assert_eq!(run(&path_week(), &filtered(Value::Null)).0, vix);
}

#[test]
fn without_india_vix_s_file_another_underlying_s_vix_is_unknown_while_the_own_chain_s_is_read() {
    let root = without_india_vix();
    let (named, _) = run(root.path(), &filtered(json!("BANKNIFTY")));
    assert_eq!(named, [(None, None, None)]);
    let (own, _) = run(root.path(), &filtered(Value::Null));
    assert!(own[0].0.is_some() && own[0].1.is_some() && own[0].2.is_some());
}

#[test]
fn an_expression_naming_another_underlying_s_vix_reads_india_vix_s_file() {
    let entering = |root: &Path| {
        let document = entering_on(r#"time >= 09:30:00 and vix("BANKNIFTY") > 0"#);
        run(root, &document).1
    };
    assert!(entering(&path_week()) > 0);
    assert_eq!(entering(without_india_vix().path()), 0);
}
