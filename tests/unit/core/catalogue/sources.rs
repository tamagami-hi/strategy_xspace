use super::*;
use crate::candles::support::candle_fixtures;
use crate::catalogue::object::RangeAsked;
use time::macros::date;

fn sids() -> std::path::PathBuf {
    candle_fixtures().join("SIDS")
}

fn walked(name: &str, holds: impl Fn(time::Date) -> bool) -> StockMinutes {
    let days = crate::candles::calendar::stock_derivative_days(&sids(), name).unwrap();
    stock_minutes(name, &days, holds)
}

fn empty() -> Catalogue {
    Catalogue {
        as_of_ts: 0,
        range: None::<RangeAsked>,
        include_untrusted_days: false,
        underlyings: Vec::new(),
    }
}

#[test]
fn a_stock_s_minutes_offer_its_options_and_futures_where_its_candles_hold_them() {
    let mm = walked("M&M", |_| true);
    assert_eq!(mm.name, "M&M");
    assert_eq!(mm.derivatives, ["options", "futures"]);
    let infy = walked("INFY", |_| true);
    assert_eq!(infy.derivatives, ["options", "futures"]);
    let tcs = walked("TCS", |_| true);
    assert!(tcs.derivatives.is_empty());
    let outside = walked("M&M", |day| day != date!(2026 - 10 - 29));
    assert!(outside.derivatives.is_empty());
}

#[test]
fn a_stock_s_minute_instruments_read_its_derivatives_then_its_equity() {
    let mut catalogue = empty();
    let stocks = [
        StockMinutes {
            name: "M&M".into(),
            derivatives: vec![OPTIONS, "futures"],
        },
        StockMinutes {
            name: "TCS".into(),
            derivatives: Vec::new(),
        },
    ];
    with_stock_minutes(&mut catalogue, &stocks);
    let read: Vec<(&str, &[&str])> = catalogue
        .underlyings
        .iter()
        .map(|entry| (entry.name.as_str(), entry.minute_instruments.as_slice()))
        .collect();
    assert_eq!(
        read,
        [
            ("M&M", &["options", "futures", "equity"][..]),
            ("TCS", &["equity"][..]),
        ]
    );
    let mm = &catalogue.underlyings[0].reasons[0].message;
    assert_eq!(
        mm,
        "the archive holds no day of M&M; FYERS's minute candles hold its option chain, which an ohlc run reads, and its futures and its cash minutes in the EQUITY files, which a replay and an ohlc run read"
    );
    let tcs = &catalogue.underlyings[1].reasons[0].message;
    assert_eq!(
        tcs,
        "the archive holds no day of TCS; FYERS's minute candles hold its cash minutes in the EQUITY files, which a replay and an ohlc run read"
    );
}
