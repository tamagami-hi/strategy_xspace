use super::{StockLeg, StockTraded};
use crate::archive::layout::MatrixKind;
use crate::archive::matrix::columns::Leg;
use crate::candles::path::PathOrder;
use crate::candles::stock_source::{StockNeeds, StockSource};
use crate::candles::support::candle_fixtures;
use crate::clock::{Opens, unix_second};
use crate::registry::table::Registry;
use crate::view::View;
use crate::view::bars::Timeframe;
use crate::view::series::PriceSeries;
use std::num::NonZeroU16;
use std::sync::Arc;
use time::macros::{date, time};

const DAY: time::Date = date!(2026 - 10 - 29);
const NEAR: time::Date = date!(2026 - 11 - 24);
const FAR: time::Date = date!(2027 - 02 - 23);

const BOTH: StockNeeds = StockNeeds {
    equity: true,
    futures: true,
    options: false,
};

fn mm() -> StockSource {
    StockSource::new(
        candle_fixtures().join("SIDS"),
        "M&M",
        PathOrder::Adverse,
        BOTH,
    )
    .unwrap()
}

fn closes() -> [u64; 3] {
    [time!(09:16), time!(09:17), time!(09:18)].map(|close| unix_second(DAY, close))
}

#[test]
fn a_stock_s_minute_volumes_are_its_candles_seen_at_each_minute_s_close() {
    let traded = StockTraded::of("M&M", &mm().minutes(DAY).unwrap());
    let [first, second, third] = closes();
    let equity = [(first, Some(900)), (second, Some(900)), (third, Some(900))];
    assert_eq!(
        traded.volumes("M&M", StockLeg::Leg(Leg::Spot)),
        Some(equity.to_vec())
    );
    let future = [(first, Some(300)), (second, Some(300)), (third, Some(300))];
    for pick in [
        StockLeg::Leg(Leg::FutCurrent),
        StockLeg::Leg(Leg::FutMid),
        StockLeg::Expiry(NEAR),
        StockLeg::Expiry(FAR),
    ] {
        assert_eq!(traded.volumes("M&M", pick), Some(future.to_vec()));
    }
    assert_eq!(traded.volumes("M&M", StockLeg::Leg(Leg::FutFar)), None);
    assert_eq!(traded.volumes("M&M", StockLeg::Expiry(DAY)), None);
    assert_eq!(traded.volumes("INFY", StockLeg::Leg(Leg::Spot)), None);
}

#[test]
fn a_stock_s_vwap_weighs_each_minute_s_close_by_its_volume_after_its_first_minute() {
    let traded = StockTraded::of("M&M", &mm().minutes(DAY).unwrap());
    let stamps = traded.stamps("M&M", StockLeg::Leg(Leg::Spot)).unwrap();
    let seen: Vec<(u64, Option<f64>)> = stamps.iter().map(|s| (s.end, s.vwap)).collect();
    let [first, second, third] = closes();
    assert_eq!(
        seen,
        [
            (first, None),
            (second, Some(320_140.0)),
            (third, Some(320_190.0))
        ]
    );
    assert!(traded.heap_bytes() > 0);
}

#[test]
fn a_stock_bar_s_volume_and_vwap_read_its_minute_volume_once_the_run_reads_them() {
    let read = |source: StockSource| {
        let ids = Registry::default();
        let mut view = View::new(Arc::new(source.open(DAY).unwrap()), &ids);
        let one = Timeframe::Minutes(NonZeroU16::new(1).unwrap());
        let equity = PriceSeries::Matrix {
            kind: MatrixKind::Stocks,
            symbol: "M&M".into(),
            leg: Leg::Spot,
        };
        let future = PriceSeries::MatrixFuture {
            kind: MatrixKind::Stocks,
            symbol: "M&M".into(),
            expiry: FAR,
        };
        let equity = view.track_bars(equity, one, time!(15:30), 0);
        let future = view.track_bars(future, one, time!(15:30), 0);
        view.advance(unix_second(DAY, time!(09:18)));
        let volumes = |track| -> Vec<Option<u64>> {
            view.bars(track)
                .unwrap()
                .iter()
                .map(|bar| bar.volume)
                .collect()
        };
        let vwap = view.vwap_by(equity, unix_second(DAY, time!(09:17)));
        (volumes(equity), volumes(future), vwap)
    };
    assert_eq!(
        read(mm().with_traded(true)),
        (vec![Some(900); 3], vec![Some(300); 3], Some(320_140.0))
    );
    assert_eq!(read(mm()), (vec![None; 3], vec![None; 3], None));
}
