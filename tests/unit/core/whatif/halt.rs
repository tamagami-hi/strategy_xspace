use super::*;
use crate::whatif::price::tests::play;

const TEN: u16 = 10 * 60;
const HALF_PAST_TWO: u16 = 14 * 60 + 30;

fn halts(passed: usize) -> Halts {
    Halts {
        evening: 25_000.0,
        passed,
    }
}

#[test]
fn ten_percent_halts_until_half_past_two_and_fifteen_and_twenty_all_day() {
    let first = halts(0);
    for level in [22_500.0, 27_500.0] {
        assert!(first.stop(level, TEN) && first.stop(level, HALF_PAST_TWO));
        assert!(!first.stop(level, HALF_PAST_TWO + 1));
    }
    assert!(!first.stop(22_501.0, TEN) && !first.stop(27_499.0, TEN));
    for level in [21_250.0, 28_750.0] {
        assert!(first.stop(level, HALF_PAST_TWO + 1));
    }
}

#[test]
fn a_halt_that_the_day_has_had_does_not_come_again_and_the_next_one_does() {
    let second = halts(1);
    assert!(!second.stop(22_400.0, TEN) && second.stop(21_250.0, TEN));
    let third = halts(2);
    assert!(!third.stop(21_000.0, TEN) && third.stop(20_000.0, HALF_PAST_TWO + 1));
}

#[test]
fn what_the_day_has_had_is_read_from_its_own_minutes_up_to_the_start() {
    let mut play = play(1);
    let found = |play: &crate::whatif::price::tests::Play, at: usize| {
        Halts::of(&play.world.known(&play.today, at))
    };
    assert_eq!(found(&play, 60), halts(0));
    play.today.logs[40] = (25_000.0_f64 * 0.89).ln();
    assert_eq!((found(&play, 39), found(&play, 60)), (halts(0), halts(1)));
}
