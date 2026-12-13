use super::*;
use crate::costs::support::{tables, trade};
use crate::results::fills::FillReason;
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
fn on_candles_an_option_sale_s_percentage_stops_at_the_5_paise_floor() {
    let sold = sale(6);
    let half = Percentage {
        ppb: 500_000_000,
        scope: SlippageScope::EveryFill,
    };
    let floor = sale_floor(
        &sold,
        InstrumentKind::IndexOption,
        true,
        &SaleFloors::default(),
    );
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
    let floor = sale_floor(
        &above,
        InstrumentKind::IndexOption,
        true,
        &SaleFloors::default(),
    );
    assert_eq!(floored_cost_nano(&above, half, floor), 5_000 * 65 * NANO);
    let under = sale(3);
    let floor = sale_floor(
        &under,
        InstrumentKind::IndexOption,
        true,
        &SaleFloors::default(),
    );
    assert_eq!(floored_price_nano(&under, half.ppb, floor), 3 * NANO);
    assert_eq!(floored_cost_nano(&under, half, floor), 0);
}

#[test]
fn no_floor_for_a_purchase_a_future_an_equity_or_a_per_second_run() {
    let sold = sale(6);
    let bought = Fill {
        side: Side::Buy,
        ..sold.clone()
    };
    assert_eq!(
        sale_floor(
            &bought,
            InstrumentKind::IndexOption,
            true,
            &SaleFloors::default()
        ),
        None
    );
    assert_eq!(
        sale_floor(
            &sold,
            InstrumentKind::IndexOption,
            false,
            &SaleFloors::default()
        ),
        None
    );
    for kind in [
        InstrumentKind::IndexFuture,
        InstrumentKind::StockFuture,
        InstrumentKind::Equity,
        InstrumentKind::EquityIntraday,
        InstrumentKind::EquityDelivery,
    ] {
        assert_eq!(sale_floor(&sold, kind, true, &SaleFloors::default()), None);
    }
    assert_eq!(floored_price_nano(&sold, 500_000_000, None), 3 * NANO);
}

mod equity_kind {
    use super::super::trade_kind;
    use crate::results::fills::{ChargeComponents, DecisionPrices, Fill, FillReason, Side};
    use crate::results::settings::DayOfWeek;
    use crate::results::trades::Trade;
    use crate::tables::InstrumentKind::{
        self, EquityDelivery, EquityIntraday, IndexFuture, IndexOption, StockFuture, StockOption,
    };
    use time::Date;
    use time::macros::date;

    const ENTRY: Date = date!(2026 - 10 - 29);
    const LATER: Date = date!(2026 - 10 - 30);

    fn exit(date: Date, unfilled_at_close: bool) -> Fill {
        Fill {
            fill_id: 2,
            ts: 0,
            date,
            decision_ts: 0,
            security_id: 500,
            leg: 0,
            side: Side::Sell,
            opens: false,
            quantity: 1,
            lots: 1,
            lot_size: 1,
            lot_size_verified: true,
            fill_price: 100,
            decision: DecisionPrices {
                ltp: None,
                bid: None,
                ask: None,
            },
            spread_slippage: None,
            charges: ChargeComponents::default(),
            fill_delay_seconds: 0,
            filled_at_decision_touch: false,
            unfilled_at_close,
            displayed_qty: None,
            exceeded_displayed_qty: false,
            settlement_approximate: false,
            reason: FillReason::StopLoss,
        }
    }

    fn trade(expiry: Option<Date>) -> Trade {
        Trade {
            trade_id: 1,
            leg: 0,
            security_id: 500,
            underlying: "M&M".into(),
            option_type: None,
            strike: None,
            expiry,
            dte: None,
            entry_ts: 0,
            exit_ts: None,
            entry_date: ENTRY,
            weekday: DayOfWeek::of(ENTRY),
            side: Side::Buy,
            quantity: 1,
            entry_price: 100,
            exit_price: None,
            gross_pnl: None,
            spread_slippage: None,
            charges: None,
            net_pnl: None,
            mae: 0,
            mfe: 0,
            holding_seconds: None,
            exit_reason: FillReason::StopLoss,
            re_entry_count: 0,
            entry_fill_id: 1,
            exit_fill_id: Some(2),
            vix_entry: None,
        }
    }

    fn kind_of(exit: Option<&Fill>, run: InstrumentKind) -> InstrumentKind {
        trade_kind(&trade(None), exit, run)
    }

    #[test]
    fn an_equity_trade_is_charged_by_when_it_closed_not_by_the_run_s_strategy_type() {
        assert_eq!(
            kind_of(Some(&exit(ENTRY, false)), EquityDelivery),
            EquityIntraday
        );
        assert_eq!(
            kind_of(Some(&exit(LATER, false)), EquityDelivery),
            EquityDelivery
        );
        assert_eq!(
            kind_of(Some(&exit(ENTRY, false)), EquityIntraday),
            EquityIntraday
        );
    }

    #[test]
    fn an_equity_trade_with_no_real_exit_stays_delivery() {
        assert_eq!(kind_of(None, EquityDelivery), EquityDelivery);
        assert_eq!(
            kind_of(Some(&exit(ENTRY, true)), EquityDelivery),
            EquityDelivery
        );
    }

    #[test]
    fn a_stock_future_beside_an_equity_keeps_its_own_kind_when_it_closes_the_same_day() {
        let future = trade(Some(date!(2026 - 11 - 24)));
        let closed = exit(ENTRY, false);
        assert_eq!(
            trade_kind(&future, Some(&closed), EquityDelivery),
            StockFuture
        );
    }

    #[test]
    fn an_option_trade_is_a_stock_option_in_a_stock_s_run_and_an_index_option_otherwise() {
        let mut option = trade(Some(date!(2026 - 11 - 24)));
        option.option_type = Some(crate::results::trades::OptionType::Pe);
        let closed = exit(ENTRY, false);
        for run in [StockOption, StockFuture, EquityIntraday, EquityDelivery] {
            assert_eq!(trade_kind(&option, Some(&closed), run), StockOption);
        }
        for run in [IndexOption, IndexFuture] {
            assert_eq!(trade_kind(&option, Some(&closed), run), IndexOption);
        }
    }
}

#[test]
fn on_candles_a_sale_s_percentage_stops_at_its_recorded_tick_not_always_5_paise() {
    let sold = sale(6);
    let floor = FillFloor {
        tick_paise: 1,
        source: crate::costs::ticks::TickSource::Dhan,
    };
    let recorded = SaleFloors {
        floors: std::collections::BTreeMap::from([(sold.fill_id, floor)]),
    };
    let floor = sale_floor(&sold, InstrumentKind::StockOption, true, &recorded);
    assert_eq!(floor, Some(1));
    assert_eq!(floored_price_nano(&sold, 500_000_000, floor), 3 * NANO);
    assert_eq!(floored_price_nano(&sold, 900_000_000, floor), NANO);
    let unrecorded = SaleFloors::default();
    assert_eq!(
        sale_floor(&sold, InstrumentKind::StockOption, true, &unrecorded),
        None
    );
}
