use crate::archive::support::fixtures;
use crate::backtest::candle::CandleRun;
use crate::backtest::candle_trials::run_trials_hybrid;
use crate::backtest::hybrid::{HybridRun, Prefer, refused_in_hybrid, run_hybrid};
use crate::backtest::input::{
    AdminRows, Extras, FillModel, RunError, RunFields, RunInput, RunSummary,
};
use crate::backtest::ohlc_support::{
    FRIDAY, MONDAY, OhlcBench, candles, entering_on, leg, ohlc_fields, on_a_stock, put_credit,
    run_week,
};
use crate::backtest::support::{Bench, fields, read_only, strategy};
use crate::backtest::trials::Trial;
use crate::calendar::days::index_days;
use crate::candles::path::PathOrder;
use crate::catalogue::build::{Inputs, Query, build_catalogue};
use crate::catalogue::object::Catalogue;
use crate::registry::candles::register_candles;
use crate::registry::register::register_archive;
use crate::registry::table::Registry;
use crate::registry::writer::RegistryWriter;
use crate::results::daily::{DAILY_FILE, DailyRow, DataSource};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, FillReason};
use crate::results::table::read_table;
use crate::results::trades::{TRADES_FILE, Trade};
use crate::spec::document::Document;
use crate::spec::series::{BarTimeframe, DataMode};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use tempfile::TempDir;
use time::Date;
use time::macros::date;

pub(super) const FIRST_SECOND_DAY: Date = date!(2026 - 10 - 19);
pub(super) const LAST_SECOND_DAY: Date = date!(2026 - 10 - 28);

pub(super) struct HybridBench {
    candles: OhlcBench,
    archive: PathBuf,
    root: PathBuf,
    registry: Registry,
    _registry: TempDir,
}

impl HybridBench {
    pub(super) fn new() -> Self {
        Self::over(run_week())
    }

    pub(super) fn over(root: PathBuf) -> Self {
        let archive = fixtures().join("examples");
        let folder = tempfile::tempdir().unwrap();
        let mut writer = RegistryWriter::open(folder.path()).unwrap();
        register_archive(&archive, &mut writer).unwrap();
        register_candles(&root, &mut writer).unwrap();
        let registry = writer.registry().clone();
        let mut candles = OhlcBench::new();
        candles.archive = archive.clone();
        candles.registry = registry.clone();
        Self {
            candles,
            archive,
            root,
            registry,
            _registry: folder,
        }
    }

    fn seconds_catalogue(&self, fields: &RunFields) -> Catalogue {
        let days = index_days(&self.archive).unwrap();
        let bench = &self.candles;
        let inputs = Inputs {
            days: &days,
            registry: &self.registry,
            lot_sizes: &bench.lot_sizes,
            charges: &bench.charges,
            sessions: &bench.sessions,
        };
        let query = Query {
            from: Some(fields.date_from),
            to: Some(fields.date_to),
            include_untrusted_days: false,
        };
        build_catalogue(&inputs, &query, 0)
    }

    pub(super) fn run(
        &self,
        document: &Document,
        fields: RunFields,
    ) -> (TempDir, Result<RunSummary, RunError>) {
        self.run_first(document, fields, Prefer::Seconds)
    }

    pub(super) fn run_first(
        &self,
        document: &Document,
        fields: RunFields,
        prefer: Prefer,
    ) -> (TempDir, Result<RunSummary, RunError>) {
        let folder = tempfile::tempdir().unwrap();
        let walking = (document, fields, prefer, folder.path());
        let result = self.walked(walking, None, |input, hybrid, extras| {
            run_hybrid(input, hybrid, extras, &mut |_| {}, &AtomicBool::new(false))
        });
        (folder, result)
    }

