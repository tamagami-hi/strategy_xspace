use super::*;
use crate::candles::frame::PRESENT;
use crate::candles::scaled_days::{MINUTES, Scaled, write_day, write_future_from};
use crate::clock::unix_second;
use crate::splits::{SplitEvent, SplitKind};
use tempfile::TempDir;
use time::macros::{date, time};

const STOCK: &str = "RELIANCE";
const DAY: Date = date!(2024 - 09 - 20);
const SEPTEMBER: Date = date!(2024 - 09 - 26);
const OCTOBER: Date = date!(2024 - 10 - 31);
const BONUS: Date = date!(2024 - 10 - 28);
const CASH: i64 = 148_850;

fn split(first_day: Date, (new_shares, old_shares): (i32, i32)) -> StockSplit {
    StockSplit {
        id: 1,
        symbol: STOCK.into(),
        first_day,
        new_shares,
        old_shares,
        kind: Some(SplitKind::Bonus),
        confirmed: true,
        event: None,
    }
}

fn rights(first_day: Date, ratio: (i32, i32)) -> StockSplit {
    StockSplit {
        event: Some(SplitEvent::Rights),
        ..split(first_day, ratio)
    }
}

fn day(future: Option<(Date, i64)>) -> TempDir {
    let root = tempfile::tempdir().unwrap();
    let day = Scaled {
        date: DAY,
        cash: CASH,
        future,
        chain: None,
    };
    write_day(root.path(), STOCK, &day);
    root
}

fn at(times: f64) -> TempDir {
    day(Some((SEPTEMBER, (CASH as f64 * times) as i64)))
}

fn opens(from: u64) -> impl Iterator<Item = (u64, i64)> {
    let open = unix_second(DAY, time!(09:15)) * MILLIS;
    (from..MINUTES).map(move |minute| (open + minute * 60_000, CASH))
}

fn scaled(root: &TempDir, rows: &[StockSplit]) -> Result<Option<DayScale>, PathDayError> {
    let scale = ShareScale::of(root.path(), STOCK, rows).unwrap();
    scale.on(DAY, opens(0))
}

fn times(root: &TempDir, rows: &[StockSplit]) -> Option<(i64, i64)> {
    let found = scaled(root, rows).ok()?;
    Some(found.unwrap().traded.ratio())
}

fn why(root: &TempDir, rows: &[StockSplit]) -> String {
    scaled(root, rows).unwrap_err().to_string()
}

#[test]
fn a_file_fetched_after_the_split_is_put_back_and_one_fetched_before_it_is_kept() {
    let rows = [split(BONUS, (2, 1))];
    let after = scaled(&at(2.005), &rows).unwrap().unwrap();
    assert_eq!(after.traded.ratio(), (2, 1));
    assert_eq!(after.traded.through, Some(BONUS));
    assert_eq!(after.known_late, None);
    let before = scaled(&at(1.004), &rows).unwrap().unwrap();
    assert_eq!(before.traded, AsTraded::HELD);
    assert_eq!(before.traded.through, None);
}

#[test]
fn the_ratios_of_two_splits_multiply_as_far_as_the_file_was_adjusted() {
    let rows = [
        split(date!(2025 - 08 - 26), (3, 2)),
        split(BONUS, (2, 1)),
        split(date!(2024 - 09 - 02), (5, 1)),
    ];
    assert_eq!(times(&at(1.0), &rows), Some((1, 1)));
    assert_eq!(times(&at(2.0), &rows), Some((2, 1)));
    assert_eq!(times(&at(3.0), &rows), Some((3, 1)));
    assert_eq!(times(&at(1.5), &rows), None);
}

#[test]
fn a_ratio_no_confirmed_split_explains_is_refused_by_name() {
    let rows = [split(BONUS, (2, 1))];
    assert_eq!(times(&at(1.945), &rows), Some((2, 1)));
    let words = "RELIANCE: before its 1:1 bonus of 2024-10-28; its future opened at 1.530 times its share, which no confirmed split explains";
    assert_eq!(why(&at(1.53), &rows), words);
    assert!(why(&at(1.93), &rows).contains("1.930 times"));
}

