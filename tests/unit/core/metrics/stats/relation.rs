use super::super::fixture::{assert_near, assert_reference, floats_named, net};
use super::super::moments::floats;
use super::*;

#[test]
fn a_straight_line_worked_by_hand() {
    let x = [1.0, 2.0, 3.0, 4.0];
    let y = [3.0, 5.0, 7.0, 9.0];
    assert_near(correlation(&x, &y), 1.0, 1e-14);
    assert_near(beta(&y, &x), 2.0, 1e-14);
}

#[test]
fn a_scatter_worked_by_hand() {
    let x = [1.0, 2.0, 3.0];
    let y = [1.0, 3.0, 2.0];
    assert_near(correlation(&x, &y), 0.5, 1e-14);
    assert_near(beta(&y, &x), 0.5, 1e-14);
}

#[test]
fn a_flat_side_a_short_sample_or_uneven_lists_are_unknown() {
    assert_eq!(correlation(&[1.0, 1.0, 1.0], &[1.0, 2.0, 3.0]), None);
    assert_eq!(correlation(&[1.0, 2.0, 3.0], &[2.0, 2.0, 2.0]), None);
    assert_eq!(correlation(&[1.0, 2.0], &[1.0, 2.0]), None);
    assert_eq!(correlation(&[1.0, 2.0, 3.0], &[1.0, 2.0]), None);
    assert_eq!(beta(&[1.0, 2.0, 3.0], &[1.0, 1.0, 1.0]), None);
    assert_eq!(beta(&[1.0, 2.0], &[1.0, 2.0]), None);
}

#[test]
fn the_benchmark_figures_match_their_references() {
    let pnl = floats(&net());
    let index = floats_named("benchmark");
    let vix = floats_named("vix_change");
    assert_reference("tail", "corr_index_oc", correlation(&pnl, &index));
    assert_reference("tail", "corr_vix_change", correlation(&pnl, &vix));
    assert_reference("tail", "beta_index", beta(&pnl, &index));
}
