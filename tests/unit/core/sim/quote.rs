use super::*;
use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::chain::day::DayColumns;
use crate::archive::support::{day, day_identity, fixtures, price_value, quantity_value};
use crate::instrument::of_day::option_key;
use crate::registry::bridge::stored_id;
use crate::registry::log::read_log;
use std::fs;
use std::sync::Arc;

#[test]
fn a_quote_through_the_view_reads_the_strike_s_own_cells_and_nothing_after_now() {
    let written = day("archive", "NIFTY", "2026-09-01");
    let (root, underlying, on) = day_identity(written);
    let columns = Arc::new(DayColumns::open(&root, underlying, on, &WIRE_ORDER).unwrap());
    let mut view = View::new(columns);
    let first = &written["kept"][0];
    let second = first["timestamp_ms"].as_u64().unwrap() / 1000;
    let mark = first["mark"].as_i64().unwrap();
    view.advance(second);
    let snapshot = view.latest().unwrap();
    let position = 2;
    let strike = snapshot.strikes()[position];
    for (option_type, side) in [(OptionType::Ce, 0), (OptionType::Pe, 1)] {
        let key = snapshot.key(chain_side(option_type), position).unwrap();
        let instrument = Instrument::new(72, key, false).unwrap();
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
    let expiry = snapshot.expiry_date();
    let unlisted = option_key("NIFTY", expiry, strike + 1, ChainSide::Call).unwrap();
    let unlisted = Instrument::new(0, unlisted, false).unwrap();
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
fn a_quote_whose_key_names_another_index_is_unknown_even_when_its_id_expiry_strike_and_side_match()
{
    let written = day("archive", "NIFTY", "2026-09-01");
    let (root, underlying, on) = day_identity(written);
    let columns = Arc::new(DayColumns::open(&root, underlying, on, &WIRE_ORDER).unwrap());
    let bytes = fs::read(fixtures().join("registry/registry.v1.log")).unwrap();
    let ids = read_log(&bytes).registry;
    let mut view = View::new(columns);
    let second = written["kept"][0]["timestamp_ms"].as_u64().unwrap() / 1000;
    view.advance(second);
    let snapshot = view.latest().unwrap();
    let nifty = snapshot.key(ChainSide::Call, 2).unwrap();
    let id = stored_id(&ids, &nifty).unwrap();
    let (expiry, strike) = (snapshot.expiry_date(), snapshot.strikes()[2]);
    let banknifty = option_key("BANKNIFTY", expiry, strike, ChainSide::Call).unwrap();
    assert_eq!(
        banknifty.to_string(),
        format!("OPT:NFO:BANKNIFTY:{expiry}:{strike}:CE")
    );
    let instrument = Instrument::new(id, banknifty, false).unwrap();
    assert_eq!(Quotes::at(&view, &instrument, second), None);
    assert_eq!(Quotes::latest(&view, &instrument), None);
    let own = Instrument::new(id, nifty, false).unwrap();
    assert!(Quotes::at(&view, &own, second).is_some());
}

#[test]
fn an_instrument_s_contract_is_built_from_its_key() {
    let built = |text: &str, intraday| {
        Instrument::new(7, InstrumentKey::parse(text).unwrap(), intraday)
            .map(|instrument| (instrument.security_id, instrument.contract))
    };
    let expiry = time::macros::date!(2026 - 12 - 29);
    let symbol = |name: &str| name.to_string();
    assert_eq!(
        built("OPT:NFO:NIFTY:2026-12-29:2420000:CE", false),
        Some((
            7,
            Contract::IndexOption {
                option_type: OptionType::Ce,
                strike_paise: 2_420_000,
                expiry
            }
        ))
    );
    assert_eq!(
        built("OPT:BFO:SENSEX:2026-12-29:8200000:PE", false),
        Some((
            7,
            Contract::IndexOption {
                option_type: OptionType::Pe,
                strike_paise: 8_200_000,
                expiry
            }
        ))
    );
    assert_eq!(
        built("SOPT:NFO:M&M:2026-12-29:350000:PE", false),
        Some((
            7,
            Contract::StockOption {
                option_type: OptionType::Pe,
                strike_paise: 350_000,
                expiry
            }
        ))
    );
    assert_eq!(
        built("FUT:NFO:NIFTY:2026-12-29", false),
        Some((
            7,
            Contract::IndexFuture {
                symbol: symbol("NIFTY"),
                expiry
            }
        ))
    );
    assert_eq!(
        built("SFUT:BFO:M&M:2026-12-29", false),
        Some((
            7,
            Contract::StockFuture {
                symbol: symbol("M&M"),
                expiry,
                exchange: Exchange::Bse
            }
        ))
    );
    assert_eq!(
        built("SFUT:NFO:ABB:2026-12-29", false),
        Some((
            7,
            Contract::StockFuture {
                symbol: symbol("ABB"),
                expiry,
                exchange: Exchange::Nse
            }
        ))
    );
    assert_eq!(
        built("EQ:NSE:M&M", true),
        Some((
            7,
            Contract::EquityIntraday {
                symbol: symbol("M&M")
            }
        ))
    );
    assert_eq!(
        built("EQ:NSE:M&M", false),
        Some((
            7,
            Contract::EquityDelivery {
                symbol: symbol("M&M")
            }
        ))
    );
    assert_eq!(built("IDX:NSE:NIFTY", false), None);
    assert_eq!(built("IDX:NSE:INDIAVIX", true), None);
    let key = InstrumentKey::parse("SOPT:NFO:M&M:2026-12-29:350000:PE").unwrap();
    assert_eq!(Instrument::new(7, key, false).unwrap().key, key);
}

#[test]
fn a_leg_entered_at_a_bar_s_first_extreme_walks_the_rest_of_that_bar_against_it() {
    use crate::archive::support::{ltp_frame, named, write_day_file};
    use crate::candles::path::PathOrder;
    use crate::candles::path_day::FrameGrid;
    use crate::candles::path_source::Walked;
    use crate::clock::sources::SourceDays;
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
    let adverse = View::new(walked(PathOrder::Adverse));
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
    let fixed = View::new(walked(PathOrder::LowFirst));
    assert_eq!(walked_side(&fixed, Held::Sell, first, second), Held::Sell);
}
