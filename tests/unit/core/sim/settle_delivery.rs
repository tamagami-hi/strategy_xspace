use super::*;
use crate::tables::{ChargeBasis, ChargeComponent, ChargeRow, ChargeSide};

const STRIKE: i64 = 240_000;

fn delivery_rows() -> Vec<ChargeRow> {
    let row = |id, component, side, rate_ppb, from| ChargeRow {
        id,
        exchange: crate::exchange::Exchange::Nse,
        instrument_kind: InstrumentKind::StockOption,
        component,
        side,
        basis: ChargeBasis::SettlementValue,
        rate_ppb,
        applies_to: None,
        effective_from: from,
        verified: false,
    };
    vec![
        row(
            1,
            ChargeComponent::Stt,
            ChargeSide::Both,
            1_000_000,
            date!(2018 - 07 - 01),
        ),
        row(
            2,
            ChargeComponent::StampDuty,
            ChargeSide::Buy,
            150_000,
            date!(2020 - 07 - 01),
        ),
        row(
            3,
            ChargeComponent::SttOnExercise,
            ChargeSide::Buy,
            1_500_000,
            date!(2026 - 04 - 01),
        ),
    ]
}

fn settled(option: OptionType, holder: Side, spot: i64) -> Day {
    let date = date!(2026 - 11 - 26);
    let rows = delivery_rows();
    let instrument = Instrument::stock_option(904, option, STRIKE, date);
    let charges = Tables {
        charges: &rows,
        plan: None,
    };
    let (mut sim, open, close) = held(instrument, date, holder, 2, charges);
    let proxy = spot_proxy(date, open, close, close, [(close - 1, Some(spot))]).unwrap();
    assert_eq!(sim.settle_expiry(close, &proxy), 1);
    sim.close_day()
}

#[test]
fn a_stock_option_in_the_money_settles_by_delivery_and_both_sides_pay_stt_on_its_value() {
    let quantity = 2 * 65;
    for (option, holder, spot, cash, stamp) in [
        (Ce, Side::Buy, 245_370, 5_370, true),
        (Pe, Side::Sell, 234_630, 5_370, true),
        (Ce, Side::Sell, 245_375, 5_375, false),
        (Pe, Side::Buy, 234_625, 5_375, false),
    ] {
        let day = settled(option, holder, spot);
        let exit = &day.fills[1];
        let value = i128::from(spot) * i128::from(quantity);
        assert_eq!(exit.fill_price, cash);
        assert_eq!(exit.charges.stt, Some(value * 1_000_000));
        let stamp = if stamp { value * 150_000 } else { 0 };
        assert_eq!(exit.charges.stamp_duty, Some(stamp));
        assert_eq!(exit.charges.stt_on_exercise, Some(0));
        assert_eq!(exit.charges.brokerage, Some(0));
        assert!(day.totals.unknown_charges.is_empty());
        assert_eq!(settlement_detail(&day)["exercise_basis"], "delivery");
    }
}

#[test]
fn a_worthless_stock_option_is_not_delivered_and_pays_nothing() {
    for (option, holder, spot) in [(Ce, Side::Buy, 239_995), (Pe, Side::Sell, 240_005)] {
        let day = settled(option, holder, spot);
        let exit = &day.fills[1];
        assert_eq!(exit.fill_price, 0);
        assert_eq!(exit.charges.total(), Some(0));
        assert!(day.totals.net_pnl.is_some());
        assert_eq!(settlement_detail(&day)["exercise_basis"], "intrinsic_value");
    }
}

const RELIANCE_DECEMBER: u32 = 905;
const TRADE_STT: i64 = 500_000;

fn stock_future(date: Date) -> Instrument {
    Instrument {
        security_id: RELIANCE_DECEMBER,
        contract: crate::sim::quote::Contract::StockFuture {
            symbol: "RELIANCE".to_string(),
            expiry: date,
            exchange: crate::exchange::Exchange::Nse,
        },
    }
}

