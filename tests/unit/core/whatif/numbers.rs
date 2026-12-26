use super::*;

fn ascending(values: &[f64]) -> bool {
    values.windows(2).all(|pair| pair[0] < pair[1])
}

#[test]
fn the_plan_s_numbers_are_the_approved_ones() {
    let plan = Numbers::plan();
    assert_eq!(
        (plan.start_every, plan.times_every, plan.redraws),
        (300, 900, 2_000)
    );
    assert_eq!((plan.least_days, plan.least_days_for_two), (40, 100));
    let ranges = [&plan.coarse, &plan.nodes, &plan.levels, &plan.growths];
    for values in ranges {
        assert!(ascending(values));
        assert!(values.iter().any(|value| value.abs() < 1e-12));
    }
    for dial in [0.8, 1.0, 1.4] {
        assert!(plan.nodes.iter().any(|node| (node - dial).abs() < 1e-9));
    }
}

#[test]
fn a_wider_search_keeps_every_value_and_reaches_twice_as_far() {
    let plan = Numbers::plan();
    let wider = plan.wider();
    for (narrow, wide) in [
        (&plan.nodes, &wider.nodes),
        (&plan.levels, &wider.levels),
        (&plan.growths, &wider.growths),
    ] {
        assert!(ascending(wide));
        assert!(narrow.iter().all(|value| wide.contains(value)));
        let span = |values: &[f64]| values[values.len() - 1] - values[0];
        assert!((span(wide) - 3.0 * span(narrow)).abs() < 1e-9);
    }
}

#[test]
fn a_best_dial_among_coarse_values_is_searched_again_in_twentieths_on_both_its_sides() {
    let plan = Numbers::plan();
    assert_eq!(plan.finer(&[1.4, 0.0, -0.95]), None);
    let finer = plan.finer(&[6.0]).unwrap();
    assert!(ascending(&finer.nodes));
    assert!(plan.nodes.iter().all(|value| finer.nodes.contains(value)));
    let within = |low: f64, high: f64| {
        let held = finer
            .nodes
            .iter()
            .filter(|value| **value > low && **value < high);
        held.count()
    };
    assert_eq!((within(5.0, 6.0), within(6.0, 8.0)), (19, 39));
    assert_eq!((within(4.0, 5.0), within(8.0, 10.0)), (0, 0));
    assert_eq!(finer.finer(&[6.0, 6.45, 7.95]), None);
}
