use super::tests::{days_of, fills_of, hybrid_fields};
use crate::archive::support::fixtures;
use crate::backtest::hybrid::{HybridRun, Prefer, run_hybrid};
use crate::backtest::input::{AdminRows, Extras, RunError, RunFields, RunInput, RunSummary};
use crate::backtest::ohlc_stock_support::{equity, future, sids, stock_bench};
use crate::backtest::ohlc_support::{OhlcBench, candles, ohlc_fields, on_a_stock};
use crate::backtest::run::run_with;
use crate::backtest::support::{fields, read_only, strategy};
use crate::backtest::walk::SOURCE_FALLBACK;
use crate::candles::names::Timeframe;
use crate::candles::path::PathOrder;
use crate::catalogue::build::{Inputs, Query, build_catalogue};
use crate::catalogue::candles::{CandleInputs, ReadExpiry, stock_candle_catalogue};
use crate::catalogue::object::Catalogue;
use crate::instrument::InstrumentKey;
use crate::results::candles::{CANDLE_FILLS_FILE, CandleFills};
use crate::results::daily::{DailyRow, DataSource};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::json::read_json;
use crate::results::table::read_table;
use crate::scan::support::scanned;
use crate::spec::document::Document;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use tempfile::TempDir;
use time::Date;
use time::macros::date;

pub(super) const CANDLE_DAY: Date = date!(2026 - 10 - 29);
pub(super) const SECOND_DAY: Date = date!(2026 - 10 - 30);

fn stock_archive() -> PathBuf {
    fixtures().join("examples/matrix-runs/regular/stock-only")
}

pub(super) struct StockBench {
    bench: OhlcBench,
    archive: TempDir,
    root: PathBuf,
}

impl StockBench {
    fn over(days: &[Date]) -> Self {
        let archive = tempfile::tempdir().unwrap();
        let stocks = archive.path().join("STOCKS");
        std::fs::create_dir_all(&stocks).unwrap();
        std::fs::create_dir_all(archive.path().join("INDICES")).unwrap();
        for day in days {
            let name = format!("{day}.bin.zst");
            std::fs::copy(
                stock_archive().join("STOCKS").join(&name),
                stocks.join(&name),
            )
            .unwrap();
        }
        let bench = stock_bench();
        Self {
            bench,
            archive,
            root: sids(),
        }
    }

    pub(super) fn holding_on(self, day: Date, bytes: &[u8]) -> Self {
        let stocks = self.archive.path().join("STOCKS");
        std::fs::write(stocks.join(format!("{day}.bin.zst")), bytes).unwrap();
        self
    }

    pub(super) fn damaged(&self, day: Date, damage: impl FnOnce(&Path)) {
        let stocks = self.archive.path().join("STOCKS");
        damage(&stocks.join(format!("{day}.bin.zst")));
    }

    pub(super) fn archived(day: Date) -> Vec<u8> {
        std::fs::read(
            stock_archive()
                .join("STOCKS")
                .join(format!("{day}.bin.zst")),
        )
        .unwrap()
    }

