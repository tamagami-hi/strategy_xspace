use super::*;
use crate::live::support::*;
use crate::whatif::spot::MINUTE;
use time::macros::date;

const STEP_UP: i64 = 5_000;
const LOW: i64 = 2_000_000;

pub(crate) fn of_the_day() -> DayOf {
    let asked = asked();
    DayOf {
        underlying: asked.underlying,
        date: asked.date,
        expiry: date!(2026 - 11 - 03),
        open: asked.open,
        close: asked.close,
    }
}

pub(crate) fn fresh(second: u64) -> When {
    When {
        at: second,
        second,
        is_fresh: true,
    }
}

pub(crate) fn hear(keeper: &mut Keeper, before: u64) {
    let second = before as i64 - open() as i64;
    let (heard_in, legs) = (before - 1, legs_at(second, 0));
    let held: Vec<i64> = keeper.pairs.keys().copied().collect();
    for strike in held {
        if !legs.iter().any(|(listed, ..)| *listed == strike) {
            keeper.leave(strike, heard_in);
        }
    }
    let (spot, vix) = indices_at(second, 0);
    keeper.hear_vix(vix, fresh(heard_in));
    keeper.hear_index(spot, fresh(heard_in));
    for (strike, call, put) in legs {
        keeper.join(strike, [true, true], heard_in);
        for (side, cell) in [(Side::Call, call), (Side::Put, put)] {
            keeper.hear_leg(
                (strike, side),
                (cell.ltp, cell.volume as u64),
                fresh(heard_in),
            );
        }
    }
}

#[derive(Debug, PartialEq)]
pub(crate) struct Told {
    ends: u64,
    indices: [Option<i64>; 3],
    strikes: Vec<i64>,
    sides: [Vec<Option<i64>>; 2],
}

pub(crate) fn told(minute: &Minute) -> Told {
    Told {
        ends: minute.ends,
        indices: [minute.opened, minute.index, minute.vix],
        strikes: minute.strikes.to_vec(),
        sides: [minute.calls.clone(), minute.puts.clone()],
    }
}

fn from_ticks(from: u64, until: u64) -> Vec<Minute> {
    let mut keeper = Keeper::of(of_the_day());
    for before in open() + from..open() + until {
        hear(&mut keeper, before);
    }
    keeper.turn(open() + until);
    keeper.made()
}

fn ends(minutes: &[Minute]) -> Vec<u64> {
    let ends = minutes.iter().map(|minute| minute.ends - open());
    ends.map(|ends| ends / MINUTE).collect()
}

#[test]
fn a_minute_of_ticks_is_the_minute_of_the_recorder_stamped_alike() {
    let running = Running::empty();
    running.write(1, &raw_of(&every_second(0, 301), EXPIRY));
    let mut recorder = crate::live::recorder::Recorder::of(running.path().into(), asked());
    let recorded = recorder.read_on(after(5) + 1).unwrap();
    let ticks = from_ticks(0, 300);
    assert_eq!(ends(&ticks), [1, 2, 3, 4, 5]);
    let all = |minutes: &[Minute]| minutes.iter().map(told).collect::<Vec<_>>();
    assert_eq!(all(&ticks), all(&recorded));
    assert!(ticks.iter().all(|minute| minute.source == Source::Line));
    for (ticks, recorded) in ticks.iter().zip(&recorded) {
        assert_eq!(ticks.rows, recorded.rows);
    }
}

#[test]
fn a_minute_is_handed_over_the_second_it_is_over_and_not_before() {
    let mut keeper = Keeper::of(of_the_day());
    for before in open()..after(1) {
        hear(&mut keeper, before);
    }
    assert!(keeper.made().is_empty());
    keeper.turn(after(1) - 1);
    assert!(keeper.made().is_empty());
    keeper.turn(after(1));
    assert_eq!(ends(&keeper.made()), [1]);
}

#[test]
fn the_newest_second_is_told_from_the_first_on_and_across_the_minutes() {
    let mut keeper = Keeper::of(of_the_day());
    keeper.hear_index(2_440_000, fresh(open() - 30));
    assert_eq!(keeper.newest(), None);
    for second in [0, 30, 59, 60, 61] {
        hear(&mut keeper, open() + second);
        keeper.turn(open() + second);
        let (index, vix) = indices_at(second as i64, 0);
        let newest = keeper.newest().unwrap();
        assert_eq!(newest.second, open() + second);
        assert_eq!(newest.closes.index, Some(index as f64 / 100.0));
        assert_eq!(newest.closes.vix, Some(vix as f64 / 100.0));
    }
    keeper.turn(after(2));
    assert_eq!(keeper.newest().unwrap().second, after(1) + 1);
}

#[test]
fn the_first_whole_minute_after_a_start_in_between_is_the_next_one() {
    assert_eq!(ends(&from_ticks(80, 300)), [3, 4, 5]);
    assert_eq!(ends(&from_ticks(0, 120)), [1, 2]);
    assert_eq!(ends(&from_ticks(1, 120)), [2]);
    assert_eq!(ends(&from_ticks(59, 180)), [2, 3]);
    assert_eq!(ends(&from_ticks(60, 180)), [3]);
}

