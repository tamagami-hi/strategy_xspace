use super::super::fixture::{assert_near, assert_reference, excursions};
use super::*;

fn trade(mae: i64, mfe: i64, scale: f64) -> Excursion {
    Excursion { mae, mfe, scale }
}

#[test]
fn the_edge_ratio_worked_by_hand() {
    let trades = [trade(-100, 200, 100.0), trade(-300, 100, 200.0)];
    assert_near(edge_ratio(&trades), 1.0, 1e-15);
    let better = [trade(-100, 300, 100.0), trade(-100, 300, 100.0)];
    assert_near(edge_ratio(&better), 3.0, 1e-15);
}

#[test]
fn no_adverse_move_or_no_scale_is_unknown() {
    assert_eq!(edge_ratio(&[]), None);
    assert_eq!(edge_ratio(&[trade(0, 100, 10.0)]), None);
    assert_eq!(edge_ratio(&[trade(-5, 100, 0.0)]), None);
    assert_eq!(edge_ratio(&[trade(-5, 100, -1.0)]), None);
}

#[test]
fn the_edge_ratio_matches_its_reference() {
    assert_reference("trades", "edge_ratio", edge_ratio(&excursions()));
}
