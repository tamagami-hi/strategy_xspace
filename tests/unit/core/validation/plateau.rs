use super::super::fixture::{assert_near, numbers, parsed};
use super::*;
use serde_json::Value;

const FIXTURE: &str = include_str!("../../../fixtures/validation/plateau.json");
const TOLERANCE: f64 = 1e-12;

fn cell(coordinates: &[usize], objective: f64, net_pnl: f64) -> Cell {
    Cell {
        coordinates: coordinates.to_vec(),
        objective,
        net_pnl,
    }
}

fn cells_of(case: &Value) -> Vec<Cell> {
    let listed = case["cells"].as_array().expect("the cells");
    let one = |item: &Value| {
        let places = numbers(&item["coordinates"]);
        let coordinates: Vec<usize> = places.iter().map(|place| *place as usize).collect();
        Cell {
            coordinates,
            objective: item["objective"].as_f64().expect("a number"),
            net_pnl: item["net_pnl"].as_f64().expect("a number"),
        }
    };
    listed.iter().map(one).collect()
}

fn direction_of(case: &Value) -> Direction {
    match case["direction"].as_str() {
        Some("minimise") => Direction::Minimise,
        _ => Direction::Maximise,
    }
}

#[test]
fn every_case_equals_numpys_slice_around_the_best_cell() {
    let cases = parsed(FIXTURE);
    for case in cases.as_array().expect("the cases") {
        let name = case["name"].as_str().expect("a name");
        let steps: Vec<usize> = numbers(&case["steps"])
            .iter()
            .map(|step| *step as usize)
            .collect();
        let best = case["best"].as_u64().expect("the best") as usize;
        let found = plateau(&cells_of(case), best, &steps, direction_of(case)).expect("neighbours");
        let wanted = &case["plateau"];
        let number = |key: &str| wanted[key].as_f64().expect("a number");
        assert_near(found.value, number("value"), TOLERANCE, name);
        assert_eq!(found.neighbours as f64, number("neighbours"), "{name}");
        assert_eq!(found.possible as f64, number("possible"), "{name}");
        assert_near(found.median, number("median"), TOLERANCE, name);
        let ratio = found.median_ratio.expect("a ratio");
        assert_near(ratio, number("median_ratio"), TOLERANCE, name);
        assert_near(
            found.positive_share,
            number("positive_share"),
            TOLERANCE,
            name,
        );
        assert_near(found.worst, number("worst"), TOLERANCE, name);
    }
}

#[test]
fn a_cell_two_steps_away_is_no_neighbour() {
    let cells = [
        cell(&[1, 1], 9.0, 1.0),
        cell(&[1, 2], 5.0, 1.0),
        cell(&[1, 3], -100.0, -1.0),
    ];
    let found = plateau(&cells, 0, &[3, 4], Direction::Maximise).expect("one neighbour");
    assert_eq!(found.neighbours, 1);
    assert_eq!(found.worst, 5.0);
    assert_eq!(found.positive_share, 1.0);
}

#[test]
fn a_diagonal_cell_is_a_neighbour() {
    let cells = [cell(&[0, 0], 9.0, 1.0), cell(&[1, 1], 5.0, -1.0)];
    let found = plateau(&cells, 0, &[2, 2], Direction::Maximise).expect("one neighbour");
    assert_eq!(found.neighbours, 1);
    assert_eq!(found.possible, 3);
    assert_eq!(found.positive_share, 0.0);
}

#[test]
fn a_cell_with_no_neighbour_tried_has_no_figure() {
    let cells = [cell(&[0, 0], 9.0, 1.0), cell(&[3, 3], 5.0, 1.0)];
    assert_eq!(plateau(&cells, 0, &[4, 4], Direction::Maximise), None);
}

#[test]
fn a_best_value_of_zero_has_no_ratio_and_keeps_the_rest() {
    let cells = [cell(&[0], 0.0, 0.0), cell(&[1], -1.0, -1.0)];
    let found = plateau(&cells, 0, &[2], Direction::Maximise).expect("one neighbour");
    assert_eq!(found.median_ratio, None);
    assert_eq!(found.median, -1.0);
}

#[test]
fn an_even_count_of_neighbours_takes_the_middle_two() {
    let cells = [
        cell(&[1], 9.0, 1.0),
        cell(&[0], 2.0, 1.0),
        cell(&[2], 4.0, 1.0),
    ];
    let found = plateau(&cells, 0, &[3], Direction::Maximise).expect("two neighbours");
    assert_eq!(found.median, 3.0);
}

#[test]
fn a_place_outside_the_cells_or_coordinates_of_another_size_are_unknown() {
    let cells = [cell(&[0, 0], 9.0, 1.0), cell(&[1], 5.0, 1.0)];
    assert_eq!(plateau(&cells, 2, &[2, 2], Direction::Maximise), None);
    assert_eq!(plateau(&cells, 0, &[2, 2], Direction::Maximise), None);
}
