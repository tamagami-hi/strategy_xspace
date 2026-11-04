use super::super::fixture::sweep;
use super::super::purge::{HoldingSpan, purged};
use super::*;
use std::collections::BTreeSet;
use time::macros::date;
use time::{Date, Duration};

const PLENTY: usize = 100_000;

fn numbers(values: &serde_json::Value) -> Vec<usize> {
    values
        .as_array()
        .expect("a list")
        .iter()
        .map(|value| value.as_u64().expect("a number") as usize)
        .collect()
}

fn flat(ranges: &[Range<usize>]) -> Vec<usize> {
    ranges.iter().cloned().flatten().collect()
}

fn kept_training(
    days: &[Date],
    groups: &[Range<usize>],
    split: &[usize],
    embargo: usize,
    holding: usize,
) -> Vec<usize> {
    let runs = train_days(groups, split, embargo);
    let last = days.len() - 1;
    let entered = flat(&runs);
    let spans: Vec<HoldingSpan> = entered
        .iter()
        .map(|day| HoldingSpan {
            entry: days[*day],
            exit: days[(day + holding).min(last)],
        })
        .collect();
    let dropped: BTreeSet<usize> = purged(days, &runs, &spans).into_iter().collect();
    entered
        .iter()
        .enumerate()
        .filter(|(place, _)| !dropped.contains(place))
        .map(|(_, day)| *day)
        .collect()
}

#[test]
fn every_case_matches_skfolio_combinatorial_purged_cv() {
    let all = sweep();
    let size = all["cpcv"]["days"].as_u64().expect("days") as usize;
    let days: Vec<Date> = (0..size as i64)
        .map(|place| date!(2026 - 07 - 23) + Duration::days(place))
        .collect();
    for case in all["cpcv"]["cases"].as_array().expect("cases") {
        let number = |key: &str| case[key].as_u64().expect("a number") as usize;
        let (count, tests) = (number("groups"), number("test_groups"));
        let groups = day_groups(size, count).expect("groups");
        let found = splits(count, tests, PLENTY).expect("splits");
        assert_eq!(found.len(), number("splits_count"));
        assert_eq!(path_count(count, tests), number("paths_count") as u128);
        let ids: Vec<Vec<usize>> = case["path_ids"]
            .as_array()
            .expect("path ids")
            .iter()
            .map(numbers)
            .collect();
        assert_eq!(path_ids(&found, count), ids);
        let wanted = case["splits"].as_array().expect("splits");
        for (split, want) in found.iter().zip(wanted) {
            let train = kept_training(&days, &groups, split, number("embargo"), number("holding"));
            assert_eq!(train, numbers(&want["train"]), "{split:?}");
            let test: Vec<Vec<usize>> = want["test"]
                .as_array()
                .expect("test folds")
                .iter()
                .map(numbers)
                .collect();
            let found: Vec<Vec<usize>> = test_days(&groups, split)
                .into_iter()
                .map(|range| range.collect())
                .collect();
            assert_eq!(found, test);
        }
    }
}

#[test]
fn the_days_left_over_go_to_the_last_group() {
    let found = day_groups(68, 6).expect("groups");
    assert_eq!(found[0], 0..11);
    assert_eq!(found[4], 44..55);
    assert_eq!(found[5], 55..68);
}

#[test]
fn even_groups_differ_by_a_session_at_most_and_cover_every_day() {
    let found = even_groups(70, 16).expect("groups");
    let sizes: Vec<usize> = found.iter().map(ExactSizeIterator::len).collect();
    assert_eq!(sizes, [5, 5, 5, 5, 5, 5, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4]);
    assert_eq!(flat(&found), (0..70).collect::<Vec<usize>>());
    assert_eq!(even_groups(68, 4).expect("groups")[3], 51..68);
}

#[test]
fn even_groups_refuse_what_day_groups_refuses() {
    assert_eq!(even_groups(5, 6), day_groups(5, 6));
    assert_eq!(even_groups(5, 0), day_groups(5, 0));
}

