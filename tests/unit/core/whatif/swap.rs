use super::*;
use crate::whatif::behind::tests::REMEMBERS;
use crate::whatif::judging::tests::asked;
use crate::whatif::paths::Paths;
use crate::whatif::price::tests::play;
use crate::whatif::real_way::RealWay;

const PATHS: usize = 160;
const ONE: usize = 40;

fn columns(paths: &Paths) -> Vec<[Vec<u32>; 3]> {
    let of = |values: &[f32]| values.iter().map(|value| value.to_bits()).collect();
    let minutes = 0..paths.minutes();
    let each = minutes.map(|at| [paths.spot(at), paths.height(at), paths.grown(at)].map(of));
    each.collect()
}

fn swapping(checks: impl Fn(&Paths, &dyn Fn(Swap<'_>) -> Paths)) {
    let play = play(1);
    asked((&play, &play.today), REMEMBERS, &[30], |start| {
        let around = (start.known, start.behind, start.dialled);
        let swap = |swap: Swap<'_>| swapped(around, start.paths, swap).unwrap();
        checks(start.paths, &swap);
    });
}

#[test]
fn with_nothing_swapped_the_paths_come_back_to_the_last_bit() {
    swapping(|drawn, swap| {
        let again = swap(Swap::default());
        assert_eq!(columns(&again), columns(drawn));
        assert_eq!(again.runs, drawn.runs);
        assert_eq!(again.small(ONE, 200), drawn.small(ONE, 200));
    });
}

#[test]
fn every_path_takes_the_index_given_and_keeps_its_own_part_of_volatility() {
    swapping(|drawn, swap| {
        let given = drawn.spots().path(ONE);
        let found = swap(Swap {
            index: Some(&given),
            by_the_rule: false,
            ..Swap::default()
        });
        for minute in [1, 90, found.minutes() - 1] {
            let near = |one: f32, other: f32| (one / other - 1.0).abs() < 1e-5;
            assert!(
                found
                    .spot(minute)
                    .iter()
                    .all(|level| near(*level, given[minute]))
            );
            let height = found.height(minute);
            assert!(near(height[ONE], drawn.height(minute)[ONE]), "{minute}");
            assert!(height.iter().any(|other| !near(*other, height[ONE])));
        }
        let mut halted = given.clone();
        halted[100..].fill(f32::NAN);
        let halted = swap(Swap {
            index: Some(&halted),
            by_the_rule: false,
            ..Swap::default()
        });
        assert!(halted.spot(99).iter().all(|level| level.is_finite()));
        assert!(halted.spot(100).iter().all(|level| level.is_nan()));
    });
}

#[test]
fn by_the_rule_alone_one_index_has_one_volatility_and_the_paths_keep_their_index() {
    swapping(|drawn, swap| {
        let ruled = swap(Swap {
            index: None,
            by_the_rule: true,
            ..Swap::default()
        });
        let last = drawn.minutes() - 1;
        assert_eq!(ruled.spot(last), drawn.spot(last));
        assert_ne!(ruled.height(last), drawn.height(last));
        assert_eq!(ruled.small(ONE, last), [0.0; 3]);
        let given = drawn.spots().path(ONE);
        let both = swap(Swap {
            index: Some(&given),
            by_the_rule: true,
            ..Swap::default()
        });
        let height = both.height(last);
        assert!(height.iter().all(|one| *one == height[0]));
        assert!((height[0] / ruled.height(last)[ONE] - 1.0).abs() < 1e-5);
    });
}

fn seen(change: impl Fn(&mut [f64])) -> SwapSeen {
    let mut play = play(1);
    change(&mut play.today.heights);
    let found = asked((&play, &play.today), REMEMBERS, &[30], |start| {
        let given = start.paths.spots().path(ONE);
        let way = RealWay::along(given);
        swap_seen(&Start {
            way: &way,
            ..*start
        })
        .unwrap()
    });
    found.into_iter().next().unwrap().found.unwrap()
}

#[test]
fn a_dearer_market_stands_above_whichever_part_is_taken_from_the_real_day() {
    let dearer = seen(|heights| heights[90..].iter_mut().for_each(|height| *height *= 3.0));
    for reading in &dearer.readings {
        let [an_hour_later, _] = reading.stands[0].map(Option::unwrap);
        assert_eq!((an_hour_later.alike, an_hour_later.of), (0, PATHS));
        assert!(an_hour_later.under > 150);
        assert!(reading.ticks[0][0].unwrap().rupees_over() > 0.0);
    }
    assert!(dearer.went.iter().all(Option::is_some));
    let told = swap_json(&[dearer], &[], &[]);
    let hour = &told["groups"]["1_day_left"]["straddle"]["60_minutes"];
    let both = &hour["both"];
    assert_eq!(
        (&both["days"], &both["above_the_edge"]),
        (&json!(1), &json!(1))
    );
    assert_eq!(both["above_the_middle"], json!(1));
    let expiry = &told["groups"]["expiry_day"]["straddle"]["close"];
    assert_eq!(expiry["as_judged"]["days"], json!(0));
    assert_eq!(told["judges"], json!(false));
}

#[test]
fn a_forward_that_runs_away_from_the_index_moves_the_gap_s_reading_alone() {
    let told = |runs_ahead: f64| {
        let mut play = play(1);
        play.today.runs_ahead = runs_ahead;
        let found = asked((&play, &play.today), REMEMBERS, &[30], |start| {
            (gap_as_it_went(start), swap_seen(start).unwrap())
        });
        found.into_iter().next().unwrap().found.unwrap()
    };
    let middles = |seen: &SwapSeen, of: usize| {
        let of = |reading: &PricedSeen| reading.ticks[of][1].unwrap().middle;
        [0, 4].map(|reading| of(&seen.readings[reading]))
    };
    let (gap, still) = told(0.0);
    assert!(gap.iter().all(|gap| gap.abs() < 1e-6));
    let (gap, ran) = told(0.002);
    assert_eq!((gap[0], gap.len()), (0.0, 346));
    for minute in [60, 345] {
        let by_hand = 0.002 * minute as f64 / 375.0;
        assert!((gap[minute] - by_hand).abs() < 1e-5, "{minute}");
    }
    let [put, call] = [1, 3];
    for of in [put, call] {
        let [judged, by_the_gap] = middles(&still, of);
        assert!((judged - by_the_gap).abs() <= 1.0, "{judged} {by_the_gap}");
    }
    let [judged, by_the_gap] = middles(&ran, call);
    assert!(by_the_gap > judged + 20.0, "{judged} {by_the_gap}");
    let [judged, by_the_gap] = middles(&ran, put);
    assert!(by_the_gap < judged - 20.0, "{judged} {by_the_gap}");
}

#[test]
fn last_trades_are_counted_on_expiry_days_whose_paths_say_the_smallest_price() {
    let day = |days_left: usize, real: f64, middle: f64| {
        let ticks = Some(Ticks {
            real,
            middle,
            apart: 0.0,
        });
        let priced = PricedSeen {
            date: Date::MIN,
            days_left,
            stands: Default::default(),
            ticks: Default::default(),
        };
        SwapSeen {
            date: Date::MIN,
            days_left,
            went: [None; ENDS.len()],
            readings: std::array::from_fn(|_| priced.clone()),
            last: [ticks; PRICED.len()],
        }
    };
    let days = [
        day(0, 1.0, 1.0),
        day(0, 3.0, 1.0),
        day(0, 90.0, 1.0),
        day(0, 2.0, 4.0),
        day(1, 2.0, 1.0),
    ];
    let told = last_trades(&days);
    let counts = json!({"5": 1, "10": 0, "15": 1, "more": 1});
    assert_eq!(told["put_2_below"], counts);
    assert_eq!(told.get("straddle"), None);
}

fn told_day(days_left: usize, went: f64, [real, middle]: [f64; 2]) -> SwapSeen {
    let stands = Some(Stands {
        under: 1_000,
        alike: 0,
        of: 2_000,
    });
    let priced = PricedSeen {
        date: Date::MIN,
        days_left,
        stands: [[stands; ENDS.len()]; PRICED.len()],
        ticks: [[
            Some(Ticks {
                real,
                middle,
                apart: 0.0,
            }),
            None,
        ]; PRICED.len()],
    };
    SwapSeen {
        date: Date::MIN,
        days_left,
        went: [Some(went), None],
        readings: std::array::from_fn(|_| priced.clone()),
        last: [None; PRICED.len()],
    }
}

#[test]
fn the_miss_is_told_in_rupees_with_its_ties_and_falls_and_rises_apart() {
    let days = [
        told_day(0, -30.0, [120.0, 100.0]),
        told_day(0, -10.0, [100.0, 100.0]),
        told_day(1, 20.0, [70.0, 100.0]),
        told_day(1, 0.0, [f64::NEG_INFINITY, 100.0]),
    ];
    let told = swap_json(&days, &[], &[]);
    let of = |group: &Value, end: &str| {
        let both = &group["0_or_1_day_left"]["call_2_above"][end]["both"];
        [
            "days",
            "same_tick_as_the_middle",
            "real_less_the_middle_in_rupees",
        ]
        .map(|name| both[name].clone())
    };
    let counts = |days: usize, ties: usize, over: Value| [json!(days), json!(ties), over];
    assert_eq!(of(&told["groups"], ENDS[0].0), counts(4, 1, json!(0.0)));
    assert_eq!(of(&told["groups"], ENDS[1].0), counts(4, 0, json!(null)));
    let by = &told["groups_by_where_the_index_stood_then"];
    assert_eq!(of(&by[WENT[0]], ENDS[0].0), counts(2, 1, json!(0.5)));
    assert_eq!(of(&by[WENT[1]], ENDS[0].0), counts(1, 0, json!(-1.5)));
    assert_eq!(of(&by[WENT[1]], ENDS[1].0), counts(0, 0, json!(null)));
}
