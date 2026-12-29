use super::*;
use crate::whatif::behind::Form;
use crate::whatif::behind::tests::{MadeDay, REMEMBERS};
use crate::whatif::judging::form_named;
use crate::whatif::judging::tests::asked;
use crate::whatif::price::tests::{Play, play};

fn fell(day: &MadeDay) -> bool {
    day.logs[375] < day.logs[30]
}

fn seen(days_left: usize, lent: f64, real: f64) -> GapSeen {
    let mut play = play(days_left);
    for day in &mut play.world.days {
        day.runs_ahead = lent;
    }
    play.today.runs_ahead = real;
    found(&play, REMEMBERS)
}

fn found(play: &Play, form: Form) -> GapSeen {
    let found = asked((play, &play.today), form, &[30], |start| {
        let found = gap_seen(start);
        assert_eq!(found.days_left, start.known.day().days_left);
        found
    });
    found.into_iter().next().unwrap().found.unwrap()
}

#[test]
fn what_the_forward_gains_is_told_on_the_paths_and_on_the_real_day_by_the_same_measure() {
    for days_left in [1, 3] {
        let found = seen(days_left, 0.001, 0.002);
        for (gained, minutes) in found.gained.into_iter().zip([60.0, 345.0]) {
            let gained = gained.unwrap();
            let by_hand = |runs: f64| 25_000.0 * runs * minutes / 375.0;
            let near = |found: f64, expected: f64| (found / expected - 1.0).abs() < 0.05;
            assert!(near(gained.real, by_hand(0.002)), "{gained:?}");
            assert!(near(gained.on_the_paths, by_hand(0.001)), "{gained:?}");
        }
    }
}

#[test]
fn the_paths_beside_a_day_are_those_whose_own_index_went_to_its_side() {
    let mut play = play(2);
    for day in &mut play.world.days {
        day.runs_ahead = if fell(day) { 0.003 } else { 0.0 };
    }
    let form = form_named("whole_day_with_a_like_smile").unwrap();
    let turned = |play: &Play| -> Vec<f64> {
        let logs = &play.today.logs;
        logs.iter().map(|at| 2.0 * logs[0] - at).collect()
    };
    let one = found(&play, form).gained[1].unwrap();
    play.today.logs = turned(&play);
    let other = found(&play, form).gained[1].unwrap();
    assert_eq!((one.way, other.way), (Way::Fall, Way::Rise));
    let more = one.on_the_paths - other.on_the_paths;
    assert!(more > 10.0, "{more}");
}

#[test]
fn a_day_stands_in_its_group_and_on_the_side_the_index_went() {
    let day = |days_left: usize, way: Way, real: f64| GapSeen {
        days_left,
        gained: [
            None,
            Some(Gained {
                way,
                real,
                on_the_paths: 2.0,
            }),
        ],
    };
    let told = gaps_json(&[
        day(2, Way::Fall, 5.0),
        day(2, Way::Fall, 7.0),
        day(2, Way::Rise, 1.0),
        day(6, Way::Fall, 9.0),
    ]);
    let two = &told["2"]["close"]["the_index_fell"];
    assert_eq!(
        (&two["days"], &two["the_real_one_more_by"]),
        (&json!(2), &json!(4.0))
    );
    assert_eq!(two["range"], json!([3.0, 5.0]));
    assert_eq!(told["2"]["close"]["the_index_rose"]["days"], 1);
    assert_eq!(
        told["4_or_more"]["close"]["the_index_fell"]["the_real_one_in_points"],
        9.0
    );
    assert_eq!(told["2"]["60_minutes"]["the_index_fell"]["days"], 0);
    assert_eq!(
        told["expiry_day"]["close"]["the_index_fell"]["range"],
        Value::Null
    );
}
