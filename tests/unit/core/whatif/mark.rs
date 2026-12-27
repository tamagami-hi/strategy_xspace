use super::*;

fn stands(days: usize, share: impl Fn(usize) -> f64) -> Vec<Stands> {
    let of = 2_000;
    let each = (0..days).map(|day| Stands {
        under: (share(day) * (of + 1) as f64) as usize,
        alike: 0,
        of,
    });
    each.collect()
}

fn named(all: bool) -> Named<'static> {
    Named {
        what: "close",
        group: "some_days",
        all,
    }
}

fn even(days: usize) -> Vec<Stands> {
    stands(days, |day| (day as f64 + 0.5) / days as f64)
}

#[test]
fn days_spread_evenly_hold_both_ranges_and_both_edges() {
    let days = even(1_400);
    let ranges = ranges(["B1", "B2"], named(true), &days);
    let found: Vec<_> = ranges.iter().map(|mark| (mark.mark, mark.found)).collect();
    assert_eq!(found, [("B1", 1_260.0), ("B2", 700.0)]);
    assert_eq!(ranges[0].band, [1_190.0, 1_330.0]);
    assert!(ranges.iter().all(|mark| mark.passes && mark.word.is_none()));
    let edges = edges("B3", named(true), &days);
    let found = edges
        .iter()
        .map(|mark| (mark.what.as_str(), mark.found, mark.passes));
    let expected = [
        ("below at close", 14.0, true),
        ("above at close", 14.0, true),
    ];
    assert_eq!(found.collect::<Vec<_>>(), expected);
}

#[test]
fn a_group_of_few_days_says_so_and_its_half_is_not_asked() {
    let ranges = ranges(["B1", "B2"], named(false), &even(100));
    assert_eq!(ranges.len(), 1);
    assert_eq!(
        (ranges[0].word, ranges[0].band),
        (Some("few_days"), [84.0, 95.0])
    );
    let many = ranges_of(400);
    assert_eq!((many.len(), many[0].word), (2, None));
    assert!(super::ranges(["B1", "B2"], named(true), &[]).is_empty());
    assert!(edges("B3", named(true), &[]).is_empty());
}

fn ranges_of(days: usize) -> Vec<Mark> {
    ranges(["B1", "B2"], named(false), &even(days))
}

#[test]
fn an_edge_is_judged_by_its_own_side_and_named_to_watch_before_it_fails() {
    let low = |outside: usize| {
        let days = stands(1_410, |day| if day < outside { 0.0 } else { 0.5 });
        edges("B3", named(true), &days).swap_remove(0)
    };
    for outside in [4, 25, 28] {
        let mark = low(outside);
        assert!(mark.passes && mark.is_to_watch(), "{outside}");
    }
    for outside in [5, 14, 24] {
        let mark = low(outside);
        assert!(mark.passes && mark.word.is_none(), "{outside}");
    }
    for outside in [3, 29] {
        let mark = low(outside);
        assert!(!mark.passes && mark.word.is_none(), "{outside}");
    }
    let told = low(25).json();
    assert_eq!(told["band"], json!([4.0, 28.0]));
    assert_eq!(told["narrower_band"], json!([5.0, 24.0]));
}
