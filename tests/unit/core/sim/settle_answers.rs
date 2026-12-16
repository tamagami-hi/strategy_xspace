use super::*;
use crate::costs::charges::Tables;
use crate::costs::units::NANO;
use crate::sim::quote::Instrument;
use crate::tables::InstrumentKind;

fn option_book(
    date: Date,
    option: OptionType,
    holder: Side,
    lots: i32,
) -> (Sim<'static>, u64, u64) {
    option_book_with_tables(date, option, holder, lots, tables(true))
}

fn option_book_with_tables<'a>(
    date: Date,
    option: OptionType,
    holder: Side,
    lots: i32,
    charges: Tables<'a>,
) -> (Sim<'a>, u64, u64) {
    let instrument = crate::sim::support::option(72, "NIFTY", option, 2_500_000, date);
    held(instrument, date, holder, lots, charges)
}

fn held<'a>(
    instrument: Instrument,
    date: Date,
    holder: Side,
    lots: i32,
    charges: Tables<'a>,
) -> (Sim<'a>, u64, u64) {
    let open = at(date, time!(09:15));
    let close = at(date, time!(15:30));
    let mut script = Script::default();
    script.quote(instrument.clone(), open, 10_000, 10_000, 10_000);
    script.quote(instrument.clone(), open + 1, 10_000, 10_000, 10_000);
    let mut sim = Sim::new(
        Context {
            date,
            exchange: crate::exchange::Exchange::Nse,
            close_second: close,
            tables: charges,
            model: Model::NEXT_TOUCH,
        },
        "NIFTY",
        1,
        1,
    );
    let mut entry = order(instrument, 0, holder, FillReason::Entry);
    entry.lots = lots;
    script.at_now(open);
    sim.decide(&script, open, entry).unwrap();
    script.at_now(open + 1);
    sim.fill_pending(&script, open + 1);
    (sim, open, close)
}

#[test]
fn sim6_calls_and_puts_charge_the_holder_intrinsic_quantity_at_the_expiry_date_rate() {
    for (date, rate) in [
        (date!(2026 - 03 - 31), 1_250_000i128),
        (date!(2026 - 04 - 01), 1_500_000),
    ] {
        for (option, spot) in [(Ce, 2_520_003), (Pe, 2_479_997)] {
            for lots in [1, 2, 3] {
                let (mut sim, open, close) = option_book(date, option, Side::Buy, lots);
                let proxy =
                    spot_proxy(date, open, close, close, [(close - 1, Some(spot))]).unwrap();
                assert_eq!(sim.settle_expiry(close - 1, &proxy), 0);
                assert_eq!(sim.settle_expiry(close, &proxy), 1);
                let day = sim.close_day();
                assert_eq!(day.fills.len(), 2);
                let exit = &day.fills[1];
                let quantity = i64::from(lots) * 65;
                assert_eq!(exit.fill_price, 20_003);
                assert_eq!(exit.quantity, quantity);
                assert_eq!(
                    exit.charges.stt_on_exercise,
                    Some(20_003 * i128::from(quantity) * rate)
                );
                assert_eq!(exit.charges.stt, Some(0));
                assert_eq!(exit.charges.brokerage, Some(0));
                assert_eq!(exit.charges.exchange_txn, Some(0));
                assert_eq!(exit.reason, FillReason::Expiry);
                assert!(exit.settlement_approximate);
                assert_eq!(day.trades[0].gross_pnl, Some(10_003 * quantity));
                assert!(day.totals.net_pnl.is_some());
                assert!(day.totals.unknown_charges.is_empty());
                assert_eq!(settlement_detail(&day)["exercise_basis"], "intrinsic_value");
            }
        }
    }
}

