use super::*;
use crate::candles::scaled_days::{Scaled, write_day};
use crate::candles::support::RATED;
use crate::splits::{SplitKind, StockSplit};

#[test]
fn a_stock_s_day_before_a_split_shows_its_share_at_the_price_it_traded_at() {
    let root = tempfile::tempdir().unwrap();
    let on = date!(2024 - 09 - 20);
    let day = Scaled {
        date: on,
        cash: 148_850,
        future: Some((date!(2024 - 09 - 26), 298_000)),
        chain: None,
    };
    write_day(root.path(), "RELIANCE", &day);
    let split = |new_shares| StockSplit {
        id: 1,
        symbol: "RELIANCE".into(),
        first_day: date!(2024 - 10 - 28),
        new_shares,
        old_shares: 1,
        kind: Some(SplitKind::Split),
        confirmed: true,
        event: None,
    };
    let shown = |rows: &[StockSplit]| {
        let share = ShareScale::of(root.path(), "RELIANCE", rows, RATED);
        CandleReplayDay::open_stock(root.path(), "RELIANCE", on, &[LTP], share.as_ref()).unwrap()
    };
    let put_back = shown(&[split(2)]);
    assert_eq!(put_back.spot(0).close(), Some(297_700));
    let walked = put_back.days().matrices()[0].price(0, 0, Leg::Spot, PriceField::Ltp);
    assert_eq!(walked, Some(297_700));
    let futures = put_back.futures().unwrap();
    assert_eq!(futures.close(0, date!(2024 - 09 - 26)), Some(298_000));
    let scale = put_back.share_scale().unwrap().unwrap();
    assert_eq!(scale.traded.ratio(), (2, 1));
    let unexplained = shown(&[split(3)]);
    assert_eq!(unexplained.spot(0).close(), Some(148_850));
    let why = unexplained.share_scale().unwrap_err();
    assert!(why.ends_with("2.002 times its share, which no confirmed split explains"));
    assert_eq!(shown(&[]).share_scale(), Ok(None));
}
