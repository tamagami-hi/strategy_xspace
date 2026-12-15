use super::*;
use crate::costs::day::DayCharges;
use crate::costs::freeze::Freezes;
use crate::costs::support::{NANO, day, seeded_charges, tables, trade};
use crate::costs::units::E27;
use crate::tables::BrokeragePlanRow;
use time::macros::date;

const OPTION: InstrumentKind = InstrumentKind::IndexOption;
const FUTURE: InstrumentKind = InstrumentKind::IndexFuture;

fn example_a(on: Date, plan: bool) -> (Charged, Charged) {
    let tables = tables(plan);
    let sell = trade(on, Exchange::Nse, OPTION, Side::Sell, 10_000, 65);
    let buy = trade(on, Exchange::Nse, OPTION, Side::Buy, 8_000, 65);
    (charge(&tables, &sell), charge(&tables, &buy))
}

fn example_b(on: Date) -> (Charged, Charged) {
    let tables = tables(true);
    let buy = trade(on, Exchange::Nse, FUTURE, Side::Buy, 2_500_000, 65);
    let sell = trade(on, Exchange::Nse, FUTURE, Side::Sell, 2_500_000, 65);
    (charge(&tables, &buy), charge(&tables, &sell))
}

fn exact(pair: &(Charged, Charged)) -> i128 {
    pair.0.exact_e27.unwrap() + pair.1.exact_e27.unwrap()
}

fn day_total(pair: &(Charged, Charged), kind: InstrumentKind) -> Option<i64> {
    let mut day = DayCharges::default();
    day.add(Exchange::Nse, kind, &pair.0);
    day.add(Exchange::Nse, kind, &pair.1);
    day.total_paise()
}

#[test]
fn the_reference_s_example_a_is_62_0251_unrounded_and_62_03_for_the_day() {
    let pair = example_a(date!(2026 - 10 - 29), true);
    let sell = pair.0.components;
    assert_eq!(sell.stt, Some(975 * NANO));
    assert_eq!(sell.exchange_txn, Some(230_944_350_000));
    assert_eq!(sell.sebi_fee, Some(650_000_000));
    assert_eq!(sell.ipft, Some(650_000));
    assert_eq!(sell.stamp_duty, Some(0));
    assert_eq!(sell.stt_on_exercise, Some(0));
    assert_eq!(sell.clearing, Some(0));
    assert_eq!(sell.brokerage, Some(2_000 * NANO));
    assert_eq!(sell.gst, Some(401_687_100_000));
    let buy = pair.1.components;
    assert_eq!(buy.stt, Some(0));
    assert_eq!(buy.exchange_txn, Some(184_755_480_000));
    assert_eq!(buy.stamp_duty, Some(15_600_000_000));
    assert_eq!(buy.gst, Some(393_349_680_000));
    assert_eq!(exact(&pair), 6_202_507_780_000 * NANO * NANO);
    assert_eq!(
        sell.total().unwrap() + buy.total().unwrap(),
        6_202_507_780_000
    );
    let rupees = exact(&pair) as f64 / E27 as f64 / 100.0;
    assert_eq!(format!("{rupees:.4}"), "62.0251");
    assert_eq!(day_total(&pair, OPTION), Some(6_203));
    assert_eq!(130_000 - day_total(&pair, OPTION).unwrap(), 123_797);
}

#[test]
fn the_reference_s_example_b_is_966_2155_unrounded_and_966_22_for_the_day() {
    let pair = example_b(date!(2026 - 10 - 29));
    let buy = pair.0.components;
    assert_eq!(buy.exchange_txn, Some(2_973_587_500_000));
    assert_eq!(buy.stamp_duty, Some(3_250 * NANO));
    assert_eq!(buy.ipft, Some(162_500_000));
    assert_eq!(buy.brokerage, Some(2_000 * NANO));
    assert_eq!(pair.1.components.stt, Some(81_250 * NANO));
    assert_eq!(exact(&pair), 9_662_155 * E27 / 100);
    assert_eq!(day_total(&pair, FUTURE), Some(96_622));
}

#[test]
fn the_same_trades_on_2026_03_15_take_that_day_s_stt() {
    let a = example_a(date!(2026 - 03 - 15), true);
    assert_eq!(a.0.components.stt, Some(650 * NANO));
    assert_eq!(exact(&a), 5_877_507_780_000 * NANO * NANO);
    let b = example_b(date!(2026 - 03 - 15));
    assert_eq!(b.1.components.stt, Some(32_500 * NANO));
    assert_eq!(exact(&b), 4_787_155 * E27 / 100);
}

