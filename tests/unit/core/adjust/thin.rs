use super::*;
use crate::results::equity::EquityPoint;
use std::collections::BTreeMap;
use time::macros::date;
use time::{Date, Duration};

const FIRST: Date = date!(2020 - 01 - 01);
const MINUTE: i64 = 60_000;

fn day(at: usize) -> Date {
    FIRST + Duration::days(at as i64)
}

fn viewed(date: Date, ts: i64, equity: Option<i64>, realised: i64, open: i16) -> ViewPoint {
    let value = equity.unwrap_or(0);
    ViewPoint {
        point: EquityPoint {
            ts,
            date,
            realised,
            unrealised: value - realised,
            equity: value,
            open_positions: open,
        },
        equity,
    }
}

fn wave(at: i64) -> i64 {
    (at * 7_919) % 10_007 - 5_000 + at / 3
}

fn curve(days: usize, minutes: usize) -> Vec<ViewPoint> {
    (0..days * minutes)
        .map(|at| {
            let (of_day, minute) = (at / minutes, at % minutes);
            let ts = (of_day as i64) * 86_400_000 + (minute as i64) * MINUTE;
            let step = at as i64;
            viewed(
                day(of_day),
                ts,
                Some(wave(step)),
                wave(step + 13),
                (step % 5) as i16,
            )
        })
        .collect()
}

type Read = fn(&ViewPoint) -> Option<i64>;

fn series() -> [Read; 4] {
    [equity, realised, unrealised, open_positions]
}

fn extremes(points: &[ViewPoint], read: Read) -> BTreeMap<Date, (i64, i64)> {
    let mut found: BTreeMap<Date, (i64, i64)> = BTreeMap::new();
    for point in points {
        if let Some(value) = read(point) {
            let day = found.entry(point.point.date).or_insert((value, value));
            *day = (day.0.min(value), day.1.max(value));
        }
    }
    found
}

fn edges(points: &[ViewPoint]) -> Vec<(ViewPoint, ViewPoint)> {
    points
        .chunk_by(|left, right| left.point.date == right.point.date)
        .map(|day| (day[0], day[day.len() - 1]))
        .collect()
}

#[test]
fn a_curve_of_no_more_than_the_most_points_is_whole_and_says_nothing() {
    let points = curve(4, 25);
    assert_eq!(thinned(points.clone(), 100), (points.clone(), None));
    let (kept, said) = thinned(points, 99);
    assert!(kept.len() <= 99);
    assert_eq!(said.unwrap().points_total, 100);
}

#[test]
fn seven_years_of_minutes_keep_each_days_first_last_low_and_high_in_order() {
    let points = curve(1_730, 375);
    let (kept, said) = thinned(points.clone(), MOST_POINTS);
    assert_eq!(
        said,
        Some(Thinning {
            points_total: 648_750,
            step: Step::PartOfDay { steps_per_day: 1 },
        })
    );
    assert!(kept.len() <= MOST_POINTS, "{}", kept.len());
    assert!(kept.is_sorted_by(|left, right| left.point.ts < right.point.ts));
    assert_eq!(edges(&kept), edges(&points));
    for read in series() {
        assert_eq!(extremes(&kept, read), extremes(&points, read));
    }
}

#[test]
fn few_long_days_are_cut_into_steps_that_each_keep_their_own_extremes() {
    let points = curve(10, 1_000);
    let (kept, said) = thinned(points.clone(), 1_010);
    let step = said.unwrap().step;
    assert_eq!(step, Step::PartOfDay { steps_per_day: 10 });
    assert!(kept.len() <= 1_010, "{}", kept.len());
    for (at, part) in points.chunks(100).enumerate() {
        let (from, to) = (part[0].point.ts, part[99].point.ts);
        let of_part: Vec<ViewPoint> = kept
            .iter()
            .filter(|each| (from..=to).contains(&each.point.ts))
            .copied()
            .collect();
        for read in series() {
            assert_eq!(extremes(&of_part, read), extremes(part, read), "{at}");
        }
        assert_eq!(
            (of_part[0], of_part[of_part.len() - 1]),
            (part[0], part[99])
        );
    }
}

#[test]
fn more_days_than_steps_put_whole_days_together() {
    let points = curve(100, 30);
    let (kept, said) = thinned(points.clone(), 310);
    assert_eq!(said.unwrap().step, Step::Days { days_per_step: 5 });
    assert!(kept.len() <= 310, "{}", kept.len());
    for part in points.chunks(5 * 30) {
        for read in series() {
            let (low, high) = (
                part.iter().filter_map(read).min(),
                part.iter().filter_map(read).max(),
            );
            let held = |wanted| {
                kept.iter().any(|each| {
                    read(each) == wanted
                        && (part[0].point.ts..=part[149].point.ts).contains(&each.point.ts)
                })
            };
            assert!(held(low) && held(high));
        }
    }
    assert_eq!(kept.last(), points.last());
}

#[test]
fn days_put_together_each_keep_their_last_point_while_there_is_room_for_one_a_day() {
    let points = curve(100, 30);
    let last_of = |points: &[ViewPoint]| -> Vec<ViewPoint> {
        edges(points).into_iter().map(|(_, last)| last).collect()
    };
    for most in [120, 310, 1_000] {
        let (kept, _) = thinned(points.clone(), most);
        assert!(kept.len() <= most, "{most}: {}", kept.len());
        assert_eq!(last_of(&kept), last_of(&points), "{most}");
    }
    let (kept, said) = thinned(points.clone(), 119);
    assert!(kept.len() <= 119, "{}", kept.len());
    assert_eq!(said.unwrap().step, Step::Days { days_per_step: 10 });
    assert_eq!(kept.last(), points.last());
}

#[test]
fn the_last_known_point_and_the_first_unknown_one_both_stay() {
    let mut points = curve(100, 30);
    for point in &mut points[1_000..] {
        point.equity = None;
    }
    for most in [FEWEST_POINTS, 310, 2_000] {
        let (kept, _) = thinned(points.clone(), most);
        assert!(kept.len() <= most, "{most}: {}", kept.len());
        assert!(kept.contains(&points[999]), "{most}");
        assert!(kept.contains(&points[1_000]), "{most}");
        let stop = kept.iter().position(|each| each.equity.is_none()).unwrap();
        assert!(kept[stop..].iter().all(|each| each.equity.is_none()));
    }
}

#[test]
fn a_flat_step_keeps_its_two_ends_alone() {
    let flat: Vec<ViewPoint> = (0..1_000)
        .map(|at| viewed(day(0), at, Some(5), 5, 1))
        .collect();
    let (kept, _) = thinned(flat, FEWEST_POINTS);
    let stamps: Vec<i64> = kept.iter().map(|each| each.point.ts).collect();
    assert_eq!(stamps, [0, 999]);
}
