use super::*;
use crate::whatif::seen::tests::Made;
use std::collections::BTreeSet;

const DAYS: usize = 420;

pub(crate) fn days(
    count: usize,
    real: impl Fn(usize, f64) -> (f64, f64),
    path: impl Fn(&mut Made) -> f64 + Copy,
) -> Vec<Seen> {
    let mut made = Made::new();
    let mut of = |day: usize| {
        let paths = made.paths(path);
        let lively = made.liveliness();
        let (down, up) = real(day, lively);
        let way = made.way(down, up);
        let third = Some(day % 3);
        Seen {
            third,
            days_left: day % 5,
            ..made.seen(&paths, way)
        }
    };
    (0..count).map(&mut of).collect()
}

fn failed(marks: &[Mark], mark: &str) -> Vec<String> {
    let of = marks
        .iter()
        .filter(|held| held.mark == mark && held.group == "all_days");
    let of = of.filter(|held| !held.passes && held.word != Some("shown"));
    of.map(|held| held.what.clone()).collect()
}

const EVERY: [&str; 9] = ["B1", "B2", "B3", "B4", "B5", "B6", "B7", "B8", "B10"];

#[test]
fn days_drawn_as_the_paths_are_pass_every_mark_and_wilder_ones_fail_at_both_edges() {
    let right = marks(&days(DAYS, |_, lively| (lively, lively), Made::liveliness));
    for mark in EVERY {
        assert_eq!(failed(&right, mark), [] as [String; 0], "{mark}");
    }
    let asked = gate(&right);
    let between = right.iter().filter(|mark| mark.is_to_watch());
    let between = between.filter(|mark| mark.group == ALL_DAYS);
    assert_eq!(asked.watched.len(), between.count());
    let by_luck = |mark: &&Mark| mark.narrower.is_some();
    let named = right.iter().filter(by_luck).map(|mark| mark.mark);
    let named: Vec<&str> = named.collect::<BTreeSet<&str>>().into_iter().collect();
    assert_eq!(named, ["B10", "B3", "B4", "B6", "B7"]);
    let earlier = (1..=9).map(|half| format!("B8 {}", clock_of(half)));
    let mut missing: Vec<String> = earlier.collect();
    missing.push(format!("B9 {PINNED}"));
    assert_eq!((asked.missing, asked.failed), (missing, vec![]));
    assert!(!asked.passes && groups_without_a_day(&[]).len() == 7);
    let few = right
        .iter()
        .find(|mark| mark.group == "expiry_day")
        .unwrap();
    assert_eq!((few.days, few.word), (84, Some("few_days")));
    let wilder = marks(&days(
        DAYS,
        |_, lively| (1.6 * lively, 1.6 * lively),
        Made::liveliness,
    ));
    assert_eq!(failed(&wilder, "B1"), ["60_minutes", "close"]);
    let edges = failed(&wilder, "B3");
    for side in ["below at close", "above at close"] {
        assert!(edges.contains(&side.to_string()), "{edges:?}");
    }
    assert!(gate(&wilder).failed.contains(&"B1 close".to_string()));
}

#[test]
fn wilder_falls_alone_fail_the_lower_edge_alone() {
    let made = marks(&days(
        DAYS,
        |_, lively| (1.5 * lively, lively),
        Made::liveliness,
    ));
    let edges = failed(&made, "B3");
    assert!(edges.contains(&"below at close".to_string()), "{edges:?}");
    assert!(
        edges.iter().all(|edge| edge.starts_with("below")),
        "{edges:?}"
    );
}

#[test]
fn paths_of_middling_size_fail_the_whole_days_and_too_wide_ones_are_not_sharp() {
    let middling = marks(&days(DAYS, |_, lively| (lively, lively), |_| 1.06));
    let failed_days = failed(&middling, "B6");
    for side in ["size below", "size above"] {
        assert!(failed_days.contains(&side.to_string()), "{failed_days:?}");
    }
    let wide = marks(&days(
        DAYS,
        |_, lively| (lively, lively),
        |made| 5.0 * made.liveliness(),
    ));
    assert!(!failed(&wide, "B5").is_empty());
}

#[test]
fn misses_in_a_row_fail_where_the_same_misses_spread_do_not() {
    let mut seen = days(DAYS, |_, lively| (lively, lively), Made::liveliness);
    let outside = |day: &Seen| !day.ends[2].unwrap().stands.is_within(FIVE_IN_100);
    assert!(failed(&marks(&seen), "B7").is_empty());
    seen.sort_by_key(|day| !outside(day));
    let sorted = marks(&seen);
    assert!(failed(&sorted, "B7").contains(&"close".to_string()));
    assert!(failed(&sorted, "B1").is_empty());
    let mut spread: Vec<Seen> = Vec::new();
    let (missed, held): (Vec<_>, Vec<_>) = seen.iter().cloned().partition(outside);
    let between = held.len() / (missed.len() + 1);
    let mut held = held.into_iter();
    for day in missed {
        spread.extend(held.by_ref().take(between));
        spread.push(day);
    }
    spread.extend(held);
    let spread = marks(&spread);
    let close = |marks: &[Mark]| {
        let held = marks
            .iter()
            .find(|mark| (mark.mark, &*mark.what) == ("B7", "close"));
        held.map(|mark| (mark.found, mark.band[0], mark.passes))
            .unwrap()
    };
    assert_eq!(close(&spread), (0.0, 0.0, true));
}