#[test]
fn a_sensex_fill_is_charged_from_bse_s_rows_and_a_nifty_one_from_nse_s() {
    let tables = tables(true);
    let on = date!(2026 - 10 - 29);
    let sensex = charge(
        &tables,
        &trade(on, Exchange::Bse, OPTION, Side::Sell, 20_000, 20),
    );
    assert_eq!(sensex.components.exchange_txn, Some(130 * NANO));
    assert_eq!(sensex.components.ipft, Some(0));
    assert_eq!(sensex.components.stt, Some(600 * NANO));
    assert_eq!(sensex.components.sebi_fee, Some(400_000_000));
    assert_eq!(sensex.components.gst, Some(383_472_000_000));
    assert_eq!(sensex.exact_e27, Some(3_113_872 * E27 / 1_000));
    let nifty = charge(
        &tables,
        &trade(on, Exchange::Nse, OPTION, Side::Sell, 20_000, 20),
    );
    assert_eq!(nifty.components.exchange_txn, Some(142_119_600_000));
    assert_eq!(nifty.components.ipft, Some(400_000));
    assert_eq!(nifty.components.gst, Some(385_653_600_000));
}

#[test]
fn with_no_brokerage_plan_none_is_booked_or_taxed() {
    let (sell, buy) = example_a(date!(2026 - 10 - 29), false);
    assert_eq!(sell.components.brokerage, Some(0));
    assert_eq!(sell.components.gst, Some(41_687_100_000));
    assert_eq!(buy.components.gst, Some(33_349_680_000));
    assert!(sell.unknown.is_empty());
}

#[test]
fn a_fill_before_a_component_s_first_row_has_that_component_unknown() {
    let tables = tables(true);
    let early = charge(
        &tables,
        &trade(
            day("2019-01-01"),
            Exchange::Nse,
            OPTION,
            Side::Buy,
            10_000,
            65,
        ),
    );
    assert_eq!(early.components.exchange_txn, None);
    assert_eq!(early.components.sebi_fee, None);
    assert_eq!(early.components.stamp_duty, None);
    assert_eq!(early.components.stt, Some(0));
    assert_eq!(early.exact_e27, None);
    assert_eq!(
        early.unknown,
        [
            "exchange_txn",
            "sebi_fee",
            "stamp_duty",
            "ipft",
            "brokerage",
            "gst"
        ]
    );
    let mut day = DayCharges::default();
    day.add(Exchange::Nse, OPTION, &early);
    assert_eq!(day.total_paise(), None);
}

#[test]
fn rows_used_are_listed_and_an_unverified_one_labels_the_fill() {
    let (sell, _) = example_a(date!(2026 - 10 - 29), true);
    assert!(sell.unverified);
    assert_eq!(sell.rows, [2, 10, 3, 11, 5]);
    assert_eq!(sell.brokerage_row, Some(7));
    let (unplanned, _) = example_a(date!(2026 - 10 - 29), false);
    assert_eq!(unplanned.brokerage_row, None);
}

#[test]
fn a_moved_price_is_charged_exactly_and_each_part_rounded_up_to_the_nano_paisa() {
    let tables = tables(true);
    let on = date!(2026 - 10 - 29);
    let mut moved = trade(on, Exchange::Nse, OPTION, Side::Sell, 10_140, 65);
    moved.price_nano = 10_140 * (NANO - 5_000_000);
    let charged = charge(&tables, &moved);
    assert_eq!(charged.components.exchange_txn, Some(233_006_683_046));
    assert_eq!(charged.components.stt, Some(983_706_750_000));
    assert_eq!(charged.exact_e27, Some(3_619_429_259_153 * NANO * NANO));
}

fn exercised(holder: Side, on: Date) -> Settlement {
    Settlement {
        date: on,
        exchange: Exchange::Nse,
        kind: OPTION,
        holder,
        cash_paise: 20_000,
        quantity: 65,
        delivery: None,
    }
}

#[test]
fn exercise_stt_is_on_the_holder_s_intrinsic_not_a_normal_sale() {
    let settlement = exercised(Side::Buy, date!(2026 - 04 - 01));
    let charged = charge_settlement(&tables(true), &settlement);
    assert_eq!(charged.components.stt_on_exercise, Some(1_950 * NANO));
    assert_eq!(charged.components.stt, Some(0));
    assert_eq!(charged.components.brokerage, Some(0));
    assert_eq!(charged.components.exchange_txn, Some(0));
    assert_eq!(charged.components.gst, Some(0));
    assert_eq!(charged.components.stamp_duty, Some(0));
    assert_eq!(charged.exact_e27, Some(1_950 * E27));
    assert_eq!(charged.rows, [7]);
    assert!(charged.unverified);
    let mut day = DayCharges::default();
    day.add(Exchange::Nse, OPTION, &charged);
    assert_eq!(day.total_paise(), Some(1_950));
    let charged = charge_settlement(&tables(false), &settlement);
    assert_eq!(charged.components.stt_on_exercise, Some(1_950 * NANO));
    assert_eq!(charged.exact_e27, Some(1_950 * E27));
}

#[test]
fn exercise_rates_are_date_effective_and_a_missing_rate_stays_unknown() {
    let mut settlement = exercised(Side::Buy, date!(2026 - 03 - 31));
    let charged = charge_settlement(&tables(false), &settlement);
    assert_eq!(charged.components.stt_on_exercise, Some(1_625 * NANO));
    assert_eq!(charged.rows, [6]);
    settlement.date = date!(2026 - 04 - 01);
    let charged = charge_settlement(&tables(false), &settlement);
    assert_eq!(charged.components.stt_on_exercise, Some(1_950 * NANO));
    assert_eq!(charged.exact_e27, Some(1_950 * E27));
    assert_eq!(charged.rows, [7]);
    assert!(charged.unknown.is_empty());
    settlement.date = date!(2024 - 09 - 30);
    let unknown = charge_settlement(&tables(false), &settlement);
    assert_eq!(unknown.components.stt_on_exercise, None);
    assert_eq!(unknown.unknown, ["stt_on_exercise"]);
}

