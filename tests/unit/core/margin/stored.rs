use super::{read_view, write_days};
use crate::backtest::record::{ANALYSIS_DIR, BASE_VIEW};
use crate::backtest::support::{Bench, example, fields, files_in};
use crate::margin::rows::{MARGIN_FILE, MarginRecord, MarginRow, RECORD_FILE, STORED_DAYS};
use crate::margin::store::{Store, days, held, walked};
use crate::margin::support::{ATM, LOT, MONTHLY};
use crate::results::daily::DAILY_FILE;
use crate::results::json::read_json;
use crate::results::table::{read_table, write_table};
use crate::results::trades::TRADES_FILE;
use crate::results::view::{VIEW_DIR, VIEW_FILE, ViewTrade};
use crate::span::support::{DAY, call};
use std::fs;
use std::path::PathBuf;
use time::macros::{date, time};

fn run() -> (Bench, tempfile::TempDir, PathBuf) {
    let bench = Bench::examples();
    let range = fields(date!(2026 - 10 - 26), date!(2026 - 10 - 28));
    let (folder, summary) = bench.run(&example(), range);
    summary.unwrap();
    let view = folder
        .path()
        .join(ANALYSIS_DIR)
        .join(BASE_VIEW)
        .join(VIEW_DIR);
    (bench, folder, view)
}

#[test]
fn the_trades_margined_are_the_view_s_and_not_the_run_s() {
    let (_bench, folder, view) = run();
    let whole = read_view(folder.path(), &view).unwrap();
    assert!(whole.trades.len() > 1);
    assert_eq!((whole.underlying.as_str(), whole.days.len()), ("NIFTY", 2));
    let mut kept: Vec<ViewTrade> = read_table(&view.join(TRADES_FILE)).unwrap();
    kept.truncate(1);
    write_table(&view.join(TRADES_FILE), &kept).unwrap();
    let fewer = read_view(folder.path(), &view).unwrap();
    assert_eq!(fewer.trades, whole.trades[..1]);
}

#[test]
fn the_days_go_beside_a_copy_of_the_view_and_the_run_stays_as_it_was() {
    let (_bench, folder, view) = run();
    let store = Store::new();
    store.whole_day(DAY);
    let exit = Some((DAY, time!(10:00), 30_000));
    let trade = held(
        1,
        call(MONTHLY, ATM),
        -LOT,
        (DAY, time!(09:20), 30_000),
        exit,
    );
    let walked = walked(&store, &[trade], &days(&[DAY]));
    let record = MarginRecord::of("base", "NIFTY", "NSE", &walked);
    let read = walked.days;
    let before = files_in(folder.path());
    let out = tempfile::tempdir().unwrap();
    let stored = serde_json::json!({ "stored_from": "2026-10-26", "stored_to": null });
    write_days(&view, out.path(), &record, &read, &stored).unwrap();
    assert_eq!(files_in(folder.path()), before);
    let mut names = files_in(&out.path().join(VIEW_DIR));
    names.sort();
    let mut want = vec![
        MARGIN_FILE,
        RECORD_FILE,
        STORED_DAYS,
        VIEW_FILE,
        DAILY_FILE,
        TRADES_FILE,
    ];
    want.sort_unstable();
    assert_eq!(names, want);
    let written = out.path().join(VIEW_DIR);
    let rows: Vec<MarginRow> = read_table(&written.join(MARGIN_FILE)).unwrap();
    assert_eq!(rows, [MarginRow::from(&read[0])]);
    let kept: MarginRecord = read_json(&written.join(RECORD_FILE)).unwrap();
    assert_eq!(kept, record);
    let days: serde_json::Value = read_json(&written.join(STORED_DAYS)).unwrap();
    assert_eq!(days, stored);
    for name in [VIEW_FILE, DAILY_FILE, TRADES_FILE] {
        let same = |root: &PathBuf| fs::read(root.join(name)).unwrap();
        assert_eq!(same(&written), same(&view), "{name}");
    }
    write_days(&view, out.path(), &record, &[], &stored).unwrap();
    let rows: Vec<MarginRow> = read_table(&written.join(MARGIN_FILE)).unwrap();
    assert!(rows.is_empty());
}
