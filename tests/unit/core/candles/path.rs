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
fn a_green_minute_walks_low_before_high_and_a_red_one_high_before_low() {
    let green = candle(100, 180, 60, 140);
    let red = candle(100, 170, 50, 80);
    assert_eq!(PathOrder::Colour.walk(&green), OPEN_LOW_HIGH_CLOSE);
    assert_eq!(PathOrder::Colour.walk(&red), OPEN_HIGH_LOW_CLOSE);
}

#[test]
fn a_doji_is_walked_as_green() {
    let doji = candle(100, 140, 60, 100);
    assert_eq!(PathOrder::Colour.walk(&doji), OPEN_LOW_HIGH_CLOSE);
}

#[test]
fn a_fixed_order_ignores_the_colour() {
    let green = candle(100, 180, 60, 140);
    let red = candle(100, 170, 50, 80);
    for guide in [green, red, Cell::default()] {
        assert_eq!(PathOrder::LowFirst.walk(&guide), OPEN_LOW_HIGH_CLOSE);
        assert_eq!(PathOrder::HighFirst.walk(&guide), OPEN_HIGH_LOW_CLOSE);
    }
}

#[test]
fn without_the_spots_candle_the_colour_orders_no_extreme() {
    assert_eq!(
        PathOrder::Colour.walk(&Cell::default()),
        [Some(Point::Open), None, None, Some(Point::Close)]
    );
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