fn future_rows(kind: InstrumentKind) -> Vec<ChargeRow> {
    let traded = ChargeRow {
        id: 4,
        exchange: crate::exchange::Exchange::Nse,
        instrument_kind: kind,
        component: ChargeComponent::Stt,
        side: ChargeSide::Sell,
        basis: ChargeBasis::Turnover,
        rate_ppb: TRADE_STT,
        applies_to: None,
        effective_from: date!(2024 - 10 - 01),
        verified: false,
    };
    let delivered = delivery_rows()
        .into_iter()
        .filter(|row| row.component != ChargeComponent::SttOnExercise)
        .map(|row| ChargeRow {
            instrument_kind: kind,
            ..row
        });
    delivered.chain([traded]).collect()
}

fn future_settled(instrument: Instrument, holder: Side, spot: i64) -> Day {
    let date = instrument.expiry().unwrap();
    let rows = future_rows(instrument.kind());
    let charges = Tables {
        charges: &rows,
        plan: None,
    };
    let (mut sim, open, close) = held(instrument, date, holder, 2, charges);
    let proxy = spot_proxy(date, open, close, close, [(close - 1, Some(spot))]).unwrap();
    assert_eq!(sim.settle_expiry(close, &proxy), 1);
    sim.close_day()
}

#[test]
fn a_stock_future_held_to_expiry_settles_by_delivery_and_both_sides_pay_stt_on_its_value() {
    let (spot, quantity) = (245_370, 2 * 65);
    let value = i128::from(spot) * i128::from(quantity);
    for (holder, stamp) in [(Side::Buy, value * 150_000), (Side::Sell, 0)] {
        let day = future_settled(stock_future(date!(2026 - 12 - 29)), holder, spot);
        let exit = &day.fills[1];
        assert_eq!(exit.fill_price, spot);
        assert_eq!(exit.charges.stt, Some(value * 1_000_000), "{holder:?}");
        assert_eq!(exit.charges.stamp_duty, Some(stamp), "{holder:?}");
        assert_eq!(exit.charges.stt_on_exercise, Some(0));
        assert!(day.totals.unknown_charges.is_empty());
        assert_eq!(settlement_detail(&day)["exercise_basis"], "delivery");
    }
}

#[test]
fn an_index_future_held_to_expiry_still_settles_in_cash_without_stt() {
    let index_future = Instrument {
        security_id: 906,
        contract: crate::sim::quote::Contract::IndexFuture {
            symbol: "NIFTY".to_string(),
            expiry: date!(2026 - 11 - 24),
        },
    };
    let day = future_settled(index_future, Side::Buy, 2_520_000);
    let exit = &day.fills[1];
    assert_eq!(exit.fill_price, 2_520_000);
    assert_eq!(exit.charges.stt, Some(0));
    assert!(settlement_detail(&day)["exercise_basis"].is_null());
}

#[test]
fn a_stock_future_closed_before_expiry_pays_its_trade_charges_and_no_delivery() {
    let date = date!(2026 - 12 - 29);
    let instrument = stock_future(date);
    let rows = future_rows(InstrumentKind::StockFuture);
    let charges = Tables {
        charges: &rows,
        plan: None,
    };
    let (mut sim, open, close) = held(instrument.clone(), date, Side::Buy, 2, charges);
    let mut script = Script::default();
    for second in open + 1..=open + 2 {
        script.quote(instrument.clone(), second, 10_000, 10_000, 10_000);
    }
    script.at_now(open + 1);
    sim.exit(&script, open + 1, 0, FillReason::TimeExit)
        .unwrap();
    script.at_now(open + 2);
    sim.fill_pending(&script, open + 2);
    let proxy = spot_proxy(date, open, close, close, [(close - 1, Some(245_370))]).unwrap();
    assert_eq!(sim.settle_expiry(close, &proxy), 0);
    let day = sim.close_day();
    let exit = &day.fills[1];
    let turnover = i128::from(10_000) * i128::from(2 * 65);
    assert_eq!(exit.reason, FillReason::TimeExit);
    assert_eq!(exit.charges.stt, Some(turnover * i128::from(TRADE_STT)));
    assert_eq!(exit.charges.stamp_duty, Some(0));
    assert_eq!(day.fills[0].charges.stamp_duty, Some(0));
    assert!(day.events.iter().all(|event| event.kind != "settlement"));
}
