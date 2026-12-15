use super::*;
use crate::archive::chain::columns::Side as ChainSide;
use crate::archive::layout::Underlying;
use crate::backtest::ohlc_support::{WEDNESDAY, candle_ids, run_week};
use crate::candles::path::PathOrder;
use crate::candles::path_source::PathSource;
use crate::clock::sources::SourceDays;
use crate::clock::{Opens, unix_second};
use crate::registry::table::Registry;
use crate::results::trades::OptionType;
use std::sync::Arc;
use time::macros::time;

const ATM: usize = 5;
const OTM4: usize = 1;
const LOT: i64 = 65;
const ATM_HIGH: i64 = 32_950;
const ATM_LOW: i64 = 6_990;
const OTM4_HIGH: i64 = 10_550;
const OTM4_LOW: i64 = 1_000;

fn red_minute() -> u64 {
    unix_second(WEDNESDAY, time!(10:00:00))
}

fn walked(path: PathOrder) -> Arc<SourceDays> {
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let source = PathSource::new(run_week(), nifty, path).unwrap();
    Arc::new(source.open(WEDNESDAY).unwrap())
}

fn option_at(view: &View<'_, Arc<SourceDays>>, position: usize, side: ChainSide) -> Instrument {
    let snapshot = view.latest().unwrap();
    let option_type = match side {
        ChainSide::Call => OptionType::Ce,
        ChainSide::Put => OptionType::Pe,
    };
    Instrument::option(
        snapshot.security_id(side, position).unwrap(),
        option_type,
        snapshot.strikes()[position],
        snapshot.expiry_date(),
    )
}

fn put_at(view: &View<'_, Arc<SourceDays>>, position: usize) -> Instrument {
    option_at(view, position, ChainSide::Put)
}

fn leg(instrument: &Instrument, read_as: Side) -> BookLeg<'_> {
    BookLeg {
        instrument,
        read_as,
        quantity: LOT,
    }
}

fn read(view: &View<'_, Arc<SourceDays>>, instrument: &Instrument, at: u64, held: Side) -> i64 {
    Quotes::held_at(view, instrument, at, held)
        .unwrap()
        .ltp
        .unwrap()
}

fn walk(view: &mut View<'_, Arc<SourceDays>>, book: &[BookLeg<'_>], second: u64) {
    view.advance(second);
    let together = together_at(view, book, second);
    view.set_together(together);
}

fn adverse_view(ids: &Registry) -> View<'_, Arc<SourceDays>> {
    let mut view = View::new(walked(PathOrder::Adverse), ids);
    view.advance(red_minute() + 15);
    view
}

#[test]
fn a_put_credit_held_into_a_red_minute_reads_both_puts_on_the_spot_s_low_first() {
    let ids = candle_ids();
    let mut view = adverse_view(&ids);
    let (short, hedge) = (put_at(&view, ATM), put_at(&view, OTM4));
    let book = [leg(&short, Side::Sell), leg(&hedge, Side::Buy)];
    let first = red_minute() + 30;
    walk(&mut view, &book, first);
    assert_eq!(
        (
            read(&view, &short, first, Side::Sell),
            read(&view, &hedge, first, Side::Buy)
        ),
        (ATM_HIGH, OTM4_HIGH),
        "both puts at the spot's low, never the sold put's high with the hedge's low"
    );
    let second = first + 15;
    walk(&mut view, &book, second);
    assert_eq!(
        (
            read(&view, &short, second, Side::Sell),
            read(&view, &hedge, second, Side::Buy)
        ),
        (ATM_LOW, OTM4_LOW)
    );
    assert_eq!(
        view.together().spot_at(red_minute(), 1),
        Some(Point::Low),
        "−32,950 + 10,550 at the spot's low is worse than −6,990 + 1,000 at its high"
    );
}

#[test]
fn a_put_debit_spread_takes_the_spot_s_high_first_as_the_worse_for_its_net() {
    let ids = candle_ids();
    let mut view = adverse_view(&ids);
    let (long, short) = (put_at(&view, ATM), put_at(&view, OTM4));
    let book = [leg(&long, Side::Buy), leg(&short, Side::Sell)];
    let first = red_minute() + 30;
    walk(&mut view, &book, first);
    assert_eq!(
        (
            read(&view, &long, first, Side::Buy),
            read(&view, &short, first, Side::Sell)
        ),
        (ATM_LOW, OTM4_LOW),
        "6,990 − 1,000 at the spot's high is worse than 32,950 − 10,550 at its low"
    );
    let second = first + 15;
    walk(&mut view, &book, second);
    assert_eq!(
        (
            read(&view, &long, second, Side::Buy),
            read(&view, &short, second, Side::Sell)
        ),
        (ATM_HIGH, OTM4_HIGH)
    );
}

#[test]
fn two_entries_waiting_at_a_first_extreme_fill_where_the_minute_hurts_the_entry() {
    let ids = candle_ids();
    let mut view = adverse_view(&ids);
    let (sold, bought) = (put_at(&view, ATM), put_at(&view, OTM4));
    let book = [leg(&sold, Side::Buy), leg(&bought, Side::Sell)];
    let first = red_minute() + 30;
    walk(&mut view, &book, first);
    assert_eq!(
        (
            read(&view, &sold, first, Side::Buy),
            read(&view, &bought, first, Side::Sell)
        ),
        (ATM_LOW, OTM4_LOW),
        "the credit 6,990 − 1,000 at the spot's high is the smaller of the two the minute held"
    );
}

