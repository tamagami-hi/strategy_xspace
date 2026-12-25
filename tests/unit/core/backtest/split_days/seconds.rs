use super::support::{Ran, bonus};
use crate::archive::support::fixtures;
use crate::backtest::hybrid::{HybridRun, Prefer, run_hybrid};
use crate::backtest::input::{AdminRows, Extras, RunFields, RunInput};
use crate::backtest::ohlc_stock_support::{
    equity, future, rated_stock_bench, sids, stock_catalogue_of,
};
use crate::backtest::ohlc_support::{OhlcBench, candles, ohlc_fields, on_a_stock};
use crate::backtest::run::run_with;
use crate::backtest::support::{fields, read_only, strategy};
use crate::candles::path::PathOrder;
use crate::candles::support::copy_into;
use crate::catalogue::build::{Inputs, Query, build_catalogue};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::table::read_table;
use crate::scan::support::scanned;
use crate::spec::series::DataMode;
use crate::splits::StockSplit;
use serde_json::{Value, json};
use std::sync::atomic::AtomicBool;
use tempfile::TempDir;
use time::Date;
use time::macros::date;

const BEFORE: Date = date!(2026 - 10 - 29);
const SPLIT: Date = date!(2026 - 10 - 30);
pub(super) const BOTH: (Date, Date) = (BEFORE, SPLIT);
const HELD: &str = "held across its 1:1 bonus of 2026-10-30";

fn row() -> StockSplit {
    StockSplit {
        symbol: "M&M".into(),
        first_day: SPLIT,
        ..bonus(true)
    }
}

pub(super) struct Seconds {
    bench: OhlcBench,
    archive: TempDir,
}

impl Seconds {
    pub(super) fn new() -> Self {
        let archive = tempfile::tempdir().unwrap();
        let held = fixtures().join("examples/matrix-runs/regular/stock-only/STOCKS");
        let stocks = archive.path().join("STOCKS");
        std::fs::create_dir_all(&stocks).unwrap();
        copy_into(&held, &stocks);
        std::fs::create_dir_all(archive.path().join("INDICES")).unwrap();
        Self {
            bench: rated_stock_bench(),
            archive,
        }
    }

    pub(super) fn ran(
        &self,
        json: &Value,
        range: (Date, Date),
        rows: &[StockSplit],
        hybrid: bool,
    ) -> Ran {
        let (document, folder) = (read_only(json), tempfile::tempdir().unwrap());
        let fields = match hybrid {
            true => RunFields {
                data_mode: DataMode::Hybrid,
                bar_timeframe: ohlc_fields(range.0, range.1).bar_timeframe,
                ..fields(range.0, range.1)
            },
            false => fields(range.0, range.1),
        };
        let bench = &self.bench;
        let (scans, matrix) = scanned(self.archive.path());
        let inputs = Inputs {
            days: &[],
            scans: &scans,
            matrix: &matrix,
            lot_sizes: &bench.lot_sizes,
            charges: &bench.charges,
            sessions: &bench.sessions,
        };
        let query = Query {
            from: Some(range.0),
            to: Some(range.1),
            include_untrusted_days: false,
        };
        let catalogue = build_catalogue(&inputs, &query, 0).with_splits(rows);
        let input = RunInput {
            document: &document,
            strategy: strategy(),
            fields,
            brokerage: None,
            archive: self.archive.path(),
            tables: AdminRows {
                sessions: &bench.sessions,
                lot_sizes: &bench.lot_sizes,
                charges: &bench.charges,
                holidays: &[],
                ticks: &[],
            },
            catalogue: &catalogue,
            folder: folder.path(),
            store: None,
        };
        let (quiet, extras) = (AtomicBool::new(false), Extras::default());
        let root = sids();
        let on_candles = stock_catalogue_of("M&M", bench, &root, &fields).with_splits(rows);
        let summary = match hybrid {
            true => {
                let hybrid = HybridRun {
                    candles: candles(&root, PathOrder::Adverse),
                    candle_catalogue: &on_candles,
                    prefer: Prefer::Minutes,
                };
                run_hybrid(&input, &hybrid, &extras, &mut |_| {}, &quiet)
            }
            false => run_with(&input, &extras, &mut |_| {}, &quiet),
        };
        Ran::of(folder, summary.unwrap().metrics.labels)
    }
}

