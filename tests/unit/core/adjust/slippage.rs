use super::*;
use crate::costs::support::{tables, trade};
use crate::results::fills::{ChargeComponents, FillReason};
use crate::results::floors::{FillFloor, SaleFloors};
use crate::results::support::fill;

fn sale(paise: i64) -> Fill {
    Fill {
        fill_price: paise,
        side: Side::Sell,
        opens: true,
        quantity: 65,
        reason: FillReason::Entry,
        ..fill(1)
    }
}

const HALF_PERCENT: Percentage = Percentage {
    ppb: 5_000_000,
    scope: SlippageScope::EveryFill,
};

#[test]
fn a_sale_of_100_rupees_at_half_a_percent_is_booked_at_99_50_and_a_purchase_at_100_50() {
    let sold = sale(10_000);
    assert_eq!(moved_price_nano(&sold, 5_000_000), 9_950 * NANO);
    let bought = Fill {
        side: Side::Buy,
        ..sold.clone()
    };
    assert_eq!(moved_price_nano(&bought, 5_000_000), 10_050 * NANO);
    let booked = book(
        &sold,
        Some(HALF_PERCENT),
        &tables(true),
        Exchange::Nse,
        InstrumentKind::IndexOption,
        None,
    );
    assert_eq!(booked.pct_nano, Some(3_250 * NANO));
    let moved = trade(
        sold.date,
        Exchange::Nse,
        InstrumentKind::IndexOption,
        Side::Sell,
        9_950,
        65,
    );
    let expected = charge(&tables(true), &moved);
    assert_eq!(booked.charged, Some(expected));
}

#[test]
fn a_moved_price_and_its_percentage_stay_exact_below_the_paisa() {
    let sold = sale(10_140);
    assert_eq!(moved_price_nano(&sold, 5_000_000), 10_140 * 995_000_000);
    let booked = book(
        &sold,
        Some(HALF_PERCENT),
        &tables(true),
        Exchange::Nse,
        InstrumentKind::IndexOption,
        None,
    );
    assert_eq!(booked.pct_nano, Some(10_140 * 5_000_000 * 65));
}

#[test]
fn a_scope_narrows_the_percentage_to_entries_or_exits() {
    let entry = sale(10_000);
    let exit = Fill {
        opens: false,
        side: Side::Buy,
        ..sale(10_000)
    };
    assert!(
        in_scope(SlippageScope::EveryFill, &entry) && in_scope(SlippageScope::EveryFill, &exit)
    );
    assert!(
        in_scope(SlippageScope::EntryOnly, &entry) && !in_scope(SlippageScope::EntryOnly, &exit)
    );
    assert!(!in_scope(SlippageScope::ExitOnly, &entry) && in_scope(SlippageScope::ExitOnly, &exit));
    let entries = Percentage {
        scope: SlippageScope::EntryOnly,
        ..HALF_PERCENT
    };
    let booked = book(
        &exit,
        Some(entries),
        &tables(true),
        Exchange::Nse,
        InstrumentKind::IndexOption,
        None,
    );
    assert_eq!(booked.pct_nano, Some(0));
    let unmoved = trade(
        exit.date,
        Exchange::Nse,
        InstrumentKind::IndexOption,
        Side::Buy,
        10_000,
        65,
    );
    assert_eq!(booked.charged, Some(charge(&tables(true), &unmoved)));
}

#[test]
fn with_no_percentage_nothing_moves_and_an_unfilled_exit_carries_no_charge() {
    let sold = sale(10_000);
    let booked = book(
        &sold,
        None,
        &tables(true),
        Exchange::Nse,
        InstrumentKind::IndexOption,
        None,
    );
    assert_eq!(booked.pct_nano, None);
    let unmoved = trade(
        sold.date,
        Exchange::Nse,
        InstrumentKind::IndexOption,
        Side::Sell,
        10_000,
        65,
    );
    assert_eq!(booked.charged, Some(charge(&tables(true), &unmoved)));
    let unfilled = Fill {
        unfilled_at_close: true,
        charges: ChargeComponents::default(),
        ..sold
    };
    let booked = book(
        &unfilled,
        Some(HALF_PERCENT),
        &tables(true),
        Exchange::Nse,
        InstrumentKind::IndexOption,
        None,
    );
    assert_eq!(booked.charged, None);
    let known = ChargeComponents {
        stt: Some(0),
        ..ChargeComponents::default()
    };
    let at_the_last_trade = Fill {
        charges: known,
        ..unfilled
    };
    let booked = book(
        &at_the_last_trade,
        None,
        &tables(true),
        Exchange::Nse,
        InstrumentKind::IndexOption,
        None,
    );
    assert_eq!(booked.charged, Some(charge(&tables(true), &unmoved)));
}