#[test]
fn sim6_nonholders_and_worthless_calls_and_puts_pay_no_exercise_charge() {
    let date = date!(2026 - 04 - 01);
    for (option, holder, spot, cash) in [
        (Ce, Side::Sell, 2_520_003, 20_003),
        (Pe, Side::Sell, 2_479_997, 20_003),
        (Ce, Side::Buy, 2_479_997, 0),
        (Pe, Side::Buy, 2_520_003, 0),
    ] {
        for lots in [1, 3] {
            let (mut sim, open, close) = option_book(date, option, holder, lots);
            let proxy = spot_proxy(date, open, close, close, [(close - 1, Some(spot))]).unwrap();
            assert_eq!(sim.settle_expiry(close, &proxy), 1);
            let day = sim.close_day();
            assert_eq!(day.fills.len(), 2);
            assert_eq!(day.fills[1].fill_price, cash);
            assert_eq!(day.fills[1].charges.total(), Some(0));
            assert!(day.totals.net_pnl.is_some());
            assert!(day.totals.unknown_charges.is_empty());
            assert_eq!(settlement_detail(&day)["exercise_basis"], "intrinsic_value");
        }
    }
}

#[test]
fn sim6_a_missing_exercise_rate_keeps_intrinsic_known_but_charges_and_net_unknown() {
    let date = date!(2026 - 04 - 01);
    let mut rows = tables(false).charges.to_vec();
    for row in &mut rows {
        if row.component == crate::tables::ChargeComponent::SttOnExercise {
            row.effective_from = date!(2027 - 01 - 01);
        }
    }
    let (mut sim, open, close) = option_book_with_tables(
        date,
        Ce,
        Side::Buy,
        2,
        Tables {
            charges: &rows,
            plan: None,
        },
    );
    let proxy = spot_proxy(date, open, close, close, [(close - 1, Some(2_520_000))]).unwrap();
    assert_eq!(sim.settle_expiry(close, &proxy), 1);
    let day = sim.close_day();
    assert_eq!(day.fills.len(), 2);
    assert_eq!(day.fills[1].fill_price, 20_000);
    assert_eq!(day.fills[1].charges.stt_on_exercise, None);
    assert_eq!(day.fills[1].charges.stt, Some(0));
    assert_eq!(day.fills[1].charges.brokerage, Some(0));
    assert_eq!(day.totals.gross_pnl, Some(1_300_000));
    assert_eq!(day.totals.charges, None);
    assert_eq!(day.totals.net_pnl, None);
    assert_eq!(
        day.totals.unknown_charges,
        std::collections::BTreeSet::from(["stt_on_exercise"])
    );
    assert_eq!(
        settlement_detail(&day)["unknown_charges"],
        serde_json::json!(["stt_on_exercise"])
    );
}

fn rounded(values: &[i64], price: i64) {
    for date in [date!(2026 - 07 - 31), date!(2026 - 12 - 07)] {
        let open = at(date, time!(09:15));
        let close = at(date, time!(15:30));
        let samples = values
            .iter()
            .enumerate()
            .map(|(index, value)| (close - 100 + index as u64, Some(*value)));
        let proxy = spot_proxy(date, open, close, close, samples).unwrap();
        assert_eq!(proxy.price_paise, Some(price), "{values:?}");
        assert_eq!(
            proxy.sum_paise,
            Some(values.iter().copied().map(i128::from).sum())
        );
        assert_eq!(proxy.captured, values.len() as u32);
        assert_eq!(proxy.expected, 1_800);
        assert_eq!(proxy.unknown, None);
    }
}

#[test]
fn sim7_rounds_signed_means_below_half_towards_the_nearest_paisa() {
    rounded(&[101, 101, 102], 101);
    rounded(&[-101, -101, -102], -101);
    rounded(&[1, 1, -1], 0);
}

#[test]
fn sim7_rounds_signed_means_above_half_towards_the_nearest_paisa() {
    rounded(&[101, 102, 102], 102);
    rounded(&[-101, -102, -102], -102);
}

#[test]
fn sim7_rounds_both_signed_half_paisa_ties_away_from_zero() {
    rounded(&[101, 102], 102);
    rounded(&[-101, -102], -102);
    rounded(&[1, 2], 2);
    rounded(&[-1, -2], -2);
}