#[test]
fn more_groups_than_days_or_fewer_than_two_are_refused() {
    assert_eq!(
        day_groups(5, 6),
        Err(SplitError::GroupsAboveDays { groups: 6, days: 5 })
    );
    assert_eq!(
        splits(1, 1, PLENTY),
        Err(SplitError::UnevenSplit {
            groups: 1,
            test_groups: 1
        })
    );
    assert_eq!(
        splits(4, 0, PLENTY),
        Err(SplitError::UnevenSplit {
            groups: 4,
            test_groups: 0
        })
    );
    assert_eq!(
        splits(4, 4, PLENTY),
        Err(SplitError::UnevenSplit {
            groups: 4,
            test_groups: 4
        })
    );
}

#[test]
fn the_references_counts() {
    assert_eq!(splits(6, 2, PLENTY).map(|found| found.len()), Ok(15));
    assert_eq!(path_count(6, 2), 5);
    assert_eq!(splits(10, 2, PLENTY).map(|found| found.len()), Ok(45));
    assert_eq!(path_count(10, 2), 9);
    assert_eq!(
        symmetric_splits(16, PLENTY).map(|found| found.len()),
        Ok(12_870)
    );
}

#[test]
fn a_symmetric_split_is_every_half_and_each_has_its_mirror() {
    let found = symmetric_splits(4, PLENTY).expect("splits");
    assert_eq!(found.len(), 6);
    assert_eq!(found[0], vec![0, 1]);
    assert_eq!(found[5], vec![2, 3]);
    for split in &found {
        let mirror: TestGroups = (0..4).filter(|group| !split.contains(group)).collect();
        assert!(found.contains(&mirror));
    }
}

#[test]
fn an_odd_group_count_cannot_be_halved() {
    assert_eq!(symmetric_splits(7, PLENTY), Err(SplitError::OddGroups(7)));
}

#[test]
fn too_many_combinations_are_refused_before_any_is_built() {
    assert_eq!(
        symmetric_splits(40, 1_000),
        Err(SplitError::TooManySplits {
            found: 137_846_528_820,
            limit: 1_000
        })
    );
}

#[test]
fn each_path_tests_every_group_once() {
    let found = splits(6, 2, PLENTY).expect("splits");
    let ids = path_ids(&found, 6);
    for path in 0..5 {
        let mut tested: Vec<usize> = found
            .iter()
            .zip(&ids)
            .flat_map(|(split, row)| {
                split
                    .iter()
                    .zip(row)
                    .filter(|(_, id)| **id == path)
                    .map(|(group, _)| *group)
            })
            .collect();
        tested.sort_unstable();
        assert_eq!(tested, vec![0, 1, 2, 3, 4, 5]);
    }
}

#[test]
fn the_embargo_follows_each_test_block_and_only_there() {
    let groups = day_groups(30, 3).expect("groups");
    assert_eq!(train_days(&groups, &[1], 0), vec![0..10, 20..30]);
    assert_eq!(train_days(&groups, &[1], 4), vec![0..10, 24..30]);
}

#[test]
fn neighbouring_training_groups_make_one_run() {
    let groups = day_groups(40, 4).expect("groups");
    assert_eq!(train_days(&groups, &[2], 0), vec![0..20, 30..40]);
}

#[test]
fn neighbouring_test_groups_share_one_embargo() {
    let groups = day_groups(40, 4).expect("groups");
    assert_eq!(train_days(&groups, &[1, 2], 3), vec![0..10, 33..40]);
}

#[test]
fn an_embargo_longer_than_a_group_runs_on_into_the_next() {
    let groups = day_groups(40, 4).expect("groups");
    assert_eq!(train_days(&groups, &[0], 15), vec![25..40]);
    assert_eq!(train_days(&groups, &[0], 45), Vec::<Range<usize>>::new());
}
