use super::*;
use crate::whatif::behind::tests::RULE;
use crate::whatif::form::{Dial, Key, Shape};
use crate::whatif::handed::{BOTTOM, CALL, Handed, LATER, PUT, fall, heat};
use crate::whatif::rules::Alone;

type Row = (u64, Result<Worth, Untold>);

fn rows(day: &Handed, minute: usize, legs: &[Contract]) -> Vec<Row> {
    let back = day.peak(minute, legs).unwrap().back.unwrap();
    let rows = back.into_iter().flatten();
    rows.map(|row| (row.second, row.worth)).collect()
}

#[test]
fn back_at_the_peak_s_level_a_contract_is_worth_less_the_later_it_comes() {
    let day = Handed::fell(0);
    let near = Contract {
        strike: 24_600.0,
        ..PUT
    };
    let found = day.peak(300, &[near]).unwrap();
    let rows = rows(&day, 300, &[near]);
    let seconds: Vec<u64> = rows.iter().map(|(second, _)| *second).collect();
    assert_eq!(seconds, [day.second(360), day.second(375)]);
    let index = found.index_then_paise.unwrap() as f64 / 100.0;
    day.at(300, |peaks| {
        let steps = Steps {
            known: peaks.known,
            behind: peaks.behind,
            dialled: &RULE,
        };
        for (second, told) in &rows {
            let worth = steps.worth_at(near, index, *second).unwrap();
            assert_eq!(told.unwrap().paise, shown_paise(worth));
        }
    });
    let [in_an_hour, settled] = [rows[0].1.unwrap().paise, rows[1].1.unwrap().paise];
    assert!(found.highest.paise > in_an_hour && in_an_hour > settled);
    let inside = 2_460_000 - found.index_then_paise.unwrap();
    assert!((settled - inside.max(0)).abs() <= 5, "{settled} {inside}");
}

#[test]
fn a_put_that_the_level_leaves_inside_settles_at_what_it_is_worth_there() {
    let day = Handed::fell(0);
    let inside = Contract {
        strike: 24_800.0,
        ..PUT
    };
    let found = day.peak(300, &[inside]).unwrap();
    let index = found.index_then_paise.unwrap();
    let rows = rows(&day, 300, &[inside]);
    let [in_an_hour, settled] = [rows[0].1.unwrap(), rows[1].1.unwrap()];
    let worth = 2_480_000 - index;
    assert!(
        worth > 1_000 && (settled.paise - worth).abs() <= 5,
        "{settled:?} {worth}"
    );
    assert!(in_an_hour.paise >= worth - 5, "{in_an_hour:?} {worth}");
}

#[test]
fn both_of_a_straddle_are_read_together() {
    let day = Handed::fell(1);
    let of = |legs: &[Contract]| rows(&day, LATER, legs)[0].1.unwrap().paise;
    let steps = |of: Contract| {
        let index = day.peak(LATER, &[CALL, PUT]).unwrap().index_then_paise;
        let index = index.unwrap() as f64 / 100.0;
        day.at(LATER, |peaks| {
            let (known, behind) = (peaks.known, peaks.behind);
            let dialled = &RULE;
            let steps = Steps {
                known,
                behind,
                dialled,
            };
            steps.worth_at(of, index, day.second(LATER + 60)).unwrap()
        })
    };
    let two = shown_paise(steps(CALL) + steps(PUT));
    assert_eq!(of(&[CALL, PUT]), two);
}

#[test]
fn a_time_further_than_was_measured_has_no_price() {
    let day = Handed::fell(1);
    let rows = rows(&day, LATER, &[PUT]);
    let seconds = [LATER + 60, LATER + 120, 375].map(|minute| day.second(minute));
    let found: Vec<u64> = rows.iter().map(|(second, _)| *second).collect();
    assert_eq!(found, seconds);
    assert!(rows[0].1.unwrap().paise > rows[1].1.unwrap().paise);
    assert_eq!(rows[2].1, Err(Untold::NotMeasuredSoFar));
    assert_eq!(Untold::NotMeasuredSoFar.name(), "not_measured_so_far_ahead");
}

#[test]
fn a_level_beyond_three_percent_was_never_measured_either() {
    let away = |minute: usize| match minute {
        ..=BOTTOM => fall(minute),
        _ => 24_700.0 + 30.0 * (minute - BOTTOM) as f64,
    };
    let day = Handed::of(1, away, heat);
    let of = |minute| day.peak(minute, &[PUT]).unwrap().back;
    assert!(of(BOTTOM + 24).is_ok());
    assert_eq!(of(BOTTOM + 28), Err(Untold::OutOfReach));
}

struct Later;

impl Dialled for Later {
    fn shape(&self) -> Shape {
        RULE.shape()
    }

    fn alone(&self, key: Key) -> Option<Alone> {
        RULE.alone(key)
    }

    fn dial(&self, key: Key) -> Option<Dial> {
        Some(Dial::One {
            dial: key.after as usize as f64 / 5.0,
        })
    }
}

#[test]
fn the_dial_of_the_level_is_the_one_for_the_minutes_since_the_peak() {
    let day = Handed::fell(1);
    let level = |minute| {
        day.at(minute, |peaks| {
            let highest = peaks.of(&[PUT]).unwrap().highest;
            let peaks = Peaks {
                dialled: &Later,
                cut: peaks.cut.clone(),
                chains: peaks.chains.clone(),
                ..*peaks
            };
            let by = |minutes: f64| {
                let group = peaks.behind.group(minute);
                let vix = peaks.known.evening().vix;
                let rule = |days| rule_after(minutes, &Later, (group, Way::Fall), (vix, days));
                peaks.again(&[PUT], (Way::Fall, highest), rule).unwrap()
            };
            let since = (peaks.known.second() - highest.second) / MINUTE;
            (
                peaks.of(&[PUT]).unwrap().again.unwrap(),
                by(since as f64),
                by(1.0),
            )
        })
    };
    let (told, since_the_peak, at_once) = level(LATER);
    assert_eq!(told, since_the_peak);
    assert_ne!(told, at_once);
}

#[test]
fn what_time_took_is_read_with_the_volatility_of_the_peak_and_the_rest_is_calmer_prices() {
    let near = Contract {
        strike: 24_700.0,
        ..PUT
    };
    let parts = |height: fn(usize) -> f64| {
        let day = Handed::of(1, |minute| fall(minute.min(BOTTOM)), height);
        let found = day.peak(LATER, &[near]).unwrap();
        let row = found.back.unwrap()[0].unwrap().worth.unwrap();
        let by_time = row.by_time_paise.unwrap();
        (by_time, found.highest.paise - row.paise - by_time)
    };
    let (time, calmer) = parts(heat);
    assert!(time > 100 && calmer > 100, "{time} {calmer}");
    let (still, nothing) = parts(|minute| heat(minute.min(BOTTOM)));
    assert_eq!(still, time);
    assert!(nothing.abs() < calmer / 10, "{nothing} {calmer}");
}
