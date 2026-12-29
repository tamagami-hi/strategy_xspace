use super::*;
use crate::whatif::later::tests::{EVERY, judged, rule_of, week};
use crate::whatif::later::{Numbers, SHARED, Sums, later_day};
use crate::whatif::later_report::tests::made_up;
use crate::whatif::spot::Minutes;
use time::macros::date;

const LOST_BY_THE_CLOSE: f64 = 0.0002;

fn read(day: &Judged) -> LaterDay {
    let (_, measured) = week();
    let rule = rule_of(&measured.kept.years);
    let numbers = Numbers {
        shared: rule.for_year(2021).unwrap(),
        its_own: None,
        lines: [None, None],
    };
    later_day(day, EVERY, numbers)
}

fn with_an_index_that_falls_behind(mut day: Judged) -> Judged {
    let (open, close) = (day.hours.open, day.hours.close);
    let closes: Vec<(u64, f64)> = day.minutes.within(open - 1, close).collect();
    let held = closes.into_iter().map(|(second, price)| {
        let along = (second - open) as f64 / (close - open) as f64;
        (second, price * (1.0 - LOST_BY_THE_CLOSE * along))
    });
    day.minutes = Minutes::of_closes(held);
    day
}

fn both_ways(day: &LaterDay, is_a_put: bool) -> (Sums, Sums) {
    let [mut near, mut all] = [Sums::default(); 2];
    for (place, sums) in &day.cells {
        if place.after == After::Close && place.is_a_put == is_a_put {
            near.add(sums);
        }
        all.add(sums);
    }
    (near, all)
}

#[test]
fn a_forward_that_climbs_beyond_the_index_makes_puts_dear_and_calls_cheap_until_it_is_known() {
    let of = || judged(&week().0.held, 3);
    let behind = || with_an_index_that_falls_behind(of());
    let off = |day: &LaterDay, is_a_put| {
        let (at_the_close, _) = both_ways(day, is_a_put);
        at_the_close.signed[SHARED] / f64::from(at_the_close.options)
    };
    let [real, climbs] = [read(&of()), read(&behind())];
    assert!(off(&climbs, true) > off(&real, true) + 0.2);
    assert!(off(&climbs, false) < off(&real, false) - 0.2);
    let [real, climbs] = [of(), behind()].map(|day| read(&day.at_its_real_forwards()));
    for is_a_put in [true, false] {
        let [real, climbs] = [&real, &climbs].map(|day| both_ways(day, is_a_put).1);
        assert_eq!(real.options, climbs.options);
        let apart = real.signed[SHARED] - climbs.signed[SHARED];
        assert!(apart.abs() < 0.02 * real.missed[SHARED], "{apart}");
    }
    let gained = |day: &LaterDay| {
        let held = day.gains.iter();
        let held = held.filter(|((after, _), _)| *after == After::Close);
        let held = held.map(|(_, held)| *held);
        held.fold((0, 0.0), |sum, held| (sum.0 + held.0, sum.1 + held.1))
    };
    let (starts, points) = gained(&climbs);
    let beside = gained(&real).1 / f64::from(starts);
    let mean = points / f64::from(starts) - beside;
    assert!((1.0..5.0).contains(&mean), "{mean}");
}

#[test]
fn a_day_counts_once_in_what_the_forward_gained() {
    let days = [(3, 2, 8.0), (3, 1, 1.0), (1, 4, -8.0)].map(|(left, starts, points)| {
        let mut day = made_up(date!(2021 - 01 - 04), left, Default::default());
        day.gains = [((After::Close, Way::Fall), (starts, points))].into();
        day
    });
    let told = gains_json(&days.iter().collect::<Vec<_>>(), 200);
    let rows = told.as_array().unwrap();
    let held: Vec<(&str, u64, f64)> = rows
        .iter()
        .map(|row| {
            assert_eq!(
                (&row["after"], &row["way"]),
                (&json!("close"), &json!("fall"))
            );
            let name = row["days_left"].as_str().unwrap();
            (
                name,
                row["days"].as_u64().unwrap(),
                row["points"].as_f64().unwrap(),
            )
        })
        .collect();
    assert_eq!(held, [("1", 1, -2.0), ("3", 2, 2.5)]);
    assert_eq!(rows[1]["range"], json!([1.0, 4.0]));
}