#[test]
fn a_lone_leg_reads_its_own_worse_extreme_and_moves_nothing_else() {
    let ids = candle_ids();
    let mut view = adverse_view(&ids);
    let (short, other) = (put_at(&view, ATM), put_at(&view, OTM4));
    let book = [leg(&short, Side::Sell)];
    let first = red_minute() + 30;
    walk(&mut view, &book, first);
    assert_eq!(read(&view, &short, first, Side::Sell), ATM_HIGH);
    assert_eq!(
        read(&view, &other, first, Side::Buy),
        OTM4_LOW,
        "a contract outside a book of one walks by its own side"
    );
    assert_eq!(Quotes::walked_spot(&view, first), None);
}

#[test]
fn a_leg_alone_at_the_first_extreme_keeps_its_path_when_a_second_joins_at_the_second() {
    let ids = candle_ids();
    let mut view = adverse_view(&ids);
    let (short, hedge) = (put_at(&view, ATM), put_at(&view, OTM4));
    let first = red_minute() + 30;
    walk(&mut view, &[leg(&short, Side::Sell)], first);
    assert_eq!(read(&view, &short, first, Side::Sell), ATM_HIGH);
    let second = first + 15;
    let joined = [leg(&short, Side::Sell), leg(&hedge, Side::Sell)];
    walk(&mut view, &joined, second);
    assert_eq!(
        (
            read(&view, &short, second, Side::Sell),
            read(&view, &hedge, second, Side::Sell)
        ),
        (ATM_LOW, OTM4_LOW),
        "the short put met its high at the spot's low, so the spot is at its high now"
    );
    assert_eq!(Quotes::walked_spot(&view, second), Some(Point::High));
}

#[test]
fn each_minute_chooses_its_own_order() {
    let ids = candle_ids();
    let mut view = adverse_view(&ids);
    let (short, hedge) = (put_at(&view, ATM), put_at(&view, OTM4));
    let puts = [leg(&short, Side::Sell), leg(&hedge, Side::Buy)];
    walk(&mut view, &puts, red_minute() + 30);
    let next = red_minute() + 60;
    let (sold, bought) = (
        option_at(&view, 0, ChainSide::Call),
        option_at(&view, 1, ChainSide::Call),
    );
    let calls = [leg(&sold, Side::Sell), leg(&bought, Side::Buy)];
    walk(&mut view, &calls, next + 15);
    walk(&mut view, &calls, next + 30);
    assert_eq!(
        view.together().spot_at(next, 1),
        Some(Point::High),
        "−5,150 + 4,630 at the 10:01 spot's high is worse than −4,990 + 4,590 at its low"
    );
    assert_eq!(view.together().spot_at(red_minute(), 1), None);
}

#[test]
fn a_tie_takes_the_spot_s_low_first_as_its_own_walk_does() {
    let ids = candle_ids();
    let mut view = adverse_view(&ids);
    let short = put_at(&view, ATM);
    let book = [leg(&short, Side::Sell), leg(&short, Side::Buy)];
    walk(&mut view, &book, red_minute() + 30);
    assert_eq!(view.together().spot_at(red_minute(), 1), Some(Point::Low));
}

#[test]
fn a_leg_with_no_price_at_the_extremes_is_left_out_of_the_choice() {
    let ids = candle_ids();
    let mut view = adverse_view(&ids);
    let (long, hedge) = (put_at(&view, ATM), put_at(&view, OTM4));
    let unlisted = Instrument::option(0, OptionType::Pe, 1, long.expiry().unwrap());
    let book = [leg(&long, Side::Buy), leg(&unlisted, Side::Sell)];
    let first = red_minute() + 30;
    walk(&mut view, &book, first);
    assert_eq!(view.together().spot_at(red_minute(), 1), Some(Point::High));
    assert_eq!(read(&view, &hedge, first, Side::Sell), OTM4_LOW);
}

#[test]
fn with_no_price_in_the_book_no_order_is_chosen_and_each_leg_walks_alone() {
    let ids = candle_ids();
    let mut view = adverse_view(&ids);
    let short = put_at(&view, ATM);
    let unlisted = Instrument::option(0, OptionType::Pe, 1, short.expiry().unwrap());
    let book = [leg(&unlisted, Side::Sell), leg(&unlisted, Side::Buy)];
    let first = red_minute() + 30;
    walk(&mut view, &book, first);
    assert_eq!(view.together().spot_at(red_minute(), 1), None);
    assert_eq!(read(&view, &short, first, Side::Sell), ATM_HIGH);
}

#[test]
fn a_fixed_order_and_a_per_second_day_never_walk_a_book_together() {
    let ids = candle_ids();
    let mut view = View::new(walked(PathOrder::LowFirst), &ids);
    view.advance(red_minute() + 15);
    let (short, hedge) = (put_at(&view, ATM), put_at(&view, OTM4));
    let book = [leg(&short, Side::Sell), leg(&hedge, Side::Buy)];
    walk(&mut view, &book, red_minute() + 30);
    assert_eq!(view.together(), Together::default());
}