#[test]
fn a_settlement_is_outside_every_percentage_scope_and_keeps_its_stored_charges() {
    let settlement = Fill {
        fill_price: 20_000,
        side: Side::Sell,
        opens: false,
        settlement_approximate: true,
        reason: FillReason::Expiry,
        charges: crate::results::fills::ChargeComponents {
            stt_on_exercise: Some(1_950 * NANO),
            ..crate::results::fills::ChargeComponents {
                stt: Some(0),
                exchange_txn: Some(0),
                sebi_fee: Some(0),
                stamp_duty: Some(0),
                ipft: Some(0),
                clearing: Some(0),
                brokerage: Some(0),
                gst: Some(0),
                stt_on_exercise: None,
            }
        },
        ..sale(20_000)
    };
    let before = settlement.clone();
    for scope in [
        SlippageScope::EveryFill,
        SlippageScope::EntryOnly,
        SlippageScope::ExitOnly,
    ] {
        assert!(!in_scope(scope, &settlement));
        assert_eq!(moved_price_nano(&settlement, 50_000_000), 20_000 * NANO);
        let booked = book(
            &settlement,
            Some(Percentage {
                ppb: 50_000_000,
                scope,
            }),
            &tables(true),
            Exchange::Nse,
            InstrumentKind::IndexOption,
            None,
        );
        assert_eq!(booked.pct_nano, Some(0));
        assert_eq!(booked.charged.unwrap().components, settlement.charges);
    }
    assert_eq!(settlement, before);
    let unknown = Fill {
        charges: crate::results::fills::ChargeComponents::default(),
        ..settlement
    };
    let booked = book(
        &unknown,
        None,
        &tables(true),
        Exchange::Nse,
        InstrumentKind::IndexOption,
        None,
    );
    assert_eq!(booked.charged.unwrap().exact_e27, None);
}

#[test]
fn an_option_sale_s_percentage_stops_at_the_5_paise_floor() {
    let sold = sale(6);
    let half = Percentage {
        ppb: 500_000_000,
        scope: SlippageScope::EveryFill,
    };
    let floor = sale_floor(&sold, InstrumentKind::IndexOption, &SaleFloors::default());
    assert_eq!(floor, Some(5));
    assert_eq!(floored_price_nano(&sold, half.ppb, floor), 5 * NANO);
    assert_eq!(floored_cost_nano(&sold, half, floor), 65 * NANO);
    let booked = book(
        &sold,
        Some(half),
        &tables(true),
        Exchange::Nse,
        InstrumentKind::IndexOption,
        floor,
    );
    assert_eq!(booked.pct_nano, Some(65 * NANO));
    let at_floor = trade(
        sold.date,
        Exchange::Nse,
        InstrumentKind::IndexOption,
        Side::Sell,
        5,
        65,
    );
    assert_eq!(booked.charged, Some(charge(&tables(true), &at_floor)));
    let above = sale(10_000);
    let floor = sale_floor(&above, InstrumentKind::IndexOption, &SaleFloors::default());
    assert_eq!(floored_cost_nano(&above, half, floor), 5_000 * 65 * NANO);
    let under = sale(3);
    let floor = sale_floor(&under, InstrumentKind::IndexOption, &SaleFloors::default());
    assert_eq!(floored_price_nano(&under, half.ppb, floor), 3 * NANO);
    assert_eq!(floored_cost_nano(&under, half, floor), 0);
}

#[test]
fn no_floor_for_a_purchase_a_future_or_an_equity_and_a_per_second_sale_floors_too() {
    let sold = sale(6);
    let bought = Fill {
        side: Side::Buy,
        ..sold.clone()
    };
    assert_eq!(
        sale_floor(&bought, InstrumentKind::IndexOption, &SaleFloors::default()),
        None
    );
    assert_eq!(
        sale_floor(&sold, InstrumentKind::IndexOption, &SaleFloors::default()),
        Some(5)
    );
    for kind in [
        InstrumentKind::IndexFuture,
        InstrumentKind::StockFuture,
        InstrumentKind::Equity,
        InstrumentKind::EquityIntraday,
        InstrumentKind::EquityDelivery,
    ] {
        assert_eq!(sale_floor(&sold, kind, &SaleFloors::default()), None);
    }
    assert_eq!(floored_price_nano(&sold, 500_000_000, None), 3 * NANO);
}

#[test]
fn a_sale_s_percentage_stops_at_its_recorded_tick_not_always_5_paise() {
    let sold = sale(6);
    let floor = FillFloor {
        tick_paise: 1,
        source: crate::costs::ticks::TickSource::Dhan,
    };
    let recorded = SaleFloors {
        floors: std::collections::BTreeMap::from([(sold.fill_id, floor)]),
    };
    let floor = sale_floor(&sold, InstrumentKind::StockOption, &recorded);
    assert_eq!(floor, Some(1));
    assert_eq!(floored_price_nano(&sold, 500_000_000, floor), 3 * NANO);
    assert_eq!(floored_price_nano(&sold, 900_000_000, floor), NANO);
    let unrecorded = SaleFloors::default();
    assert_eq!(
        sale_floor(&sold, InstrumentKind::StockOption, &unrecorded),
        Some(1)
    );
}

