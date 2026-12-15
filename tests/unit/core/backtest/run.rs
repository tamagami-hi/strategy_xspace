use super::*;
use crate::backtest::input::{FillModel, LeftOut, RunFields};
use crate::backtest::record::RunRecord;
use crate::backtest::support::{
    Bench, edited, fields, files_in, opening_at_strike, opening_second, strategy,
};
use crate::costs::support::seeded_charges;
use crate::exchange::Exchange;
use crate::metrics::report::{METRICS_FILE, Metrics};
use crate::results::daily::{DAILY_FILE, DailyRow, DayStatus};
use crate::results::equity::{EQUITY_FILE, EquityPoint};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::json::read_json;
use crate::results::table::read_table;
use crate::results::trades::{TRADES_FILE, Trade};
use crate::results::view::{ViewDay, ViewRecord};
use crate::spec::series::{BarTimeframe, DataMode};
use crate::tables::{ChargeComponent, InstrumentKind};
use serde_json::Value;
use std::path::Path;
use time::macros::date;

const ALL_FILES: [&str; 17] = [
    "analysis/base/view/daily.parquet",
    "analysis/base/view/fill_ticks.json",
    "analysis/base/view/metrics.json",
    "analysis/base/view/positions.parquet",
    "analysis/base/view/trades.parquet",
    "analysis/base/view/view.json",
    "brokerage_orders.json",
    "daily.parquet",
    "entry_iv.parquet",
    "equity.parquet",
    "events.parquet",
    "fills.parquet",
    "metrics.json",
    "path.parquet",
    "run.json",
    "sale_floors.json",
    "trades.parquet",
];

fn codes(error: &RunError) -> Vec<(String, String)> {
    match error {
        RunError::Invalid(issues) => issues
            .iter()
            .map(|issue| (issue.code.to_string(), issue.path.clone()))
            .collect(),
        RunError::NotBacktestable(reasons) => reasons
            .iter()
            .map(|reason| {
                (
                    reason.code.to_string(),
                    reason.instrument.unwrap_or("").to_string(),
                )
            })
            .collect(),
        other => vec![(other.to_string(), String::new())],
    }
}

fn refused(
    bench: &Bench,
    document: &crate::spec::document::Document,
    fields: RunFields,
) -> RunError {
    let (folder, result) = bench.run(document, fields);
    assert_eq!(files_in(folder.path()), Vec::<String>::new());
    match result {
        Ok(summary) => panic!("the run was not refused: {summary:?}"),
        Err(error) => error,
    }
}

fn view_dir(folder: &Path) -> std::path::PathBuf {
    folder.join("analysis").join("base").join("view")
}

#[test]
fn a_run_writes_its_files_and_each_reads_back_with_ssp_schema_1() {
    let bench = Bench::archive();
    let document = opening_second("NIFTY");
    let (folder, summary) = bench.run(
        &document,
        fields(date!(2026 - 10 - 29), date!(2026 - 10 - 29)),
    );
    let summary = summary.unwrap();
    assert_eq!(files_in(folder.path()), ALL_FILES);
    let at = |name: &str| folder.path().join(name);
    let fills: Vec<Fill> = read_table(&at(FILLS_FILE)).unwrap();
    let trades: Vec<Trade> = read_table(&at(TRADES_FILE)).unwrap();
    let days: Vec<DailyRow> = read_table(&at(DAILY_FILE)).unwrap();
    let equity: Vec<EquityPoint> = read_table(&at(EQUITY_FILE)).unwrap();
    let events: Vec<Event> = read_table(&at(EVENTS_FILE)).unwrap();
    assert_eq!((fills.len(), trades.len(), days.len()), (4, 2, 1));
    let floors = crate::results::floors::SaleFloors::read(folder.path()).unwrap();
    let ruled = crate::results::floors::FillFloor {
        tick_paise: 5,
        source: crate::costs::ticks::TickSource::NseRule,
    };
    let every = fills.iter().map(|fill| (fill.fill_id, ruled)).collect();
    assert_eq!(floors.floors, every);
    let ticks: crate::results::view::FillTicks =
        read_json(&view_dir(folder.path()).join("fill_ticks.json")).unwrap();
    let five = fills.iter().map(|fill| (fill.fill_id, 5)).collect();
    assert_eq!(ticks.ticks, five);
    assert_eq!(days[0].status, DayStatus::Traded);
    assert_eq!(
        equity.first().map(|point| point.ts),
        Some(1_793_245_500_000)
    );
    assert_eq!(equity.last().map(|point| point.ts), Some(1_793_245_502_000));
    assert_eq!(
        events.iter().filter(|event| event.kind == "order").count(),
        4
    );
    let record: RunRecord = read_json(&at("run.json")).unwrap();
    assert_eq!(record.strategy, *strategy());
    assert_eq!(
        (record.underlying.as_str(), record.exchange.as_str()),
        ("NIFTY", "NSE")
    );
    assert_eq!(
        (record.data_mode.as_str(), record.fill_model.as_str()),
        ("per_second", "next_touch")
    );
    assert_eq!((record.days_total, record.days_traded), (1, 1));
    assert_eq!(record.document["underlying"]["name"], Value::from("NIFTY"));
    assert_eq!(
        record.document["legs"][0]["risk"]["stop_loss"]["value"],
        Value::from(25)
    );
    assert_eq!(record.rows, summary.rows);
    let metrics: Metrics = read_json(&at(METRICS_FILE)).unwrap();
    assert_eq!(metrics, summary.metrics);
    let copied: Metrics = read_json(&view_dir(folder.path()).join(METRICS_FILE)).unwrap();
    assert_eq!(copied, summary.metrics);
    let view: ViewRecord = read_json(&view_dir(folder.path()).join("view.json")).unwrap();
    assert_eq!(view.strategy, *strategy());
    assert_eq!(view.settings.slippage_pct_ppb, Some(5_000_000));
    assert_eq!(view.settings.dte, Some(vec![0, 1, 2, 3, 4, 5, 6]));
    assert_eq!((view.kept_days, view.gap_days), (1, 0));
    let view_days: Vec<ViewDay> = read_table(&view_dir(folder.path()).join(DAILY_FILE)).unwrap();
    assert_eq!(view_days.len(), 1);
    assert!(view_days[0].kept);
}

