use super::*;
use crate::costs::day::DayCharges;
use crate::costs::support::{NANO, day};
use crate::results::trades::OptionType;
use time::macros::date;

const STOCK_OPTION: InstrumentKind = InstrumentKind::StockOption;
const EXPIRY: Date = date!(2026 - 11 - 26);
const ONE_PAISA: (i64, i64) = (24_537, 500);
const FIVE_PAISE: (i64, i64) = (123_455, 250);
const DELIVERY_STT: i128 = 1_000_000;
const DELIVERY_STAMP: i128 = 150_000;

fn row(
    id: i64,
    component: ChargeComponent,
    side: ChargeSide,
    basis: ChargeBasis,
    rate_ppb: i64,
    from: &str,
) -> ChargeRow {
    let applies_to = (component == ChargeComponent::Gst).then(|| {
        vec![
            ChargeComponent::ExchangeTxn,
            ChargeComponent::SebiFee,
            ChargeComponent::Ipft,
            ChargeComponent::Clearing,
        ]
    });
    ChargeRow {
        id,
        exchange: Exchange::Nse,
        instrument_kind: STOCK_OPTION,
        component,
        side,
        basis,
        rate_ppb,
        applies_to,
        effective_from: day(from),
        verified: false,
    }
}

fn stock_option_rows() -> Vec<ChargeRow> {
    use ChargeBasis::{Charges, PremiumTurnover, SettlementValue};
    use ChargeComponent::{Gst, StampDuty, Stt, SttOnExercise};
    use ChargeSide::{Both, Buy, Sell};
    vec![
        row(1, Stt, Sell, PremiumTurnover, 1_500_000, "2026-04-01"),
        row(
            2,
            SttOnExercise,
            Buy,
            SettlementValue,
            1_500_000,
            "2026-04-01",
        ),
        row(3, StampDuty, Buy, PremiumTurnover, 30_000, "2020-07-01"),
        row(4, Stt, Both, SettlementValue, 1_000_000, "2018-07-01"),
        row(5, StampDuty, Buy, SettlementValue, 150_000, "2020-07-01"),
        row(6, Gst, Both, Charges, 180_000_000, "2024-10-01"),
    ]
}

fn settled(
    rows: &[ChargeRow],
    option_type: OptionType,
    holder: Side,
    strike_paise: i64,
    (spot_paise, quantity): (i64, i64),
) -> Charged {
    let cash_paise = match option_type {
        OptionType::Ce => spot_paise - strike_paise,
        OptionType::Pe => strike_paise - spot_paise,
    }
    .max(0);
    let delivery = Delivery::of(STOCK_OPTION, option_type, holder, spot_paise, cash_paise);
    let settlement = Settlement {
        date: EXPIRY,
        exchange: Exchange::Nse,
        kind: STOCK_OPTION,
        holder,
        cash_paise,
        quantity,
        delivery,
    };
    let tables = Tables {
        charges: rows,
        plan: None,
    };
    charge_settlement(&tables, &settlement)
}

fn delivery_value((spot_paise, quantity): (i64, i64)) -> i128 {
    i128::from(spot_paise) * i128::from(quantity)
}

fn assert_purchaser_pays(charged: &Charged, contract: (i64, i64)) {
    let stt = delivery_value(contract) * DELIVERY_STT;
    let stamp = delivery_value(contract) * DELIVERY_STAMP;
    assert_eq!(charged.components.stt, Some(stt));
    assert_eq!(charged.components.stamp_duty, Some(stamp));
    assert_eq!(charged.components.stt_on_exercise, Some(0));
    assert_eq!(charged.components.gst, Some(0));
    assert_eq!(charged.components.brokerage, Some(0));
    assert_eq!(charged.components.total(), Some(stt + stamp));
    assert_eq!(charged.exact_e27, Some((stt + stamp) * NANO * NANO));
    assert_eq!(charged.rows, [4, 5]);
    assert!(charged.unknown.is_empty());
    assert!(charged.unverified);
    let mut day = DayCharges::default();
    day.add(Exchange::Nse, STOCK_OPTION, charged);
    let paise = (stt + stamp + NANO - 1) / NANO;
    assert_eq!(day.total_paise(), Some(paise as i64));
}

