use super::*;
use crate::whatif::mark::Mark;

fn table(name: &'static str, passes: [bool; 2]) -> Vec<Mark> {
    let mark = |passes: bool| {
        let found = if passes { 1.0 } else { 9.0 };
        Mark::of((name, "a", ALL_DAYS), 300, (found, [0.0, 2.0]))
    };
    passes.map(mark).to_vec()
}

fn misses(level: f64, uneven: f64) -> Vec<f64> {
    let of = |day: usize| level * (1.0 + uneven * [1.0, -1.0, 0.5, -0.5][day % 4]);
    (0..600).map(of).collect()
}

fn found(new: (&[f64], &[Mark], bool), beside: (&[f64], &[Mark])) -> Force {
    let of = |(misses, marks, edges_hold)| Held {
        misses,
        marks,
        edges_hold,
    };
    Force::of(&of(new), &of((beside.0, beside.1, true))).unwrap()
}

#[test]
fn a_force_is_taken_that_lowers_the_miss_by_a_hundredth_in_nine_redraws_of_ten() {
    let (before, none) = (misses(1.0, 0.0), Vec::new());
    let of =
        |level: f64, uneven: f64| found((&misses(level, uneven), &none, true), (&before, &none));
    let clear = of(0.98, 0.05);
    assert!(clear.passes && clear.lowers_in > 0.99, "{clear:?}");
    assert!((clear.changes_by + 0.02).abs() < 1e-9);
    let [low, high] = clear.range;
    assert!(low < -0.02 && -0.02 < high && high < -0.01, "{clear:?}");
    let slight = of(0.988, 0.05);
    assert!(!slight.passes && slight.lowers_in > 0.5, "{slight:?}");
    let none = found((&misses(0.98, 0.0), &none, false), (&before, &none));
    assert!(!none.passes, "an edge does not hold");
}

#[test]
fn a_force_that_mends_a_table_is_taken_where_it_makes_the_miss_no_worse() {
    let before = misses(1.0, 0.0);
    let (whole, broken) = (table("B6", [true, true]), table("B6", [true, false]));
    let of = |level: f64, new: &[Mark], old: &[Mark]| {
        found((&misses(level, 0.02), new, true), (&before, old))
    };
    let mended = of(1.001, &whole, &broken);
    assert_eq!((mended.passes, &mended.mends[..]), (true, &["B6"][..]));
    assert!(
        !of(1.02, &whole, &broken).passes,
        "it misses by 2 in 100 more"
    );
    for (new, old) in [(&whole, &whole), (&broken, &broken), (&broken, &whole)] {
        let found = of(1.001, new, old);
        assert_eq!((found.passes, found.mends.len()), (false, 0));
    }
}

#[test]
fn a_mark_without_a_day_or_of_one_group_neither_mends_nor_breaks_a_table() {
    let before = misses(1.0, 0.0);
    let mut new = table("hour_after", [true, true]);
    new.push(Mark::of(
        ("hour_after", "at a join", ALL_DAYS),
        0,
        (f64::NAN, [0.0, 1.0]),
    ));
    new.push(Mark::of(("hour_after", "a", "calm"), 90, (9.0, [0.0, 1.0])));
    let old = table("hour_after", [false, true]);
    let found = found((&before, &new, true), (&before, &old));
    assert_eq!(
        (found.passes, &found.mends[..]),
        (true, &["hour_after"][..])
    );
    let said = found.said(["whole_day", "plain_60"]);
    let expected =
        "whole_day beside plain_60: the miss +0.00% (+0.00 to +0.00), mends hour_after: taken.";
    assert_eq!(said, expected);
}