#[test]
fn the_same_inputs_give_byte_identical_files() {
    let bench = Bench::archive();
    let document = opening_second("NIFTY");
    let range = fields(date!(2026 - 08 - 27), date!(2026 - 10 - 29));
    let (first, _) = bench.run(&document, range);
    let (second, _) = bench.run(&document, range);
    assert_eq!(files_in(first.path()), ALL_FILES);
    for name in ALL_FILES {
        let bytes = |folder: &Path| std::fs::read(folder.join(name)).unwrap();
        assert_eq!(bytes(first.path()), bytes(second.path()), "{name}");
    }
}

#[test]
fn a_run_its_document_does_not_fit_is_refused_with_its_codes_and_writes_nothing() {
    let bench = Bench::archive();
    let document = opening_second("NIFTY");
    let mut timed = fields(date!(2026 - 10 - 29), date!(2026 - 10 - 29));
    timed.bar_timeframe = Some(BarTimeframe::M5);
    let error = refused(&bench, &document, timed);
    assert_eq!(
        codes(&error),
        [("E_BAR_TIMEFRAME".to_string(), "/bar_timeframe".to_string())]
    );
    let mut untimed = fields(date!(2026 - 10 - 29), date!(2026 - 10 - 29));
    untimed.data_mode = DataMode::Ohlc;
    let error = refused(&bench, &document, untimed);
    assert_eq!(
        codes(&error),
        [("E_BAR_TIMEFRAME".to_string(), "/bar_timeframe".to_string())]
    );
    let late = edited(|json| {
        json["timing"]["entry"]["at"] = Value::from("15:20:00");
    });
    let error = refused(
        &bench,
        &late,
        fields(date!(2026 - 10 - 29), date!(2026 - 10 - 29)),
    );
    assert_eq!(
        codes(&error),
        [("E_TIME_ORDER".to_string(), "/timing/entry/at".to_string())]
    );
}

#[test]
fn ohlc_and_hybrid_runs_and_the_next_bar_open_model_are_unsupported() {
    let bench = Bench::archive();
    let document = opening_second("NIFTY");
    for (mode, timeframe) in [
        (DataMode::Ohlc, BarTimeframe::M5),
        (DataMode::Hybrid, BarTimeframe::M1),
    ] {
        let mut asked = fields(date!(2026 - 10 - 29), date!(2026 - 10 - 29));
        (asked.data_mode, asked.bar_timeframe) = (mode, Some(timeframe));
        let error = refused(&bench, &document, asked);
        assert!(
            matches!(&error, RunError::Unsupported(message) if message.contains("BAR-4")),
            "{error}"
        );
    }
    let mut asked = fields(date!(2026 - 10 - 29), date!(2026 - 10 - 29));
    asked.fill_model = FillModel::NextBarOpen;
    let error = refused(&bench, &document, asked);
    assert!(
        matches!(&error, RunError::Unsupported(message) if message.contains("next_bar_open")),
        "{error}"
    );
}

#[test]
fn a_catalogue_built_for_another_range_or_another_choice_of_untrusted_days_is_refused() {
    let bench = Bench::archive();
    let document = opening_second("NIFTY");
    let asked = fields(date!(2026 - 10 - 29), date!(2026 - 10 - 29));
    for built_for in [
        fields(date!(2026 - 09 - 01), date!(2026 - 10 - 29)),
        RunFields {
            include_untrusted_days: true,
            ..asked
        },
    ] {
        let catalogue = bench.catalogue(&built_for);
        let folder = tempfile::tempdir().unwrap();
        let input = bench.input(&document, asked, &catalogue, folder.path());
        let result = run(&input, &mut |_| {}, &AtomicBool::new(false));
        assert!(
            matches!(result, Err(RunError::CatalogueRange { .. })),
            "{result:?}"
        );
        assert_eq!(files_in(folder.path()), Vec::<String>::new());
    }
}

