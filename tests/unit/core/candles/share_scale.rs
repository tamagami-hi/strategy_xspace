use super::*;
use crate::candles::frame::{Cell, PRESENT, VOLUME};
use crate::candles::scaled_days::{MINUTES, Scaled, write_day, write_future_from};
use crate::clock::unix_second;
use crate::splits::{SplitEvent, SplitKind};
use crate::tables::{DayKind, HolidayRow, RiskFreeRateRow};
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

const RATE: RiskFreeRateRow = RiskFreeRateRow {
    id: 1,
    effective_from: date!(2024 - 01 - 01),
    rate_ppb: 65_000_000,
};

const FREE: RiskFreeRateRow = RiskFreeRateRow {
    rate_ppb: 0,
    ..RATE
};
const NO_RATE: &str =
    "no risk-free rate is in force that day, so what its future costs to carry is unknown";

fn scale_of(root: &TempDir, rows: &[StockSplit], rates: &[RiskFreeRateRow]) -> Option<ShareScale> {
    let holidays = &[];
    ShareScale::of(root.path(), STOCK, rows, ScaleTables { rates, holidays })
}

fn scaled(root: &TempDir, rows: &[StockSplit]) -> Result<Option<DayScale>, PathDayError> {
    scale_of(root, rows, &[FREE]).unwrap().on(DAY, opens(0))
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

fn found(
    times: f64,
    (new, old): (i32, i32),
    rates: &[RiskFreeRateRow],
) -> Result<(i64, i64), String> {
    let a_month_away = date!(2024 - 10 - 24);
    let root = day(Some((a_month_away, (CASH as f64 * times) as i64)));
    let scale = scale_of(&root, &[rights(BONUS, (new, old))], rates).unwrap();
    let found = scale.on(DAY, opens(0)).map_err(|why| why.to_string())?;
    Ok(found.unwrap().traded.ratio())
}

#[test]
fn the_carry_in_a_future_s_price_is_taken_off_before_a_factor_is_picked() {
    let of_two_percent = |times, rate| found(times, (51, 50), &[rate]);
    assert!(of_two_percent(1.014, RATE).is_err());
    assert_eq!(of_two_percent(1.012, RATE), Ok((1, 1)));
    assert_eq!(of_two_percent(1.026, RATE), Ok((51, 50)));
    assert!(of_two_percent(1.012, FREE).is_err());
}

#[test]
fn a_day_with_no_rate_in_force_gives_no_scale_and_says_so() {
    let later = RiskFreeRateRow {
        effective_from: BONUS,
        ..RATE
    };
    for rates in [&[][..], &[later]] {
        let words = format!("RELIANCE: before its rights issue of 2024-10-28; {NO_RATE}");
        assert_eq!(found(1.026, (51, 50), rates), Err(words));
        let root = at(1.0);
        let scale = scale_of(&root, &[split(DAY, (2, 1))], rates).unwrap();
        let words =
            format!("RELIANCE: on the first sessions of its 1:1 bonus of 2024-09-20; {NO_RATE}");
        assert_eq!(scale.on(DAY, opens(0)).unwrap_err().to_string(), words);
    }
}

#[test]
fn a_factor_further_off_than_a_third_of_the_step_to_the_next_is_not_picked() {
    let of_three_percent = |times| found(times, (103, 100), &[FREE]).ok();
    assert_eq!(of_three_percent(1.009), Some((1, 1)));
    assert_eq!(of_three_percent(1.011), None);
    assert_eq!(of_three_percent(1.021), Some((103, 100)));
    assert_eq!(of_three_percent(1.039), Some((103, 100)));
    assert_eq!(of_three_percent(1.042), None);
    assert_eq!(of_three_percent(0.989), None);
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
    let scale = scale_of(&at(2.0), &rows, &[FREE]).unwrap();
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
    let scale = scale_of(&root, &[split(BONUS, (2, 1))], &[FREE]).unwrap();
    let share_as_late = scale.on(DAY, opens(6)).unwrap().unwrap();
    assert_eq!(share_as_late.known_late, None);
}

#[test]
fn only_a_day_before_a_confirmed_row_of_the_stock_itself_is_looked_at() {
    let unread = tempfile::tempdir().unwrap();
    let of = |rows: &[StockSplit]| scale_of(&unread, rows, &[]);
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

fn watched(
    root: &TempDir,
    rows: &[StockSplit],
    holidays: &[HolidayRow],
) -> Result<Option<(i64, i64)>, String> {
    let tables = ScaleTables {
        rates: &[FREE],
        holidays,
    };
    let scale = ShareScale::of(root.path(), STOCK, rows, tables).unwrap();
    let found = scale.on(DAY, opens(0)).map_err(|why| why.to_string())?;
    Ok(found.map(|found| found.traded.ratio()))
}

#[test]
fn a_row_dated_too_early_is_told_on_its_first_ten_sessions() {
    let early = |first_day| [split(first_day, (2, 1))];
    let on_the_day = early(DAY);
    let words = "RELIANCE: its future opened at 2.005 times its share, as before its 1:1 bonus of 2024-09-20, so that row's first day is too early";
    assert_eq!(
        watched(&at(2.005), &on_the_day, &[]),
        Err(words.to_string())
    );
    assert_eq!(watched(&at(1.004), &on_the_day, &[]), Ok(None));
    let unlike = "RELIANCE: on the first sessions of its 1:1 bonus of 2024-09-20; its future opened at 1.500 times its share, which no confirmed split explains";
    assert_eq!(watched(&at(1.5), &on_the_day, &[]), Err(unlike.to_string()));
    assert_eq!(watched(&day(None), &on_the_day, &[]), Ok(None));
    let tenth = early(date!(2024 - 09 - 09));
    assert!(watched(&at(2.0), &tenth, &[]).is_err());
    let eleventh = early(date!(2024 - 09 - 06));
    assert_eq!(watched(&at(2.0), &eleventh, &[]), Ok(None));
    let holiday = HolidayRow {
        date: date!(2024 - 09 - 16),
        exchange: Exchange::Nse,
        kind: DayKind::Holiday,
    };
    assert!(watched(&at(2.0), &eleventh, &[holiday]).is_err());
}

#[test]
fn a_refused_futures_file_leaves_a_split_s_first_sessions_out_as_a_day_before_it() {
    let root = at(1.0);
    let place = stock_futures(root.path(), Exchange::Nse, STOCK, DAY);
    std::fs::write(root.path().join(place.relative()), b"not a day file").unwrap();
    for first_day in [DAY, BONUS] {
        let error = scaled(&root, &[split(first_day, (2, 1))]).unwrap_err();
        assert!(matches!(error, PathDayError::Refused { .. }), "{error}");
    }
}

fn carried(new: i32, old: i32, on: Date, future: i64) -> Result<i64, String> {
    let rows = [rights(BONUS, (new, old))];
    let scale = scale_of(&at(1.0), &rows, &[RATE]).unwrap();
    let beside = || Some((OCTOBER, future));
    scale.carried((on, 100_000), BONUS, beside).unwrap()
}

#[test]
fn an_older_close_is_refused_where_the_factors_stand_too_close_for_the_sessions_between() {
    let (ten_before, one_before) = (date!(2024 - 10 - 14), date!(2024 - 10 - 25));
    let of = |on: Date, sessions: &str| {
        format!(
            "RELIANCE: its last close is of {on}, before its rights issue of 2024-10-28; its factors stand too close together to be told apart over {sessions}"
        )
    };
    let after_a_fall = 95_500;
    let close = Err(of(ten_before, "10 sessions"));
    assert_eq!(carried(53, 50, ten_before, after_a_fall), close);
    assert_eq!(
        carried(53, 50, one_before, 100_000),
        Err(of(one_before, "1 session"))
    );
    assert_eq!(carried(2, 1, ten_before, 98_000), Ok(100_000));
    assert_eq!(carried(2, 1, ten_before, 49_000), Ok(50_000));
    let far = date!(2024 - 09 - 20);
    assert_eq!(carried(3, 2, far, 100_000), Err(of(far, "26 sessions")));
}

#[test]
fn an_older_close_with_no_rate_in_force_is_unknown() {
    let scale = scale_of(&at(1.0), &[split(BONUS, (2, 1))], &[]).unwrap();
    let beside = || Some((OCTOBER, 100_000));
    let why = scale.carried((date!(2024 - 10 - 25), 100_000), BONUS, beside);
    assert!(why.unwrap().unwrap_err().ends_with(NO_RATE));
}

#[test]
fn a_row_dated_too_early_is_told_beside_a_later_split_s_factor() {
    let rows = |later| [split(date!(2024 - 09 - 18), (2, 1)), split(BONUS, later)];
    let of = |times, later| watched(&at(times), &rows(later), &[]);
    assert_eq!(of(5.0, (5, 1)), Ok(Some((5, 1))));
    assert_eq!(of(1.0, (5, 1)), Ok(Some((1, 1))));
    for times in [10.0, 2.0] {
        let why = of(times, (5, 1)).unwrap_err();
        assert!(
            why.ends_with("of 2024-09-18, so that row's first day is too early"),
            "{why}"
        );
    }
    assert_eq!(of(2.0, (2, 1)), Ok(Some((2, 1))));
    assert!(
        of(3.0, (5, 1))
            .unwrap_err()
            .contains("which no confirmed split explains")
    );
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
