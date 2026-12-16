use super::support::*;
use crate::backtest::support::read_only;
use crate::metrics::positions::Books;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FillReason, Side};
use crate::results::table::read_table;
use serde_json::{Value, json};
use tempfile::TempDir;
use time::Date;
use time::macros::date;

const EXPIRY: Date = date!(2026 - 11 - 24);
const FUTURE: &str = "FUT:NFO:NIFTY:2026-11-24";

pub(super) fn held(stock: bool, exit_at: &str) -> crate::spec::document::Document {
    let mut json = serde_json::to_value(document(stock, "current")).unwrap();
    json["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": exit_at });
    json["timing"]["exit_time"] = Value::Null;
    read_only(&json)
}

fn events(folder: &TempDir) -> Vec<Event> {
    read_table(&folder.path().join(EVENTS_FILE)).unwrap()
}

#[test]
fn an_index_future_open_at_its_expiry_settles_on_the_index_spot_not_its_own_price() {
    let bench = Bench::new("expiring");
    let (folder, result) = bench.run(&held(false, "09:15:04"), EXPIRY);
    result.unwrap();
    let (fills, trades, days) = rows(&folder);
    let settled = fills.last().unwrap();
    assert_eq!(
        (fills[0].side, fills[0].fill_price, fills[0].reason),
        (Side::Sell, 10_020, FillReason::Entry)
    );
    assert_eq!(
        (settled.side, settled.fill_price, settled.reason),
        (Side::Buy, 2_500_041, FillReason::Expiry)
    );
    assert!(settled.settlement_approximate);
    assert_eq!(trades[0].gross_pnl, Some((10_020 - 2_500_041) * 65));
    assert_eq!(
        days.last().unwrap().gross_pnl,
        Some((10_020 - 2_500_041) * 65)
    );
    let event = events(&folder)
        .into_iter()
        .find(|event| event.kind == "settlement")
        .unwrap();
    let detail: Value = serde_json::from_str(&event.detail).unwrap();
    assert_eq!(detail["source"], "INDICES_FnO/NIFTY/spot");
    assert_eq!(detail["approximate"], true);
    assert_eq!(detail["exercise_basis"], Value::Null);
}

#[test]
fn a_stock_future_settles_on_the_stock_s_captured_ltp() {
    let bench = Bench::new("expiring");
    let (folder, result) = bench.run(&held(true, "09:15:04"), EXPIRY);
    result.unwrap();
    let (fills, trades, _) = rows(&folder);
    assert_eq!(fills[0].fill_price, 30_020);
    assert_eq!(fills.last().unwrap().fill_price, 20_041);
    assert_eq!(trades[0].gross_pnl, Some((30_020 - 20_041) * 200));
    let event = events(&folder)
        .into_iter()
        .find(|event| event.kind == "settlement")
        .unwrap();
    assert!(event.detail.contains("STOCKS/M&M/spot"), "{}", event.detail);
}

#[test]
fn a_future_held_overnight_keeps_its_contract_and_exits_at_the_next_session() {
    let bench = Bench::new("regular");
    let (folder, result) = bench.run(&held(false, "09:15:04"), NEXT);
    result.unwrap();
    let (fills, trades, days) = rows(&folder);
    assert_eq!(
        fills
            .iter()
            .map(|fill| (
                fill.key.to_string(),
                fill.side,
                fill.fill_price,
                fill.reason
            ))
            .collect::<Vec<_>>()[..2],
        [
            (FUTURE.to_string(), Side::Sell, 10_010, FillReason::Entry),
            (FUTURE.to_string(), Side::Buy, 10_032, FillReason::TimeExit),
        ]
    );
    assert_eq!(trades[0].entry_date, FIRST);
    assert!(trades[0].exit_ts.is_some());
    assert_eq!(trades[0].gross_pnl, Some((10_010 - 10_032) * 65));
    assert_eq!(days.len(), 2);
}

#[test]
fn an_archive_lot_that_differs_from_the_table_is_reported_and_never_preferred() {
    let folder = lot_disagreement_is_reported(Bench::new("regular"));
    let (_, _, days) = rows(&folder);
    assert_eq!(
        days[0].data_source,
        Some(crate::results::daily::DataSource::Archive)
    );
}

#[test]
fn a_store_backed_day_reports_the_archive_lot_as_its_archive_day_does() {
    let mut bench = Bench::new("regular");
    let cache = tempfile::tempdir().unwrap();
    stored(cache.path(), &bench.archive, FIRST);
    bench.store = Some(crate::store::day_source::StoreAccess {
        cache: cache.path().to_path_buf(),
        limit: 64 * 1024 * 1024,
        allow_untrusted: false,
    });
    let folder = lot_disagreement_is_reported(bench);
    let (_, _, days) = rows(&folder);
    assert_eq!(
        days[0].data_source,
        Some(crate::results::daily::DataSource::Store)
    );
}