#[test]
fn a_range_the_catalogue_cannot_back_is_refused_with_its_reasons_and_writes_nothing() {
    let mut bench = Bench::archive();
    let nifty = opening_second("NIFTY");
    let schema_1 = fields(date!(2026 - 08 - 27), date!(2026 - 08 - 27));
    let error = refused(&bench, &nifty, schema_1);
    assert_eq!(
        codes(&error),
        [("no_trusted_days".to_string(), "options".to_string())]
    );
    let empty = fields(date!(2026 - 10 - 01), date!(2026 - 10 - 02));
    let error = refused(&bench, &nifty, empty);
    assert_eq!(
        codes(&error),
        [("no_days".to_string(), "options".to_string())]
    );
    let nse_txn = (
        Exchange::Nse,
        InstrumentKind::IndexOption,
        ChargeComponent::ExchangeTxn,
    );
    for row in &mut bench.charges {
        if (row.exchange, row.instrument_kind, row.component) == nse_txn {
            row.effective_from = date!(2027 - 01 - 01);
        }
    }
    let error = refused(
        &bench,
        &nifty,
        fields(date!(2026 - 10 - 29), date!(2026 - 10 - 29)),
    );
    assert_eq!(
        codes(&error),
        [("no_charge_rate".to_string(), "options".to_string())]
    );
    bench.charges = seeded_charges().to_vec();
    bench.lot_sizes.retain(|row| row.underlying != "SENSEX");
    let error = refused(
        &bench,
        &opening_second("SENSEX"),
        fields(date!(2026 - 10 - 29), date!(2026 - 10 - 29)),
    );
    assert_eq!(
        codes(&error),
        [("no_lot_size".to_string(), "options".to_string())]
    );
    bench.sessions.clear();
    let error = refused(
        &bench,
        &nifty,
        fields(date!(2026 - 10 - 29), date!(2026 - 10 - 29)),
    );
    assert_eq!(
        codes(&error),
        [("no_session".to_string(), "options".to_string())]
    );
}

#[test]
fn schema_1_days_are_left_out_unless_asked_for_and_a_day_without_its_file_is_no_data() {
    let bench = Bench::archive();
    let range = fields(date!(2026 - 08 - 27), date!(2026 - 09 - 01));
    let (folder, summary) = bench.run(&opening_second("NIFTY"), range);
    let summary = summary.unwrap();
    assert_eq!((summary.days_total, summary.days_traded), (3, 1));
    let untrusted = |date| {
        LeftOut::new(
            date,
            DayStatus::AxisUntrusted,
            "a schema-1 day's strike axis is untrusted (row 28)",
        )
    };
    assert_eq!(
        summary.left_out,
        [
            untrusted(date!(2026 - 08 - 27)),
            untrusted(date!(2026 - 08 - 31))
        ]
    );
    let days: Vec<DailyRow> = read_table(&folder.path().join(DAILY_FILE)).unwrap();
    let statuses: Vec<DayStatus> = days.iter().map(|day| day.status).collect();
    assert_eq!(
        statuses,
        [
            DayStatus::AxisUntrusted,
            DayStatus::AxisUntrusted,
            DayStatus::Traded
        ]
    );
    assert_eq!((days[0].net_pnl, days[0].data_source), (None, None));
    let asked = RunFields {
        include_untrusted_days: true,
        ..range
    };
    let (_, summary) = bench.run(&opening_second("NIFTY"), asked);
    let summary = summary.unwrap();
    assert_eq!((summary.days_total, summary.days_traded), (3, 3));
    assert_eq!(summary.left_out, []);
    let (_, summary) = bench.run(&opening_at_strike("BANKNIFTY", 5_470_000), range);
    let summary = summary.unwrap();
    let missing = |date| {
        LeftOut::new(
            date,
            DayStatus::NoData,
            "INDICES/BANKNIFTY has no file for the day",
        )
    };
    assert_eq!(
        summary.left_out,
        [
            missing(date!(2026 - 08 - 27)),
            missing(date!(2026 - 08 - 31))
        ]
    );
    assert_eq!((summary.days_total, summary.days_traded), (3, 1));
}

#[test]
fn progress_counts_the_days_done_and_a_set_stop_ends_the_run() {
    let bench = Bench::archive();
    let document = opening_second("NIFTY");
    let range = fields(date!(2026 - 08 - 27), date!(2026 - 09 - 01));
    let catalogue = bench.catalogue(&range);
    let folder = tempfile::tempdir().unwrap();
    let input = bench.input(&document, range, &catalogue, folder.path());
    let mut seen = Vec::new();
    run(
        &input,
        &mut |progress| seen.push(*progress),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(
        seen.first().copied(),
        Some(Progress {
            days_done: 1,
            days_total: 3,
            pnl_paise: Some(0)
        })
    );
    assert!(
        seen.windows(2)
            .all(|pair| pair[0].days_done < pair[1].days_done)
    );
    let stopped = tempfile::tempdir().unwrap();
    let input = bench.input(&document, range, &catalogue, stopped.path());
    let result = run(&input, &mut |_| {}, &AtomicBool::new(true));
    assert!(matches!(result, Err(RunError::Stopped)), "{result:?}");
}
