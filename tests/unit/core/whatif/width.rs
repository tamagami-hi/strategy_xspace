use super::*;
use crate::whatif::behind::tests::REMEMBERS;
use crate::whatif::fades::GAP;
use crate::whatif::judging::tests::asked;
use crate::whatif::luck::Stands;
use crate::whatif::price::tests::{Play, play};
use crate::whatif::priced_later::priced_later;
use time::Date;

const MINUTES: [usize; 3] = [1, 60, 300];

fn leaning(days_left: usize) -> Play {
    let mut play = play(days_left);
    for (at, day) in play.world.days.iter_mut().enumerate() {
        day.leans = [-0.02, 0.02, 0.04][at % 3];
        day.runs_ahead = [0.002, -0.001][at % 2];
    }
    play
}

#[test]
fn each_part_of_a_path_is_taken_out_by_itself() {
    let play = leaning(2);
    asked((&play, &play.today), REMEMBERS, &[30], |start| {
        let paths = start.paths;
        let around = (start.known, start.behind, start.dialled);
        let by_the_rule = Swap {
            by_the_rule: true,
            ..Swap::default()
        };
        let ruled = swapped(around, paths, by_the_rule).unwrap();
        let every = || {
            MINUTES
                .into_iter()
                .flat_map(|at| (0..paths.count).map(move |path| (path, at)))
        };
        for out in [TILT, GAP] {
            let without = paths.without_the(out);
            assert!(every().any(|(path, at)| paths.small(path, at)[out].abs() > 1e-4));
            for (path, at) in every() {
                let mut expected = paths.small(path, at);
                expected[out] = 0.0;
                assert_eq!(without.small(path, at), expected);
            }
            for at in MINUTES {
                assert_eq!(without.height(at), paths.height(at));
                assert_eq!(without.spot(at), paths.spot(at));
            }
        }
        let ruled_height = paths.with_the_height_of(&ruled);
        for at in MINUTES {
            assert_eq!(ruled_height.height(at), ruled.height(at));
            assert_eq!(ruled_height.grown(at), ruled.grown(at));
            assert_ne!(ruled_height.height(at), paths.height(at));
            assert_eq!(ruled_height.spot(at), paths.spot(at));
        }
        for (path, at) in every() {
            assert_eq!(ruled_height.small(path, at), paths.small(path, at));
        }
    });
}

#[test]
fn only_days_with_two_or_more_left_are_read_and_the_first_reading_is_the_judged_one() {
    for days_left in [1, 2, 3] {
        let play = leaning(days_left);
        let found = asked((&play, &play.today), REMEMBERS, &[30], |start| {
            let without = start.paths.without_the(TILT);
            let upright = priced_on(start, &without).ok();
            (width_seen(start), priced_later(start), upright)
        });
        let (width, later, upright) = found.into_iter().next().unwrap().found.unwrap();
        assert_eq!(width.is_some(), days_left > 1);
        let Some(width) = width else {
            continue;
        };
        assert_eq!(width.days_left, days_left);
        assert_eq!(width.readings[0], later.unwrap().unwrap());
        assert_eq!(Some(&width.readings[3]), upright.as_ref());
        assert_ne!(width.readings[3], width.readings[0], "their tilt moves");
        let apart = |reading: usize, of: usize| width.readings[reading].ticks[of][1].unwrap().apart;
        for of in 0..PRICED.len() {
            assert!(apart(0, of) > 0.0);
            assert!(
                apart(1, of) < apart(0, of),
                "the index is most of the width"
            );
        }
    }
}

fn day(days_left: usize, went: f64, [real, middle, apart]: [f64; 3]) -> WidthSeen {
    let stands = Stands {
        under: 1_000,
        alike: 0,
        of: 2_000,
    };
    let ticks = Ticks {
        real,
        middle,
        apart,
    };
    let priced = PricedSeen {
        date: Date::MIN,
        days_left,
        stands: [[Some(stands); ENDS.len()]; PRICED.len()],
        ticks: [[Some(ticks); ENDS.len()]; PRICED.len()],
    };
    WidthSeen {
        days_left,
        went: [Some(went); ENDS.len()],
        readings: std::array::from_fn(|_| priced.clone()),
    }
}

#[test]
fn how_far_the_real_price_lies_stands_over_how_far_a_path_does_by_group_and_way() {
    let days = [
        day(2, -30.0, [120.0, 100.0, 40.0]),
        day(2, 30.0, [80.0, 100.0, 20.0]),
        day(3, 30.0, [100.0, 100.0, 20.0]),
        day(6, 30.0, [100.0, f64::INFINITY, f64::NAN]),
    ];
    let told = width_json(&days);
    let of = |group: &str, way: &str| {
        told[group][way]["put_2_below"]["close"]["the_tilt_as_at_the_start"].clone()
    };
    let two = of("2_days_left", "all");
    assert_eq!(two["days"], 2);
    assert_eq!(two["the_real_one_from_the_middle_in_rupees"], 1.0);
    assert_eq!(two["a_path_from_the_middle_in_rupees"], 1.5);
    assert!((two["the_real_one_over_a_path"].as_f64().unwrap() - 2.0 / 3.0).abs() < 1e-9);
    assert_eq!(
        (&two["within_90"], &two["within_the_half"]),
        (&json!(2), &json!(2))
    );
    assert_eq!(
        of("2_days_left", "the_index_fell")["the_real_one_over_a_path"],
        0.5
    );
    assert_eq!(of("2_or_more_days_left", "all")["days"], 3);
    assert_eq!(
        of("4_or_more_days_left", "all")["days"],
        0,
        "a middle beyond every price"
    );
}
