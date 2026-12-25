use super::*;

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
