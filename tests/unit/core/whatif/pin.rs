use super::*;
use crate::whatif::behind::tests::REMEMBERS;
use crate::whatif::held::tests::what_if;
use crate::whatif::judging::tests::asked;
use crate::whatif::looking::ToLookAt;
use crate::whatif::price::tests::play;
use time::macros::date;

#[test]
fn an_expiry_day_that_settles_near_the_strike_is_counted_with_its_paths() {
    let play = play(0);
    let level = play.today.logs[345..]
        .iter()
        .map(|log| log.exp())
        .sum::<f64>()
        / 31.0;
    let at = |strike: f64| {
        let found = asked((&play, &play.today), REMEMBERS, &[PIN_START], |start| {
            pin_seen(start, strike)
        });
        found[0].found.clone().unwrap().unwrap()
    };
    let (near, far) = (at(level * 1.0015), at(level * 1.05));
    assert!(near.near.real && !far.near.real);
    assert!(near.near.paths > 0.0 && far.near.paths == 0.0);
    let mark = pin_mark(&[near, far]);
    assert_eq!((mark.mark, mark.found, mark.days), ("B9", 1.0, 2));
    assert!(mark.narrower.is_some());
}

#[test]
fn a_day_that_is_no_expiry_has_no_pin() {
    let play = play(1);
    let found = asked((&play, &play.today), REMEMBERS, &[PIN_START], |start| {
        pin_seen(start, 25_000.0)
    });
    assert_eq!(found[0].found, Ok(None));
}

#[test]
fn the_strike_with_the_most_open_interest_is_the_one_a_count_by_hand_finds() {
    let date = date!(2021 - 01 - 07);
    let day = ToLookAt::day(crate::whatif::days::Index::Nifty, date).unwrap();
    let day = day.by_the_minute(&what_if()).unwrap();
    let second = crate::clock::unix_second(date, time::macros::time!(14:00));
    let frame = day.closed_by(second).unwrap();
    let mut most = (0, 0);
    for (place, strike) in day.strikes().iter().enumerate() {
        let oi = |side| {
            day.leg(frame, side, place)
                .and_then(|leg| leg.oi())
                .unwrap_or(0)
        };
        let both = oi(Side::Call) + oi(Side::Put);
        if both > most.0 {
            most = (both, *strike);
        }
    }
    let by_hand = (most.0 > 0).then_some(most.1 as f64 / 100.0);
    assert_eq!(most_open_interest(&day, second), by_hand);
}

#[test]
fn calls_and_puts_of_a_strike_count_together_and_the_lower_of_two_alike_wins() {
    let strikes = [1_360_000, 1_365_000, 1_370_000, 1_375_000];
    let held = |side: Side, place: usize| match side {
        Side::Call => [Some(100), Some(60), None, Some(90)][place],
        Side::Put => [Some(20), Some(70), Some(130), None][place],
    };
    assert_eq!(most_held(&strikes, held), Some(13_650.0));
    assert_eq!(most_held(&strikes[..1], held), Some(13_600.0));
    assert_eq!(most_held(&strikes, |_, _| Some(0)), None);
}
