use super::fill_candles;
use crate::archive::layout::Underlying;
use crate::backtest::candle::CandleRun;
use crate::backtest::ohlc_support::{
    OhlcBench, THURSDAY, WEDNESDAY, candles, ohlc_fields, put_credit, run_week,
};
use crate::backtest::support::{Bench, example, fields, files_in, read_only};
use crate::candles::names::Timeframe;
use crate::candles::path::PathOrder;
use crate::candles::path_source::PathSource;
use crate::clock::unix_second;
use crate::costs::ticks::TickSource;
use crate::results::candles::{CANDLE_FILLS_FILE, CandleFills, CandlePoint, FillCandle, FillFrame};
use crate::results::daily::{DAILY_FILE, DailyRow, DataSource};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, Side};
use crate::results::floors::{FillFloor, SaleFloors};
use crate::results::json::read_json;
use crate::results::table::read_table;
use time::macros::{date, time};
use time::{Date, Time};

fn at(date: Date, clock: Time) -> i64 {
    (unix_second(date, clock) * 1_000) as i64
}

type Seen = (
    i64,
    u16,
    i64,
    [i64; 4],
    FillFrame,
    CandlePoint,
    Option<FillFrame>,
);

fn seen(path: PathOrder) -> Vec<Seen> {
    let root = run_week();
    let document = read_only(&put_credit());
    let fields = ohlc_fields(WEDNESDAY, THURSDAY);
    let (folder, result) = OhlcBench::new().run(&document, fields, &candles(&root, path));
    result.unwrap();
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let stored: CandleFills = read_json(&folder.path().join(CANDLE_FILLS_FILE)).unwrap();
    assert_eq!(stored.fills.len(), fills.len());
    fills
        .iter()
        .map(|fill| {
            let candle: &FillCandle = stored
                .fills
                .iter()
                .find(|candle| candle.fill_id == fill.fill_id)
                .unwrap();
            (
                candle.minute_start,
                fill.leg,
                fill.fill_price,
                [candle.open, candle.high, candle.low, candle.close],
                candle.frame,
                candle.point,
                candle.between.map(|between| between.from),
            )
        })
        .collect()
}

const SHORT_0920: [i64; 4] = [8_000, 8_050, 7_970, 7_980];
const HEDGE_0920: [i64; 4] = [1_600, 1_610, 1_570, 1_580];
const SHORT_1000: [i64; 4] = [7_000, 32_950, 6_990, 32_900];
const HEDGE_1000: [i64; 4] = [1_000, 10_550, 1_000, 10_500];

fn opened(date: Date) -> [Seen; 2] {
    let minute = at(date, time!(09:20:00));
    [
        (
            minute,
            0,
            7_950,
            SHORT_0920,
            FillFrame::NextOpen,
            CandlePoint::Open,
            None,
        ),
        (
            minute,
            1,
            1_650,
            HEDGE_0920,
            FillFrame::NextOpen,
            CandlePoint::Open,
            None,
        ),
    ]
}

fn stopped(
    frame: FillFrame,
    from: FillFrame,
    (short, hedge): (i64, i64),
    hedge_point: CandlePoint,
) -> [Seen; 2] {
    let minute = at(WEDNESDAY, time!(10:00:00));
    [
        (
            minute,
            0,
            short,
            SHORT_1000,
            frame,
            CandlePoint::High,
            Some(from),
        ),
        (minute, 1, hedge, HEDGE_1000, frame, hedge_point, Some(from)),
    ]
}

fn timed_out() -> [Seen; 2] {
    let minute = at(THURSDAY, time!(15:10:00));
    [
        (
            minute,
            0,
            8_050,
            SHORT_0920,
            FillFrame::NextOpen,
            CandlePoint::Open,
            None,
        ),
        (
            minute,
            1,
            1_550,
            HEDGE_0920,
            FillFrame::NextOpen,
            CandlePoint::Open,
            None,
        ),
    ]
}

#[test]
fn adverse_moves_the_spread_with_the_spot_so_both_puts_are_stopped_from_their_highs() {
    let expected: Vec<Seen> = [
        opened(WEDNESDAY),
        stopped(
            FillFrame::Extreme1,
            FillFrame::Open,
            (12_510, 2_955),
            CandlePoint::High,
        ),
        opened(THURSDAY),
        timed_out(),
    ]
    .concat();
    assert_eq!(seen(PathOrder::Adverse), expected);
}

#[test]
fn low_first_names_the_first_extreme_where_the_put_reads_its_high() {
    let expected: Vec<Seen> = [
        opened(WEDNESDAY),
        stopped(
            FillFrame::Extreme1,
            FillFrame::Open,
            (12_510, 2_955),
            CandlePoint::High,
        ),
        opened(THURSDAY),
        timed_out(),
    ]
    .concat();
    assert_eq!(seen(PathOrder::LowFirst), expected);
}

fn together(path: PathOrder) -> Vec<(i64, Option<u16>, serde_json::Value)> {
    let root = run_week();
    let document = read_only(&put_credit());
    let fields = ohlc_fields(WEDNESDAY, THURSDAY);
    let (folder, result) = OhlcBench::new().run(&document, fields, &candles(&root, path));
    result.unwrap();
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    events
        .iter()
        .filter(|event| event.kind == "legs_together")
        .map(|event| {
            (
                event.ts,
                event.leg,
                serde_json::from_str(&event.detail).unwrap(),
            )
        })
        .collect()
}

