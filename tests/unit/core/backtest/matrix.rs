#[path = "matrix_dte.rs"]
mod dte;
#[path = "matrix_equity.rs"]
mod equity;
#[path = "example_b.rs"]
mod example_b;
#[path = "../exposure/quoted.rs"]
mod exposure_quoted;
#[path = "golden_matrix.rs"]
mod golden_matrix;
#[path = "matrix_hold.rs"]
mod hold;
#[path = "matrix_index_underlying.rs"]
mod index_underlying;
#[path = "matrix_spot_rules.rs"]
mod spot_rules;
#[path = "stale_frames.rs"]
mod stale_frames;
#[path = "matrix_support.rs"]
mod support;
#[path = "matrix_underlying.rs"]
mod underlying;
use crate::clock::unix_second;
use crate::results::fills::FillReason;
use crate::results::table::read_table;
use crate::results::view::ViewDay;
use crate::spec::document::{Entry, EntryTime};
use crate::spec::values::{Clock, ParamOr};
use support::*;
use time::macros::{date, time};

#[test]
fn whole_run_index_future_slots_use_their_keys_expiry_lots_and_kind_charges() {
    let bench = Bench::new("regular");
    for (at, (slot, key, entry, exit, lot_row, expiry, charges)) in [
        (
            "current",
            "FUT:NFO:NIFTY:2026-11-24",
            10_010,
            10_032,
            101,
            date!(2026 - 11 - 24),
            1_303,
        ),
        (
            "mid",
            "FUT:NFO:NIFTY:2026-12-29",
            11_010,
            11_032,
            102,
            date!(2026 - 12 - 29),
            1_433,
        ),
        (
            "far",
            "FUT:NFO:NIFTY:2027-01-26",
            12_010,
            12_032,
            103,
            date!(2027 - 01 - 26),
            1_563,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let (folder, result) = bench.run(&document(false, slot), FIRST);
        assert!(result.is_ok(), "{slot}: {result:?}");
        let summary = result.unwrap();
        let (fills, trades, days) = rows(&folder);
        assert_eq!(
            fills
                .iter()
                .map(|f| (f.key.to_string(), f.fill_price, f.lot_size))
                .collect::<Vec<_>>(),
            [(key.to_string(), entry, 65), (key.to_string(), exit, 65)]
        );
        assert_eq!(fills[0].lot_size_verified, lot_row != 102);
        assert_eq!(
            summary.rows.lot_sizes.iter().copied().collect::<Vec<_>>(),
            [lot_row]
        );
        assert_eq!(
            summary.rows.sessions.iter().copied().collect::<Vec<_>>(),
            [601]
        );
        assert_eq!(
            summary.rows.charges.iter().copied().collect::<Vec<_>>(),
            [411]
        );
        assert_eq!(trades[0].expiry, Some(expiry));
        assert_eq!((trades[0].option_type, trades[0].strike), (None, None));
        assert_eq!(days[0].gross_pnl, Some(-1_430));
        assert_eq!(days[0].charges, Some(charges));
        let view: Vec<ViewDay> =
            read_table(&folder.path().join("analysis/base/view/daily.parquet")).unwrap();
        assert_eq!(view[0].day.charges, Some(charges));
        assert_eq!(view[0].pct_slippage, Some([13_028, 14_328, 15_628][at]));
    }
}

#[test]
fn a_stock_future_runs_without_a_chain_and_never_uses_an_index_lot_or_charge() {
    let mut bench = Bench::new("regular");
    bench.archive = bench.archive.join("stock-only");
    let (folder, result) = bench.run(&document(true, "current"), FIRST);
    assert!(result.is_ok(), "{result:?}");
    let summary = result.unwrap();
    let (fills, trades, days) = rows(&folder);
    assert_eq!(
        fills
            .iter()
            .map(|f| (f.key.to_string(), f.fill_price, f.quantity))
            .collect::<Vec<_>>(),
        [
            ("SFUT:NFO:M&M:2026-11-24".to_string(), 30_010, 200),
            ("SFUT:NFO:M&M:2026-11-24".to_string(), 30_032, 200)
        ]
    );
    assert_eq!(trades[0].underlying, "M&M");
    assert_eq!(
        summary.rows.lot_sizes.iter().copied().collect::<Vec<_>>(),
        [201]
    );
    assert_eq!(
        summary.rows.charges.iter().copied().collect::<Vec<_>>(),
        [421]
    );
    assert_eq!(days[0].gross_pnl, Some(-4_400));
    assert_eq!(days[0].charges, Some(36_026));
}

#[test]
fn zero_selection_prices_and_missing_slots_do_not_fabricate_whole_run_fills() {
    for (case, slot) in [("slot", "far"), ("missing", "current")] {
        let bench = Bench::new(case);
        let (folder, result) = bench.run(&document(false, slot), FIRST);
        assert!(result.is_ok(), "{case}: {result:?}");
        let (fills, trades, days) = rows(&folder);
        assert!(fills.is_empty() && trades.is_empty());
        assert_eq!(days[0].trades, 0);
    }
    let bench = Bench::new("zero");
    let (folder, result) = bench.run(&document(false, "current"), FIRST);
    assert!(result.is_ok(), "zero: {result:?}");
    let (fills, _, _) = rows(&folder);
    let retried = unix_second(FIRST, time!(09:15:02)) as i64 * 1000;
    let entry = fills
        .iter()
        .find(|f| f.reason == FillReason::Entry)
        .unwrap();
    assert_eq!((entry.decision_ts, entry.fill_price), (retried, 10_020));
}

#[test]
fn date_effective_future_sessions_and_charges_do_not_change_the_prefetched_first_day() {
    let bench = Bench::new("regular");
    let document = document(false, "current");
    let (one, result) = bench.run(&document, FIRST);
    assert!(result.is_ok(), "{result:?}");
    let (two, result) = bench.run(&document, NEXT);
    assert!(result.is_ok(), "{result:?}");
    let summary = result.unwrap();
    assert_eq!(
        summary.rows.sessions.iter().copied().collect::<Vec<_>>(),
        [601, 602]
    );
    assert_eq!(
        summary.rows.charges.iter().copied().collect::<Vec<_>>(),
        [411, 412]
    );
    let (fills, trades, days) = rows(&two);
    let (earlier_fills, earlier_trades, earlier_days) = rows(&one);
    assert_eq!(&fills[..2], earlier_fills);
    assert_eq!(&trades[..1], earlier_trades);
    assert_eq!(&days[..1], earlier_days);
    assert_eq!((fills[2].fill_price, fills[3].fill_price), (10_020, 10_032));
    assert_eq!(days[1].gross_pnl, Some(-780));
    assert_eq!(days[1].charges, Some(2_607));
    assert_eq!(trades[1].entry_date, NEXT);
}

#[test]
fn the_source_union_clock_never_decides_a_future_entry_in_a_chain_only_second() {
    use crate::archive::chain::columns::WIRE_ORDER;
    use crate::archive::layout::{MatrixKind, Underlying};
    use crate::backtest::day::{DayRun, DaySetup, Start};
    use crate::backtest::vix::VixDay;
    use crate::clock::sources::{ChainSource, MatrixSource, Sources};
    use crate::clock::{Opens, unix_second};
    use crate::sim::fill::Model;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use time::macros::time;
    let bench = Bench::new("regular");
    let mut json = serde_json::to_value(document(false, "current")).unwrap();
    json["timing"]["entry"]["at"] = serde_json::json!("09:15:01");
    let document = crate::backtest::support::read_only(&json);
    let source = Sources {
        archive: bench.archive.clone(),
        chain: Some(ChainSource {
            underlying: Underlying::from_name("NIFTY").unwrap(),
            columns: WIRE_ORDER.to_vec(),
        }),
        matrices: vec![MatrixSource {
            kind: MatrixKind::IndexFno,
            symbols: vec!["NIFTY".into()],
            columns: WIRE_ORDER.to_vec(),
        }],
        day_budget_bytes: crate::backtest::input::DAY_BUDGET_BYTES,
    };
    let setup = DaySetup {
        document: &document,
        tables: bench.tables(),
        brokerage: None,
        model: Model::NEXT_TOUCH,
        in_run: None,
        risk_free_rates: &[],
        prior_range: None,
        expressions: None,
        market_rows: &[],
        minute_rows: &[],
        entries_end: None,
        pricing: None,
        ticks: None,
    };
    let mut day = DayRun::open(
        &setup,
        Arc::new(source.open(FIRST).unwrap()),
        VixDay::of(None),
        Start::DAY,
    )
    .unwrap();
    let at = |second| unix_second(FIRST, time!(09:15)) + second;
    let go = AtomicBool::new(false);
    day.step_to(at(1), &go).unwrap();
    assert_eq!(day.state().second, Some(at(1)));
    let new = day.take_new();
    assert!(
        !new.events
            .iter()
            .any(|e| e.kind == "order" || e.kind == "unresolved_leg")
    );
    day.step_to(at(4), &go).unwrap();
    let new = day.take_new();
    assert_eq!(new.fills.len(), 1);
    assert_eq!(
        (
            new.fills[0].decision_ts,
            new.fills[0].ts,
            new.fills[0].fill_price
        ),
        ((at(2) * 1000) as i64, (at(4) * 1000) as i64, 10_020)
    );
    assert_eq!(day.finish(&go).unwrap().row.gross_pnl, Some(-780));
}

#[test]
fn a_missing_matrix_source_day_is_not_silently_removed_from_the_archive_calendar() {
    let mut bench = Bench::new("regular");
    let copy = tempfile::tempdir().unwrap();
    for (source, date) in [
        ("STOCKS", FIRST),
        ("INDICES_FnO", FIRST),
        ("INDICES_FnO", NEXT),
    ] {
        let target = copy.path().join(source);
        std::fs::create_dir_all(&target).unwrap();
        let name = format!("{date}.bin.zst");
        std::fs::copy(bench.archive.join(source).join(&name), target.join(name)).unwrap();
    }
    bench.archive = copy.path().into();
    let (folder, result) = bench.run(&document(true, "current"), NEXT);
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(result.unwrap().days_total, 2);
    let (fills, _, days) = rows(&folder);
    assert_eq!(fills.len(), 2);
    assert_eq!(days[1].status, crate::results::daily::DayStatus::NoData);
    assert_eq!(
        (days[1].gross_pnl, days[1].charges, days[1].net_pnl),
        (None, None, None)
    );
}

#[test]
fn a_condition_on_a_future_reads_the_day_s_matrix_at_the_first_captured_second() {
    let bench = Bench::new("regular");
    let mut document = document(false, "current");
    let clock = |at: time::Time| ParamOr::Literal(Clock(at));
    document.timing.entry = EntryTime::Between([clock(time!(09:15:01)), clock(time!(09:15:03))]);
    document.entry = Entry::Condition {
        expr: "future(\"current\").ltp > 0 and future(\"current\").oi >= 0 and time >= 09:15:02"
            .to_string(),
        max_entries: ParamOr::Literal(1),
    };
    let (folder, result) = bench.run(&document, FIRST);
    result.unwrap();
    let (fills, ..) = rows(&folder);
    let decided = unix_second(FIRST, time!(09:15:02)) as i64 * 1000;
    let first = fills.first().map(|fill| (fill.decision_ts, fill.reason));
    assert_eq!(first, Some((decided, FillReason::Entry)));
}