pub(super) fn within(legs: Value) -> Value {
    let mut json = on_a_stock("M&M", legs);
    json["timing"] = json!({
        "entry": { "at": "09:15:00" }, "exit_time": "09:17:00", "no_reentry_after": null
    });
    json
}

fn held(legs: Value) -> Value {
    let mut json = within(legs);
    json["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:15:02" });
    json["timing"]["exit_time"] = Value::Null;
    json["filters"]["weekdays"] = json!(["thu"]);
    json
}

#[test]
fn a_future_per_second_and_in_a_hybrid_run_is_left_out_before_the_split() {
    let seconds = Seconds::new();
    let mut reading = within(json!([equity()]));
    reading["timing"]["entry"] = json!({ "between": ["09:15:00", "09:16:00"] });
    reading["entry"] = json!({
        "type": "condition", "expr": "future(\"current\").ltp > 0", "max_entries": 1
    });
    let ran = seconds.ran(&reading, BOTH, &[row()], false);
    assert_eq!((ran.traded(), ran.left_out().len()), (vec![SPLIT], 1));
    let document = within(json!([future()]));
    for hybrid in [false, true] {
        let plain = seconds.ran(&document, BOTH, &[], hybrid);
        assert_eq!(plain.traded(), [BEFORE, SPLIT], "{hybrid}");
        let ran = seconds.ran(&document, BOTH, &[row()], hybrid);
        assert_eq!(ran.traded(), [SPLIT], "{hybrid}");
        assert_eq!(ran.left_out()[0].1, "before_split");
        let after = seconds.ran(&document, (SPLIT, SPLIT), &[row()], hybrid);
        assert_eq!(ran.fills(), after.fills(), "{hybrid}");
    }
}

#[test]
fn a_contract_that_expires_before_the_split_runs_per_second_and_in_a_hybrid_run() {
    let seconds = Seconds::new();
    let later = StockSplit {
        first_day: date!(2026 - 12 - 01),
        ..row()
    };
    let document = within(json!([future()]));
    for hybrid in [false, true] {
        let plain = seconds.ran(&document, BOTH, &[], hybrid);
        let ran = seconds.ran(&document, BOTH, std::slice::from_ref(&later), hybrid);
        assert_eq!(ran.traded(), [BEFORE, SPLIT], "{hybrid}");
        assert!(ran.left_out().is_empty());
        assert_eq!(ran.fills(), plain.fills(), "{hybrid}");
        assert_eq!(ran.days(), plain.days(), "{hybrid}");
    }
    let mut reading = within(json!([equity()]));
    reading["timing"]["entry"] = json!({ "between": ["09:15:00", "09:16:00"] });
    let on_expiry = StockSplit {
        first_day: date!(2026 - 11 - 24),
        ..row()
    };
    for (slot, split, left) in [
        ("current", &later, 0),
        ("mid", &later, 2),
        ("current", &on_expiry, 2),
    ] {
        let condition = format!("future(\"{slot}\").ltp > 0");
        reading["entry"] = json!({ "type": "condition", "expr": condition, "max_entries": 1 });
        let ran = seconds.ran(&reading, BOTH, std::slice::from_ref(split), false);
        assert_eq!(ran.left_out().len(), left, "{slot}");
    }
}

