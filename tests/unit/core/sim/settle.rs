use super::*;
use crate::clock::unix_second;
use crate::costs::support::tables;
use crate::results::fills::{FillReason, Side};
use crate::results::trades::OptionType::{Ce, Pe};
use crate::sim::day::Day;
use crate::sim::fill::Model;
use crate::sim::order::{Context, Refusal};
use crate::sim::proxy::{minute_proxy, spot_proxy};
use crate::sim::support::{Script, ce, order};
use time::macros::{date, time};

fn at(date: Date, clock: time::Time) -> u64 {
    unix_second(date, clock)
}

#[test]
fn the_mean_uses_only_known_captured_spots_in_the_half_open_window() {
    for date in [date!(2026 - 07 - 31), date!(2026 - 12 - 07)] {
        let open = at(date, time!(09:15));
        let close = at(date, time!(15:30));
        let start = close - 1_800;
        let samples = [
            (start - 1, Some(9_000_000)),
            (start, Some(2_510_000)),
            (start + 1, Some(0)),
            (start + 3, Some(2_520_000)),
            (close - 1, Some(2_530_000)),
            (close, Some(8_000_000)),
            (close + 1, Some(7_000_000)),
        ];
        let value = spot_proxy(date, open, close, close, samples);
        assert!(value.is_some());
        let value = value.unwrap();
        assert_eq!(value.kind, ProxyKind::Mean30Minutes);
        assert_eq!(value.price_paise, Some(2_520_000));
        assert_eq!(value.sum_paise, Some(7_560_000));
        assert_eq!(value.first_second, start);
        assert_eq!(value.last_second, Some(close - 1));
        assert_eq!((value.captured, value.expected), (3, 1_800));
        assert_eq!(value.unknown, None);
    }
}

#[test]
fn the_auction_regime_takes_the_last_known_spot_at_or_before_the_close_in_force() {
    for date in [date!(2026 - 08 - 03), date!(2026 - 12 - 06)] {
        for clock in [time!(15:35), time!(15:40)] {
            let open = at(date, time!(09:15));
            let close = at(date, clock);
            let samples = [
                (open - 1, Some(9_000_000)),
                (open, Some(2_510_000)),
                (close - 1, Some(2_520_000)),
                (close, Some(2_530_000)),
                (close + 1, Some(8_000_000)),
            ];
            let value = spot_proxy(date, open, close, close, samples);
            assert!(value.is_some());
            let value = value.unwrap();
            assert_eq!(value.kind, ProxyKind::LastSpot);
            assert_eq!(value.price_paise, Some(2_530_000));
            assert_eq!(value.last_second, Some(close));
            assert_eq!(value.captured, 3);
            assert_eq!(u64::from(value.expected), close - open + 1);
        }
    }
}

#[test]
fn a_zero_or_missing_spot_is_skipped_and_never_repaired() {
    let date = date!(2026 - 08 - 03);
    let open = at(date, time!(09:15));
    let close = at(date, time!(15:40));
    let samples = [
        (close - 3, Some(2_520_000)),
        (close - 1, None),
        (close, Some(0)),
    ];
    let value = spot_proxy(date, open, close, close, samples);
    assert!(value.is_some());
    let value = value.unwrap();
    assert_eq!(value.price_paise, Some(2_520_000));
    assert_eq!(value.last_second, Some(close - 3));
    assert_eq!(value.captured, 1);
    for date in [date!(2026 - 07 - 31), date!(2026 - 08 - 03)] {
        let open = at(date, time!(09:15));
        let close = at(date, time!(15:40));
        let value = spot_proxy(date, open, close, close, [(close + 1, Some(2_520_000))]);
        assert!(value.is_some());
        let value = value.unwrap();
        assert_eq!(value.price_paise, None);
        assert_eq!(value.captured, 0);
        assert_eq!(value.unknown, Some("no_settlement_spot"));
    }
}

#[test]
fn a_proxy_cannot_be_seen_before_the_expiry_close() {
    let date = date!(2026 - 07 - 31);
    let open = at(date, time!(09:15));
    let close = at(date, time!(15:30));
    assert_eq!(
        spot_proxy(date, open, close, close - 1, [(close - 1, Some(2_520_000))]),
        None
    );
}

#[test]
fn a_fractional_paisa_mean_is_rounded_without_losing_its_exact_sum_or_count() {
    let date = date!(2026 - 07 - 31);
    let open = at(date, time!(09:15));
    let close = at(date, time!(15:30));
    let value = spot_proxy(
        date,
        open,
        close,
        close,
        [(close - 2, Some(101)), (close - 1, Some(102))],
    );
    assert!(value.is_some());
    let value = value.unwrap();
    assert_eq!(value.price_paise, Some(102));
    assert_eq!(value.sum_paise, Some(203));
    assert_eq!(value.captured, 2);
    assert_eq!(value.unknown, None);
}

