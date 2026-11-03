use super::*;
use crate::costs::support::{tables, trade};
use crate::results::fills::FillReason;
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
    );
    assert_eq!(booked.charged.unwrap().exact_e27, None);
}
