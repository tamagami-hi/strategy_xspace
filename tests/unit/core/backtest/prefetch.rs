use super::{HybridBench, hybrid_fields};
use crate::archive::support::fixtures;
use crate::backtest::input::{RunError, RunSummary};
use crate::backtest::ohlc_stock_support::{equity, run_document_in, stock_bench};
use crate::backtest::ohlc_support::{
    FRIDAY, MONDAY, OhlcBench, SLIPPAGE, candles, hybrid_seam, ohlc_fields, on_a_stock, put_credit,
    run_week,
};
use crate::backtest::support::{Bench, edited, fields, read_only};
use crate::candles::path::PathOrder;
use crate::candles::support::candle_fixtures;
use crate::store::codec::Codec;
use crate::store::column::Encoding;
use crate::store::day_source::StoreAccess;
use crate::store::layout::Orientation;
use crate::store::manifest::tests::LIMIT;
use crate::store::publication::{Build, Expected};
use crate::store::transcode::Job;
use crate::store::transcode_day::transcode_day;
use serde_json::{Value, json};
use std::path::Path;
use tempfile::TempDir;
use time::Date;
use time::macros::date;

const SECONDS_FROM: Date = date!(2026 - 10 - 19);
const SECONDS_TO: Date = date!(2026 - 10 - 28);
const BIG: usize = 64 * 1024 * 1024;

fn cold(
    name: &'static str,
    (_folder, result): (TempDir, Result<RunSummary, RunError>),
) -> (&'static str, u32) {
    let summary = result.unwrap_or_else(|error| panic!("{name}: {error}"));
    (name, summary.days_opened_cold)
}

fn stored(archive: &Path, dates: &[Date]) -> TempDir {
    let cache = tempfile::tempdir().unwrap();
    for date in dates {
        let build = Build::begin(cache.path(), archive, *date, "prefetch", LIMIT).unwrap();
        let job = Job {
            build: &build,
            encoding: Encoding {
                capacity: 1024,
                orientation: Orientation::SecurityMajor,
                codec: Codec::Lz4,
            },
            limit: BIG,
            stop: &|| false,
        };
        let scans = crate::scan::support::scan_index(archive);
        transcode_day(&job, &scans, 1_793_245_600_000, Expected::Absent).unwrap();
    }
    cache
}

fn store_backed() -> (TempDir, Result<RunSummary, RunError>) {
    let mut bench = Bench::examples();
    let dates = [
        date!(2026 - 10 - 22),
        date!(2026 - 10 - 23),
        date!(2026 - 10 - 26),
        SECONDS_TO,
    ];
    let cache = stored(&bench.archive, &dates);
    bench.store = Some(StoreAccess {
        cache: cache.path().to_path_buf(),
        limit: BIG,
        allow_untrusted: false,
    });
    let ran = bench.run(&edited(|_| {}), fields(SECONDS_FROM, SECONDS_TO));
    drop(cache);
    ran
}

fn on_another_index_vix() -> (TempDir, Result<RunSummary, RunError>) {
    let document = edited(|doc| {
        doc["filters"]["vix"] = json!({
            "op": "above", "value_x100": 0, "at": "entry", "origin": "BANKNIFTY"
        });
    });
    Bench::archive().run(
        &document,
        fields(date!(2026 - 08 - 27), date!(2026 - 10 - 29)),
    )
}

fn over_an_earlier_window() -> (TempDir, Result<RunSummary, RunError>) {
    let document = edited(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:20:00", "12:00:00"] });
        doc["entry"] = json!({
            "type": "range_breakout", "kind": "positional", "range_days": 3, "source": "spot",
            "range_start": "09:15:00", "range_end": "09:30:00",
            "breakout": "either", "buffer": { "type": "points", "value_paise": 2_250 },
            "on_high": { "open": ["ce_short"] }, "on_low": { "open": ["pe_short"] },
            "stop_loss_at_range": null, "check_on": { "type": "ltp" }
        });
    });
    Bench::examples().run(&document, fields(SECONDS_TO, SECONDS_TO))
}

fn on_index_candles() -> (TempDir, Result<RunSummary, RunError>) {
    let root = run_week();
    let run = candles(&root, PathOrder::Adverse);
    OhlcBench::new().run(&read_only(&put_credit()), ohlc_fields(MONDAY, FRIDAY), &run)
}

fn on_stock_candles() -> (TempDir, Result<RunSummary, RunError>) {
    let mut bench = stock_bench();
    for session in &mut bench.sessions {
        session.effective_from = session.effective_from.min(date!(2024 - 01 - 01));
    }
    for row in &mut bench.lot_sizes {
        row.first_expiry = row.first_expiry.min(date!(2024 - 01 - 01));
    }
    for row in &mut bench.charges {
        row.effective_from = row.effective_from.min(date!(2024 - 01 - 01));
    }
    let document = on_a_stock("M&M", json!([equity()]));
    let range = ohlc_fields(date!(2024 - 03 - 27), date!(2024 - 03 - 28));
    let root = candle_fixtures().join("OHLC");
    run_document_in(&root, &bench, ("M&M", document), (range, SLIPPAGE))
}

fn hybrid() -> (TempDir, Result<RunSummary, RunError>) {
    let mut json: Value = put_credit();
    json["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:20:00" });
    json["timing"]["exit_time"] = Value::Null;
    json["timing"]["no_reentry_after"] = Value::Null;
    json["overall_risk"] = Value::Null;
    json["filters"]["weekdays"] = json!(["fri"]);
    let range = hybrid_fields(date!(2026 - 10 - 16), date!(2026 - 10 - 20));
    HybridBench::over(hybrid_seam()).run(&read_only(&json), range)
}

#[test]
fn every_run_path_opens_each_day_after_the_first_prefetched() {
    let archive = fixtures();
    assert!(archive.join("examples").is_dir());
    let seen = [
        cold(
            "per_second",
            Bench::examples().run(&edited(|_| {}), fields(SECONDS_FROM, SECONDS_TO)),
        ),
        cold("store_backed", store_backed()),
        cold("candle_index", on_index_candles()),
        cold("candle_stock", on_stock_candles()),
        cold("hybrid", hybrid()),
        cold("vix_of_another_index", on_another_index_vix()),
        cold("earlier_window", over_an_earlier_window()),
    ];
    let none_cold: Vec<(&str, u32)> = seen.iter().map(|(name, _)| (*name, 0)).collect();
    assert_eq!(seen.to_vec(), none_cold);
}
