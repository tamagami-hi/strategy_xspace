use super::*;
use crate::results::support::trade;
use time::Date;
use time::macros::date;

const DAY: Date = date!(2026 - 10 - 29);
const OPEN_MS: i64 = 1_793_158_200_000;
const MINUTE_MS: i64 = 60_000;

fn at(minutes: i64) -> i64 {
    OPEN_MS + minutes * MINUTE_MS
}

fn leg(trade_id: u32, entry: i64, exit: Option<i64>, gross: Option<i64>) -> Trade {
    Trade {
        trade_id,
        entry_ts: entry,
        exit_ts: exit,
        entry_date: DAY,
        gross_pnl: gross,
        ..trade(trade_id)
    }
}

fn stretch(from: i64, low: i64, high: i64, last: i64) -> Stretch {
    Stretch {
        date: DAY,
        from_ts: from,
        seconds: 60,
        low,
        high,
        fall: 0,
        last,
    }
}

fn path() -> Vec<Stretch> {
    vec![
        stretch(at(0), 1_000, 1_000, 1_000),
        stretch(at(5), 800, 1_300, 1_100),
        stretch(at(45), 900, 1_500, 1_200),
        stretch(at(90), 1_250, 1_250, 1_250),
    ]
}

fn files<'a>(trades: &'a [Trade], path: &'a [Stretch]) -> RunFiles<'a> {
    RunFiles {
        fills: &[],
        trades,
        path,
        intraday: true,
    }
}

#[test]
fn the_legs_together_go_from_the_equity_before_the_first_entry_to_each_stretch_s_extremes() {
    let trades = [
        leg(1, at(5), Some(at(45)), Some(-300)),
        leg(2, at(5), Some(at(90)), Some(550)),
    ];
    let path = path();
    let legs: Vec<&Trade> = trades.iter().collect();
    assert_eq!(
        joint(&legs, &Joined::of(&files(&trades, &path))),
        Ok((-200, 500))
    );
}

#[test]
fn a_trade_closed_before_the_entry_moves_the_base_by_its_gross() {
    let trades = [
        leg(1, at(1), Some(at(5)), Some(100)),
        leg(2, at(5), Some(at(45)), Some(-300)),
        leg(3, at(5), Some(at(90)), Some(550)),
    ];
    let path = vec![
        stretch(at(0), 1_000, 1_000, 1_000),
        stretch(at(1), 950, 1_100, 1_100),
        stretch(at(5), 900, 1_400, 1_200),
        stretch(at(45), 1_000, 1_600, 1_300),
        stretch(at(90), 1_350, 1_350, 1_350),
    ];
    let legs: Vec<&Trade> = trades[1..].iter().collect();
    assert_eq!(
        joint(&legs, &Joined::of(&files(&trades, &path))),
        Ok((-200, 500))
    );
}

#[test]
fn another_book_holding_at_the_same_time_leaves_it_unknown() {
    let trades = [
        leg(1, at(5), Some(at(45)), Some(-300)),
        leg(2, at(5), Some(at(90)), Some(550)),
        leg(3, at(40), Some(at(100)), Some(10)),
    ];
    let path = path();
    let legs: Vec<&Trade> = trades[..2].iter().collect();
    assert_eq!(
        joint(&legs, &Joined::of(&files(&trades, &path))),
        Err(BOOKS_TOGETHER)
    );
}

#[test]
fn a_hand_over_in_the_entry_second_is_not_holding_together() {
    let trades = [
        leg(1, at(1), Some(at(5)), Some(100)),
        leg(2, at(5), Some(at(45)), Some(-300)),
        leg(3, at(5), Some(at(90)), Some(550)),
    ];
    let path = vec![
        stretch(at(0), 1_000, 1_000, 1_000),
        stretch(at(1), 900, 1_150, 1_150),
        stretch(at(5), 1_000, 1_400, 1_200),
        stretch(at(45), 1_000, 1_600, 1_300),
        stretch(at(90), 1_350, 1_350, 1_350),
    ];
    let legs: Vec<&Trade> = trades[1..].iter().collect();
    assert_eq!(
        joint(&legs, &Joined::of(&files(&trades, &path))),
        Ok((-100, 500))
    );
}

#[test]
fn what_the_path_cannot_give_is_unknown_with_its_reason() {
    let trades = [
        leg(1, at(5), Some(at(45)), Some(-300)),
        leg(2, at(5), Some(at(90)), Some(550)),
    ];
    let legs: Vec<&Trade> = trades.iter().collect();
    let path = path();
    let overnight = RunFiles {
        intraday: false,
        ..files(&trades, &path)
    };
    assert_eq!(joint(&legs, &Joined::of(&overnight)), Err(HELD_OVERNIGHT));
    let unfilled = path[..2].to_vec();
    assert_eq!(
        joint(&legs, &Joined::of(&files(&trades, &unfilled))),
        Err(NO_PATH)
    );
    assert_eq!(
        joint(&legs, &Joined::of(&files(&trades, &[]))),
        Err(NO_PATH)
    );
    let open = [
        leg(1, at(5), None, None),
        leg(2, at(5), Some(at(90)), Some(550)),
    ];
    let legs: Vec<&Trade> = open.iter().collect();
    assert_eq!(
        joint(&legs, &Joined::of(&files(&open, &path))),
        Err(STILL_OPEN)
    );
    let earlier = [
        leg(1, at(1), Some(at(3)), None),
        leg(2, at(5), Some(at(45)), Some(-300)),
        leg(3, at(5), Some(at(90)), Some(550)),
    ];
    let legs: Vec<&Trade> = earlier[1..].iter().collect();
    assert_eq!(
        joint(&legs, &Joined::of(&files(&earlier, &path))),
        Err(UNPRICED_BEFORE)
    );
}
