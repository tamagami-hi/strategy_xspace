use super::*;
use time::macros::date;

fn asked(dte: Option<&'static str>, weekday: Option<&'static str>) -> DayAsked<'static> {
    DayAsked {
        dte,
        weekday,
        ..DayAsked::default()
    }
}

#[test]
fn the_day_filters_read_lists_a_month_and_a_range() {
    let mut problems = Vec::new();
    let all = DayAsked {
        dte: Some("0, 1,6"),
        weekday: Some("mon,thu"),
        month: Some("2026-09"),
        date_from: Some("2026-09-01"),
        date_to: Some("2026-09-30"),
    };
    let filter = day_filter(&all, &mut problems);
    assert_eq!(problems, []);
    assert_eq!(
        filter,
        DayFilter {
            dte: Some(vec![0, 1, 6]),
            weekdays: Some(vec![DayOfWeek::Mon, DayOfWeek::Thu]),
            month: Some((2026, Month::September)),
            from: Some(date!(2026 - 09 - 01)),
            to: Some(date!(2026 - 09 - 30)),
        }
    );
    let thursday = date!(2026 - 09 - 03);
    assert!(filter.holds(thursday, Some(1), DayOfWeek::Thu));
    assert!(!filter.holds(thursday, Some(2), DayOfWeek::Thu));
    assert!(!filter.holds(thursday, None, DayOfWeek::Thu));
    assert!(!filter.holds(date!(2026 - 10 - 01), Some(1), DayOfWeek::Thu));
    assert!(DayFilter::default().holds(thursday, None, DayOfWeek::Sun));
    let september = DayFilter {
        month: Some((2026, Month::September)),
        ..DayFilter::default()
    };
    assert!(september.holds(thursday, None, DayOfWeek::Thu));
    assert!(!september.holds(date!(2026 - 10 - 01), None, DayOfWeek::Thu));
    assert!(!september.holds(date!(2025 - 09 - 04), None, DayOfWeek::Thu));
}

#[test]
fn a_bad_filter_names_its_field_and_reads_as_absent() {
    for (dte, weekday, path) in [
        (Some("1,x"), None, "dte"),
        (Some(""), None, "dte"),
        (None, Some("mon,funday"), "weekday"),
    ] {
        let mut problems = Vec::new();
        let filter = day_filter(&asked(dte, weekday), &mut problems);
        assert_eq!(problems.len(), 1, "{path}");
        assert_eq!(problems[0].path, path);
        assert_eq!(filter, DayFilter::default());
    }
    for month in ["2026-13", "2026-00", "2026", "26-x"] {
        let mut problems = Vec::new();
        let asked = DayAsked {
            month: Some(month),
            ..DayAsked::default()
        };
        day_filter(&asked, &mut problems);
        assert_eq!(problems.len(), 1, "{month}");
        assert_eq!(problems[0].path, "month");
    }
}

#[test]
fn a_page_takes_its_limit_from_its_offset_and_points_at_the_next() {
    let mut problems = Vec::new();
    let first = paged(Some(2), None, &mut problems);
    let (items, next) = first.take(vec![1, 2, 3, 4, 5]);
    assert_eq!(items, [1, 2]);
    let cursor = next.unwrap();
    let second = paged(Some(2), Some(&cursor), &mut problems);
    assert_eq!(second.offset, 2);
    let (items, next) = second.take(vec![1, 2, 3, 4]);
    assert_eq!((items, next), (vec![3, 4], None));
    assert_eq!(problems, []);
    assert_eq!(paged(None, None, &mut problems).limit, 50);
    for (limit, cursor, path) in [
        (Some(0), None, "limit"),
        (Some(501), None, "limit"),
        (None, Some("nope"), "cursor"),
    ] {
        let mut problems = Vec::new();
        paged(limit, cursor, &mut problems);
        assert_eq!(problems.len(), 1, "{path}");
        assert_eq!(problems[0].path, path);
    }
}

#[test]
fn trades_sort_by_the_key_asked_then_by_their_number() {
    let mut problems = Vec::new();
    assert_eq!(sort_of(None, None, &mut problems), (SortBy::EntryTs, false));
    assert_eq!(
        sort_of(Some("mfe"), Some("desc"), &mut problems),
        (SortBy::Mfe, true)
    );
    assert_eq!(problems, []);
    sort_of(Some("luck"), Some("sideways"), &mut problems);
    let paths: Vec<&str> = problems
        .iter()
        .map(|problem| problem.path.as_str())
        .collect();
    assert_eq!(paths, ["sort", "order"]);
}
