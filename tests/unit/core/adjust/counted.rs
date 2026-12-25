use super::*;
use crate::results::daily::DayStatus;
use time::macros::date;

const ENTERED: Date = date!(2026 - 10 - 28);
const HELD: Date = date!(2026 - 10 - 29);
const MARKED: Date = date!(2026 - 10 - 30);
const AFTER: Date = date!(2026 - 11 - 02);

fn counted() -> CountedOn {
    let out = |date: Date, counted_on: Option<Date>| LeftOut {
        counted_on,
        ..LeftOut::new(date, DayStatus::NoData, "why")
    };
    CountedOn::of(&[
        out(ENTERED, Some(MARKED)),
        out(HELD, Some(MARKED)),
        out(AFTER, None),
    ])
}

#[test]
fn a_day_counts_on_the_one_the_run_names_and_any_other_on_itself() {
    let counted = counted();
    let of = [ENTERED, HELD, MARKED, AFTER].map(|date| counted.date_of(date));
    assert_eq!(of, [MARKED, MARKED, MARKED, AFTER]);
}

#[test]
fn the_dates_whose_fills_count_are_the_kept_days_and_those_counted_on_one() {
    let dates = |kept: &[Date]| counted().dates_of(&kept.iter().copied().collect());
    let every = BTreeSet::from([ENTERED, HELD, MARKED, AFTER]);
    assert_eq!(dates(&[MARKED, AFTER]), every);
    assert_eq!(dates(&[AFTER]), BTreeSet::from([AFTER]));
    assert_eq!(CountedOn::default().dates_of(&every), every);
}

#[test]
fn a_filter_at_the_entry_reads_the_first_entry_the_day_counts() {
    let day = |date: Date, entered: Option<i64>, vix: i64| DailyRow {
        first_entry_ts: entered,
        vix_entry: entered.map(|_| vix),
        ..DailyRow::left_out(date, DayStatus::Traded, None)
    };
    let days = [day(ENTERED, Some(1), 1_500), day(HELD, Some(2), 1_600)];
    let marked = day(MARKED, Some(3), 1_700);
    let read = counted().entered(&marked, &days);
    assert_eq!(
        (read.first_entry_ts, read.vix_entry),
        (Some(1), Some(1_500))
    );
    assert_eq!((read.date, read.status), (MARKED, DayStatus::Traded));
    let idle = [day(ENTERED, None, 0), day(HELD, None, 0)];
    assert_eq!(*counted().entered(&marked, &idle), marked);
    assert_eq!(*counted().entered(&days[0], &days), days[0]);
}
