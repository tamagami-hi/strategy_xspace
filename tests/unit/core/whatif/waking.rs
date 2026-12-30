use super::*;
use crate::whatif::walk::tests::{Bell, walked};
use time::Duration;
use time::macros::date;

const START: usize = 45;
const TO: usize = 375;
const FIRST: Date = date!(2022 - 01 - 03);

fn on(day: usize) -> Date {
    FIRST + Duration::days(day as i64)
}

fn walks(days: usize) -> Vec<Walk> {
    let mut bell = Bell::new(7);
    let each = (0..days).map(|day| {
        let lively = |logs: &[f64]| match logs.len() <= START {
            true => 1.0 + (day % 7) as f64 / 10.0,
            false => 1.0 + (day % 11) as f64 / 10.0,
        };
        walked(on(day), 12.0 + (day % 5) as f64, &mut bell, lively)
    });
    each.collect()
}

fn by_hand(walks: &[Walk], of: impl Fn(&Walk) -> f64) -> f64 {
    let mut values: Vec<f64> = walks.iter().map(of).collect();
    values.sort_by(f64::total_cmp);
    (values[29] + values[30]) / 2.0
}

#[test]
fn the_middles_are_those_of_the_sixty_days_before() {
    let walks = walks(70);
    let found = Middles::of(&walks, on(70), (START, TO)).unwrap();
    let last = &walks[10..];
    let vix = by_hand(last, |walk| walk.vix(START).unwrap());
    let so_far = by_hand(last, |walk| walk.squares(0, START).sqrt());
    let rest = by_hand(last, |walk| walk.squares(START, TO).sqrt());
    assert_eq!(found, Middles { vix, so_far, rest });
    assert!(Middles::of(&walks[..59], on(70), (START, TO)).is_none());
    assert!(Middles::of(&walks, on(130), (START, TO)).is_some());
    assert!(Middles::of(&walks, on(131), (START, TO)).is_none());
    assert!(Middles::of(&walks, on(70), (START, TO + 1)).is_none());
}

const MIDDLES: Middles = Middles {
    vix: 0.14,
    so_far: 0.002,
    rest: 0.01,
};

#[test]
fn a_start_is_calm_or_lively_only_where_both_say_so_and_mixed_elsewhere() {
    let of = |vix, so_far| MIDDLES.morning(vix, so_far);
    assert_eq!(of(0.13, 0.001), Morning::Calm);
    assert_eq!(of(0.15, 0.003), Morning::Lively);
    let mixed = [of(0.13, 0.003), of(0.15, 0.001)];
    let at_the_middle = [of(0.14, 0.001), of(0.14, 0.003)];
    assert_eq!([mixed, at_the_middle], [[Morning::Mixed; 2]; 2]);
}

#[test]
fn a_path_woke_when_it_moved_more_than_the_middle_of_the_days_before() {
    let ways = [
        vec![0.0, 0.008, 0.016],
        vec![0.0, 0.009, 0.0],
        vec![0.0, -0.02, -0.03],
        vec![0.0, -0.001, -0.002],
    ];
    let woke = ways.each_ref().map(|way| MIDDLES.woke(way));
    assert_eq!(woke, [Some(0.016), Some(0.0), Some(-0.03), None]);
    let found = PathsWoke::of(&MIDDLES, &ways);
    assert_eq!((found.share, found.fell), (0.75, 1.0 / 3.0));
    let [down, up] = found.squares;
    assert!((down - 0.0009 / 3.0).abs() < 1e-15);
    assert!((up - 0.000_256 / 3.0).abs() < 1e-15);
    let none = PathsWoke::of(&MIDDLES, &ways[3..]);
    assert_eq!((none.share, none.fell, none.squares), (0.0, 0.0, [0.0; 2]));
}

fn waking(morning: Morning, real: Option<f64>, share: f64, fell: f64) -> Waking {
    let squares = [fell * 4.0, (1.0 - fell) * 4.0];
    Waking {
        morning,
        real,
        paths: PathsWoke {
            share,
            fell,
            squares,
        },
        closed: None,
    }
}

