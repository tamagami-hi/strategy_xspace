use super::support::{
    Leg, Quote, STRIKE, attribute, frame, hand_trade, hand_view, ms, parts_sum, rates, row_on,
    view_day, write_day,
};
use crate::exposure::attribution::{
    GROSS_UNKNOWN, NO_CARRIED_VALUE, NO_COMPLETE_READ, NO_MARKET_DATA, NO_RISK_FREE_RATE,
};
use crate::results::fills::Side;
use crate::results::trades::OptionType;
use crate::tables::RiskFreeRateRow;
use time::macros::{date, time};
use time::{Date, Time};

const DAY: Date = date!(2026 - 10 - 26);
const NEXT: Date = date!(2026 - 10 - 27);
const EXPIRY: Date = date!(2026 - 11 - 03);

fn quote(call: i64, put: i64) -> Quote {
    Quote {
        strike: STRIKE,
        call: [call, call - 10, call + 10],
        put: [put, put - 10, put + 10],
    }
}

fn no_bid_on_the_call(call: i64, put: i64) -> Quote {
    Quote {
        call: [call, 0, call + 10],
        ..quote(call, put)
    }
}

fn call_leg(entry: (Time, i64), exit: Option<(Time, i64)>) -> Leg {
    Leg {
        id: 1,
        option_type: OptionType::Ce,
        side: Side::Sell,
        expiry: EXPIRY,
        entry: (ms(DAY, entry.0), entry.1),
        exit: exit.map(|(at, price)| (ms(DAY, at), price)),
    }
}

#[test]
fn a_missing_bid_at_a_read_lengthens_the_step_and_is_counted() {
    let root = tempfile::tempdir().unwrap();
    let frames = [
        frame(ms(DAY, time!(09:20:01)), &[quote(10_000, 9_000)]),
        frame(
            ms(DAY, time!(09:25:00)),
            &[no_bid_on_the_call(10_500, 8_500)],
        ),
        frame(ms(DAY, time!(09:30:00)), &[quote(11_000, 8_000)]),
    ];
    write_day(root.path(), DAY, EXPIRY, &frames);
    let leg = call_leg((time!(09:20:01), 9_990), Some((time!(09:30:00), 11_010)));
    let gross = -65 * (11_010 - 9_990);
    let stored = hand_view(
        vec![hand_trade(&leg, DAY)],
        vec![view_day(DAY, Some(gross))],
    );
    let read = attribute(root.path(), &stored, &rates());
    let row = row_on(&read.attributed, DAY);
    assert_eq!((row.reads, row.reads_unknown), (2, 1));
    assert_eq!(row.longest_step_seconds, 599);
    assert_eq!(row.unread, Some(0));
    assert_eq!(row.execution, Some(-65 * 10 + -65 * 10));
    assert_eq!(parts_sum(row) + row.residual.unwrap(), gross);
}

#[test]
fn a_leg_never_read_puts_its_whole_day_in_unread_and_the_book_reads_null() {
    let root = tempfile::tempdir().unwrap();
    let beside = |call: i64, put: i64| Quote {
        strike: STRIKE + 5_000,
        ..quote(call, put)
    };
    let frames = [
        frame(
            ms(DAY, time!(09:20:01)),
            &[no_bid_on_the_call(10_000, 9_000), beside(9_500, 9_400)],
        ),
        frame(
            ms(DAY, time!(09:30:00)),
            &[no_bid_on_the_call(11_000, 8_000), beside(10_500, 8_400)],
        ),
    ];
    write_day(root.path(), DAY, EXPIRY, &frames);
    let call = call_leg((time!(09:20:01), 9_990), Some((time!(09:30:00), 11_010)));
    let put = Leg {
        id: 2,
        option_type: OptionType::Pe,
        entry: (ms(DAY, time!(09:20:01)), 8_990),
        exit: Some((ms(DAY, time!(09:30:00)), 8_010)),
        ..call_leg((time!(09:20:01), 0), None)
    };
    let call_gross = -65 * (11_010 - 9_990);
    let put_gross = -65 * (8_010 - 8_990);
    let stored = hand_view(
        vec![hand_trade(&call, DAY), hand_trade(&put, DAY)],
        vec![view_day(DAY, Some(call_gross + put_gross))],
    );
    let read = attribute(root.path(), &stored, &rates());
    let row = row_on(&read.attributed, DAY);
    assert_eq!(row.unknown, None);
    assert_eq!(row.unread, Some(call_gross));
    assert!(row.delta.unwrap() != 0, "{row:?}");
    let entry = read.attributed.book.first().unwrap();
    assert_eq!((entry.open_legs, entry.unknown_legs), (1, 1));
    assert_eq!(
        (entry.delta, entry.vega, entry.forward_paise),
        (None, None, None)
    );
}

#[test]
fn a_settlement_s_last_stretch_is_unread() {
    let root = tempfile::tempdir().unwrap();
    let frames = [
        frame(ms(DAY, time!(09:20:01)), &[quote(10_000, 9_000)]),
        frame(ms(DAY, time!(15:39:50)), &[quote(12_000, 7_000)]),
    ];
    write_day(root.path(), DAY, DAY, &frames);
    let leg = Leg {
        expiry: DAY,
        ..call_leg((time!(09:20:01), 9_990), Some((time!(15:40:00), 12_400)))
    };
    let gross = -65 * (12_400 - 9_990);
    let stored = hand_view(
        vec![hand_trade(&leg, DAY)],
        vec![view_day(DAY, Some(gross))],
    );
    let read = attribute(root.path(), &stored, &rates());
    let row = row_on(&read.attributed, DAY);
    assert_eq!(row.unread, Some(-65 * (12_400 - 12_000)));
    assert_eq!(row.execution, Some(-65 * 10));
}

