use crate::backtest::ohlc_support::{
    FRIDAY, LOT, OhlcBench, THURSDAY, WEDNESDAY, candles, ohlc_fields, put_credit, run_week,
    run_week_b, spiked, spiked_on, trailed, with_fyers_iv,
};
use crate::backtest::support::read_only;
use crate::candles::path::PathOrder;
use crate::candles::support::cas_week;
use crate::clock::unix_second;
use crate::results::fills::{Fill, FillReason, Side};
use time::macros::{date, time};
use time::{Date, Time};

const SHORT: u16 = 0;
const HEDGE: u16 = 1;

fn at(date: Date, clock: Time) -> i64 {
    (unix_second(date, clock) * 1_000) as i64
}

fn seen(fills: &[Fill]) -> Vec<(i64, u16, Side, i64, i64, FillReason)> {
    fills
        .iter()
        .map(|fill| {
            (
                fill.ts,
                fill.leg,
                fill.side,
                fill.fill_price,
                fill.quantity,
                fill.reason,
            )
        })
        .collect()
}

fn put_credit_fills(path: PathOrder) -> Vec<Fill> {
    let root = run_week();
    let document = read_only(&put_credit());
    OhlcBench::new().fills(
        &document,
        ohlc_fields(WEDNESDAY, THURSDAY),
        &candles(&root, path),
    )
}

fn entries(date: Date) -> [(i64, u16, Side, i64, i64, FillReason); 2] {
    let open = at(date, time!(09:20:15));
    [
        (open, SHORT, Side::Sell, 8_000 - 50, LOT, FillReason::Entry),
        (open, HEDGE, Side::Buy, 1_600 + 50, LOT, FillReason::Entry),
    ]
}

fn bought_on_tick(paise: i64) -> i64 {
    sold_on_tick(paise + 4)
}

fn sold_on_tick(paise: i64) -> i64 {
    paise.div_euclid(5) * 5
}

fn stopped(clock: Time, (short, hedge): (i64, i64)) -> [(i64, u16, Side, i64, i64, FillReason); 2] {
    let frame = at(WEDNESDAY, clock);
    [
        (
            frame,
            SHORT,
            Side::Buy,
            bought_on_tick(short + 50),
            LOT,
            FillReason::OverallSl,
        ),
        (
            frame,
            HEDGE,
            Side::Sell,
            sold_on_tick(hedge - 50),
            LOT,
            FillReason::OverallSl,
        ),
    ]
}

fn time_exits() -> [(i64, u16, Side, i64, i64, FillReason); 2] {
    let open = at(THURSDAY, time!(15:10:15));
    [
        (
            open,
            SHORT,
            Side::Buy,
            8_000 + 50,
            LOT,
            FillReason::TimeExit,
        ),
        (
            open,
            HEDGE,
            Side::Sell,
            1_600 - 50,
            LOT,
            FillReason::TimeExit,
        ),
    ]
}

#[test]
fn a_put_credit_enters_at_the_next_open_stops_at_its_level_in_the_red_minute_and_exits_at_the_1510_open()
 {
    let fills = put_credit_fills(PathOrder::Adverse);
    let both_puts_at_the_spots_low_first = (12_459, 3_009);
    let expected: Vec<_> = [
        entries(WEDNESDAY),
        stopped(time!(10:00:30), both_puts_at_the_spots_low_first),
        entries(THURSDAY),
        time_exits(),
    ]
    .concat();
    assert_eq!(seen(&fills), expected);
}

#[test]
fn low_first_moves_the_stop_to_the_minutes_first_extreme() {
    let fills = put_credit_fills(PathOrder::LowFirst);
    let expected: Vec<_> = [
        entries(WEDNESDAY),
        stopped(time!(10:00:30), (12_459, 3_009)),
        entries(THURSDAY),
        time_exits(),
    ]
    .concat();
    assert_eq!(seen(&fills), expected);
}

#[test]
fn the_runs_iv_form_reaches_the_strategy_at_close_frames() {
    let root = run_week();
    let mut json = put_credit();
    json["overall_risk"] = serde_json::Value::Null;
    json["exit_conditions"] = serde_json::json!([{ "exit": "all", "expr": "atm_iv > 0.1" }]);
    let fields = ohlc_fields(THURSDAY, THURSDAY);
    let run = with_fyers_iv(candles(&root, PathOrder::Adverse));
    let fills = OhlcBench::new().fills(&read_only(&json), fields, &run);
    let exits: Vec<_> = seen(&fills[2..]);
    let frame = at(THURSDAY, time!(09:21:00));
    assert_eq!(
        exits,
        [
            (frame, SHORT, Side::Buy, 7_980 + 50, LOT, FillReason::Signal),
            (
                frame,
                HEDGE,
                Side::Sell,
                1_580 - 50,
                LOT,
                FillReason::Signal
            ),
        ]
    );
}

fn trail_exit(path: PathOrder) -> (i64, i64) {
    let root = run_week();
    let fields = ohlc_fields(FRIDAY, FRIDAY);
    let fills = OhlcBench::new().fills(&trailed(), fields, &candles(&root, path));
    assert_eq!(
        seen(&fills[..1]),
        [(
            at(FRIDAY, time!(09:20:15)),
            SHORT,
            Side::Sell,
            7_950,
            LOT,
            FillReason::Entry
        )]
    );
    let exit = &fills[1];
    assert_eq!((exit.side, exit.reason), (Side::Buy, FillReason::Signal));
    (exit.ts, exit.fill_price)
}

