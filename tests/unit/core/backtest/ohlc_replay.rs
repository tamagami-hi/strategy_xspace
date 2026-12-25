#[path = "golden_candle_replay.rs"]
mod golden_candle_replay;
#[path = "ohlc_replay_unpriced.rs"]
mod unpriced;
use crate::archive::chain::columns::{Column, PriceField};
use crate::archive::layout::Underlying;
use crate::archive::source::opens::take;
use crate::backtest::candle::CandleRun;
use crate::backtest::candle_replay::{MinuteAsk, MinuteDay, minute_day};
use crate::backtest::daily::seed_day;
use crate::backtest::day::{DayOutcome, DayRun, DaySetup, Start};
use crate::backtest::input::{AdminRows, FillModel, RunError, RunFields};
use crate::backtest::ohlc_support::{
    MONDAY, OhlcBench, THURSDAY, WEDNESDAY, candles, entering_on, ohlc_fields, put_credit,
    run_week, spiked,
};
use crate::backtest::support::read_only;
use crate::backtest::vix::VixDay;
use crate::calendar::market::sessions_before;
use crate::candles::path::PathOrder;
use crate::candles::replay_day::CandleReplayDay;
use crate::candles::support::candle_fixtures;
use crate::candles::support::copied;
use crate::exchange::Exchange;
use crate::results::daily::{DAILY_FILE, DailyRow};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::spec::expressions::{ExpressionDay, Expressions};
use crate::spec::series::{BarTimeframe, DataMode};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use time::Date;

pub(super) type Ran = (Vec<Fill>, Vec<Event>, Vec<DailyRow>);

fn ask<'a>(
    bench: &'a OhlcBench,
    document: &'a Document,
    candles: CandleRun<'a>,
    date: Date,
) -> MinuteAsk<'a> {
    MinuteAsk {
        document,
        candles,
        bar: Some(BarTimeframe::M1),
        fill: (FillModel::NextBarOpen, None),
        sessions: &bench.sessions,
        risk_free_rates: &bench.rates,
        date,
        ticks: &[],
        holidays: &bench.holidays,
        splits: &[],
    }
}

fn run_of(bench: &OhlcBench, document: &Document, candles: &CandleRun<'_>, at: At) -> Ran {
    let fields = RunFields {
        bar_timeframe: Some(at.1),
        ..ohlc_fields(at.0, at.0)
    };
    let (folder, result) = bench.run(document, fields, candles);
    result.unwrap();
    let read = |file: &str| folder.path().join(file);
    (
        read_table(&read(FILLS_FILE)).unwrap(),
        read_table(&read(EVENTS_FILE)).unwrap(),
        read_table(&read(DAILY_FILE)).unwrap(),
    )
}

fn minutes_of(minute: &MinuteDay) -> BTreeSet<u64> {
    let day = &minute.day;
    let chain = day
        .chain()
        .into_iter()
        .flat_map(|chain| (0..chain.len()).map(|frame| chain.second(frame)));
    let matrices = day
        .matrices()
        .iter()
        .flat_map(|matrix| (0..matrix.len()).map(|frame| matrix.second(frame)));
    chain
        .chain(matrices)
        .map(|second| second - second % 60)
        .collect()
}

pub(super) fn stepped(
    bench: &OhlcBench,
    document: &Document,
    minute: &MinuteDay,
    bar: BarTimeframe,
) -> Ran {
    let outcome = stepped_outcome(bench, document, minute, bar);
    let mut events = minute.events.clone();
    events.extend(outcome.events);
    (outcome.fills, events, vec![outcome.row])
}

pub(super) fn stepped_outcome(
    bench: &OhlcBench,
    document: &Document,
    minute: &MinuteDay,
    bar: BarTimeframe,
) -> DayOutcome {
    let state = Expressions::of_run(document, (DataMode::Ohlc, Some(bar)))
        .unwrap()
        .map(Mutex::new);
    let date = minute.day.date();
    let expressions = state.as_ref().map(|state| ExpressionDay {
        state,
        sessions_per_year: sessions_before(date, Exchange::Nse, &bench.holidays),
    });
    let setup = DaySetup {
        document,
        tables: AdminRows {
            sessions: &bench.sessions,
            lot_sizes: &bench.lot_sizes,
            charges: &bench.charges,
            holidays: &bench.holidays,
            ticks: &[],
        },
        brokerage: None,
        model: minute.model,
        in_run: None,
        risk_free_rates: &bench.rates,
        prior_range: None,
        expressions,
        market_rows: &[],
        minute_rows: &minute.minute_rows,
        entries_end: None,
        pricing: None,
        ticks: minute.ticks.as_ref(),
    };
    let vix = VixDay::Sources(Arc::clone(&minute.day));
    let dates = Arc::new(minute.archived_dates.clone());
    let day = Arc::clone(&minute.day);
    let mut run = DayRun::open_with_days(&setup, day, vix, Start::DAY, dates).unwrap();
    if let Some(daily) = &minute.daily {
        seed_day(&mut run, daily.view(daily.lookback()));
    }
    let quiet = AtomicBool::new(false);
    for second in minutes_of(minute) {
        run.step_to(second, &quiet).unwrap();
    }
    run.finish(&quiet).unwrap()
}

type At = (Date, BarTimeframe);

