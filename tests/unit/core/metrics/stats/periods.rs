use super::super::drawdowns::DayPnl;
use super::super::fixture::{days, expected, iso};
use super::*;
use serde_json::Value;

fn totals(rows: &Value) -> BTreeMap<(i32, u8), i128> {
    rows.as_array()
        .expect("rows")
        .iter()
        .map(|row| {
            let part = |at: usize| row[at].as_i64().expect("a whole number");
            ((part(0) as i32, part(1) as u8), i128::from(part(2)))
        })
        .collect()
}

#[test]
fn months_and_weeks_match_pandas() {
    let all = expected();
    assert_eq!(month_totals(&days()), totals(&all["days"]["months"]));
    assert_eq!(iso_week_totals(&days()), totals(&all["days"]["weeks"]));
}

#[test]
fn a_new_year_can_stay_in_the_old_iso_week() {
    let days = [
        DayPnl {
            date: iso("2026-12-31"),
            net: 5,
        },
        DayPnl {
            date: iso("2027-01-01"),
            net: 7,
        },
    ];
    let months = month_totals(&days);
    assert_eq!(months.get(&(2026, 12)), Some(&5));
    assert_eq!(months.get(&(2027, 1)), Some(&7));
    assert_eq!(iso_week_totals(&days).get(&(2026, 53)), Some(&12));
}
