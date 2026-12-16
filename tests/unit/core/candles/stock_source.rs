use super::{StockNeeds, StockSource};
use crate::archive::chain::columns::PriceField;
use crate::archive::matrix::columns::Leg;
use crate::candles::error::CandleFileError;
use crate::candles::path::PathOrder;
use crate::candles::path_source::PathDayError;
use crate::candles::support::candle_fixtures;
use crate::clock::{ClockError, Opens};
use time::macros::date;

const DAY: time::Date = date!(2026 - 10 - 29);

fn sids(symbol: &str, needs: StockNeeds) -> StockSource {
    StockSource::new(
        candle_fixtures().join("SIDS"),
        symbol,
        PathOrder::Adverse,
        needs,
    )
    .unwrap()
}

const BOTH: StockNeeds = StockNeeds {
    equity: true,
    futures: true,
    options: false,
};

#[test]
fn a_stock_day_walks_its_equity_and_its_futures_from_their_minute_files() {
    let days = sids("M&M", BOTH).open(DAY).unwrap();
    let matrix = &days.matrices()[0];
    assert_eq!(matrix.symbols(), ["M&M"]);
    assert_eq!(matrix.len(), 12);
    let spot: Vec<Option<i64>> = (0..4)
        .map(|frame| matrix.price(frame, 0, Leg::Spot, PriceField::Ltp))
        .collect();
    assert_eq!(
        spot,
        [Some(320_000), Some(319_900), Some(320_150), Some(320_040)]
    );
    let near: Vec<Option<i64>> = (4..8)
        .map(|frame| matrix.price(frame, 0, Leg::FutCurrent, PriceField::Ltp))
        .collect();
    assert_eq!(
        near,
        [Some(321_100), Some(321_000), Some(321_250), Some(321_140)]
    );
    assert_eq!(
        matrix.expiry(0, 0, Leg::FutCurrent),
        Some(date!(2026 - 11 - 24))
    );
    assert_eq!(
        matrix.expiry(0, 0, Leg::FutMid),
        Some(date!(2027 - 02 - 23))
    );
    assert!(days.walked().is_some());
}

#[test]
fn a_leg_the_day_does_not_hold_leaves_the_day_out_naming_why() {
    let futures = sids("INFY", BOTH).open(DAY).unwrap();
    assert_eq!(
        futures.matrices()[0].expiry(0, 0, Leg::FutCurrent),
        Some(date!(2026 - 11 - 26))
    );
    let no_futures = sids("TCS", BOTH).open(DAY).unwrap_err();
    assert_eq!(
        no_futures,
        ClockError::Candles(PathDayError::NoEquity {
            symbol: "NSE:TCS-EQ".into(),
            date: DAY
        })
    );
    let futures_only = StockNeeds {
        futures: true,
        ..StockNeeds::default()
    };
    let missing = sids("TCS", futures_only).open(DAY).unwrap_err();
    assert_eq!(
        missing.to_string(),
        "no candle futures file for TCS on 2026-10-29, which a run with a future leg reads"
    );
    let unlisted = sids("M&M", BOTH).open(date!(2026 - 10 - 30)).unwrap_err();
    assert_eq!(
        unlisted.to_string(),
        "no NSE:M&M-EQ candle in the EQUITY file of 2026-10-30, which a run with an equity leg reads"
    );
}

#[test]
fn a_stock_s_options_walk_its_candle_chain_beside_its_equity() {
    let needs = StockNeeds {
        equity: true,
        options: true,
        ..StockNeeds::default()
    };
    let days = sids("INFY", needs).open(DAY).unwrap();
    let chain = days.chain().unwrap();
    assert_eq!(chain.expiry_date(), date!(2026 - 11 - 24));
    assert_eq!(chain.strikes(0), [145_000, 150_000, 155_000]);
    assert_eq!(days.matrices().len(), 1);
    let options = StockNeeds {
        options: true,
        ..StockNeeds::default()
    };
    let alone = sids("INFY", options).open(DAY).unwrap();
    assert!(alone.chain().is_some() && alone.matrices().is_empty());
    let missing = sids("TCS", options).open(DAY).unwrap_err();
    assert_eq!(
        missing.to_string(),
        "no candle chain file for TCS on 2026-10-29, which a run with legs reads"
    );
    let mm = sids("M&M", options).open(DAY).unwrap();
    let chain = mm.chain().unwrap();
    assert_eq!(chain.strikes(0), [310_000, 320_000, 330_000]);
    assert_eq!(chain.underlying().name(), "M&M");
}

#[test]
fn a_chain_file_whose_spot_symbol_names_another_stock_is_refused_naming_it() {
    let root = tempfile::tempdir().unwrap();
    let file = "1MIN/CHAIN/NSE/M_M/2026/2026-10-29.bin.zst";
    let copy = root.path().join(file);
    std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
    std::fs::copy(candle_fixtures().join("SIDS").join(file), &copy).unwrap();
    let options = StockNeeds {
        options: true,
        ..StockNeeds::default()
    };
    let open = |symbol: &str| {
        let source = StockSource::new(
            root.path().to_path_buf(),
            symbol,
            PathOrder::Adverse,
            options,
        );
        source.unwrap().chain().unwrap().read(DAY)
    };
    assert_eq!(open("M&M").unwrap().header.spot_symbol, "NSE:M&M-EQ");
    let refused = open("M_M").unwrap_err();
    assert_eq!(
        refused,
        PathDayError::Refused {
            file: file.into(),
            error: CandleFileError::NotATradingsymbol {
                found: "NSE:M&M-EQ".into(),
                expected: "NSE:M_M-EQ".into(),
            },
        }
    );
    assert!(!refused.is_failure());
    assert_eq!(
        refused.to_string(),
        "1MIN/CHAIN/NSE/M_M/2026/2026-10-29.bin.zst is refused: the header's spot_symbol is \
         NSE:M&M-EQ, not NSE:M_M-EQ: a stock's symbol is <exchange>:<tradingsymbol>-EQ"
    );
}