#[test]
fn sim7_rounding_and_exact_sums_do_not_overflow_at_integer_price_limits() {
    rounded(&[i64::MAX, i64::MAX - 1], i64::MAX);
    rounded(&[i64::MIN, i64::MIN + 1], i64::MIN);
    rounded(&[i64::MAX, i64::MIN], -1);
    rounded(&[i64::MAX, i64::MAX], i64::MAX);
    rounded(&[i64::MIN, i64::MIN], i64::MIN);
    assert_eq!(intrinsic(Ce, i64::MIN, i64::MAX), None);
    assert_eq!(intrinsic(Pe, i64::MAX, i64::MIN), None);
}

#[test]
fn sim7_a_rounded_settlement_keeps_exact_event_provenance_timing_and_adjustment_prices() {
    let date = date!(2026 - 07 - 31);
    let (mut sim, _, open, close) = expiry_book(date, Side::Buy);
    let samples = [
        (close - 1_801, Some(8_000_000)),
        (close - 1_800, Some(2_520_000)),
        (close - 1_799, Some(0)),
        (close - 1_798, None),
        (close - 1, Some(2_520_001)),
        (close, Some(9_000_000)),
    ];
    let proxy = spot_proxy(date, open, close, close, samples).unwrap();
    assert_eq!(sim.settle_expiry(close - 1, &proxy), 0);
    assert_eq!(sim.settle_expiry(close, &proxy), 1);
    assert_eq!(sim.settle_expiry(close + 1, &proxy), 0);
    let day = sim.close_day();
    assert_eq!(day.fills.len(), 2);
    let exit = &day.fills[1];
    assert_eq!(exit.fill_price, 20_001);
    assert_eq!(exit.ts, (close * 1_000) as i64);
    assert_eq!(exit.charges.stt_on_exercise, Some(1_950_097_500_000));
    assert_eq!(exit.charges.stt, Some(0));
    assert_eq!(exit.charges.brokerage, Some(0));
    assert!(exit.settlement_approximate);
    assert_eq!(day.totals.gross_pnl, Some(650_065));
    assert_eq!(day.totals.charges, Some(2_243));
    assert_eq!(day.totals.net_pnl, Some(647_822));
    assert_eq!(
        day.events
            .iter()
            .filter(|event| event.kind == "settlement")
            .count(),
        1
    );
    assert_eq!(
        settlement_detail(&day),
        serde_json::json!({
            "approximate": true,
            "proxy": "mean_captured_spot_30m",
            "source": "INDICES/NIFTY/spot_price",
            "window_start_second": close - 1_800,
            "spot_paise": 2_520_001,
            "cash_paise": 20_001,
            "captured_seconds": 2,
            "expected_seconds": 1_800,
            "gap_seconds": 1_798,
            "sum_paise": "5040001",
            "last_captured_second": close - 1,
            "age_seconds": 1,
            "unknown": null,
            "unknown_charges": [],
            "exercise_basis": "intrinsic_value"
        })
    );
    for scope in [
        crate::results::settings::SlippageScope::EveryFill,
        crate::results::settings::SlippageScope::EntryOnly,
        crate::results::settings::SlippageScope::ExitOnly,
    ] {
        let booked = crate::adjust::slippage::book(
            exit,
            Some(crate::adjust::slippage::Percentage {
                ppb: 50_000_000,
                scope,
            }),
            &tables(true),
            crate::exchange::Exchange::Nse,
            InstrumentKind::IndexOption,
            None,
        );
        assert_eq!(booked.pct_nano, Some(0));
        assert_eq!(booked.charged.unwrap().components, exit.charges);
        assert_eq!(
            crate::adjust::slippage::moved_price_nano(exit, 50_000_000),
            20_001 * NANO
        );
    }
}

#[path = "settle_delivery.rs"]
mod settle_delivery;