fn the_same_on(root: &Path, document: &Document, at: At) -> Ran {
    let bench = OhlcBench::new();
    let on = candles(root, PathOrder::Adverse);
    let ran = run_of(&bench, document, &on, at);
    let quiet = AtomicBool::new(false);
    let asked = MinuteAsk {
        bar: Some(at.1),
        ..ask(&bench, document, on, at.0)
    };
    let minute = minute_day(&asked, None, &quiet).unwrap();
    assert_eq!(stepped(&bench, document, &minute, at.1), ran);
    let nifty = Underlying::from_name("NIFTY").unwrap();
    if let Ok((_, read)) = CandleReplayDay::open_index_read(root, nifty, at.0, &LAST) {
        let shared = minute_day(&asked, read, &quiet).unwrap();
        assert_eq!(stepped(&bench, document, &shared, at.1), ran);
    }
    ran
}

const LAST: [Column; 1] = [Column::Price(PriceField::Ltp)];

#[test]
fn a_replay_with_a_strategy_decodes_its_chain_file_once() {
    let bench = OhlcBench::new();
    let root = copied(&run_week());
    let document = read_only(&put_credit());
    let on = candles(root.path(), PathOrder::Adverse);
    let nifty = Underlying::from_name("NIFTY").unwrap();
    take(root.path());
    let (_, read) = CandleReplayDay::open_index_read(root.path(), nifty, WEDNESDAY, &LAST).unwrap();
    let asked = ask(&bench, &document, on, WEDNESDAY);
    minute_day(&asked, read, &AtomicBool::new(false)).unwrap();
    let counts = take(root.path());
    let chain = format!("1MIN/CHAIN/NSE/NIFTY/2026/{WEDNESDAY}.bin.zst");
    let count = counts.get(Path::new(&chain)).copied().unwrap_or_default();
    assert_eq!(count.decodes(), 1, "{counts:?}");
}

pub(super) fn the_same(document: &Document, date: Date) -> Ran {
    the_same_on(&run_week(), document, (date, BarTimeframe::M1))
}

#[test]
fn a_candle_day_stepped_gives_its_minutes_run_s_fills_events_and_day() {
    let (fills, _, days) = the_same(&read_only(&put_credit()), WEDNESDAY);
    assert_eq!(fills.len(), 4, "{fills:?}");
    assert!(days[0].net_pnl.is_some(), "{days:?}");
}

#[test]
fn a_spike_reads_the_earlier_days_minutes_as_its_run_does() {
    let (fills, _, _) = the_same(&spiked(0), THURSDAY);
    assert!(!fills.is_empty());
}

#[test]
fn a_daily_bar_reads_the_earlier_sessions_as_its_run_does() {
    let wide = read_only(&entering_on(
        r#"time >= 09:30:00 and spot > 0 and bar(spot, "1d").high - bar(spot, "1d").low > 300"#,
    ));
    let (fills, events, _) = the_same(&wide, THURSDAY);
    assert_eq!(fills.len(), 2, "{fills:?}");
    assert!(events.iter().all(|event| event.kind != "warm_up_short"));
    let (fills, events, _) = the_same(&wide, MONDAY);
    assert!(fills.is_empty());
    assert!(events.iter().any(|event| event.kind == "warm_up_short"));
}

#[test]
fn a_candle_day_takes_the_minutes_run_s_labels() {
    let bench = OhlcBench::new();
    let root = run_week();
    let document = read_only(&put_credit());
    let on = candles(&root, PathOrder::Adverse);
    let quiet = AtomicBool::new(false);
    let minute = minute_day(&ask(&bench, &document, on, WEDNESDAY), None, &quiet).unwrap();
    let (folder, result) = bench.run(&document, ohlc_fields(WEDNESDAY, WEDNESDAY), &on);
    let summary = result.unwrap();
    drop(folder);
    let ran: BTreeSet<&String> = summary.metrics.labels.iter().collect();
    assert!(minute.labels.iter().all(|label| ran.contains(label)));
    assert!(
        minute.labels[0].starts_with("OHLC 1m (FYERS)"),
        "{:?}",
        minute.labels
    );
}

#[test]
fn a_candle_day_refuses_what_its_minutes_run_refuses() {
    let bench = OhlcBench::new();
    let root = run_week();
    let document = read_only(&put_credit());
    let on = candles(&root, PathOrder::Adverse);
    let quiet = AtomicBool::new(false);
    let asked = |fill, bar| MinuteAsk {
        fill,
        bar,
        ..ask(&bench, &document, on, WEDNESDAY)
    };
    for (fill, bar) in [
        ((FillModel::NextTouch, None), Some(BarTimeframe::M1)),
        ((FillModel::NextBarOpen, Some(2)), Some(BarTimeframe::M1)),
        ((FillModel::NextBarOpen, None), None),
    ] {
        let refused = minute_day(&asked(fill, bar), None, &quiet);
        assert!(
            matches!(refused, Err(RunError::Unsupported(_))),
            "{refused:?}"
        );
    }
    let missing = minute_day(
        &ask(&bench, &document, on, date_without_candles()),
        None,
        &quiet,
    );
    assert!(
        matches!(missing, Err(RunError::Unsupported(ref why)) if why.contains("no candle")),
        "{missing:?}"
    );
}

#[test]
fn a_five_minute_candle_day_stepped_gives_its_five_minute_run() {
    let root = candle_fixtures().join("RUN_5M");
    let five_day = time::macros::date!(2026 - 07 - 24);
    let (fills, _, days) = the_same_on(
        &root,
        &read_only(&put_credit()),
        (five_day, BarTimeframe::M5),
    );
    assert!(!fills.is_empty(), "{days:?}");
}

#[test]
fn a_five_minute_replay_builds_its_bars_from_the_minutes_it_read() {
    let (fills, _, days) = the_same_on(
        &run_week(),
        &read_only(&put_credit()),
        (WEDNESDAY, BarTimeframe::M5),
    );
    assert!(!fills.is_empty(), "{days:?}");
}

fn date_without_candles() -> Date {
    time::macros::date!(2026 - 08 - 03)
}