fn stored(cache: &std::path::Path, archive: &std::path::Path, date: Date) {
    use crate::store::column::Encoding;
    use crate::store::publication::{Build, Expected};
    let build = Build::begin(
        cache,
        archive,
        date,
        "lots",
        crate::store::manifest::tests::LIMIT,
    )
    .unwrap();
    let job = crate::store::transcode::Job {
        build: &build,
        encoding: Encoding {
            capacity: 1024,
            orientation: crate::store::layout::Orientation::SecurityMajor,
            codec: crate::store::codec::Codec::Lz4,
        },
        limit: 64 * 1024 * 1024,
        stop: &|| false,
    };
    let registry = Bench::new("regular").registry;
    crate::store::transcode_day::transcode_day(
        &job,
        &registry,
        1_793_245_600_000,
        Expected::Absent,
    )
    .unwrap();
}

fn lot_disagreement_is_reported(mut bench: Bench) -> TempDir {
    let (folder, result) = bench.run(&document(false, "current"), FIRST);
    result.unwrap();
    assert!(!events(&folder).iter().any(|e| e.kind == "lot_disagreement"));
    for row in &mut bench.lots {
        row.lot_size = 75;
    }
    let (folder, result) = bench.run(&document(false, "current"), FIRST);
    result.unwrap();
    let (fills, _, _) = rows(&folder);
    assert_eq!((fills[0].lot_size, fills[0].quantity), (75, 75));
    let found = events(&folder)
        .into_iter()
        .find(|event| event.kind == "lot_disagreement")
        .unwrap();
    let detail: Value = serde_json::from_str(&found.detail).unwrap();
    assert_eq!(
        (detail["table"].as_i64(), detail["archive"].as_i64()),
        (Some(75), Some(65))
    );
    assert_eq!(detail["row"].as_i64(), Some(101));
    folder
}

#[test]
fn an_option_and_a_future_trade_together_each_on_its_own_source_and_charges() {
    use crate::adjust::view::{Run, Stored, adjust};
    use crate::backtest::support::{Bench as ChainBench, edited, fields};
    use crate::costs::charges::Tables;
    use crate::exchange::Exchange;
    use crate::results::settings::Settings;
    use crate::results::view::StrategyVersion;
    use crate::tables::InstrumentKind;
    let day = date!(2026 - 10 - 26);
    let bench = ChainBench::mixed();
    let document = edited(|doc| {
        doc["legs"][1]["instrument"] = json!({ "type": "future", "slot": "current" });
        doc["legs"][1]["strike"] = Value::Null;
        doc["legs"][1]["action"] = json!("buy");
        doc["legs"][1]["risk"]["stop_loss"] = Value::Null;
        doc["legs"][1]["reentry"] = Value::Null;
        doc["legs"][0]["risk"]["stop_loss"] = Value::Null;
        doc["legs"][0]["reentry"] = Value::Null;
        doc["overall_risk"] = Value::Null;
        doc["parameters"] = json!({});
    });
    let out = bench.simulate(&document, fields(day, day), None);
    let rows: Vec<_> = out
        .fills
        .iter()
        .map(|fill| {
            (
                fill.leg,
                fill.side,
                fill.fill_price,
                fill.quantity,
                fill.reason,
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            (0, Side::Sell, 10_140, 65, FillReason::Entry),
            (1, Side::Buy, 2_510_102, 65, FillReason::Entry),
            (0, Side::Buy, 9_020, 65, FillReason::TimeExit),
            (1, Side::Sell, 2_510_300, 65, FillReason::TimeExit),
        ]
    );
    assert_eq!(out.days[0].dte_nearest, Some(1));
    assert!(out.trades[0].option_type.is_some());
    assert_eq!(out.trades[1].option_type, None);
    let run = Run {
        exchange: Exchange::Nse,
        kind: InstrumentKind::IndexFuture,
        tables: Tables {
            charges: &bench.charges,
            plan: None,
        },
        unverified_rates: false,
        capital_paise: None,
        benchmark_sharpe: None,
        risk_free_rates: Vec::new(),
        strategy: StrategyVersion {
            strategy_id: String::new(),
            version: 1,
        },
        intraday: false,
        books: Books::one(),
        special_days: Default::default(),
        floors: crate::results::floors::SaleFloors::default(),
        session_dte: None,
    };
    let stored = Stored {
        fills: &out.fills,
        trades: &out.trades,
        days: &out.days,
        path: &[],
    };
    let view = adjust(&stored, &Settings::default(), &run);
    assert_eq!(out.days[0].charges, Some(93_810));
    assert_eq!(view.days[0].day.charges, Some(93_810));
}

#[test]
fn an_option_read_by_name_on_a_day_with_no_chain_is_unknown_and_the_future_still_trades() {
    let bench = Bench::new("expiring");
    let mut json = serde_json::to_value(held(false, "09:15:04")).unwrap();
    let (plain, plain_result) = bench.run(&read_only(&json), EXPIRY);
    json["exit_conditions"] = json!([{ "expr": "option(\"atm\", \"CE\").oi < 0", "exit": "all" }]);
    let (watching, watching_result) = bench.run(&read_only(&json), EXPIRY);
    assert_eq!(
        watching_result.unwrap().left_out,
        plain_result.unwrap().left_out
    );
    let keys = |folder| {
        let (fills, _, days) = rows(folder);
        let priced = fills.iter().map(|fill| (fill.ts, fill.fill_price));
        (priced.collect::<Vec<_>>(), days.len())
    };
    let plain = keys(&plain);
    assert!(!plain.0.is_empty());
    assert_eq!(keys(&watching), plain);
}
