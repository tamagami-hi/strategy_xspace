use super::*;
use crate::archive::chain::columns::PriceField;
use crate::archive::matrix::columns::Leg;
use crate::candles::cells::CandleCells;
use crate::candles::scaled_days::{MINUTES, Scaled, write_day, write_future_from};
use crate::candles::share_scale::ShareScale;
use crate::candles::stock_price::StockPrices;
use crate::candles::support::RATED;
use crate::clock::{ClockError, Opens};
use crate::splits::{SplitKind, StockSplit};
use tempfile::TempDir;
use time::macros::{date, time};

const STOCK: &str = "RELIANCE";
const DAY: Date = date!(2024 - 09 - 20);
const EXPIRY: Date = date!(2024 - 09 - 26);
const BONUS: Date = date!(2024 - 10 - 28);
const HELD: i64 = 148_850;
const TRADED: i64 = 297_700;
const FUTURE: i64 = 298_000;
const VIX: i64 = 1_250;
const EVERY: StockNeeds = StockNeeds {
    equity: true,
    futures: true,
    options: true,
};

fn bonus() -> StockSplit {
    StockSplit {
        id: 1,
        symbol: STOCK.into(),
        first_day: BONUS,
        new_shares: 2,
        old_shares: 1,
        kind: Some(SplitKind::Bonus),
        confirmed: true,
        event: None,
    }
}

fn held(date: Date, future: i64) -> TempDir {
    let root = tempfile::tempdir().unwrap();
    let day = Scaled {
        date,
        cash: HELD,
        future: Some((EXPIRY, future)),
        chain: Some((EXPIRY, 298_000, 5_000)),
    };
    write_day(root.path(), STOCK, &day);
    root
}

fn source(root: &TempDir, needs: StockNeeds, rows: &[StockSplit]) -> StockSource {
    let source = StockSource::new(root.path().into(), STOCK, PathOrder::Adverse, needs);
    let share = ShareScale::of(root.path(), STOCK, rows, RATED);
    source.unwrap().with_share(share)
}

fn stock_spots(day: &SourceDays) -> BTreeSet<Option<i64>> {
    let matrix = &day.matrices()[0];
    let spot = |frame| matrix.price(frame, 0, Leg::Spot, PriceField::Ltp);
    (0..matrix.len()).map(spot).collect()
}

#[test]
fn every_price_of_the_share_opens_on_its_contracts_scale_and_nothing_else_moves() {
    let root = held(DAY, FUTURE);
    let day = source(&root, EVERY, &[bonus()]).open(DAY).unwrap();
    let chain = day.chain().unwrap();
    let spots: BTreeSet<_> = (0..chain.len()).map(|frame| chain.spot(frame)).collect();
    assert_eq!(spots, BTreeSet::from([Some(TRADED)]));
    assert_eq!((chain.vix(0), chain.strikes(0)[1]), (Some(VIX), 298_000));
    assert_eq!(stock_spots(&day), BTreeSet::from([Some(TRADED)]));
    let future = day.matrices()[0].price(0, 0, Leg::FutCurrent, PriceField::Ltp);
    assert_eq!(future, Some(FUTURE));
    let scale = day.share_scale().unwrap();
    assert_eq!((scale.traded.ratio(), scale.known_late), ((2, 1), None));
    let Some(CandleCells::Stock { minutes, chain, .. }) = day.candle_cells() else {
        panic!("a stock's day keeps its candles");
    };
    let equity = minutes.as_ref().unwrap().equity.as_ref().unwrap();
    let first = equity.values().next().unwrap();
    assert_eq!((first.high, first.volume), (TRADED, 450));
    let frame = &chain.as_ref().unwrap().reading.frames[0];
    assert_eq!((frame.spot.low, frame.calls[0].close), (TRADED, 5_000));
}

#[test]
fn bars_built_from_the_minutes_and_their_closes_are_scaled_with_them() {
    let root = held(DAY, FUTURE);
    let bar = Timeframe::of_minutes(5).unwrap();
    let five = |rows: &[StockSplit]| {
        let source = source(&root, EVERY, rows).at(bar);
        source.with_chain(|chain| chain.at(bar)).open(DAY)
    };
    let day = five(&[bonus()]).unwrap();
    assert_eq!(day.chain().unwrap().spot(0), Some(TRADED));
    assert_eq!(stock_spots(&day), BTreeSet::from([Some(TRADED)]));
    let closes = &day.built().unwrap().minute_spots;
    assert_eq!(closes.len() as u64, MINUTES);
    assert!(closes.iter().all(|(_, close)| *close == Some(TRADED)));
    assert_eq!(five(&[]).unwrap().chain().unwrap().spot(0), Some(HELD));
}

#[test]
fn a_future_alone_settles_at_the_price_its_share_traded_at() {
    let root = held(EXPIRY, FUTURE);
    let futures = StockNeeds {
        equity: false,
        options: false,
        ..EVERY
    };
    let settled = |rows: &[StockSplit]| {
        let day = source(&root, futures, rows).open(EXPIRY).unwrap();
        match day.settlement().unwrap().spots().unwrap() {
            OwnSpots::Read(spots) => Ok(spots.last().unwrap().1),
            OwnSpots::Unknown(why) => Err(why.clone()),
        }
    };
    assert_eq!(settled(&[]), Ok(Some(HELD)));
    assert_eq!(settled(&[bonus()]), Ok(Some(TRADED)));
    let unlike = StockSplit {
        new_shares: 3,
        ..bonus()
    };
    let why = settled(&[unlike]).unwrap_err();
    assert!(why.contains("its future opened at 2.002 times"), "{why}");
}