fn along(from: i64, to: i64, before: f64, now: f64) -> i64 {
    let fraction = before / (before - now);
    (from as f64 + fraction * (to - from) as f64).round() as i64
}

#[test]
fn a_trail_fires_at_the_minutes_second_extreme_and_fills_where_its_line_was_crossed_when_its_high_comes_first()
 {
    let spot_75_over_a_highest_of_25110_50_to_25_under_25150 = along(5_000, 7_000, 114.5, -25.0);
    let expected = (
        at(FRIDAY, time!(10:30:45)),
        bought_on_tick(spot_75_over_a_highest_of_25110_50_to_25_under_25150 + 50),
    );
    assert_eq!(expected.1, 6_695);
    assert_eq!(trail_exit(PathOrder::HighFirst), expected);
}

#[test]
fn a_trail_fires_at_the_close_at_the_earliest_and_fills_where_its_line_was_crossed_when_the_low_comes_first()
 {
    let spot_75_over_a_highest_of_25110_50_to_5_under_25150 = along(5_000, 6_600, 114.5, -5.0);
    let expected = (
        at(FRIDAY, time!(10:31:00)),
        bought_on_tick(spot_75_over_a_highest_of_25110_50_to_5_under_25150 + 50),
    );
    assert_eq!(trail_exit(PathOrder::LowFirst), expected);
    assert_eq!(trail_exit(PathOrder::Adverse), expected);
}

fn spike_fills(root: &std::path::Path) -> Vec<Fill> {
    let fields = ohlc_fields(WEDNESDAY, FRIDAY);
    OhlcBench::new().fills(&spiked(8), fields, &candles(root, PathOrder::Adverse))
}

#[test]
fn the_first_days_spike_reads_only_earlier_candle_days() {
    let (week, other) = (run_week(), run_week_b());
    let (quiet, wild) = (spike_fills(&week), spike_fills(&other));
    let on = |fills: &[Fill], date: Date| -> Vec<Fill> {
        fills
            .iter()
            .filter(|fill| fill.date == date)
            .cloned()
            .collect()
    };
    let wednesday = on(&quiet, WEDNESDAY);
    let spike_up_0_4472_to_22_7856_against_8_pe_25000_from_79_90_to_69_90 =
        along(7_990, 6_990, 0.4472 - 8.0, 22.7856 - 8.0);
    assert_eq!(
        seen(&wednesday[..1]),
        [(
            at(WEDNESDAY, time!(09:45:45)),
            SHORT,
            Side::Sell,
            sold_on_tick(spike_up_0_4472_to_22_7856_against_8_pe_25000_from_79_90_to_69_90 - 50),
            LOT,
            FillReason::Entry
        )]
    );
    assert_eq!(wednesday, on(&wild, WEDNESDAY));
    assert_eq!(on(&quiet, THURSDAY), on(&wild, THURSDAY));
}

#[test]
fn spike_on_atm_iv_is_known_from_settle_when_the_spot_ends_before_the_chain() {
    let root = cas_week();
    let days = [
        date!(2026 - 08 - 12),
        date!(2026 - 08 - 13),
        date!(2026 - 08 - 14),
    ];
    let fields = ohlc_fields(days[0], days[2]);
    let run = with_fyers_iv(candles(&root, PathOrder::Adverse));
    let fills = OhlcBench::new().fills(&spiked_on("atm_iv", 0), fields, &run);
    let entries: Vec<_> = fills
        .iter()
        .filter(|fill| fill.reason == FillReason::Entry)
        .cloned()
        .collect();
    let at_settle = |date| {
        (
            at(date, time!(09:20:15)),
            SHORT,
            Side::Sell,
            8_000 - 50,
            LOT,
            FillReason::Entry,
        )
    };
    assert_eq!(seen(&entries), days.map(at_settle));
}

#[test]
fn the_put_credit_stop_lost_half_its_premium_before_slippage_and_the_ticks_it_was_rounded_by() {
    for (path, (short, hedge), ticks) in [
        (PathOrder::Adverse, (12_459, 3_009), 5),
        (PathOrder::LowFirst, (12_459, 3_009), 5),
    ] {
        let rounded =
            bought_on_tick(short + 50) - (short + 50) + (hedge - 50) - sold_on_tick(hedge - 50);
        let fills = put_credit_fills(path);
        let paid = |fill: &Fill| match fill.side {
            Side::Buy => fill.fill_price,
            Side::Sell => -fill.fill_price,
        };
        let unslipped = |fill: &Fill| paid(fill) - if fill.opens { 0 } else { 50 };
        let loss: i64 = fills[..4].iter().map(unslipped).sum();
        let premium: i64 = fills[..2].iter().map(|fill| -paid(fill)).sum();
        assert_eq!(
            ((loss - rounded) * 2, rounded, fills[2].reason),
            (premium, ticks, FillReason::OverallSl)
        );
    }
}
