use super::*;
use crate::whatif::past::tests::made;
use time::macros::date;

fn rows() -> Vec<PastMinute> {
    (0..3).flat_map(|day| made(day).rows().0).collect()
}

#[test]
fn the_days_before_a_day_never_hold_it_nor_a_later_one() {
    let table = PastTable::of(&rows());
    let dates = |before| -> Vec<Date> {
        let days = table.days_before(before);
        days.map(|day| day.date()).collect()
    };
    let every = [
        date!(2023 - 03 - 06),
        date!(2023 - 03 - 07),
        date!(2023 - 03 - 08),
    ];
    assert_eq!(dates(every[0]), []);
    assert_eq!(dates(every[1]), every[..1]);
    assert_eq!(dates(every[2]), every[..2]);
    assert_eq!(dates(date!(2023 - 03 - 09)), every);
}

#[test]
fn a_later_day_changes_nothing_of_what_a_day_is_given() {
    let every = rows();
    let last = every.last().unwrap().date;
    let known: Vec<PastMinute> = every
        .iter()
        .filter(|row| row.date < last)
        .cloned()
        .collect();
    let told = |rows: &[PastMinute]| {
        let table = PastTable::of(rows);
        let days = table.days_before(last);
        let told: Vec<String> = days
            .flat_map(|day| {
                day.minutes().map(move |minute| {
                    let (spot, vix) = (day.spot_paise(minute), day.vix_x100(minute));
                    format!(
                        "{spot:?} {vix:?} {:?} {:?}",
                        day.smile(minute),
                        day.gap(minute)
                    )
                })
            })
            .collect();
        told
    };
    assert_eq!(told(&every), told(&known));
    assert_eq!(told(&known).len(), 2 * 376);
}

#[test]
fn a_minute_gives_back_what_its_row_holds_and_nothing_where_it_holds_nothing() {
    let mut rows = rows();
    rows[100].spot_paise = None;
    rows[101].vix_x100 = None;
    rows[60].smile = rows[60].smile.map(|smile| Smile {
        bend: None,
        ..smile
    });
    rows[65].smile = None;
    rows[65].gap = None;
    let table = PastTable::of(&rows);
    let near = |held: Option<f64>, row: Option<f64>| match (held, row) {
        (Some(held), Some(row)) => (held - row).abs() <= row.abs() * 1e-7,
        (None, None) => true,
        _ => false,
    };
    let mut days = table.days_before(Date::MAX);
    for day in rows.chunk_by(|a, b| a.date == b.date) {
        let held = days.next().unwrap();
        assert_eq!((held.date(), held.expiry()), (day[0].date, day[0].expiry));
        assert_eq!(held.days_left(), day[0].days_left);
        assert_eq!(held.minutes(), 555..931);
        for row in day {
            let exact = |value: Option<i64>| value.map(|value| value as f64);
            assert_eq!(held.spot_paise(row.minute), exact(row.spot_paise));
            assert_eq!(held.vix_x100(row.minute), exact(row.vix_x100));
            let of = |read: fn(Smile) -> Option<f64>| {
                near(
                    held.smile(row.minute).and_then(read),
                    row.smile.and_then(read),
                )
            };
            assert!(of(|smile| Some(smile.height_left)), "{row:?}");
            assert!(
                of(|smile| Some(smile.tilt)) && of(|smile| smile.bend),
                "{row:?}"
            );
            assert!(near(held.gap(row.minute), row.gap), "{row:?}");
        }
        for beyond in [554, 931] {
            assert_eq!(held.spot_paise(beyond), None);
            assert_eq!((held.smile(beyond), held.gap(beyond)), (None, None));
        }
    }
    assert!(days.next().is_none());
}

#[test]
fn eight_years_of_days_take_less_memory_than_the_budget_of_a_table() {
    let rows = rows();
    let a_day = PastTable::of(&rows).bytes() / 3;
    assert!(a_day * 2_000 < 15_000_000, "{a_day}");
}

#[test]
fn a_day_names_the_one_before_it_and_its_own_last_india_vix() {
    let mut rows = rows();
    let last = rows.len() - 1;
    let known = rows[last - 1].vix_x100.unwrap();
    rows[last].vix_x100 = None;
    let table = PastTable::of(&rows);
    let days: Vec<DayThen<'_>> = table.days_before(date!(2023 - 03 - 09)).collect();
    assert!(days[0].day_before().is_none());
    let before = days[2].day_before().map(|day| day.date());
    assert_eq!(before, Some(days[1].date()));
    assert_eq!(days[2].last_vix_x100(), Some(known as f64));
}