#[test]
fn no_rate_in_force_reads_null_with_its_reason_and_opens_no_day() {
    let root = tempfile::tempdir().unwrap();
    let leg = call_leg((time!(09:20:01), 9_990), Some((time!(09:30:00), 11_010)));
    let stored = hand_view(
        vec![hand_trade(&leg, DAY)],
        vec![view_day(DAY, Some(-66_300))],
    );
    let read = attribute(root.path(), &stored, &[]);
    assert_eq!(read.opened, []);
    let row = row_on(&read.attributed, DAY);
    assert_eq!(row.unknown.as_deref(), Some(NO_RISK_FREE_RATE));
    assert_eq!((row.delta, row.residual, row.unread), (None, None, None));
    assert_eq!(row.gross_pnl, Some(-66_300));
    assert_eq!(row.net_pnl, Some(-67_300));
}

#[test]
fn a_rate_in_force_from_the_next_day_leaves_only_the_first_day_unknown() {
    let root = tempfile::tempdir().unwrap();
    let frames = [
        frame(ms(NEXT, time!(09:20:01)), &[quote(10_000, 9_000)]),
        frame(ms(NEXT, time!(09:30:00)), &[quote(11_000, 8_000)]),
    ];
    write_day(root.path(), NEXT, EXPIRY, &frames);
    let first = call_leg((time!(09:20:01), 9_990), Some((time!(09:30:00), 11_010)));
    let second = Leg {
        id: 2,
        entry: (ms(NEXT, time!(09:20:01)), 9_990),
        exit: Some((ms(NEXT, time!(09:30:00)), 11_010)),
        ..call_leg((time!(09:20:01), 0), None)
    };
    let stored = hand_view(
        vec![hand_trade(&first, DAY), hand_trade(&second, NEXT)],
        vec![view_day(DAY, Some(-66_300)), view_day(NEXT, Some(-66_300))],
    );
    let later = [RiskFreeRateRow {
        id: 9,
        effective_from: NEXT,
        rate_ppb: 52_500_000,
    }];
    let read = attribute(root.path(), &stored, &later);
    assert_eq!(read.opened, [NEXT]);
    let unknown = row_on(&read.attributed, DAY);
    assert_eq!(unknown.unknown.as_deref(), Some(NO_RISK_FREE_RATE));
    assert_eq!(unknown.risk_free_rate_id, None);
    let known = row_on(&read.attributed, NEXT);
    assert_eq!(
        (known.unknown.as_ref(), known.risk_free_rate_id),
        (None, Some(9))
    );
    let ids: Vec<i64> = read
        .attributed
        .record
        .risk_free_rates
        .iter()
        .map(|row| row.id)
        .collect();
    assert_eq!(ids, [9]);
}

#[test]
fn a_day_that_will_not_open_reads_no_market_data_and_the_next_no_carried_value() {
    let root = tempfile::tempdir().unwrap();
    let frames = [frame(ms(NEXT, time!(09:20:01)), &[quote(10_000, 9_000)])];
    write_day(root.path(), NEXT, EXPIRY, &frames);
    let leg = Leg {
        exit: Some((ms(NEXT, time!(09:20:01)), 10_010)),
        ..call_leg((time!(09:20:01), 9_990), None)
    };
    let stored = hand_view(
        vec![hand_trade(&leg, DAY)],
        vec![view_day(DAY, Some(-1_000)), view_day(NEXT, Some(-300))],
    );
    let read = attribute(root.path(), &stored, &rates());
    let first = row_on(&read.attributed, DAY);
    assert_eq!(first.unknown.as_deref(), Some(NO_MARKET_DATA));
    let next = row_on(&read.attributed, NEXT);
    assert_eq!(next.unknown.as_deref(), Some(NO_CARRIED_VALUE));
    assert_eq!(next.delta, None);
}

#[test]
fn a_day_with_no_complete_read_of_any_leg_reads_unknown_never_all_unread() {
    let root = tempfile::tempdir().unwrap();
    let frames = [frame(
        ms(DAY, time!(09:20:01)),
        &[no_bid_on_the_call(10_000, 9_000)],
    )];
    write_day(root.path(), DAY, EXPIRY, &frames);
    let leg = call_leg((time!(09:20:01), 9_990), Some((time!(09:30:00), 11_010)));
    let stored = hand_view(
        vec![hand_trade(&leg, DAY)],
        vec![view_day(DAY, Some(-66_300))],
    );
    let read = attribute(root.path(), &stored, &rates());
    let row = row_on(&read.attributed, DAY);
    assert_eq!(row.unknown.as_deref(), Some(NO_COMPLETE_READ));
    assert_eq!(row.unread, None);
    assert!(row.reads_unknown > 0);
}

#[test]
fn a_null_gross_reads_gross_unknown_and_its_parts_stay_null() {
    let root = tempfile::tempdir().unwrap();
    let frames = [frame(ms(DAY, time!(09:20:01)), &[quote(10_000, 9_000)])];
    write_day(root.path(), DAY, EXPIRY, &frames);
    let leg = call_leg((time!(09:20:01), 9_990), None);
    let stored = hand_view(vec![hand_trade(&leg, DAY)], vec![view_day(DAY, None)]);
    let read = attribute(root.path(), &stored, &rates());
    let row = row_on(&read.attributed, DAY);
    assert_eq!(row.unknown.as_deref(), Some(GROSS_UNKNOWN));
    assert_eq!((row.delta, row.residual), (None, None));
}