#[test]
fn the_price_behind_a_sale_s_tick_is_the_traded_one() {
    let root = held(DAY, FUTURE);
    let second = unix_second(DAY, time!(10:00));
    let last = |rows: &[StockSplit]| {
        let share = ShareScale::of(root.path(), STOCK, rows, RATED);
        let prices = StockPrices::of(root.path(), STOCK).unwrap();
        prices.with_share(share).last_before(DAY, second)
    };
    assert_eq!(last(&[]), Some(HELD));
    assert_eq!(last(&[bonus()]), Some(TRADED));
}

const BEFORE: Date = date!(2024 - 10 - 25);
const OCTOBER: Date = date!(2024 - 10 - 31);

fn over_the_bonus(before: i64, future: Option<i64>) -> TempDir {
    let root = held(DAY, FUTURE);
    let day = Scaled {
        date: BEFORE,
        cash: before,
        future: Some((OCTOBER, FUTURE)),
        chain: None,
    };
    write_day(root.path(), STOCK, &day);
    if let Some(future) = future {
        write_future_from(root.path(), STOCK, (BONUS, OCTOBER, future), 0);
    }
    root
}

fn known(root: &TempDir, date: Date) -> Result<Option<i64>, String> {
    let share = ShareScale::of(root.path(), STOCK, &[bonus()], RATED);
    let prices = StockPrices::of(root.path(), STOCK).unwrap();
    let second = unix_second(date, time!(10:00));
    prices.with_share(share).known_before(date, second)
}

#[test]
fn on_a_split_s_first_day_the_close_before_it_is_read_on_that_day_s_scale() {
    let adjusted = over_the_bonus(HELD, Some(HELD + 300));
    assert_eq!(known(&adjusted, BONUS), Ok(Some(HELD)));
    let as_traded = over_the_bonus(TRADED, Some(HELD + 300));
    assert_eq!(known(&as_traded, BONUS), Ok(Some(HELD)));
    let after = date!(2024 - 10 - 29);
    write_future_from(adjusted.path(), STOCK, (after, OCTOBER, HELD), 0);
    assert_eq!(known(&adjusted, after), Ok(Some(HELD)));
}

#[test]
fn a_close_whose_scale_is_unknown_is_no_price_and_says_why() {
    let words = "RELIANCE: its last close is of 2024-10-25, before its 1:1 bonus of 2024-10-28; no future's price tells the scale of that close";
    assert_eq!(known(&over_the_bonus(HELD, None), BONUS), Err(words.into()));
    let unlike = over_the_bonus(HELD, Some(HELD * 3 / 2));
    let words = "RELIANCE: its last close is of 2024-10-25, before its 1:1 bonus of 2024-10-28; its future stands at 1.500 times that close, which no confirmed split explains";
    assert_eq!(known(&unlike, BONUS), Err(words.into()));
    let within = known(&over_the_bonus(HELD, None), BEFORE).unwrap_err();
    assert!(within.ends_with("are on two price scales"), "{within}");
}

#[test]
fn a_future_s_older_close_is_no_price_across_a_split() {
    let root = tempfile::tempdir().unwrap();
    let futures = |date, price| {
        write_future_from(root.path(), STOCK, (date, OCTOBER, price), 0);
    };
    futures(BEFORE, FUTURE);
    let words = "RELIANCE: its last price is its future's of 2024-10-25, before its 1:1 bonus of 2024-10-28";
    assert_eq!(known(&root, BONUS), Err(words.into()));
    assert_eq!(known(&root, date!(2024 - 10 - 26)), Ok(Some(FUTURE)));
    futures(BONUS, HELD);
    assert_eq!(known(&root, BONUS), Ok(Some(HELD)));
}

#[test]
fn a_day_whose_scale_no_row_explains_is_left_out_by_name() {
    let root = held(DAY, HELD * 3 / 2);
    let only = |equity: bool, options: bool| StockNeeds {
        equity,
        futures: true,
        options,
    };
    for needs in [only(true, false), only(false, true)] {
        let error = source(&root, needs, &[bonus()]).open(DAY).unwrap_err();
        let out = crate::backtest::input::LeftOut::of_failed_open(DAY, error).unwrap();
        assert_eq!(out.status, "before_split");
        assert!(out.detail.starts_with("RELIANCE: before its 1:1 bonus"));
        assert!(out.detail.contains("1.500 times its share"), "{out:?}");
    }
    let beside = source(&root, only(false, false), &[bonus()]).with_cash(true);
    let error = beside.open(DAY).unwrap_err();
    assert!(matches!(
        error,
        ClockError::Candles(PathDayError::TwoScales(_))
    ));
}

#[test]
fn a_day_without_a_row_after_it_opens_as_it_did_and_reads_no_future() {
    let root = held(DAY, FUTURE);
    let options = StockNeeds {
        equity: false,
        futures: false,
        options: true,
    };
    let past = StockSplit {
        first_day: DAY,
        ..bonus()
    };
    let shown = |rows: &[StockSplit]| {
        let day = source(&root, options, rows).open(DAY).unwrap();
        assert_eq!(day.share_scale(), None);
        format!("{day:?}")
    };
    let plain = shown(&[]);
    std::fs::remove_dir_all(root.path().join("1MIN/FUTURES")).unwrap();
    assert_eq!(shown(&[]), plain);
    assert_eq!(shown(&[past]), plain);
    write_future_from(root.path(), STOCK, (DAY, EXPIRY, FUTURE), 0);
    let found = source(&root, options, &[bonus()]).open(DAY).unwrap();
    assert!(found.share_scale().is_some());
}
