use super::super::fixture::sweep;
use super::*;

fn plan(in_sample: usize, out_of_sample: usize, anchored: bool) -> WalkForwardPlan {
    WalkForwardPlan {
        in_sample,
        out_of_sample,
        step: out_of_sample,
        anchored,
        embargo: 0,
    }
}

fn range(pair: &serde_json::Value) -> Range<usize> {
    let bound = |at: usize| pair[at].as_u64().expect("a bound") as usize;
    bound(0)..bound(1)
}

#[test]
fn every_case_matches_skfolio_walk_forward() {
    let all = sweep();
    let days = all["walk_forward"]["days"].as_u64().expect("days") as usize;
    for case in all["walk_forward"]["cases"].as_array().expect("cases") {
        let size = |key: &str| case[key].as_u64().expect("a size") as usize;
        let chosen = WalkForwardPlan {
            embargo: size("embargo"),
            ..plan(
                size("in_sample"),
                size("out_of_sample"),
                case["anchored"].as_bool().expect("a flag"),
            )
        };
        let found = windows(days, chosen).expect("windows");
        let wanted = case["windows"].as_array().expect("windows");
        assert_eq!(found.len(), wanted.len(), "{case}");
        for (window, want) in found.iter().zip(wanted) {
            assert_eq!(window.in_sample, range(&want["in_sample"]));
            assert_eq!(window.out_of_sample, range(&want["out_of_sample"]));
        }
    }
}

#[test]
fn the_api_example_rolls_twice_over_a_hundred_days() {
    let found = windows(100, plan(60, 20, false)).expect("windows");
    assert_eq!(
        found,
        vec![
            Window {
                in_sample: 0..60,
                out_of_sample: 60..80
            },
            Window {
                in_sample: 20..80,
                out_of_sample: 80..100
            }
        ]
    );
}

#[test]
fn an_anchored_in_sample_grows_from_the_first_day() {
    let found = windows(100, plan(60, 20, true)).expect("windows");
    assert_eq!(found[0].in_sample, 0..60);
    assert_eq!(found[1].in_sample, 0..80);
}

#[test]
fn a_last_window_that_does_not_fit_is_left_out() {
    assert_eq!(
        windows(99, plan(60, 20, false)).map(|found| found.len()),
        Ok(1)
    );
}

#[test]
fn the_embargo_holds_between_every_in_sample_and_its_out_of_sample() {
    let chosen = WalkForwardPlan {
        embargo: 3,
        ..plan(30, 10, false)
    };
    let found = windows(68, chosen).expect("windows");
    assert_eq!(found.len(), 3);
    for window in found {
        assert_eq!(window.out_of_sample.start, window.in_sample.end + 3);
    }
}

#[test]
fn the_out_of_sample_windows_are_consecutive_and_never_overlap() {
    let found = windows(68, plan(30, 10, false)).expect("windows");
    assert_eq!(found.len(), 3);
    for pair in found.windows(2) {
        assert_eq!(pair[0].out_of_sample.end, pair[1].out_of_sample.start);
    }
}

#[test]
fn a_step_past_the_out_of_sample_leaves_days_between_windows() {
    let chosen = WalkForwardPlan {
        step: 8,
        ..plan(10, 5, false)
    };
    let found = windows(30, chosen).expect("windows");
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].out_of_sample, 10..15);
    assert_eq!(found[1].in_sample, 8..18);
    assert_eq!(found[1].out_of_sample, 18..23);
}

#[test]
fn a_step_inside_the_out_of_sample_would_count_days_twice_and_is_refused() {
    let chosen = WalkForwardPlan {
        step: 4,
        ..plan(10, 5, false)
    };
    assert_eq!(
        windows(30, chosen),
        Err(SplitError::OverlappingWindows {
            step: 4,
            out_of_sample: 5
        })
    );
}

#[test]
fn an_empty_length_is_refused() {
    assert_eq!(windows(30, plan(0, 5, false)), Err(SplitError::EmptyWindow));
    assert_eq!(windows(30, plan(5, 0, false)), Err(SplitError::EmptyWindow));
    let still = WalkForwardPlan {
        step: 0,
        ..plan(10, 5, false)
    };
    assert_eq!(windows(30, still), Err(SplitError::EmptyWindow));
}

#[test]
fn too_few_days_for_one_window_are_refused() {
    let chosen = WalkForwardPlan {
        embargo: 2,
        ..plan(10, 5, false)
    };
    assert_eq!(
        windows(16, chosen),
        Err(SplitError::NoWindow {
            days: 16,
            needed: 17
        })
    );
}