#[test]
fn a_long_call_in_the_money_takes_delivery_paying_stt_and_stamp_on_the_settlement_price() {
    let rows = stock_option_rows();
    let charged = settled(&rows, OptionType::Ce, Side::Buy, 24_000, ONE_PAISA);
    assert_purchaser_pays(&charged, ONE_PAISA);
    assert_eq!(charged.components.stt, Some(12_268_500_000_000));
    assert_eq!(charged.components.stamp_duty, Some(1_840_275_000_000));
    let charged = settled(&rows, OptionType::Ce, Side::Buy, 120_000, FIVE_PAISE);
    assert_purchaser_pays(&charged, FIVE_PAISE);
    assert_eq!(charged.components.stt, Some(30_863_750_000_000));
    assert_eq!(charged.components.stamp_duty, Some(4_629_562_500_000));
}

#[test]
fn a_short_put_assigned_buys_the_shares_paying_stt_and_stamp_and_no_exercise_stt() {
    let rows = stock_option_rows();
    for (strike, contract) in [(25_000, ONE_PAISA), (125_000, FIVE_PAISE)] {
        let charged = settled(&rows, OptionType::Pe, Side::Sell, strike, contract);
        assert_purchaser_pays(&charged, contract);
    }
}

#[test]
fn the_seller_of_the_shares_pays_the_delivery_stt_and_no_stamp() {
    let rows = stock_option_rows();
    for (option_type, holder, strike, contract) in [
        (OptionType::Pe, Side::Buy, 25_000, ONE_PAISA),
        (OptionType::Ce, Side::Sell, 120_000, FIVE_PAISE),
    ] {
        let charged = settled(&rows, option_type, holder, strike, contract);
        let stt = delivery_value(contract) * DELIVERY_STT;
        assert_eq!(charged.components.stt, Some(stt));
        assert_eq!(charged.components.stamp_duty, Some(0));
        assert_eq!(charged.components.stt_on_exercise, Some(0));
        assert_eq!(charged.components.total(), Some(stt));
        assert_eq!(charged.rows, [4]);
    }
}

#[test]
fn a_worthless_stock_option_is_delivered_nothing_and_charged_nothing() {
    let rows = stock_option_rows();
    for (option_type, holder, strike, contract) in [
        (OptionType::Ce, Side::Buy, 25_000, ONE_PAISA),
        (OptionType::Pe, Side::Sell, 120_000, FIVE_PAISE),
    ] {
        let charged = settled(&rows, option_type, holder, strike, contract);
        assert_eq!(charged.components.total(), Some(0));
        assert_eq!(charged.exact_e27, Some(0));
        assert!(charged.rows.is_empty());
        assert!(charged.unknown.is_empty());
        assert!(!charged.unverified);
    }
}

#[test]
fn a_delivery_with_no_rate_in_force_is_unknown_naming_it() {
    let rows: Vec<ChargeRow> = stock_option_rows()
        .into_iter()
        .map(|mut row| {
            row.effective_from = date!(2027 - 01 - 01);
            row
        })
        .collect();
    let charged = settled(&rows, OptionType::Ce, Side::Buy, 24_000, ONE_PAISA);
    assert_eq!(charged.components.stt, None);
    assert_eq!(charged.components.stamp_duty, None);
    assert_eq!(charged.exact_e27, None);
    assert_eq!(charged.unknown, ["stt", "stamp_duty"]);
}

#[test]
fn only_a_stock_option_in_the_money_is_a_delivery() {
    let call = OptionType::Ce;
    assert_eq!(
        Delivery::of(STOCK_OPTION, call, Side::Buy, 24_537, 537),
        Some(Delivery {
            side: Side::Buy,
            price_paise: 24_537
        })
    );
    assert_eq!(
        Delivery::of(STOCK_OPTION, OptionType::Pe, Side::Sell, 24_537, 463),
        Some(Delivery {
            side: Side::Buy,
            price_paise: 24_537
        })
    );
    assert_eq!(Delivery::of(STOCK_OPTION, call, Side::Buy, 24_537, 0), None);
    let index = InstrumentKind::IndexOption;
    assert_eq!(
        Delivery::of(index, call, Side::Buy, 2_453_700, 53_700),
        None
    );
}