#[test]
fn shorts_and_worthless_options_never_pay_the_purchaser_s_exercise_stt() {
    for (holder, cash) in [(Side::Sell, 20_000), (Side::Buy, 0)] {
        let settlement = Settlement {
            cash_paise: cash,
            ..exercised(holder, date!(2026 - 04 - 01))
        };
        let charged = charge_settlement(&tables(true), &settlement);
        assert_eq!(charged.components.total(), Some(0));
        assert_eq!(charged.exact_e27, Some(0));
        assert!(charged.unknown.is_empty());
        assert!(charged.rows.is_empty());
    }
}

#[path = "settlement_answers.rs"]
mod answers;

#[path = "stock_delivery.rs"]
mod stock_delivery;

#[test]
fn a_nifty_order_above_the_freeze_quantity_pays_brokerage_on_each_slice() {
    let sell = trade(
        date!(2026 - 10 - 01),
        Exchange::Nse,
        OPTION,
        Side::Sell,
        500,
        1_950,
    );
    let sliced = charge(&crate::costs::support::frozen("NIFTY"), &sell);
    assert_eq!(sliced.components.brokerage, Some(4_000 * NANO));
    let slicing = sliced.brokerage_slicing.unwrap();
    assert_eq!(
        (slicing.orders, slicing.freeze.map(|freeze| freeze.qty)),
        (2, Some(1_800))
    );
    assert!(!sliced.brokerage_floor());
    assert!(sliced.unverified);
    let unsliced = charge(&tables(true), &sell);
    assert_eq!(unsliced.components.brokerage, Some(2_000 * NANO));
    assert_eq!(
        unsliced.brokerage_slicing.map(|slicing| slicing.orders),
        Some(1)
    );
    assert!(unsliced.brokerage_floor());
    let none = charge(&tables(false), &sell);
    assert_eq!(none.brokerage_slicing, None);
    assert!(!none.brokerage_floor());
}

#[test]
fn an_exact_multiple_of_the_freeze_quantity_pays_brokerage_on_its_slices_only() {
    let sell = trade(
        date!(2026 - 10 - 01),
        Exchange::Nse,
        OPTION,
        Side::Sell,
        500,
        3_600,
    );
    let sliced = charge(&crate::costs::support::frozen("NIFTY"), &sell);
    assert_eq!(sliced.components.brokerage, Some(4_000 * NANO));
    assert_eq!(
        sliced.brokerage_slicing.map(|slicing| slicing.orders),
        Some(2)
    );
}

#[test]
fn a_sell_row_and_a_both_row_from_one_date_leave_that_component_unknown() {
    let mut rows = seeded_charges().to_vec();
    let stt = rows
        .iter()
        .filter(|row| {
            row.exchange == Exchange::Nse
                && row.instrument_kind == OPTION
                && row.component == ChargeComponent::Stt
        })
        .max_by_key(|row| row.effective_from)
        .cloned()
        .expect("a seeded STT row");
    rows.push(ChargeRow {
        id: 99,
        side: ChargeSide::Both,
        ..stt
    });
    let tables = Tables {
        charges: &rows,
        plan: None,
    };
    let sell = charge(
        &tables,
        &trade(
            date!(2026 - 10 - 29),
            Exchange::Nse,
            OPTION,
            Side::Sell,
            20_000,
            75,
        ),
    );
    assert_eq!(sell.components.stt, None);
    assert!(sell.unknown.contains(&"stt"));
    assert!(!sell.rows.contains(&99));
}

#[test]
fn an_equity_leg_s_brokerage_is_one_order_and_never_a_floor() {
    let rows = [BrokeragePlanRow {
        id: 9,
        name: "flat 20".to_string(),
        instrument_kind: InstrumentKind::EquityIntraday,
        per_order_paise: Some(2_000),
        pct_ppb: None,
        cap_paise: None,
        effective_from: date!(2024 - 01 - 01),
        verified: true,
    }];
    let tables = Tables {
        charges: seeded_charges(),
        plan: Some(Plan {
            name: "flat 20",
            rows: &rows,
            freezes: Freezes::NONE,
        }),
    };
    let sell = trade(
        date!(2026 - 10 - 01),
        Exchange::Nse,
        InstrumentKind::EquityIntraday,
        Side::Sell,
        250_000,
        20_000,
    );
    let charged = charge(&tables, &sell);
    assert_eq!(charged.components.brokerage, Some(2_000 * NANO));
    assert_eq!(charged.brokerage_row, Some(9));
    assert_eq!(charged.brokerage_slicing, None);
    assert!(!charged.brokerage_floor());
}
