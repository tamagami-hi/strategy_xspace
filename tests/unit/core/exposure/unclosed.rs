use super::carried::btst;
use super::support::{
    Leg, attribute_minutes, base_of, hand_trade, hand_view, ms, parts_sum, row_on, view_day,
};
use crate::backtest::support::{Bench, example, fields, sessions};
use crate::candles::support::candle_fixtures;
use crate::exposure::attribution::{GROSS_UNKNOWN, NO_CARRIED_VALUE};
use crate::exposure::stored::StoredView;
use crate::results::daily::DataSource;
use crate::results::fills::Side;
use crate::results::trades::{OptionType, Trade};
use crate::results::view::ViewDay;
use time::macros::{date, time};
use time::{Date, Time};

const FRIDAY: Date = date!(2026 - 07 - 24);
const MONDAY: Date = date!(2026 - 07 - 27);
const EXPIRY: Date = date!(2026 - 07 - 28);
const LAST_EXPIRY: Date = date!(2026 - 07 - 21);
const GROSS: i64 = -65 * (8_005 - 7_995);

fn sold(id: u32, (date, expiry): (Date, Date), exit: Option<Time>) -> Trade {
    let leg = Leg {
        id,
        option_type: OptionType::Ce,
        side: Side::Sell,
        expiry,
        entry: (ms(date, time!(09:20:00)), 7_995),
        exit: exit.map(|exit| (ms(date, exit), 8_005)),
    };
    hand_trade(&leg, date)
}

fn minute_day(date: Date, gross: Option<i64>) -> ViewDay {
    let mut day = view_day(date, gross);
    day.day.data_source = Some(DataSource::Candles);
    day
}

fn after(unclosed: Trade, within_a_day: bool) -> StoredView {
    let closed = sold(2, (MONDAY, EXPIRY), Some(time!(10:00:00)));
    let days = vec![minute_day(FRIDAY, None), minute_day(MONDAY, Some(GROSS))];
    StoredView {
        within_a_day,
        ..hand_view(vec![unclosed, closed], days)
    }
}

fn read(stored: &StoredView) -> crate::exposure::attribution::Attributed {
    attribute_minutes(&candle_fixtures().join("RUN"), stored, &sessions())
}

#[test]
fn a_trade_that_never_closed_in_an_intraday_run_leaves_the_next_day_known() {
    let stored = after(sold(1, (FRIDAY, EXPIRY), None), true);
    let attributed = read(&stored);
    let friday = row_on(&attributed, FRIDAY);
    assert_eq!(friday.unknown.as_deref(), Some(GROSS_UNKNOWN));
    let monday = row_on(&attributed, MONDAY);
    assert_eq!(monday.unknown, None);
    assert_eq!(parts_sum(monday) + monday.residual.unwrap(), GROSS);
}

#[test]
fn a_trade_that_never_closed_is_not_held_past_its_expiry() {
    let entered = date!(2026 - 07 - 20);
    let stored = after(sold(1, (entered, LAST_EXPIRY), None), false);
    let attributed = read(&stored);
    assert!(attributed.rows.iter().all(|row| row.date != FRIDAY));
    let monday = row_on(&attributed, MONDAY);
    assert_eq!(monday.unknown, None);
    assert_eq!(parts_sum(monday) + monday.residual.unwrap(), GROSS);
}

#[test]
fn a_position_a_run_leaves_open_is_held_until_its_expiry() {
    let stored = after(sold(1, (FRIDAY, EXPIRY), None), false);
    let [open, _] = &stored.holdings()[..] else {
        panic!("two holdings")
    };
    let held = [FRIDAY, MONDAY, EXPIRY, date!(2026 - 07 - 29)].map(|date| open.held_on(date));
    assert_eq!(held, [true, true, true, false]);
    let carried = [FRIDAY, MONDAY, EXPIRY].map(|date| open.carried_past(date));
    assert_eq!(carried, [true, true, false]);
    let attributed = read(&stored);
    let monday = row_on(&attributed, MONDAY);
    assert_eq!(monday.unknown.as_deref(), Some(NO_CARRIED_VALUE));
}

#[test]
fn a_run_s_document_says_whether_its_trades_end_with_their_day() {
    let (first, last) = (date!(2026 - 10 - 26), date!(2026 - 10 - 28));
    let (folder, summary) = Bench::examples().run(&example(), fields(first, last));
    summary.unwrap();
    assert!(base_of(folder.path()).within_a_day);
    let (friday, monday) = (date!(2026 - 10 - 23), date!(2026 - 10 - 26));
    let (folder, summary) = Bench::holds("steady").run(&btst(), fields(friday, monday));
    summary.unwrap();
    assert!(!base_of(folder.path()).within_a_day);
}