#[test]
fn a_rights_issue_of_three_percent_is_told_from_an_ordinary_premium() {
    let rows = [rights(BONUS, (103, 100))];
    assert_eq!(times(&at(1.005), &rows), Some((1, 1)));
    assert_eq!(times(&at(1.036), &rows), Some((103, 100)));
    assert!(why(&at(1.015), &rows).contains("1.015 times"));
}

#[test]
fn a_contract_that_lived_through_the_split_gives_no_scale() {
    let words = "RELIANCE: before its 1:1 bonus of 2024-10-28; its shares, futures and options are on two price scales";
    for expiry in [OCTOBER, BONUS] {
        let root = day(Some((expiry, CASH * 2)));
        assert_eq!(why(&root, &[split(BONUS, (2, 1))]), words, "{expiry}");
    }
}

#[test]
fn a_day_without_a_future_s_price_beside_a_share_s_gives_no_scale() {
    let rows = [split(BONUS, (2, 1))];
    let words = "RELIANCE: before its 1:1 bonus of 2024-10-28; no future's price tells the scale of its shares that day";
    assert_eq!(why(&day(None), &rows), words);
    let scale = ShareScale::of(at(2.0).path(), STOCK, &rows).unwrap();
    let error = scale.on(DAY, std::iter::empty()).unwrap_err();
    assert_eq!(error.to_string(), words);
}

#[test]
fn a_future_that_trades_later_than_the_share_says_from_when_the_scale_is_known() {
    let root = at(2.0);
    write_future_from(root.path(), STOCK, (DAY, SEPTEMBER, CASH * 2), 6);
    let found = scaled(&root, &[split(BONUS, (2, 1))]).unwrap().unwrap();
    assert_eq!(found.traded.ratio(), (2, 1));
    let known = unix_second(DAY, time!(09:21:15));
    assert_eq!(found.known_late, Some(known));
    let scale = ShareScale::of(root.path(), STOCK, &[split(BONUS, (2, 1))]).unwrap();
    let share_as_late = scale.on(DAY, opens(6)).unwrap().unwrap();
    assert_eq!(share_as_late.known_late, None);
}

#[test]
fn only_a_day_before_a_confirmed_row_of_the_stock_itself_is_looked_at() {
    let unread = tempfile::tempdir().unwrap();
    let of = |rows: &[StockSplit]| ShareScale::of(unread.path(), STOCK, rows);
    let proposed = StockSplit {
        confirmed: false,
        ..split(BONUS, (2, 1))
    };
    let other = StockSplit {
        symbol: "TECHM".into(),
        ..split(BONUS, (2, 1))
    };
    assert_eq!(of(&[proposed, other]), None);
    assert_eq!(of(&[]), None);
    let scale = of(&[split(BONUS, (2, 1))]).unwrap();
    assert_eq!(scale.on(BONUS, opens(0)), Ok(None));
}

fn held() -> Cell {
    Cell {
        flags: PRESENT | VOLUME,
        open: 148_853,
        high: 149_001,
        low: 148_000,
        close: 148_511,
        volume: 1_202,
        ..Cell::default()
    }
}

#[test]
fn a_candle_is_put_back_in_price_and_a_split_s_shares_in_volume() {
    let traded = |rows: &[StockSplit], times| {
        let found = scaled(&at(times), rows).unwrap();
        found.unwrap().traded.cell(&held())
    };
    let bonus = traded(&[split(BONUS, (2, 1))], 2.0);
    let prices = [bonus.open, bonus.high, bonus.low, bonus.close];
    assert_eq!(prices, [297_706, 298_002, 296_000, 297_022]);
    assert_eq!((bonus.volume, bonus.flags), (601, PRESENT | VOLUME));
    let demerger = traded(&[rights(BONUS, (13_317, 5_000))], 2.66);
    assert_eq!((demerger.open, demerger.volume), (396_455, 1_202));
    assert_eq!(traded(&[split(BONUS, (2, 1))], 1.0), held());
    let doubled = AsTraded::of_price(2, 1).unwrap();
    assert_eq!(doubled.cell(&Cell::default()), Cell::default());
    assert_eq!(doubled.price(148_853), 297_706);
    assert_eq!(AsTraded::of_price(4, 3).unwrap().price(100), 133);
    assert_eq!(AsTraded::of_price(0, 3), None);
}