#[test]
fn the_table_counts_by_days_and_by_weight() {
    let days = [
        Some(waking(Morning::Calm, Some(-0.03), 0.4, 0.5)),
        Some(waking(Morning::Calm, Some(0.01), 0.2, 0.7)),
        Some(waking(Morning::Calm, None, 0.3, 0.9)),
        Some(waking(Morning::Calm, Some(-0.5), 0.0, 0.0)),
        Some(waking(Morning::Lively, Some(0.02), 0.6, 0.4)),
        None,
        Some(waking(Morning::Mixed, None, 0.5, 0.5)),
    ];
    let days = days.into_iter().enumerate().map(|(at, day)| (on(at), day));
    let told = waking_json(days);
    let calm = &told["calm"];
    let near = |found: &Value, by_hand: f64| (found.as_f64().unwrap() - by_hand).abs() < 1e-9;
    assert_eq!(
        (&calm["days"], &calm["woke"]["days"]),
        (&json!(4), &json!(3))
    );
    assert!(near(&calm["woke"]["the_paths_say"], 0.9));
    assert_eq!(calm["woke_and_no_path_did"], 1);
    let below = &calm["of_these_closed_below_the_start"];
    assert_eq!(below["days"], 1);
    assert!(near(&below["the_paths_say"], 1.2));
    let weight = &calm["of_these_by_weight"];
    assert!(near(&weight["below_in_100"], 90.0));
    assert!(near(&weight["the_paths_say"], 60.0));
    let largest = &weight["largest_day"];
    assert_eq!(largest["date"], on(0).to_string());
    assert_eq!(largest["closed_below"], true);
    assert!(near(&largest["in_100"], 90.0));
    let lively = &told["lively"]["of_these_closed_below_the_start"];
    assert_eq!(
        (&lively["days"], &told["lively"]["days"]),
        (&json!(0), &json!(1))
    );
    assert_eq!(told["mixed"]["woke"]["days"], 0);
    assert_eq!(told["mixed"]["days"], 1);
    let empty = waking_json(std::iter::empty());
    assert_eq!(empty["calm"]["days"], 0);
    assert!(empty["calm"]["of_these_by_weight"]["largest_day"].is_null());
}

fn made(days: usize, fell: f64, said: f64) -> Value {
    let mut bell = Bell::new(11);
    let mut one = |day: usize| {
        let down = crate::metrics::stats::distribution::normal_cdf(bell.drawn()) < fell;
        let moved = if down { -0.01 } else { 0.01 };
        (on(day), Some(waking(Morning::Calm, Some(moved), 0.5, said)))
    };
    let days: Vec<_> = (0..days).map(&mut one).collect();
    waking_json(days.into_iter())["calm"]["of_these_closed_below_the_start"].take()
}

#[test]
fn paths_that_say_what_the_days_do_stand_within_luck_and_even_ones_do_not() {
    let within = |told: &Value| {
        let days = told["days"].as_u64().unwrap();
        let band: Vec<u64> = serde_json::from_value(told["by_luck"].clone()).unwrap();
        band[0] <= days && days <= band[1]
    };
    assert!(within(&made(200, 0.7, 0.7)));
    assert!(within(&made(200, 0.5, 0.5)));
    assert!(!within(&made(200, 0.7, 0.5)));
    assert!(!within(&made(200, 0.5, 0.7)));
}

#[test]
fn the_closes_beyond_the_outer_paths_are_counted_on_either_side() {
    let day = |at: usize, under: usize| {
        let (alike, of) = (0, 200);
        let closed = Stands { under, alike, of };
        let day = Waking {
            closed: Some(closed),
            ..waking(Morning::Calm, None, 0.5, 0.5)
        };
        (on(at), Some(day))
    };
    let unders = [0, 9, 11, 19, 21, 100, 179, 181, 189, 191, 200];
    let days = unders.iter().enumerate().map(|(at, under)| day(at, *under));
    let closed = waking_json(days)["calm"]["closed_beyond_the_paths"].take();
    let of = |outer: &str| ["below", "above"].map(|side| closed[outer][side]["days"].clone());
    assert_eq!(of("outer_5_in_100"), [json!(2), json!(2)]);
    assert_eq!(of("outer_10_in_100"), [json!(4), json!(4)]);
    let due = closed["outer_10_in_100"]["below"]["the_paths_say"].as_f64();
    assert!((due.unwrap() - 1.1).abs() < 1e-9);
}