    pub(super) fn on_candles_of(self, root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            ..self
        }
    }

    pub(super) fn both_days() -> Self {
        Self::over(&[CANDLE_DAY, SECOND_DAY])
    }

    pub(super) fn second_day_only() -> Self {
        Self::over(&[SECOND_DAY])
    }

    fn seconds_catalogue(&self, fields: &RunFields) -> Catalogue {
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
        build_catalogue(&inputs, &query(fields), 0)
    }

    fn candle_catalogue(&self, fields: &RunFields) -> Catalogue {
        let bench = &self.bench;
        let inputs = CandleInputs {
            root: &self.root,
            timeframe: Timeframe::MINUTE,
            lot_sizes: &bench.lot_sizes,
            charges: &bench.charges,
            sessions: &bench.sessions,
            expiries: &ReadExpiry,
        };
        stock_candle_catalogue(&inputs, "M&M", &query(fields), 0)
    }

    fn input<'a>(
        &'a self,
        document: &'a Document,
        fields: RunFields,
        (catalogue, folder): (&'a Catalogue, &'a Path),
    ) -> RunInput<'a> {
        let bench = &self.bench;
        RunInput {
            document,
            strategy: strategy(),
            fields,
            brokerage: None,
            archive: self.archive.path(),
            tables: AdminRows {
                sessions: &bench.sessions,
                lot_sizes: &bench.lot_sizes,
                charges: &bench.charges,
                holidays: &bench.holidays,
                ticks: &[],
            },
            catalogue,
            folder,
            store: None,
        }
    }

    pub(super) fn hybrid(
        &self,
        document: &Document,
        range: (Date, Date),
        prefer: Prefer,
    ) -> (TempDir, Result<RunSummary, RunError>) {
        let folder = tempfile::tempdir().unwrap();
        let walking = (document, range, prefer, folder.path());
        let result = self.walked(walking, |input, hybrid, extras| {
            let quiet = AtomicBool::new(false);
            run_hybrid(input, hybrid, extras, &mut |_| {}, &quiet)
        });
        (folder, result)
    }

    pub(super) fn walked<T>(
        &self,
        (document, (from, to), prefer, folder): (&Document, (Date, Date), Prefer, &Path),
        walk: impl FnOnce(&RunInput<'_>, &HybridRun<'_>, &Extras<'_>) -> T,
    ) -> T {
        let fields = hybrid_fields(from, to);
        let seconds = self.seconds_catalogue(&fields);
        let on_candles = self.candle_catalogue(&fields);
        let input = self.input(document, fields, (&seconds, folder));
        let hybrid = HybridRun {
            candles: candles(&self.root, PathOrder::Adverse),
            candle_catalogue: &on_candles,
            prefer,
        };
        let extras = Extras {
            risk_free_rates: &self.bench.rates,
            ..Extras::default()
        };
        walk(&input, &hybrid, &extras)
    }

    pub(super) fn per_second(
        &self,
        document: &Document,
        (from, to): (Date, Date),
    ) -> (TempDir, Result<RunSummary, RunError>) {
        let folder = tempfile::tempdir().unwrap();
        let fields = fields(from, to);
        let catalogue = self.seconds_catalogue(&fields);
        let input = self.input(document, fields, (&catalogue, folder.path()));
        let quiet = AtomicBool::new(false);
        let result = run_with(&input, &Extras::default(), &mut |_| {}, &quiet);
        (folder, result)
    }

    fn on_candles(
        &self,
        document: &Document,
        day: Date,
    ) -> (TempDir, Result<RunSummary, RunError>) {
        self.on_candles_over(document, (day, day))
    }

    pub(super) fn on_candles_over(
        &self,
        document: &Document,
        (from, to): (Date, Date),
    ) -> (TempDir, Result<RunSummary, RunError>) {
        let fields = ohlc_fields(from, to);
        let catalogue = self.candle_catalogue(&fields);
        let run = candles(&self.root, PathOrder::Adverse);
        self.bench
            .run_with_catalogue(document, fields, &run, &catalogue)
    }
}

fn query(fields: &RunFields) -> Query {
    Query {
        from: Some(fields.date_from),
        to: Some(fields.date_to),
        include_untrusted_days: false,
    }
}

pub(super) fn opening_at_0915() -> Value {
    let mut json = on_a_stock("M&M", json!([future(), equity()]));
    json["timing"] = json!({
        "entry": { "at": "09:15:00" },
        "exit_time": "09:17:00",
        "no_reentry_after": "09:17:00"
    });
    json
}

fn held_overnight() -> Value {
    let mut json = opening_at_0915();
    json["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:15:02" });
    json["timing"]["exit_time"] = Value::Null;
    json["timing"]["no_reentry_after"] = Value::Null;
    json["filters"]["weekdays"] = json!(["thu"]);
    json
}

pub(super) fn sources(folder: &Path) -> Vec<(Date, Option<DataSource>)> {
    days_of(folder)
        .iter()
        .map(|day: &DailyRow| (day.date, day.data_source))
        .collect()
}

fn on_day(fills: &[Fill], date: Date) -> Vec<Fill> {
    fills
        .iter()
        .filter(|fill| fill.date == date)
        .cloned()
        .collect()
}

pub(super) fn walked() -> [(Date, Option<DataSource>); 2] {
    [
        (CANDLE_DAY, Some(DataSource::Candles)),
        (SECOND_DAY, Some(DataSource::Archive)),
    ]
}

#[test]
fn a_stock_hybrid_run_equals_the_candle_run_on_its_candle_day_and_the_per_second_run_on_its_archive_day()
 {
    let bench = StockBench::both_days();
    let document = read_only(&opening_at_0915());
    let (folder, result) = bench.hybrid(&document, (CANDLE_DAY, SECOND_DAY), Prefer::Minutes);
    let summary = result.unwrap();
    assert_eq!(summary.days_total, 2);
    assert_eq!(sources(folder.path()), walked());
    let (minutes, ran) = bench.on_candles(&document, CANDLE_DAY);
    ran.unwrap();
    let (seconds, ran) = bench.per_second(&document, (SECOND_DAY, SECOND_DAY));
    ran.unwrap();
    let days = days_of(folder.path());
    assert_eq!(days[..1], days_of(minutes.path())[..]);
    assert_eq!(days[1..], days_of(seconds.path())[..]);
    let fills = fills_of(folder.path());
    let candle_fills = fills_of(minutes.path());
    let second_fills = fills_of(seconds.path());
    assert_eq!(candle_fills.len(), 4);
    assert_eq!(second_fills.len(), 2);
    assert_eq!(on_day(&fills, CANDLE_DAY), candle_fills);
    assert_eq!(on_day(&fills, SECOND_DAY), second_fills);
    let label = "Hybrid, minutes first (PRJ-17): 1 days on FYERS candles, 1 days per second from the archive where the candles hold no day (ENG-12); each day names its source";
    assert!(
        summary.metrics.labels.iter().any(|found| found == label),
        "{:?}",
        summary.metrics.labels
    );
}