#[test]
fn a_share_held_over_the_split_is_left_out_whole_per_second_and_from_candles_to_seconds() {
    let seconds = Seconds::new();
    let document = held(json!([equity()]));
    for hybrid in [false, true] {
        let plain = seconds.ran(&document, BOTH, &[], hybrid);
        assert_eq!(plain.trades().len(), 1);
        assert!(plain.trades()[0].gross_pnl.is_some());
        let ran = seconds.ran(&document, BOTH, &[row()], hybrid);
        let cycles = ran.record.left_out_cycles.clone().unwrap();
        assert_eq!(cycles.len(), 1, "{hybrid}");
        assert_eq!(cycles[0].reason.as_deref(), Some(HELD));
        assert_eq!(ran.trades()[0].exit_price, None);
        assert!(ran.left_out().is_empty());
        let known: Vec<Option<i64>> = ran.days().iter().map(|day| day.gross_pnl).collect();
        assert_eq!(known, [None, Some(0)], "{hybrid}");
    }
}

fn events_of(ran: &Ran) -> Vec<Event> {
    read_table(&ran.folder.path().join(EVENTS_FILE)).unwrap()
}

#[test]
fn the_bars_warmed_up_on_the_split_s_day_read_no_day_before_it_and_say_so() {
    let mut document = within(json!([equity()]));
    document["timing"]["entry"] = json!({ "between": ["09:15:00", "09:16:00"] });
    document["entry"] = json!({
        "type": "condition", "expr": "ema(bar(spot, \"1m\").close, 1) > 0", "max_entries": 1
    });
    let seconds = Seconds::new();
    let why = |ran: &Ran| {
        let short = ran.events("warm_up_short");
        short
            .into_iter()
            .map(|event| event.1["refused"].clone())
            .next()
    };
    let plain = seconds.ran(&document, (SPLIT, SPLIT), &[], false);
    assert_eq!(why(&plain), None);
    assert_eq!(plain.traded(), [SPLIT]);
    let ran = seconds.ran(&document, (SPLIT, SPLIT), &[row()], false);
    let words = "M&M: a day before its 1:1 bonus of 2026-10-30 is on another price scale";
    let refused = json!([{ "date": BEFORE.to_string(), "why": words }]);
    assert_eq!(why(&ran), Some(refused));
    let bars = |ran: &Ran| ran.fills().first().map(|fill| fill.decision_ts);
    assert_ne!(bars(&ran), bars(&plain));
}

#[test]
fn a_range_of_the_day_before_the_split_is_unknown_and_named() {
    let mut document = within(json!([equity()]));
    document["timing"]["entry"] = json!({ "between": ["09:15:00", "09:16:00"] });
    document["entry"] = json!({
        "type": "range_breakout", "kind": "positional", "range_days": 1, "source": "spot",
        "range_start": "09:15:00", "range_end": "09:15:04", "breakout": "high",
        "buffer": { "type": "points", "value_paise": 0 },
        "on_high": { "open": ["eq"] }, "on_low": { "open": [] },
        "stop_loss_at_range": null, "check_on": { "type": "ltp" }
    });
    let seconds = Seconds::new();
    let kinds = |ran: &Ran| -> Vec<String> {
        let events = events_of(ran).into_iter();
        events.map(|event| event.kind).collect()
    };
    let unknown = "range_unknown".to_string();
    for from in [BEFORE, SPLIT] {
        let plain = seconds.ran(&document, (from, SPLIT), &[], false);
        let on_split = |ran: &Ran| {
            let events = events_of(ran).into_iter();
            events
                .filter(|event| event.date == SPLIT && event.kind == unknown)
                .count()
        };
        assert_eq!(on_split(&plain), 0, "{from}");
        let ran = seconds.ran(&document, (from, SPLIT), &[row()], false);
        assert_eq!(on_split(&ran), 1, "{from} {:?}", kinds(&ran));
        assert!(!ran.traded().contains(&SPLIT));
    }
    let ran = seconds.ran(&document, (SPLIT, SPLIT), &[row()], false);
    let named = ran.events("range_day_not_backtestable");
    assert!(named[0].1.to_string().contains("1:1 bonus"), "{named:?}");
}
