use super::*;
use crate::whatif::cloud::{Columns, Edges};

const MINUTES: usize = 20;
const LEVEL: f64 = 1_000.0;

fn columns(count: usize, level: impl Fn(usize, usize) -> f32) -> Vec<f32> {
    let level = &level;
    let minutes = 0..=MINUTES;
    minutes
        .flat_map(|minute| (0..count).map(move |path| level(path, minute)))
        .collect()
}

fn around(half: f32) -> Edges {
    let level = |by: f32| (0..=MINUTES).map(|at| 1_000.0 + by * at as f32).collect();
    Edges {
        lower: level(-half),
        middle: level(0.0),
        upper: level(half),
        ..Edges::default()
    }
}

fn flat() -> Vec<Option<f64>> {
    vec![Some(LEVEL); MINUTES + 1]
}

fn found(levels: &[f32], edges: &Edges, index: &[Option<f64>]) -> Result<Gaps, NotRanked> {
    let days: Vec<u32> = (0..levels.len() as u32).collect();
    found_of(&days, levels, edges, index)
}

fn found_of(
    days: &[u32],
    levels: &[f32],
    edges: &Edges,
    index: &[Option<f64>],
) -> Result<Gaps, NotRanked> {
    let count = levels.len() / (MINUTES + 1);
    let kept = Kept {
        spots: Columns::of(count, levels),
        edges,
        runs_from: vec![0],
    };
    gaps(&kept, days, index)
}

fn beside(offsets: &[f32]) -> Vec<f32> {
    columns(offsets.len(), |path, at| match at {
        0 => 1_000.0,
        _ => 1_000.0 + offsets[path],
    })
}

fn listed(gaps: &Gaps) -> Vec<usize> {
    gaps.closest.iter().map(|each| each.path).collect()
}

#[test]
fn a_path_is_close_where_its_average_gap_is_a_quarter_of_the_average_half_width_or_less() {
    let levels = beside(&[-2.75, 1.0, 10.0, 2.8]);
    let found = found(&levels, &around(1.0), &flat()).unwrap();
    assert_eq!((found.until, found.within, found.close), (20, 2.75, 2));
    assert_eq!(listed(&found), [1, 0]);
    let last = found.closest[1];
    assert_eq!((last.average, last.largest, last.now), (2.75, 2.75, -2.75));
}

#[test]
fn every_counted_minute_weighs_the_same_and_the_largest_and_present_gaps_are_told() {
    let levels = columns(1, |_, at| match at {
        3 => 1_004.0,
        19 => 999.0,
        _ => 1_000.0,
    });
    let mut index = flat();
    index[7] = None;
    index[20] = None;
    let only = found(&levels, &around(1.0), &index).unwrap().closest[0];
    assert_eq!(only.average, 5.0 / 18.0);
    assert_eq!((only.largest, only.now), (4.0, -1.0));
}

#[test]
fn a_path_with_an_unknown_value_at_a_counted_minute_is_never_close() {
    let levels = columns(2, |path, at| match (path, at) {
        (0, 4) => f32::NAN,
        _ => 1_000.0,
    });
    let mut index = flat();
    let whole = found(&levels, &around(1.0), &index).unwrap();
    assert_eq!((whole.close, listed(&whole)), (1, vec![1]));
    index[4] = None;
    assert_eq!(found(&levels, &around(1.0), &index).unwrap().close, 2);
}

#[test]
fn ten_of_the_close_are_listed_ties_by_their_number_and_all_of_them_are_counted() {
    let offsets: Vec<f32> = (0..30)
        .map(|path| if path == 25 { 0.5 } else { 1.0 })
        .collect();
    let found = found(&beside(&offsets), &around(1.0), &flat()).unwrap();
    assert_eq!(found.close, 30);
    assert_eq!(listed(&found), [25, 0, 1, 2, 3, 4, 5, 6, 7, 8]);
}

#[test]
fn of_paths_that_began_with_the_same_past_day_the_closest_alone_is_listed_and_all_are_counted() {
    let levels = beside(&[1.0, 0.5, 2.0, 0.5, 1.5]);
    let days = [7, 7, 3, 7, 3];
    let found = found_of(&days, &levels, &around(1.0), &flat()).unwrap();
    assert_eq!((found.close, listed(&found)), (5, vec![1, 4]));
}

#[test]
fn none_close_is_an_empty_list_and_an_unknown_width_keeps_the_one_before() {
    let none = found(&beside(&[9.0, -9.0]), &around(1.0), &flat()).unwrap();
    assert_eq!((none.close, none.closest.len(), none.within), (0, 0, 2.75));
    let mut edges = around(1.0);
    edges.upper[20] = f32::NAN;
    let held = found(&beside(&[1.0]), &edges, &flat()).unwrap();
    assert_eq!(held.within, 0.25 * 219.0 / 20.0);
}

#[test]
fn before_fifteen_minutes_and_without_an_index_price_nothing_is_ranked() {
    let levels = beside(&[1.0]);
    let early = found(&levels, &around(1.0), &flat()[..15]);
    assert_eq!(early, Err(NotRanked::TooEarly));
    let none = found(&levels, &around(1.0), &vec![None; MINUTES + 1]);
    assert_eq!(none, Err(NotRanked::NoIndex));
}