#[test]
fn a_moved_option_price_lands_on_its_tick_a_purchase_rounded_up_and_a_sale_down() {
    let unrecorded = SaleFloors::default();
    let sold = sale(10_000);
    let bought = Fill {
        side: Side::Buy,
        ..sold.clone()
    };
    let tiny = Percentage {
        ppb: 1_200_000,
        scope: SlippageScope::EveryFill,
    };
    let index = InstrumentKind::IndexOption;
    let (sold_tick, bought_tick) = (
        fill_tick(&sold, index, &unrecorded),
        fill_tick(&bought, index, &unrecorded),
    );
    assert_eq!((sold_tick, bought_tick), (Some(5), Some(5)));
    assert_eq!(floored_price_nano(&sold, tiny.ppb, sold_tick), 9_985 * NANO);
    assert_eq!(
        floored_price_nano(&bought, tiny.ppb, bought_tick),
        10_015 * NANO
    );
    assert_eq!(floored_cost_nano(&sold, tiny, sold_tick), 15 * 65 * NANO);
    assert_eq!(
        floored_cost_nano(&bought, tiny, bought_tick),
        15 * 65 * NANO
    );
    let booked = book(
        &bought,
        Some(tiny),
        &tables(true),
        Exchange::Nse,
        index,
        bought_tick,
    );
    assert_eq!(booked.pct_nano, Some(15 * 65 * NANO));
    let on_tick = trade(bought.date, Exchange::Nse, index, Side::Buy, 10_015, 65);
    assert_eq!(booked.charged, Some(charge(&tables(true), &on_tick)));
    let stock = sale(10_140);
    let stock_bought = Fill {
        side: Side::Buy,
        ..stock.clone()
    };
    let tick = fill_tick(&stock, InstrumentKind::StockOption, &unrecorded);
    assert_eq!(tick, Some(1));
    assert_eq!(floored_price_nano(&stock, 5_000_000, tick), 10_089 * NANO);
    assert_eq!(
        floored_price_nano(&stock_bought, 5_000_000, tick),
        10_191 * NANO
    );
}

#[test]
fn an_unmoved_fill_keeps_its_price_and_a_fill_with_no_known_tick_stays_exact() {
    let off_tick = sale(10_003);
    assert_eq!(floored_price_nano(&off_tick, 0, Some(5)), 10_003 * NANO);
    let bought = Fill {
        side: Side::Buy,
        ..sale(10_000)
    };
    for kind in [InstrumentKind::IndexFuture, InstrumentKind::Equity] {
        let tick = fill_tick(&bought, kind, &SaleFloors::default());
        assert_eq!(tick, None);
        assert_eq!(
            floored_price_nano(&bought, 1_200_000, tick),
            10_000 * (NANO + 1_200_000)
        );
    }
}

#[test]
fn a_recorded_purchase_tick_rounds_its_purchase_and_floors_no_purchase() {
    let bought = Fill {
        side: Side::Buy,
        ..sale(6)
    };
    let floor = FillFloor {
        tick_paise: 1,
        source: crate::costs::ticks::TickSource::Dhan,
    };
    let recorded = SaleFloors {
        floors: std::collections::BTreeMap::from([(bought.fill_id, floor)]),
    };
    let tick = fill_tick(&bought, InstrumentKind::StockOption, &recorded);
    assert_eq!(tick, Some(1));
    assert_eq!(floored_price_nano(&bought, 120_000_000, tick), 7 * NANO);
    assert_eq!(
        sale_floor(&bought, InstrumentKind::StockOption, &recorded),
        None
    );
}

#[test]
fn a_future_s_view_rounds_to_its_recorded_tick_and_never_floors_its_sale() {
    let tick = FillFloor {
        tick_paise: 15,
        source: crate::costs::ticks::TickSource::Nse,
    };
    let recorded = SaleFloors {
        floors: std::collections::BTreeMap::from([(sale(40).fill_id, tick)]),
    };
    for (key, kind) in [
        ("FUT:NFO:NIFTY:2026-11-24", InstrumentKind::IndexFuture),
        ("SFUT:NFO:M&M:2026-11-24", InstrumentKind::StockFuture),
    ] {
        let sold = |price| Fill {
            key: crate::instrument::InstrumentKey::parse(key).unwrap(),
            ..sale(price)
        };
        let tick = fill_tick(&sold(40), kind, &recorded);
        assert_eq!(tick, Some(15), "{key}");
        assert_eq!(sale_floor(&sold(40), kind, &recorded), None, "{key}");
        assert_eq!(floored_price_nano(&sold(40), 500_000_000, tick), 15 * NANO);
        assert_eq!(floored_price_nano(&sold(40), 900_000_000, tick), 0, "{key}");
    }
}
