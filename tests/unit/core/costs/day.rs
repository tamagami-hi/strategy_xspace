use super::*;
use crate::costs::charges::charge;
use crate::costs::support::{tables, trade};
use crate::results::fills::Side;
use time::macros::date;

#[test]
fn each_segment_s_day_total_is_rounded_up_on_its_own() {
    let tables = tables(true);
    let on = date!(2026 - 10 - 29);
    let option = InstrumentKind::IndexOption;
    let mut day = DayCharges::default();
    for (side, paise) in [(Side::Sell, 10_000), (Side::Buy, 8_000)] {
        day.add(
            Exchange::Nse,
            option,
            &charge(&tables, &trade(on, Exchange::Nse, option, side, paise, 65)),
        );
    }
    let sensex = charge(
        &tables,
        &trade(on, Exchange::Bse, option, Side::Sell, 15_000, 20),
    );
    day.add(Exchange::Bse, option, &sensex);
    assert_eq!(day.segment_paise(Exchange::Nse, Segment::Fo), Some(6_203));
    assert_eq!(day.segment_paise(Exchange::Bse, Segment::Fo), Some(2_926));
    assert_eq!(day.total_paise(), Some(9_129));
    assert_eq!(day.segment_paise(Exchange::Nse, Segment::Cm), Some(0));
}

#[test]
fn an_unknown_part_leaves_its_segment_and_the_day_unknown() {
    let tables = tables(true);
    let option = InstrumentKind::IndexOption;
    let mut day = DayCharges::default();
    let early = trade(
        date!(2019 - 01 - 01),
        Exchange::Nse,
        option,
        Side::Buy,
        10_000,
        65,
    );
    day.add(Exchange::Nse, option, &charge(&tables, &early));
    let fine = trade(
        date!(2026 - 10 - 29),
        Exchange::Bse,
        option,
        Side::Sell,
        15_000,
        20,
    );
    day.add(Exchange::Bse, option, &charge(&tables, &fine));
    assert_eq!(day.segment_paise(Exchange::Nse, Segment::Fo), None);
    assert_eq!(day.segment_paise(Exchange::Bse, Segment::Fo), Some(2_926));
    assert_eq!(day.total_paise(), None);
    assert_eq!(DayCharges::default().total_paise(), Some(0));
}

#[test]
fn derivatives_are_the_fo_segment_and_equity_the_cash_one() {
    assert_eq!(segment_of(InstrumentKind::IndexOption), Segment::Fo);
    assert_eq!(segment_of(InstrumentKind::StockFuture), Segment::Fo);
    assert_eq!(segment_of(InstrumentKind::EquityIntraday), Segment::Cm);
    assert_eq!(segment_of(InstrumentKind::Equity), Segment::Cm);
}