#[test]
fn option_cash_values_are_intrinsic_and_a_future_uses_the_underlying_proxy() {
    assert_eq!(intrinsic(Ce, 2_500_000, 2_520_000), Some(20_000));
    assert_eq!(intrinsic(Pe, 2_500_000, 2_480_000), Some(20_000));
    assert_eq!(intrinsic(Ce, 2_500_000, 2_480_000), Some(0));
    assert_eq!(intrinsic(Pe, 2_500_000, 2_520_000), Some(0));
    assert_eq!(intrinsic(Ce, 2_500_000, 0), None);
    let date = date!(2026 - 08 - 03);
    let open = at(date, time!(09:15));
    let close = at(date, time!(15:40));
    let value = spot_proxy(date, open, close, close, [(close, Some(2_520_000))]);
    assert!(value.is_some());
    assert_eq!(value.unwrap().price_paise, Some(2_520_000));
}

fn expiry_book(date: Date, side: Side) -> (Sim<'static>, Script, u64, u64) {
    let open = at(date, time!(09:15));
    let close = at(
        date,
        if date == date!(2026 - 07 - 31) {
            time!(15:30)
        } else {
            time!(15:40)
        },
    );
    let mut sim = Sim::new(
        Context {
            date,
            exchange: crate::exchange::Exchange::Nse,
            close_second: close,
            tables: tables(false),
            model: Model::NEXT_TOUCH,
        },
        "NIFTY",
        1,
        1,
    );
    let instrument =
        crate::sim::support::option(ce().security_id, "NIFTY", OptionType::Ce, 2_500_000, date);
    let mut script = Script::default();
    script.quote(instrument.clone(), open, 10_000, 10_000, 10_000);
    script.quote(instrument.clone(), open + 1, 10_000, 10_000, 10_000);
    script.at_now(open);
    sim.decide(&script, open, order(instrument, 0, side, FillReason::Entry))
        .unwrap();
    script.at_now(open + 1);
    sim.fill_pending(&script, open + 1);
    (sim, script, open, close)
}

fn proxy_at(date: Date, open: u64, close: u64, price: Option<i64>) -> SpotProxy {
    let value = spot_proxy(date, open, close, close, [(close, price)]);
    assert!(value.is_some());
    value.unwrap()
}

fn settlement_detail(day: &Day) -> serde_json::Value {
    let event = day.events.iter().find(|event| event.kind == "settlement");
    assert!(event.is_some());
    serde_json::from_str(&event.unwrap().detail).unwrap()
}

#[test]
fn a_long_call_settles_at_intrinsic_with_exercise_stt_and_explicit_proxy_coverage() {
    let date = date!(2026 - 11 - 03);
    let (mut sim, _, open, close) = expiry_book(date, Side::Buy);
    let proxy = proxy_at(date, open, close, Some(2_520_000));
    assert_eq!(sim.settle_expiry(close, &proxy), 1);
    assert_eq!(sim.settle_expiry(close, &proxy), 0);
    let day = sim.close_day();
    assert_eq!(day.fills.len(), 2);
    let exit = &day.fills[1];
    assert_eq!(
        (exit.fill_price, exit.side, exit.reason),
        (20_000, Side::Sell, FillReason::Expiry)
    );
    assert_eq!(exit.ts, (close * 1_000) as i64);
    assert!(exit.settlement_approximate);
    assert_eq!(exit.spread_slippage, Some(0));
    assert_eq!(exit.charges.stt_on_exercise, Some(1_950_000_000_000));
    assert_eq!(exit.charges.stt, Some(0));
    assert_eq!(day.trades[0].gross_pnl, Some(650_000));
    assert_eq!(day.totals.charges, Some(2_243));
    assert_eq!(day.totals.net_pnl, Some(647_757));
    let detail = settlement_detail(&day);
    assert_eq!(detail["approximate"], true);
    assert_eq!(detail["source"], "INDICES/NIFTY/spot_price");
    assert_eq!(detail["proxy"], "last_captured_spot_at_fo_close");
    assert_eq!(detail["captured_seconds"], 1);
    assert_eq!(detail["expected_seconds"], 23_101);
    assert_eq!(detail["gap_seconds"], 23_100);
}

