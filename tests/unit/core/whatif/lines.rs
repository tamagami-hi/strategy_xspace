use super::*;
use crate::whatif::cloud::edges;

const MINUTES: usize = 100;

fn fan(count: usize) -> Vec<Vec<f32>> {
    let slope = |path: usize| path as f32 / (count - 1) as f32 * 2.0 - 1.0;
    let of = |path: usize| {
        (0..=MINUTES)
            .map(|at| 1_000.0 + slope(path) * at as f32)
            .collect()
    };
    (0..count).map(of).collect()
}

fn columns(paths: &[Vec<f32>]) -> Vec<f32> {
    let minutes = 0..paths[0].len();
    minutes
        .flat_map(|at| paths.iter().map(move |path| path[at]))
        .collect()
}

fn lines(paths: &[Vec<f32>]) -> [usize; 3] {
    let values = columns(paths);
    let columns = Columns::of(paths.len(), &values);
    nearest(&columns, &edges(&columns))
}

#[test]
fn in_a_fan_the_lines_are_the_twentieth_a_side_and_the_middle_one() {
    assert_eq!(lines(&fan(2_001)), [19, 1_000, 1_981]);
}

#[test]
fn a_path_that_wandered_and_merely_closes_at_the_edge_is_not_its_line() {
    let mut paths = fan(2_001);
    for (at, level) in paths[19].iter_mut().enumerate() {
        *level += 60.0 * (at as f32 / MINUTES as f32 * std::f32::consts::PI).sin();
    }
    let [lower, middle, upper] = lines(&paths);
    assert!([18, 20].contains(&lower), "{lower}");
    assert!([1_000, 1_001].contains(&middle), "{middle}");
    assert_eq!(upper, 1_981);
}

#[test]
fn a_distance_counts_by_the_width_of_its_minute() {
    let around = Edges {
        lower: vec![-1.0, -100.0],
        middle: vec![0.0, 0.0],
        upper: vec![1.0, 100.0],
        ..Edges::default()
    };
    let values = [0.9, 0.0, 0.0, 5.0];
    assert_eq!(nearest(&Columns::of(2, &values), &around)[1], 1);
}

#[test]
fn the_largest_move_within_an_hour_is_no_longer_one() {
    let steady: Vec<f32> = (0..200).map(|at| 100.0 - at as f32 / 10.0).collect();
    let found = row(&steady).unwrap().within_an_hour;
    assert!((found + 6.0).abs() < 1e-3, "{found}");
}

#[test]
fn of_two_alike_the_lower_number_is_taken_and_one_without_values_never() {
    let mut paths = fan(2_001);
    paths[1_500] = paths[1_000].clone();
    paths[7] = paths[1_000].clone();
    assert_eq!(lines(&paths)[1], 7);
    paths[7].fill(f32::NAN);
    assert_eq!(lines(&paths)[1], 1_000);
}

#[test]
fn a_path_that_ended_stands_where_it_stopped_and_can_be_a_line() {
    let mut paths = fan(2_001);
    for path in &mut paths[..15] {
        path[80..].fill(f32::NAN);
    }
    let stays = lines(&paths);
    assert_eq!(stays, [19, 1_000, 1_981]);
    for path in &mut paths[..30] {
        path[80..].fill(f32::NAN);
    }
    let [lower, middle, upper] = lines(&paths);
    assert_eq!((middle, upper), (1_000, 1_981));
    assert_eq!(lower, 19);
    for path in &mut paths {
        path[80..].fill(f32::NAN);
    }
    assert_eq!(lines(&paths), [19, 1_000, 1_981]);
}

#[test]
fn an_ended_path_is_held_against_the_edge_where_it_stopped_and_an_unknown_width_stays_the_last() {
    let gone = f32::NAN;
    let around = Edges {
        lower: vec![0.0, -10.0, -10.0, -10.0],
        middle: vec![0.0, 0.0, 0.0, 0.0],
        upper: vec![0.0, 10.0, 10.0, 10.0],
        ..Edges::default()
    };
    let values = [0.0, 0.0, -10.0, -7.0, gone, -9.0, gone, -9.0];
    assert_eq!(nearest(&Columns::of(2, &values), &around)[0], 0);
    let half_known = Edges {
        lower: vec![0.0, -10.0, gone, gone],
        ..around
    };
    let values = [0.0, 0.0, 0.1, 1.0, 9.0, 1.0, 9.0, 1.0];
    assert_eq!(nearest(&Columns::of(2, &values), &half_known)[1], 1);
}

#[test]
fn the_row_of_a_line_is_the_one_read_by_hand() {
    let mut levels = vec![100.0; 200];
    (levels[10], levels[40], levels[90], levels[199]) = (97.0, 104.0, 95.5, 101.0);
    let of = |level, minute| Reached { level, minute };
    let found = row(&levels).unwrap();
    let expected = Row {
        start: 100.0,
        close: 101.0,
        lowest: of(95.5, 90),
        highest: of(104.0, 40),
        within_an_hour: -8.5,
        ended: None,
    };
    assert_eq!(found, expected);
    levels[100..].fill(f32::NAN);
    let ended = row(&levels).unwrap();
    assert_eq!((ended.close, ended.ended), (100.0, Some(99)));
    levels[20] = 95.5;
    levels[30] = 104.0;
    let again = row(&levels).unwrap();
    assert_eq!((again.lowest, again.highest), (of(95.5, 20), of(104.0, 30)));
    assert_eq!(row(&[f32::NAN; 3]), None);
}