    pub(super) fn trials(
        &self,
        (document, fields, prefer): (&Document, RunFields, Prefer),
        trials: &[Trial<'_>],
        embargo: Option<usize>,
    ) -> (Vec<(usize, u32)>, Result<(), RunError>) {
        let scratch = tempfile::tempdir().unwrap();
        let mut seen = Vec::new();
        let walking = (document, fields, prefer, scratch.path());
        let result = self.walked(walking, embargo, |input, hybrid, extras| {
            let mut done = |index: usize, summary: &RunSummary| {
                seen.push((index, summary.days_total));
            };
            let quiet = AtomicBool::new(false);
            run_trials_hybrid(
                input,
                hybrid,
                extras,
                trials,
                &mut |_| {},
                &mut done,
                &quiet,
            )
        });
        (seen, result)
    }

    fn walked<T>(
        &self,
        (document, fields, prefer, folder): (&Document, RunFields, Prefer, &Path),
        embargo: Option<usize>,
        walk: impl FnOnce(&RunInput<'_>, &HybridRun<'_>, &Extras<'_>) -> T,
    ) -> T {
        let seconds = self.seconds_catalogue(&fields);
        let on_candles = self.candles.catalogue(&self.root, &fields);
        let bench = &self.candles;
        let input = RunInput {
            document,
            strategy: strategy(),
            fields,
            brokerage: None,
            archive: &self.archive,
            registry: &self.registry,
            tables: AdminRows {
                sessions: &bench.sessions,
                lot_sizes: &bench.lot_sizes,
                charges: &bench.charges,
                holidays: &bench.holidays,
            },
            catalogue: &seconds,
            folder,
            store: None,
        };
        let hybrid = HybridRun {
            candles: self.candles_run(),
            candle_catalogue: &on_candles,
            prefer,
        };
        let extras = Extras {
            risk_free_rates: &bench.rates,
            embargo,
            ..Extras::default()
        };
        walk(&input, &hybrid, &extras)
    }

    fn candles_run(&self) -> CandleRun<'_> {
        candles(&self.root, PathOrder::Colour)
    }

    fn per_second(&self, document: &Document) -> (TempDir, Result<RunSummary, RunError>) {
        self.per_second_over(document)
    }

    pub(super) fn per_second_over(
        &self,
        document: &Document,
    ) -> (TempDir, Result<RunSummary, RunError>) {
        let mut bench = Bench::examples();
        bench.plan = false;
        bench.registry = self.registry.clone();
        bench.run(document, fields(FIRST_SECOND_DAY, LAST_SECOND_DAY))
    }

    fn ohlc(&self, document: &Document) -> (TempDir, Result<RunSummary, RunError>) {
        self.ohlc_over(document, (MONDAY, FRIDAY))
    }

    pub(super) fn ohlc_over(
        &self,
        document: &Document,
        (from, to): (Date, Date),
    ) -> (TempDir, Result<RunSummary, RunError>) {
        let run = self.candles_run();
        self.candles.run(document, ohlc_fields(from, to), &run)
    }
}

pub(super) fn hybrid_fields(from: Date, to: Date) -> RunFields {
    RunFields {
        data_mode: DataMode::Hybrid,
        bar_timeframe: Some(BarTimeframe::M1),
        fill_model: FillModel::NextTouch,
        ..fields(from, to)
    }
}

pub(super) fn days_of(folder: &Path) -> Vec<DailyRow> {
    read_table(&folder.join(DAILY_FILE)).unwrap()
}

pub(super) fn fills_of(folder: &Path) -> Vec<Fill> {
    read_table::<Fill>(&folder.join(FILLS_FILE))
        .unwrap()
        .into_iter()
        .map(|fill| Fill { fill_id: 0, ..fill })
        .collect()
}

fn on(days: &[DailyRow], range: (Date, Date)) -> Vec<DailyRow> {
    days.iter()
        .filter(|day| (range.0..=range.1).contains(&day.date))
        .cloned()
        .collect()
}

fn fills_on(fills: &[Fill], range: (Date, Date)) -> Vec<Fill> {
    fills
        .iter()
        .filter(|fill| (range.0..=range.1).contains(&fill.date))
        .cloned()
        .collect()
}

#[test]
fn a_hybrid_run_equals_the_ohlc_run_on_candle_days_and_the_per_second_run_on_archive_days() {
    let bench = HybridBench::new();
    let document = read_only(&put_credit());
    let (folder, result) = bench.run(&document, hybrid_fields(MONDAY, LAST_SECOND_DAY));
    let summary = result.unwrap();
    let (ohlc, ohlc_result) = bench.ohlc(&document);
    ohlc_result.unwrap();
    let (seconds, seconds_result) = bench.per_second(&document);
    seconds_result.unwrap();
    let days = days_of(folder.path());
    let fills = fills_of(folder.path());
    let week = (MONDAY, FRIDAY);
    let later = (FIRST_SECOND_DAY, LAST_SECOND_DAY);
    assert_eq!(on(&days, week), days_of(ohlc.path()));
    assert_eq!(on(&days, later), days_of(seconds.path()));
    assert_eq!(fills_on(&fills, week), fills_of(ohlc.path()));
    assert_eq!(fills_on(&fills, later), fills_of(seconds.path()));
    assert_eq!(days.len(), on(&days, week).len() + on(&days, later).len());
    assert_eq!(summary.days_total as usize, days.len());
    let label = "Hybrid: 7 days per second from the archive, 5 days on FYERS candles where the archive holds no day (ENG-12); each day names its source";
    assert!(summary.metrics.labels.iter().any(|found| found == label));
}

#[test]
fn each_day_of_a_hybrid_run_names_its_source() {
    let bench = HybridBench::new();
    let document = read_only(&put_credit());
    let (folder, result) = bench.run(&document, hybrid_fields(MONDAY, LAST_SECOND_DAY));
    result.unwrap();
    let sources: Vec<(Date, Option<DataSource>)> = days_of(folder.path())
        .iter()
        .map(|day| (day.date, day.data_source))
        .collect();
    assert!(sources.len() > 5);
    for (date, source) in sources {
        let expected = match date < FIRST_SECOND_DAY {
            true => DataSource::Candles,
            false => DataSource::Archive,
        };
        assert_eq!(source, Some(expected), "{date}");
    }
}

#[test]
fn a_position_open_on_the_last_candle_day_carries_into_the_first_per_second_day() {
    let bench = HybridBench::new();
    let mut json = put_credit();
    json["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:16:00" });
    json["timing"]["exit_time"] = Value::Null;
    json["timing"]["no_reentry_after"] = Value::Null;
    json["overall_risk"] = Value::Null;
    json["filters"]["weekdays"] = json!(["fri"]);
    let document = read_only(&json);
    let (folder, result) = bench.run(&document, hybrid_fields(FRIDAY, FIRST_SECOND_DAY));
    result.unwrap();
    let fills = fills_of(folder.path());
    let opened: Vec<Date> = fills.iter().map(|fill| fill.date).collect();
    assert_eq!(opened, [FRIDAY, FRIDAY]);
    assert!(fills.iter().all(|fill| fill.opens));
    let days = days_of(folder.path());
    let sources: Vec<(Date, Option<DataSource>)> =
        days.iter().map(|day| (day.date, day.data_source)).collect();
    assert_eq!(
        sources,
        [
            (FRIDAY, Some(DataSource::Candles)),
            (FIRST_SECOND_DAY, Some(DataSource::Archive)),
        ]
    );
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    let missed: Vec<(Date, Option<u32>, String)> = events
        .iter()
        .filter(|event| event.kind == "expiry_session_missing")
        .map(|event| (event.date, event.security_id, event.detail.clone()))
        .collect();
    let held: Vec<Option<u32>> = fills.iter().map(|fill| Some(fill.security_id)).collect();
    assert_eq!(missed.len(), 2);
    for (date, security, detail) in &missed {
        assert_eq!(*date, FIRST_SECOND_DAY);
        assert!(held.contains(security));
        assert!(detail.contains("2026-08-04"), "{detail}");
    }
    let trades: Vec<Trade> = read_table(&folder.path().join(TRADES_FILE)).unwrap();
    let ended: Vec<(Date, FillReason, Option<i64>)> = trades
        .iter()
        .map(|trade| (trade.entry_date, trade.exit_reason, trade.exit_price))
        .collect();
    assert_eq!(ended, [(FRIDAY, FillReason::Expiry, None); 2]);
}

#[test]
fn a_hybrid_run_takes_an_expression_of_the_present_sample() {
    let document = read_only(&entering_on("spot > 0"));
    assert_eq!(refused_in_hybrid(&document), None);
}

#[test]
fn a_hybrid_run_refuses_a_stock_strategy_by_name() {
    let equity = leg("eq", json!({ "type": "equity" }), "buy", Value::Null);
    let document = read_only(&on_a_stock("RELIANCE", json!([equity])));
    let refusal = refused_in_hybrid(&document).unwrap();
    assert!(refusal.contains("RELIANCE"), "{refusal}");
}

#[test]
fn a_hybrid_run_fills_its_per_second_days_by_its_own_fill_model_and_refuses_next_bar_open() {
    let bench = HybridBench::new();
    let document = read_only(&put_credit());
    let fields = RunFields {
        fill_model: FillModel::NextBarOpen,
        ..hybrid_fields(MONDAY, LAST_SECOND_DAY)
    };
    let (_, result) = bench.run(&document, fields);
    assert!(
        matches!(result, Err(RunError::Unsupported(_))),
        "{result:?}"
    );
}
