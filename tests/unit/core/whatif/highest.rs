use super::*;
use crate::whatif::behind::tests::RULE;
use crate::whatif::handed::{CALL, Handed, LATER, PUT};
use crate::whatif::known::Known;

fn seen(day: &Handed, minute: usize, legs: &[Contract]) -> (Seen, u64) {
    day.played(minute, |played, known: &Known, behind| {
        let seen = Peaks::read(played, known, behind, &RULE).seen(legs);
        assert!(played.latest.get() <= known.second());
        (seen, known.hours().open)
    })
}

fn at(open: u64, minute: u64, paise: i64) -> Reached {
    Reached {
        paise,
        second: open + minute * MINUTE,
    }
}

#[test]
fn the_highest_price_is_looked_for_after_half_past_nine_and_the_first_of_two_alike_counts() {
    let day = Handed::fell(1)
        .with(15, PUT, 900.0)
        .with(16, PUT, 800.0)
        .with(100, PUT, 800.0)
        .with(LATER, PUT, 300.5);
    let (seen, open) = seen(&day, LATER, &[PUT]);
    let traded = Trade {
        paise: 30_050,
        first_paise: 30_050,
    };
    assert_eq!(seen.now, Some(traded));
    assert_eq!(seen.highest, Some(at(open, 16, 80_000)));
    assert_eq!(seen.higher_before, Some(at(open, 15, 90_000)));
}

#[test]
fn a_price_before_half_past_nine_is_told_only_where_it_was_higher() {
    let day = Handed::fell(1).with(5, PUT, 700.0).with(40, PUT, 700.0);
    let (seen, open) = seen(&day, LATER, &[PUT]);
    assert_eq!(seen.highest, Some(at(open, 40, 70_000)));
    assert_eq!(seen.higher_before, None);
}

#[test]
fn a_straddle_counts_only_the_minutes_in_which_both_have_a_price() {
    let day = Handed::fell(1)
        .with(50, PUT, 900.0)
        .with(50, CALL, None)
        .with(70, PUT, 500.0)
        .with(70, CALL, 400.25)
        .with(LATER, CALL, None);
    let (seen, open) = seen(&day, LATER, &[CALL, PUT]);
    assert_eq!(seen.highest, Some(at(open, 70, 90_025)));
    assert_eq!(seen.now, None);
}

#[test]
fn the_trade_of_now_keeps_the_first_leg_s_own_price() {
    let day = Handed::fell(1)
        .with(LATER, PUT, 300.5)
        .with(LATER, CALL, 100.0);
    let now = |legs: [Contract; 2]| seen(&day, LATER, &legs).0.now;
    let both = |first_paise| {
        Some(Trade {
            paise: 40_050,
            first_paise,
        })
    };
    assert_eq!(now([CALL, PUT]), both(10_000));
    assert_eq!(now([PUT, CALL]), both(30_050));
}

#[test]
fn an_option_that_never_traded_has_none_of_them() {
    let never = Contract {
        strike: 90_000.0,
        ..PUT
    };
    let (seen, _) = seen(&Handed::fell(1), LATER, &[never]);
    assert_eq!(seen, Seen::default());
}
