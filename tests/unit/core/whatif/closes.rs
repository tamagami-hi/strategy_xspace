use super::*;
use crate::whatif::judging::VARIANTS;
use crate::whatif::ranges::tests::days;
use crate::whatif::seen::tests::Made;
use time::Date;
use time::macros::date;

#[test]
fn the_levels_and_what_lies_beyond_them_are_those_of_a_count_by_hand() {
    let moved: Vec<f64> = (0..200).map(|path| f64::from(path * 7 % 200)).collect();
    let moved: Vec<f64> = moved.iter().map(|rank| (rank - 60.0) / 1e4).collect();
    let taken: Vec<u32> = (0..200).map(|path| path * 7 % 200 / 4).collect();
    let found = Closes::of(25_000.0, &moved, &taken);
    let level = |rank: f64| (rank - 60.0) / 1e4;
    let by_hand = [1.0, 9.0, 19.0, 49.0, 99.0, 150.0, 180.0, 190.0, 198.0].map(level);
    assert_eq!(found.levels, by_hand);
    assert!((found.mean - level(99.5)).abs() < 1e-12);
    assert!((found.beyond[0] - level(4.5)).abs() < 1e-12);
    assert!((found.beyond[1] - level(194.5)).abs() < 1e-12);
    assert_eq!((found.below_the_start, found.index), (0.3, 25_000.0));
    assert_eq!(found.days_beyond, [3, 3]);
    let without = Closes::of(25_000.0, &moved, &[]);
    assert_eq!((without.days_beyond, without.levels), ([0; 2], by_hand));
}

#[test]
fn the_file_has_a_line_for_every_day_and_start_in_their_order() {
    let on = [
        date!(2021 - 03 - 02),
        date!(2021 - 03 - 01),
        date!(2021 - 03 - 02),
    ];
    let starts = [60, 30, 30];
    let seen = days(3, |_, lively| (lively, lively), Made::liveliness);
    let day = |((date, start), seen): ((Date, usize), Seen)| Answered {
        date,
        form: VARIANTS[0],
        start,
        found: Ok(Parts {
            seen: Some(Seen {
                date,
                start,
                ..seen
            }),
            ..Parts::default()
        }),
    };
    let mut found: Vec<Answered<Parts>> = on
        .into_iter()
        .zip(starts)
        .zip(seen.clone())
        .map(day)
        .collect();
    found.push(Answered {
        found: Err("no evening".to_string()),
        ..found[0].clone()
    });
    let file = closes_csv(&found).unwrap();
    let lines: Vec<Vec<&str>> = file.lines().map(|line| line.split(',').collect()).collect();
    let order: Vec<[&str; 2]> = lines[1..].iter().map(|line| [line[0], line[1]]).collect();
    let by_hand = [
        ["2021-03-01", "09:45"],
        ["2021-03-02", "09:45"],
        ["2021-03-02", "10:15"],
    ];
    assert_eq!(order, by_hand);
    assert!(lines.iter().all(|line| line.len() == lines[0].len()));
    let at = |name: &str| lines[0].iter().position(|named| *named == name).unwrap();
    let last = &lines[3];
    let near = |name: &str, value: f64| {
        let told: f64 = last[at(name)].parse().unwrap();
        assert!((told - value).abs() < 6e-7, "{name}: {told} for {value}");
    };
    let end = seen[0].ends[2].unwrap();
    near("real", end.real);
    near("usual", end.usual);
    near("p1", seen[0].closes.levels[0]);
    near("p99", seen[0].closes.levels[8]);
    near("beyond_upper_5", seen[0].closes.beyond[1]);
    assert_eq!((last[at("minutes")], last[at("halted")]), ("75", "false"));
    assert_eq!(last[at("index")], "25000.00");
    assert!(closes_csv(&found[3..]).is_none());
}
