use super::*;
use crate::whatif::behind::Run;
use crate::whatif::behind::tests::REMEMBERS;
use crate::whatif::judging::tests::asked;
use crate::whatif::paths::{Paths, RunDrawn};
use crate::whatif::price::tests::play;
use crate::whatif::real_way::RealWay;
use crate::whatif::walk::tests::Bell;
use time::macros::date;

const PATHS: usize = 200;
const MINUTES: usize = 130;

fn line(bell: &mut Bell, keeps: bool) -> Vec<f32> {
    let mut drift = 0.0;
    let mut log = 0.0;
    let each = (0..MINUTES).map(|minute| {
        if minute == 0 || (minute == 60 && !keeps) {
            drift = 0.00004 * bell.drawn();
        }
        let level = 25_000.0 * f64::exp(log);
        log += drift + 0.0002 * bell.drawn();
        level as f32
    });
    each.collect()
}

fn paths(lines: &[Vec<f32>], first_days: Vec<u32>) -> Paths {
    let minutes = 0..lines[0].len();
    let spots = minutes.flat_map(|minute| lines.iter().map(move |line| line[minute]));
    let spots: Vec<f32> = spots.collect();
    let ones = vec![1.0; spots.len()];
    let mut paths = Paths::of(30, lines.len(), [spots, ones.clone(), ones]);
    paths.runs = vec![RunDrawn {
        run: Run { from: 30, to: 90 },
        days: lines.len(),
        smile_days: lines.len(),
        smiles: first_days.clone(),
        taken: first_days,
    }];
    paths
}

fn seen(days: usize, keeps: bool) -> Vec<StacksSeen> {
    let play = play(1);
    let mut found = Vec::new();
    asked((&play, &play.today), REMEMBERS, &[30], |start| {
        let mut bell = Bell::new(11);
        for day in 0..days {
            let lines: Vec<Vec<f32>> = (0..PATHS).map(|_| line(&mut bell, keeps)).collect();
            let paths = paths(&lines, (0..PATHS as u32).collect());
            let way = RealWay::along(line(&mut bell, keeps));
            let one = stacks_seen(&Start {
                paths: &paths,
                way: &way,
                ..*start
            });
            found.push(StacksSeen {
                date: date!(2022 - 01 - 03) + time::Duration::days(4 * day as i64),
                ..one.unwrap()
            });
        }
    });
    found
}

#[test]
fn where_the_next_hour_goes_on_as_the_hour_before_the_majority_says_the_side() {
    let days = seen(180, true);
    let majority = Majority::of(&days).unwrap();
    assert!(majority.passes(), "{majority:?}");
    let told = stacks_json(&days);
    assert_eq!(told["passes"], json!(true));
    let lit = told["every_stack"]["above_nothing_by_2_05_spreads"]
        .as_u64()
        .unwrap();
    assert!(lit > 30, "{lit}");
}

#[test]
fn where_nothing_goes_on_the_majority_says_nothing_and_luck_lights_a_few_cells() {
    let days = seen(180, false);
    let majority = Majority::of(&days).unwrap();
    assert!(!majority.passes(), "{majority:?}");
    let told = stacks_json(&days);
    assert_eq!(told["days"], json!(180));
    let cells = told["every_stack"]["cells"].as_array().unwrap();
    assert_eq!(cells.len(), CELLS);
    let luck = &told["every_stack"]["by_luck_alone"];
    let [middle, most] =
        ["middle", "two_in_a_hundred_more_than"].map(|of| luck[of].as_u64().unwrap());
    assert!(middle <= 4 && most > middle && most < 60, "{luck}");
}

#[test]
fn of_paths_with_one_past_day_the_closest_alone_is_listed() {
    let gaps = [3.0, 1.0, f64::NAN, 2.0, 1.0];
    assert_eq!(one_a_past_day(&gaps, &[7, 7, 9, 8, 6]), [1, 4, 3]);
}

#[test]
fn the_side_is_the_one_of_more_and_a_tie_has_none() {
    let of = |moves: &[f64]| side(moves.iter().copied());
    assert_eq!(of(&[0.1, 0.2, -5.0]), 1.0);
    assert_eq!(of(&[0.1, -0.2, -5.0]), -1.0);
    assert_eq!(of(&[0.1, -0.2, 0.0, f64::NAN]), 0.0);
}

#[test]
fn what_a_stack_by_lot_says_is_the_lean_of_all() {
    let date = date!(2021 - 01 - 04);
    let leans: Vec<f64> = (0..100)
        .map(|at| if at < 90 { 1.0 } else { -1.0 })
        .collect();
    assert_eq!(by_lot(&leans, 25, date), 1.0);
    let even: Vec<f64> = (0..100).map(|at| [1.0, -1.0][at % 2]).collect();
    assert!(by_lot(&even, 25, date).abs() < 0.25);
}

#[test]
fn a_far_move_is_counted_by_side_and_by_the_share_of_the_stack_that_goes_there() {
    let day = |of_the_stack: usize, came: bool| StacksSeen {
        date: date!(2021 - 01 - 04),
        cells: vec![None; CELLS],
        by_lot: 0.0,
        far: [
            FarSide {
                of_the_stack,
                stack: 25,
                came,
            },
            FarSide {
                of_the_stack: 0,
                stack: 25,
                came: false,
            },
        ],
    };
    let told = far_json(&[day(5, true), day(6, false), day(4, true), day(0, true)]);
    let both = |name: &str| {
        (
            told[name]["sides"].as_u64(),
            told[name]["index_went_there"].as_u64(),
        )
    };
    assert_eq!(both("a_fifth_or_more_go_there"), (Some(2), Some(1)));
    assert_eq!(both("fewer_do"), (Some(1), Some(1)));
    assert_eq!(both("none_does"), (Some(5), Some(1)));
}