#[test]
fn each_fill_read_with_the_legs_together_names_the_spot_s_extreme_in_the_events() {
    let frame = at(WEDNESDAY, time!(10:00:30));
    let low = serde_json::json!({ "spot": "low" });
    assert_eq!(
        together(PathOrder::Adverse),
        [(frame, Some(0), low.clone()), (frame, Some(1), low)]
    );
    assert_eq!(together(PathOrder::LowFirst), []);
}

#[test]
fn the_frames_are_spelled_as_the_api_gives_them() {
    let spelled: Vec<String> = [
        FillFrame::Open,
        FillFrame::NextOpen,
        FillFrame::Extreme1,
        FillFrame::Extreme2,
        FillFrame::Close,
    ]
    .iter()
    .map(|frame| serde_json::to_value(frame).unwrap().to_string())
    .collect();
    assert_eq!(
        spelled,
        [
            "\"open\"",
            "\"next_open\"",
            "\"extreme_1\"",
            "\"extreme_2\"",
            "\"close\""
        ]
    );
}

#[test]
fn a_candle_sale_floored_at_5_paise_is_marked_on_its_candle_and_in_the_events() {
    let root = run_week();
    let document = read_only(&put_credit());
    let costly = CandleRun {
        slippage_paise: 2_000,
        ..candles(&root, PathOrder::Adverse)
    };
    let fields = ohlc_fields(WEDNESDAY, THURSDAY);
    let (folder, result) = OhlcBench::new().run(&document, fields, &costly);
    result.unwrap();
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    let stored: CandleFills = read_json(&folder.path().join(CANDLE_FILLS_FILE)).unwrap();
    let at_the_floor: Vec<(u32, u16)> = fills
        .iter()
        .filter(|fill| fill.side == Side::Sell && fill.fill_price == 5)
        .map(|fill| (fill.fill_id, fill.leg))
        .collect();
    assert_eq!(at_the_floor, [(4, 1), (8, 1)]);
    let said: Vec<(Option<u16>, serde_json::Value)> = events
        .iter()
        .filter(|event| event.kind == "sale_floored")
        .map(|event| (event.leg, serde_json::from_str(&event.detail).unwrap()))
        .collect();
    let detail = |fill: u32| {
        serde_json::json!({
            "fill_id": fill,
            "unfloored_paise": -400,
            "tick_paise": 5,
            "tick_source": "nse_rule",
            "tick_note": "NSE's rule, its start date not known",
        })
    };
    assert_eq!(said, [(Some(1), detail(4)), (Some(1), detail(8))]);
    let recorded = SaleFloors::read(folder.path()).unwrap();
    let floor = FillFloor {
        tick_paise: 5,
        source: TickSource::NseRule,
    };
    assert_eq!(recorded.floors.get(&4), Some(&floor));
    assert_eq!(recorded.floors.get(&8), Some(&floor));
    let marked: Vec<u32> = stored
        .fills
        .iter()
        .filter(|candle| candle.floored)
        .map(|candle| candle.fill_id)
        .collect();
    assert_eq!(marked, [4, 8]);
}

#[test]
fn a_per_second_run_writes_no_candle_fills() {
    let bench = Bench::examples();
    let (folder, result) = bench.run(
        &example(),
        fields(date!(2026 - 10 - 20), date!(2026 - 10 - 28)),
    );
    result.unwrap();
    assert!(!files_in(folder.path()).contains(&CANDLE_FILLS_FILE.to_string()));
}

#[test]
fn only_the_fills_of_a_day_run_on_candles_are_given_a_candle() {
    let root = run_week();
    let bench = OhlcBench::new();
    let document = read_only(&put_credit());
    let fields = ohlc_fields(WEDNESDAY, THURSDAY);
    let (folder, result) = bench.run(&document, fields, &candles(&root, PathOrder::HighFirst));
    result.unwrap();
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    let mut days: Vec<DailyRow> = read_table(&folder.path().join(DAILY_FILE)).unwrap();
    for day in days.iter_mut().filter(|day| day.date == THURSDAY) {
        day.data_source = Some(DataSource::Archive);
    }
    let source = PathSource::new(
        root.clone(),
        Underlying::from_name("NIFTY").unwrap(),
        PathOrder::HighFirst,
    )
    .unwrap()
    .at(Timeframe::MINUTE)
    .with_sessions(bench.sessions.clone().into());
    let given = fill_candles(&source, &bench.registry, (&fills, &days), &events);
    let on_candles: Vec<u32> = fills
        .iter()
        .filter(|fill| fill.date == WEDNESDAY)
        .map(|fill| fill.fill_id)
        .collect();
    let candled: Vec<u32> = given.fills.iter().map(|candle| candle.fill_id).collect();
    assert!(fills.iter().any(|fill| fill.date == THURSDAY));
    assert!(!on_candles.is_empty());
    assert_eq!(candled, on_candles);
}
