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