#[test]
fn an_expiry_exit_pending_at_the_close_fills_at_its_decision_touch_before_settlement() {
    let date = date!(2026 - 11 - 03);
    let (mut sim, mut script, open, close) = expiry_book(date, Side::Sell);
    let instrument = sim.position(0).unwrap().instrument.clone();
    script.quote(instrument.clone(), close - 1, 99_990, 99_980, 100_000);
    script.at_now(close - 1);
    sim.exit(&script, close - 1, 0, FillReason::TimeExit)
        .unwrap();
    let proxy = proxy_at(date, open, close, Some(2_520_000));
    assert_eq!(sim.settle_expiry(close - 1, &proxy), 0);
    assert!(sim.has_pending(0));
    assert_eq!(sim.settle_expiry(close, &proxy), 0);
    assert!(!sim.has_pending(0));
    assert_eq!(
        sim.decide(
            &script,
            close,
            order(instrument, 0, Side::Sell, FillReason::Entry)
        )
        .err()
        .map(Refusal::name),
        Some("settled")
    );
    let day = sim.close_day();
    assert_eq!(day.fills.len(), 2);
    assert_eq!(day.fills[1].fill_price, 100_000);
    assert_eq!(day.fills[1].reason, FillReason::TimeExit);
    assert!(day.fills[1].filled_at_decision_touch);
    assert!(!day.fills[1].settlement_approximate);
    assert_eq!(day.trades[0].gross_pnl, Some(-5_850_000));
    assert!(day.events.iter().all(|event| event.kind != "settlement"));
    assert!(day.events.iter().any(|event| event.kind == "order_refused"));
}

#[test]
fn a_worthless_option_is_known_zero_but_missing_spot_is_unknown() {
    let date = date!(2026 - 11 - 03);
    for (spot, cash, charges) in [
        (Some(2_480_000), Some(0), Some(293)),
        (Some(2_520_000), Some(20_000), Some(2_243)),
        (None, None, None),
    ] {
        let (mut sim, _, open, close) = expiry_book(date, Side::Buy);
        let proxy = proxy_at(date, open, close, spot);
        assert_eq!(sim.settle_expiry(close, &proxy), 1);
        let day = sim.close_day();
        assert_eq!(day.trades[0].exit_price, cash);
        assert_eq!(day.totals.charges, charges);
        assert_eq!(day.totals.net_pnl.is_some(), charges.is_some());
        if cash.is_none() {
            assert_eq!(day.fills.len(), 1);
            assert_eq!(day.trades[0].gross_pnl, None);
        }
        assert_eq!(settlement_detail(&day)["approximate"], true);
    }
}

#[test]
fn closing_an_expiry_without_a_proxy_cannot_leave_a_known_trade_or_use_an_option_mark() {
    let (sim, _, _, _) = expiry_book(date!(2026 - 11 - 03), Side::Buy);
    let day = sim.close_day();
    assert_eq!(day.trades.len(), 1);
    assert_eq!(day.trades[0].exit_reason, FillReason::Expiry);
    assert_eq!(day.trades[0].gross_pnl, None);
    assert_eq!(day.totals.net_pnl, None);
    assert_eq!(day.totals.charges, None);
}

#[test]
fn a_mean_settlement_reports_its_missing_seconds_and_never_fills_at_option_ltp() {
    let date = date!(2026 - 07 - 31);
    let (mut sim, _, open, close) = expiry_book(date, Side::Buy);
    let samples = [
        (close - 1_800, Some(2_510_000)),
        (close - 1_798, Some(2_520_000)),
        (close - 1, Some(2_530_000)),
        (close, Some(9_000_000)),
    ];
    let proxy = spot_proxy(date, open, close, close, samples);
    assert!(proxy.is_some());
    assert_eq!(sim.settle_expiry(close, &proxy.unwrap()), 1);
    let day = sim.close_day();
    assert_eq!(day.fills.len(), 2);
    assert_eq!(day.fills[1].fill_price, 20_000);
    assert_eq!(day.totals.net_pnl, Some(647_757));
    let detail = settlement_detail(&day);
    assert_eq!(detail["proxy"], "mean_captured_spot_30m");
    assert_eq!(detail["gap_seconds"], 1_797);
    assert_eq!(detail["captured_seconds"], 3);
    assert_eq!(detail["expected_seconds"], 1_800);
}

#[path = "settle_answers.rs"]
mod answers;

#[test]
fn a_settlement_on_bar_closes_counts_bars_and_says_it_took_them() {
    let date = date!(2026 - 07 - 31);
    let (mut sim, _, open, close) = expiry_book(date, Side::Buy);
    let five = |second: u64| second.is_multiple_of(300);
    let samples = [(close - 300, Some(2_520_000)), (close, Some(2_520_000))];
    let proxy = minute_proxy(date, (open, close, close), samples, (five, Counted::Bars));
    assert_eq!(sim.settle_expiry(close, &proxy.unwrap()), 1);
    let detail = settlement_detail(&sim.close_day());
    assert_eq!(detail["captured_bars"], 2);
    assert_eq!(detail["expected_bars"], 6);
    assert_eq!(detail["gap_bars"], 4);
    assert_eq!(detail["from_bar_closes"], true);
    assert_eq!(detail["approximate"], true);
}