#[test]
fn a_stock_position_opened_on_candles_exits_at_the_archive_s_price_the_next_day() {
    let bench = StockBench::both_days();
    let document = read_only(&held_overnight());
    let (folder, result) = bench.hybrid(&document, (CANDLE_DAY, SECOND_DAY), Prefer::Minutes);
    result.unwrap();
    assert_eq!(sources(folder.path()), walked());
    let fills = fills_of(folder.path());
    let (minutes, ran) = bench.on_candles(&document, CANDLE_DAY);
    ran.unwrap();
    let (seconds, ran) = bench.per_second(&document, (CANDLE_DAY, SECOND_DAY));
    ran.unwrap();
    let entries = fills_of(minutes.path());
    let exits = on_day(&fills_of(seconds.path()), SECOND_DAY);
    assert_eq!(entries.len(), 2);
    assert_eq!(exits.len(), 2);
    assert!(entries.iter().all(|fill| fill.opens));
    assert!(exits.iter().all(|fill| !fill.opens));
    let carried: Vec<Fill> = entries.into_iter().chain(exits).collect();
    assert_eq!(fills, carried);
    let held: Vec<InstrumentKey> = fills.iter().take(2).map(|fill| fill.key).collect();
    let closed: Vec<InstrumentKey> = fills.iter().skip(2).map(|fill| fill.key).collect();
    assert_eq!(held, closed);
    let stored: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let opened: Vec<u32> = on_day(&stored, CANDLE_DAY)
        .iter()
        .map(|fill| fill.fill_id)
        .collect();
    let candles: CandleFills = read_json(&folder.path().join(CANDLE_FILLS_FILE)).unwrap();
    let candled: Vec<u32> = candles.fills.iter().map(|fill| fill.fill_id).collect();
    assert_eq!(candled, opened);
}

#[test]
fn a_stock_strategy_filtered_out_on_the_candle_day_enters_on_the_archive_s_next_day() {
    let bench = StockBench::both_days();
    let mut json = held_overnight();
    json["filters"]["weekdays"] = json!(["fri"]);
    let document = read_only(&json);
    let entries = |from: Date, prefer: Prefer| {
        let (folder, result) = bench.hybrid(&document, (from, SECOND_DAY), prefer);
        result.unwrap();
        fills_of(folder.path())
    };
    let alone = entries(SECOND_DAY, Prefer::Seconds);
    assert_eq!(alone.len(), 2);
    assert!(alone.iter().all(|fill| fill.opens));
    for prefer in Prefer::ALL {
        assert_eq!(entries(CANDLE_DAY, prefer), alone, "{prefer:?}");
    }
}

#[test]
fn a_seconds_first_stock_run_takes_candles_only_where_the_archive_holds_no_stocks_day() {
    let bench = StockBench::second_day_only();
    let document = read_only(&opening_at_0915());
    let (folder, result) = bench.hybrid(&document, (CANDLE_DAY, SECOND_DAY), Prefer::Seconds);
    result.unwrap();
    assert_eq!(sources(folder.path()), walked());
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    let fell_back: Vec<(Date, String)> = events
        .iter()
        .filter(|event| event.kind == SOURCE_FALLBACK)
        .map(|event| (event.date, event.detail.clone()))
        .collect();
    assert_eq!(fell_back.len(), 1, "{fell_back:?}");
    assert_eq!(fell_back[0].0, CANDLE_DAY);
    assert!(
        fell_back[0]
            .1
            .contains("the archive holds no day 2026-10-29"),
        "{}",
        fell_back[0].1
    );
    let both = StockBench::both_days();
    let (folder, result) = both.hybrid(&document, (CANDLE_DAY, SECOND_DAY), Prefer::Seconds);
    result.unwrap();
    let every_second = [
        (CANDLE_DAY, Some(DataSource::Archive)),
        (SECOND_DAY, Some(DataSource::Archive)),
    ];
    assert_eq!(sources(folder.path()), every_second);
}
