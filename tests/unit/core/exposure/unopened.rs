use super::support::{
    Leg, Quote, STRIKE, attribute, frame, hand_trade, hand_view, ms, parts_sum, rates, row_on,
    view_day, write_day,
};
use crate::archive::chain::day::DayColumns;
use crate::archive::support::{day, day_identity};
use crate::exposure::attribution::{
    AXIS_UNTRUSTED, GROSS_NOT_WALKED, NO_CARRIED_VALUE, NO_MARKET_DATA,
};
use crate::results::fills::Side;
use crate::results::trades::{OptionType, Trade};
use time::Date;
use time::macros::{date, time};

const MONDAY: Date = date!(2026 - 10 - 26);
const TUESDAY: Date = date!(2026 - 10 - 27);
const WEDNESDAY: Date = date!(2026 - 10 - 28);
const THURSDAY: Date = date!(2026 - 10 - 29);
const EXPIRY: Date = date!(2026 - 11 - 03);
const SOLD_AT: i64 = 9_990;
const UNITS: i64 = -65;

fn quote(mid: i64) -> Quote {
    Quote {
        strike: STRIKE,
        call: [mid, mid - 10, mid + 10],
        put: [9_000, 8_990, 9_010],
    }
}

fn sold_on_monday(exit: (i64, i64)) -> Leg {
    Leg {
        id: 1,
        option_type: OptionType::Ce,
        side: Side::Sell,
        expiry: EXPIRY,
        entry: (ms(MONDAY, time!(09:20:01)), SOLD_AT),
        exit: Some(exit),
    }
}

#[test]
fn the_day_after_a_day_that_would_not_open_reads_unknown_and_the_next_reads_again() {
    let root = tempfile::tempdir().unwrap();
    let monday = [
        frame(ms(MONDAY, time!(09:20:01)), &[quote(10_000)]),
        frame(ms(MONDAY, time!(15:29:59)), &[quote(10_000)]),
    ];
    let wednesday = [
        frame(ms(WEDNESDAY, time!(09:15:00)), &[quote(12_500)]),
        frame(ms(WEDNESDAY, time!(15:29:59)), &[quote(12_000)]),
    ];
    let thursday = [
        frame(ms(THURSDAY, time!(09:15:00)), &[quote(12_000)]),
        frame(ms(THURSDAY, time!(09:20:00)), &[quote(11_000)]),
    ];
    write_day(root.path(), MONDAY, EXPIRY, &monday);
    write_day(root.path(), WEDNESDAY, EXPIRY, &wednesday);
    write_day(root.path(), THURSDAY, EXPIRY, &thursday);
    let leg = sold_on_monday((ms(THURSDAY, time!(09:20:00)), 11_010));
    let wednesday_gross = UNITS * (12_000 - 13_000);
    let thursday_gross = UNITS * (11_010 - 12_000);
    let stored = hand_view(
        vec![hand_trade(&leg, MONDAY)],
        vec![
            view_day(MONDAY, Some(UNITS * (10_000 - SOLD_AT))),
            view_day(TUESDAY, Some(UNITS * (13_000 - 10_000))),
            view_day(WEDNESDAY, Some(wednesday_gross)),
            view_day(THURSDAY, Some(thursday_gross)),
        ],
    );
    let read = attribute(root.path(), &stored, &rates());
    assert_eq!(read.opened, [MONDAY, TUESDAY, WEDNESDAY, THURSDAY]);
    assert_eq!(row_on(&read.attributed, MONDAY).unknown, None);
    let unopened = row_on(&read.attributed, TUESDAY);
    assert_eq!(unopened.unknown.as_deref(), Some(NO_MARKET_DATA));
    let after = row_on(&read.attributed, WEDNESDAY);
    assert_eq!(after.unknown.as_deref(), Some(NO_CARRIED_VALUE));
    let parts = (after.delta, after.theta, after.residual, after.unread);
    assert_eq!(parts, (None, None, None, None));
    assert_eq!(after.gross_pnl, Some(wednesday_gross));
    let then = row_on(&read.attributed, THURSDAY);
    assert_eq!(then.unknown, None);
    assert_eq!(parts_sum(then) + then.residual.unwrap(), thursday_gross);
    assert_eq!(read.attributed.record.days_unknown, 2);
}

#[test]
fn a_day_whose_legs_do_not_walk_to_its_gross_reads_unknown_never_a_residual() {
    let root = tempfile::tempdir().unwrap();
    let monday = [
        frame(ms(MONDAY, time!(09:20:01)), &[quote(10_000)]),
        frame(ms(MONDAY, time!(09:30:00)), &[quote(11_000)]),
    ];
    write_day(root.path(), MONDAY, EXPIRY, &monday);
    let leg = sold_on_monday((ms(MONDAY, time!(09:30:00)), 11_010));
    let walked = UNITS * (11_010 - SOLD_AT);
    let stored = hand_view(
        vec![hand_trade(&leg, MONDAY)],
        vec![view_day(MONDAY, Some(walked + 1))],
    );
    let read = attribute(root.path(), &stored, &rates());
    let row = row_on(&read.attributed, MONDAY);
    assert_eq!(row.unknown.as_deref(), Some(GROSS_NOT_WALKED));
    assert_eq!((row.delta, row.residual), (None, None));
    assert_eq!(row.gross_pnl, Some(walked + 1));
}

#[test]
fn a_schema_1_day_reads_axis_untrusted_and_the_day_after_it_no_carried_value() {
    let (root, underlying, untrusted) = day_identity(day("archive", "NIFTY", "2026-08-31"));
    let next = date!(2026 - 09 - 01);
    let chain = DayColumns::open(&root, underlying, untrusted, &[]).unwrap();
    assert!(chain.axis_untrusted());
    let leg = Leg {
        expiry: chain.expiry_date(),
        entry: (chain.timestamp_ms(0) as i64, SOLD_AT),
        ..sold_on_monday((ms(next, time!(09:20:00)), 10_000))
    };
    let trade = Trade {
        strike: Some(chain.strikes(0)[chain.width(0) / 2]),
        ..hand_trade(&leg, untrusted)
    };
    let stored = hand_view(
        vec![trade],
        vec![
            view_day(untrusted, Some(UNITS * 10)),
            view_day(next, Some(UNITS * 10)),
        ],
    );
    let read = attribute(&root, &stored, &rates());
    let row = row_on(&read.attributed, untrusted);
    assert_eq!(row.unknown.as_deref(), Some(AXIS_UNTRUSTED));
    assert_eq!((row.delta, row.residual, row.reads), (None, None, 0));
    let after = row_on(&read.attributed, next);
    assert_eq!(after.unknown.as_deref(), Some(NO_CARRIED_VALUE));
    assert!(read.attributed.book.iter().all(|row| row.date != untrusted));
}
