use super::*;
use crate::candles::frame::PRESENT;

const OPEN_LOW_HIGH_CLOSE: Walk = [
    Some(Point::Open),
    Some(Point::Low),
    Some(Point::High),
    Some(Point::Close),
];
const OPEN_HIGH_LOW_CLOSE: Walk = [
    Some(Point::Open),
    Some(Point::High),
    Some(Point::Low),
    Some(Point::Close),
];

fn candle(open: i64, high: i64, low: i64, close: i64) -> Cell {
    Cell {
        flags: PRESENT,
        open,
        high,
        low,
        close,
        ..Cell::default()
    }
}

#[test]
fn a_fixed_order_walks_every_minute_alike_and_reads_no_close() {
    assert_eq!(PathOrder::LowFirst.walk(), OPEN_LOW_HIGH_CLOSE);
    assert_eq!(PathOrder::HighFirst.walk(), OPEN_HIGH_LOW_CLOSE);
}

#[test]
fn adverse_walks_what_no_leg_reads_low_first() {
    assert_eq!(PathOrder::Adverse.walk(), OPEN_LOW_HIGH_CLOSE);
    assert!(PathOrder::Adverse.is_adverse());
    assert!(!PathOrder::LowFirst.is_adverse() && !PathOrder::HighFirst.is_adverse());
}

#[test]
fn a_sold_leg_meets_its_high_before_its_low_and_a_bought_leg_its_low_first() {
    let read = |held| {
        (0..POINTS)
            .map(|point| held_point(point, held))
            .collect::<Vec<_>>()
    };
    assert_eq!(read(Held::Sell), OPEN_HIGH_LOW_CLOSE);
    assert_eq!(read(Held::Buy), OPEN_LOW_HIGH_CLOSE);
    assert_eq!(held_point(POINTS, Held::Sell), None);
}

#[test]
fn under_adverse_a_legs_extremes_are_its_own_by_its_side_whatever_the_option() {
    for side in [Side::Call, Side::Put] {
        let read = |held| {
            (0..POINTS)
                .map(|point| PathOrder::Adverse.read_point(point, held, side))
                .collect::<Vec<_>>()
        };
        assert_eq!(read(Held::Sell), OPEN_HIGH_LOW_CLOSE, "{side:?}");
        assert_eq!(read(Held::Buy), OPEN_LOW_HIGH_CLOSE, "{side:?}");
    }
    let fixed = PathOrder::LowFirst.read_point(1, Held::Sell, Side::Put);
    assert_eq!(fixed, Some(Point::High));
}

#[test]
fn an_extreme_is_read_from_its_own_column_and_an_end_from_the_last_price() {
    assert_eq!(Point::High.held_field(), PriceField::OhlcHigh);
    assert_eq!(Point::Low.held_field(), PriceField::OhlcLow);
    assert_eq!(Point::Open.held_field(), PriceField::Ltp);
    assert_eq!(Point::Close.held_field(), PriceField::Ltp);
}

#[test]
fn every_fill_is_walked_against_its_own_order() {
    assert_eq!(held_by(Held::Buy), Held::Sell);
    assert_eq!(held_by(Held::Sell), Held::Buy);
    assert_eq!(held_point(1, held_by(Held::Sell)), Some(Point::Low));
    assert_eq!(held_point(1, held_by(Held::Buy)), Some(Point::High));
}

#[test]
fn a_call_follows_the_spot_and_a_put_takes_the_other_extreme() {
    let option = candle(800, 900, 700, 850);
    let at = |point, side| price_at(&option, Some(point), side);
    assert_eq!(
        [Point::Open, Point::Low, Point::High, Point::Close].map(|p| at(p, Side::Call)),
        [Some(800), Some(700), Some(900), Some(850)]
    );
    assert_eq!(
        [Point::Open, Point::Low, Point::High, Point::Close].map(|p| at(p, Side::Put)),
        [Some(800), Some(900), Some(700), Some(850)]
    );
}

#[test]
fn a_missing_candle_or_an_unordered_extreme_has_no_price() {
    let absent = Cell::default();
    for point in [Point::Open, Point::Low, Point::High, Point::Close] {
        assert_eq!(price_at(&absent, Some(point), Side::Call), None);
        assert_eq!(price_at(&absent, Some(point), Side::Put), None);
    }
    let option = candle(800, 900, 700, 850);
    assert_eq!(price_at(&option, None, Side::Call), None);
}
