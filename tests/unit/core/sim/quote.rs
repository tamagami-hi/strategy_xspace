use super::*;
use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::chain::day::DayColumns;
use crate::archive::support::{day, day_identity, fixtures, price_value, quantity_value};
use crate::registry::log::read_log;
use std::fs;
use std::sync::Arc;

#[test]
fn a_quote_through_the_view_reads_the_strike_s_own_cells_and_nothing_after_now() {
    let written = day("archive", "NIFTY", "2026-09-01");
    let (root, underlying, on) = day_identity(written);
    let columns = Arc::new(DayColumns::open(&root, underlying, on, &WIRE_ORDER).unwrap());
    let bytes = fs::read(fixtures().join("registry").join("registry.v1.log")).unwrap();
    let ids = read_log(&bytes).registry;
    let mut view = View::new(columns, &ids);
    let first = &written["kept"][0];
    let second = first["timestamp_ms"].as_u64().unwrap() / 1000;
    let mark = first["mark"].as_i64().unwrap();
    view.advance(second);
    let snapshot = view.latest().unwrap();
    let position = 2;
    let strike = snapshot.strikes()[position];
    for (option_type, side) in [(OptionType::Ce, 0), (OptionType::Pe, 1)] {
        let instrument = Instrument::option(
            snapshot
                .security_id(chain_side(option_type), position)
                .unwrap(),
            option_type,
            strike,
            snapshot.expiry_date(),
        );
        let quote = Quotes::at(&view, &instrument, second).unwrap();
        assert_eq!(quote.second, second);
        assert_eq!(quote.ltp, Some(price_value(strike, mark, 0, side)));
        assert_eq!(quote.bid, Some(price_value(strike, mark, 1, side)));
        assert_eq!(quote.ask, Some(price_value(strike, mark, 2, side)));
        let quantity = |index| quantity_value(mark as u64, index, position as u64, side as u64);
        assert_eq!((quote.bid_qty, quote.ask_qty), (quantity(4), quantity(5)));
        assert_eq!(
            (quote.oi, quote.volume),
            (Some(quantity(0)), Some(quantity(1)))
        );
        assert_eq!(Quotes::latest(&view, &instrument), Some(quote));
        assert_eq!(Quotes::at(&view, &instrument, second + 1), None);
    }
    let unlisted = Instrument::option(0, OptionType::Ce, strike + 1, snapshot.expiry_date());
    assert_eq!(Quotes::at(&view, &unlisted, second), None);
}

#[test]
fn a_touch_is_the_ask_for_a_buy_and_the_bid_for_a_sell_and_unknown_when_zero() {
    let quote = Quote {
        second: 5,
        ltp: Some(100),
        bid: Some(99),
        ask: None,
        bid_qty: 30,
        ask_qty: 40,
        oi: None,
        volume: None,
    };
    assert_eq!(quote.touch(Side::Sell), Some((99, 30)));
    assert_eq!(quote.touch(Side::Buy), None);
}

#[test]
fn a_quote_with_the_wrong_security_id_is_unknown_even_when_expiry_strike_and_side_match() {
    let written = day("archive", "NIFTY", "2026-09-01");
    let (root, underlying, on) = day_identity(written);
    let columns = Arc::new(DayColumns::open(&root, underlying, on, &WIRE_ORDER).unwrap());
    let bytes = fs::read(fixtures().join("registry/registry.v1.log")).unwrap();
    let ids = read_log(&bytes).registry;
    let mut view = View::new(columns, &ids);
    let second = written["kept"][0]["timestamp_ms"].as_u64().unwrap() / 1000;
    view.advance(second);
    let snapshot = view.latest().unwrap();
    let instrument = Instrument::option(
        snapshot.security_id(ChainSide::Call, 2).unwrap() + 1,
        OptionType::Ce,
        snapshot.strikes()[2],
        snapshot.expiry_date(),
    );
    assert_eq!(Quotes::at(&view, &instrument, second), None);
    assert_eq!(Quotes::latest(&view, &instrument), None);
}

#[test]
fn a_leg_entered_at_a_bar_s_first_extreme_walks_the_rest_of_that_bar_against_it() {
    use crate::archive::support::{ltp_frame, named, write_day_file};
    use crate::candles::path::PathOrder;
    use crate::candles::path_day::FrameGrid;
    use crate::candles::path_source::Walked;
    use crate::clock::sources::SourceDays;
    use crate::registry::table::Registry;
    use crate::results::fills::Side as Held;
    use crate::view::View;
    use time::macros::date;
    let start: u64 = 1_793_245_500;
    let root = tempfile::tempdir().unwrap();
    let frame = ltp_frame((start + 15) * 1_000, 2_420_000, &[(2_420_000, 100, 100)]);
    write_day_file(root.path(), "NIFTY", "2026-10-29", "2026-11-03", &[&frame]);
    let date = date!(2026 - 10 - 29);
    let walked = |path| {
        let day = DayColumns::open(root.path(), named("NIFTY"), date, &WIRE_ORDER).unwrap();
        let grid = FrameGrid::MINUTE;
        let walk = Walked {
            iv: None,
            grid,
            path,
        };
        Arc::new(SourceDays::new(date, Some(day), Vec::new()).with_walked(walk))
    };
    let ids = Registry::default();
    let adverse = View::new(walked(PathOrder::Adverse), &ids);
    let (first, second) = (start + 30, start + 45);
    assert_eq!(walked_side(&adverse, Held::Sell, first, second), Held::Buy);
    assert_eq!(walked_side(&adverse, Held::Buy, first, second), Held::Sell);
    assert_eq!(
        walked_side(&adverse, Held::Sell, first, start + 60),
        Held::Sell
    );
    assert_eq!(
        walked_side(&adverse, Held::Sell, first, start + 105),
        Held::Sell
    );
    assert_eq!(
        walked_side(&adverse, Held::Sell, start + 15, second),
        Held::Sell
    );
    let fixed = View::new(walked(PathOrder::LowFirst), &ids);
    assert_eq!(walked_side(&fixed, Held::Sell, first, second), Held::Sell);
}
