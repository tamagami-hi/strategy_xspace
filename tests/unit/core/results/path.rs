use super::*;
use crate::results::table::{read_table, write_table};
use time::macros::date;

const DAY: Date = date!(2026 - 10 - 29);
const NEXT: Date = date!(2026 - 10 - 30);
const OPEN: i64 = 1_793_158_200_000;

fn walked(seconds: &[(Date, i64, bool)]) -> Vec<Stretch> {
    let mut path = SecondPath::default();
    for (index, (date, equity, filled)) in seconds.iter().enumerate() {
        path.push(*date, OPEN + index as i64 * 1_000, *equity, *filled);
    }
    path.finish()
}

#[test]
fn a_low_between_two_kept_minutes_stays_on_the_path() {
    let stretches = walked(&[
        (DAY, 100, false),
        (DAY, 40, false),
        (DAY, 80, false),
        (DAY, 90, false),
    ]);
    assert_eq!(
        stretches,
        [Stretch {
            date: DAY,
            from_ts: OPEN,
            seconds: 4,
            low: 40,
            high: 100,
            fall: 60,
            last: 90,
        }]
    );
}

#[test]
fn a_fall_runs_from_a_high_to_a_later_low_and_never_backwards() {
    let stretches = walked(&[(DAY, 40, false), (DAY, 100, false), (DAY, 70, false)]);
    assert_eq!(
        (stretches[0].low, stretches[0].high, stretches[0].fall),
        (40, 100, 30)
    );
}

#[test]
fn a_fill_starts_a_stretch_at_its_own_second() {
    let stretches = walked(&[
        (DAY, 100, false),
        (DAY, 60, false),
        (DAY, 90, true),
        (DAY, 95, false),
    ]);
    let shape: Vec<_> = stretches
        .iter()
        .map(|stretch| (stretch.from_ts, stretch.seconds, stretch.last))
        .collect();
    assert_eq!(shape, [(OPEN, 2, 60), (OPEN + 2_000, 2, 95)]);
}

#[test]
fn a_new_day_starts_a_stretch_and_a_day_s_first_second_may_be_a_fill() {
    let stretches = walked(&[(DAY, 100, false), (NEXT, 60, true), (NEXT, 70, false)]);
    let shape: Vec<_> = stretches
        .iter()
        .map(|stretch| (stretch.date, stretch.seconds))
        .collect();
    assert_eq!(shape, [(DAY, 1), (NEXT, 2)]);
}

#[test]
fn no_second_is_no_stretch() {
    assert_eq!(SecondPath::default().finish(), []);
}

#[test]
fn the_file_reads_back_the_rows_it_wrote() {
    let rows = walked(&[(DAY, 100, false), (DAY, -40, true), (NEXT, 80, false)]);
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(PATH_FILE);
    write_table(&path, &rows).unwrap();
    assert_eq!(read_table::<Stretch>(&path).unwrap(), rows);
}
