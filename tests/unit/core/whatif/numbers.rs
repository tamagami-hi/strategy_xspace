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
    assert_eq!(plan.least_days_to_remember, 250);
    assert_eq!(plan.learns, Learns::FromTheYearsBefore);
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

#[test]
fn the_gaps_a_memory_s_dial_may_lie_in_are_filled_to_quarters_and_no_gap_further_out() {
    let plan = Numbers::plan();
    let filled = plan.filled().unwrap();
    assert!(ascending(&filled.nodes));
    assert!(plan.nodes.iter().all(|value| filled.nodes.contains(value)));
    let between = |low: f64, high: f64| {
        let nodes = filled.nodes.iter();
        let nodes: Vec<f64> = nodes
            .copied()
            .filter(|node| *node >= low && *node <= high)
            .collect();
        nodes
    };
    for (low, high) in [(-7.0, -1.0), (4.0, 10.0)] {
        let nodes = between(low, high);
        let steps = nodes.windows(2).map(|pair| pair[1] - pair[0]);
        assert!(steps.into_iter().all(|step| (step - 0.25).abs() < 1e-9));
    }
    let fine = |numbers: &Numbers| {
        let nodes = numbers.nodes.iter();
        nodes.filter(|node| **node >= -1.0 && **node <= 4.0).count()
    };
    assert_eq!(fine(&filled), fine(&plan));
    assert_eq!(between(13.0, 30.0), [13.0, 17.0, 22.0, 29.0]);
    assert_eq!(
        (&filled.levels, &filled.growths),
        (&plan.levels, &plan.growths)
    );
    assert_eq!(filled.filled(), None);
}

#[test]
fn a_year_is_taught_by_those_before_it_by_the_others_or_by_all() {
    let by = |learns: Learns| {
        let taught = |year: i32| (2020..=2022).filter(move |day| learns.lets(*day, year));
        let years = learns.years(2020, 2022);
        years
            .map(|year| (year, taught(year).collect::<Vec<i32>>()))
            .collect::<Vec<_>>()
    };
    let before = [
        (2021, vec![2020]),
        (2022, vec![2020, 2021]),
        (2023, vec![2020, 2021, 2022]),
    ];
    assert_eq!(by(Learns::FromTheYearsBefore), before);
    let others = [
        (2020, vec![2021, 2022]),
        (2021, vec![2020, 2022]),
        (2022, vec![2020, 2021]),
    ];
    assert_eq!(by(Learns::FromTheOtherYears), others);
    let every = by(Learns::FromEveryYear).into_iter();
    assert!(every.map(|(_, days)| days.len()).eq([3, 3, 3]));
}