#[test]
fn a_silence_of_more_than_five_seconds_leaves_its_minutes_to_the_recorder() {
    let with_a_gap = |from: u64, until: u64| {
        let mut keeper = Keeper::of(of_the_day());
        for before in (0..from).chain(until..300) {
            hear(&mut keeper, open() + before);
        }
        keeper.turn(after(5));
        ends(&keeper.made())
    };
    assert_eq!(with_a_gap(81, 85), [1, 2, 3, 4, 5]);
    assert_eq!(with_a_gap(81, 86), [1, 3, 4, 5]);
    assert_eq!(with_a_gap(115, 124), [1, 4, 5]);
    assert_eq!(with_a_gap(100, 130), [1, 4, 5]);
}

fn from_the_open_on(quiet_before: u64, index_until: u64, legs_from: u64) -> Vec<Minute> {
    let mut keeper = Keeper::of(of_the_day());
    keeper.hear_index(2_400_000, fresh(open() - quiet_before));
    keeper.join(2_450_000, [true, false], open() - 1);
    for heard_in in open()..after(3) {
        if heard_in < open() + index_until {
            keeper.hear_index(2_455_555, fresh(heard_in));
        }
        if heard_in >= open() + legs_from {
            let volume = heard_in - open();
            keeper.hear_leg((2_450_000, Side::Call), (500, volume), fresh(heard_in));
        }
    }
    keeper.turn(after(3));
    keeper.made()
}

#[test]
fn the_first_minute_opens_with_what_stood_at_the_open_when_that_was_of_then() {
    let made = from_the_open_on(4, 180, 0);
    assert_eq!(ends(&made), [1, 2, 3]);
    assert_eq!(made[0].opened, Some(2_400_000));
    assert_eq!(made[0].index, Some(2_455_555));
    assert_eq!(ends(&from_the_open_on(6, 180, 0)), [2, 3]);
}

#[test]
fn a_minute_without_options_or_without_the_index_is_left_to_the_file() {
    assert_eq!(ends(&from_the_open_on(4, 180, 180)), [0; 0]);
    assert_eq!(ends(&from_the_open_on(4, 180, 70)), [3]);
    assert_eq!(ends(&from_the_open_on(4, 100, 0)), [1]);
}

#[test]
fn what_is_not_of_now_is_known_and_makes_no_minute() {
    let day = |is_fresh: bool| {
        let mut keeper = Keeper::of(of_the_day());
        keeper.join(2_450_000, [true, false], open() - 1);
        for second in open() - 1..=after(1) {
            let when = When {
                at: second,
                second,
                is_fresh,
            };
            keeper.hear_index(2_455_555, when);
            keeper.hear_leg((2_450_000, Side::Call), (500, 75), when);
        }
        (ends(&keeper.made()), keeper.spot)
    };
    assert_eq!(day(true), (vec![1], Some(2_455_555)));
    assert_eq!(day(false), (vec![], Some(2_455_555)));
}

#[test]
fn a_strike_joins_with_both_its_sides_and_without_a_price_in_its_first_minute() {
    let new = 2_500_000;
    let mut keeper = Keeper::of(of_the_day());
    keeper.hear_index(2_455_000, fresh(open() - 1));
    keeper.join(LOW, [false, true], open() - 1);
    keeper.join(new, [true, true], open() - 1);
    keeper.join(new + STEP_UP, [true, false], open() - 1);
    for second in 0..240 {
        let heard_in = open() + second;
        keeper.hear_index(2_455_000, fresh(heard_in));
        keeper.hear_leg((LOW, Side::Put), (100, 0), fresh(heard_in));
        if second >= 70 {
            keeper.hear_leg((new, Side::Call), (500, second), fresh(heard_in));
            keeper.hear_leg((new + STEP_UP, Side::Call), (300, second), fresh(heard_in));
        }
        if second >= 130 {
            keeper.hear_leg((new, Side::Put), (700, second), fresh(heard_in));
        }
    }
    keeper.turn(after(4));
    let made = keeper.made();
    let strikes = |at: usize| made[at].strikes.to_vec();
    assert_eq!(strikes(0), [LOW]);
    assert_eq!(strikes(1), [LOW, new + STEP_UP]);
    assert_eq!(made[1].calls, [None, None]);
    assert_eq!(strikes(2), [LOW, new, new + STEP_UP]);
    assert_eq!(made[2].calls, [None, None, Some(300)]);
    assert_eq!(made[3].calls, [None, Some(500), Some(300)]);
    assert_eq!(made[3].puts, [None, Some(700), None]);
}

#[test]
fn a_line_gives_its_minutes_while_index_and_options_are_of_now() {
    let mut keeper = Keeper::of(of_the_day());
    assert!(!keeper.gives(open()));
    let old = |second| When {
        at: second,
        second,
        is_fresh: false,
    };
    keeper.join(2_450_000, [true, false], open());
    for second in open()..open() + 20 {
        keeper.hear_index(2_455_555, old(second));
        keeper.hear_leg((2_450_000, Side::Call), (500, 75), fresh(second));
        keeper.turn(second);
        assert!(!keeper.gives(second));
    }
    for second in open() + 20..open() + 30 {
        keeper.hear_index(2_455_555, fresh(second));
        keeper.hear_leg((2_450_000, Side::Call), (500, 75), fresh(second));
        keeper.turn(second);
    }
    assert!(keeper.gives(open() + 34));
    assert!(!keeper.gives(open() + 35));
    keeper.hear_index(2_455_555, fresh(open() + 35));
    assert!(!keeper.gives(open() + 35));
    keeper.hear_leg((2_450_000, Side::Call), (500, 75), fresh(open() + 35));
    assert!(keeper.gives(open() + 35));
}
