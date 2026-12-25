use super::*;

fn ascending(values: &[f64]) -> bool {
    values.windows(2).all(|pair| pair[0] < pair[1])
}

#[test]
fn the_plan_s_numbers_are_the_approved_ones() {
    let plan = Numbers::plan();
    assert_eq!(
        (plan.start_every, plan.least_days, plan.redraws),
        (300, 140, 2_000)
    );
    for values in [&plan.nodes, &plan.levels, &plan.growths] {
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
