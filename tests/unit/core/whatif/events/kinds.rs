use super::*;
use crate::archive::layout::parse_date;
use crate::whatif::events::went::tests::{Made, days, table};
use time::Weekday;
use time::macros::date;

const AS_ENTERED: &str = include_str!("entered.txt");
const NO_HOUR: [Date; 2] = [date!(2022 - 06 - 08), date!(2027 - 02 - 05)];

fn entered(words: &str) -> Entered {
    Entered::of(date!(2022 - 02 - 10), "policy", words).unwrap()
}

#[test]
fn a_minute_is_the_one_clock_time_in_the_row_s_words() {
    let minute = |words: &str| entered(words).minute();
    assert_eq!(minute("a decision, 10:00"), Some(600));
    assert_eq!(
        minute("a decision (put off from 9 February), 14:05"),
        Some(845)
    );
    assert_eq!(minute("10:00, and once more 10:00"), Some(600));
    for words in [
        "a decision",
        "a decision, 2021-22",
        "10:00 or 11:00",
        "at 24:00",
        "at 10:60",
        "at 10:00:30",
        "at 9:30",
        "",
    ] {
        assert_eq!(minute(words), None, "{words}");
    }
}

#[test]
fn every_policy_and_budget_day_as_entered_has_its_minute_but_two() {
    let rows = AS_ENTERED.lines().map(|line| {
        let mut parts = line.splitn(3, '|');
        let mut next = || parts.next().unwrap();
        let date = parse_date(next()).unwrap();
        Entered::of(date, next(), next()).unwrap()
    });
    let rows: Vec<Entered> = rows.collect();
    assert_eq!(rows.len(), 70);
    let without = rows.iter().filter(|row| row.minute().is_none());
    assert_eq!(without.map(|row| row.date).collect::<Vec<_>>(), NO_HOUR);
    for row in rows.iter().filter(|row| row.kind == Kind::Budget) {
        assert_eq!(row.minute(), Some(11 * 60), "{}", row.date);
    }
    let on = |date: Date| rows.iter().find(|row| row.date == date).unwrap().minute();
    assert_eq!(on(date!(2018 - 12 - 05)), Some(14 * 60 + 30));
    assert_eq!(on(date!(2020 - 02 - 06)), Some(11 * 60 + 45));
    assert_eq!(on(date!(2020 - 08 - 06)), Some(12 * 60));
    assert_eq!(on(date!(2022 - 05 - 04)), Some(14 * 60));
}

#[test]
fn only_the_three_kinds_the_admin_enters_are_read() {
    let of = |kind: &str| Entered::of(date!(2022 - 02 - 10), kind, "").map(|event| event.kind);
    assert_eq!(of("budget"), Some(Kind::Budget));
    assert_eq!(of("election"), Some(Kind::Election));
    assert_eq!((of("results"), of("other"), of("halt")), (None, None, None));
}

#[test]
fn an_expiry_day_tells_its_last_half_hour_only_where_the_settlement_is_a_mean() {
    let of = |date: Date, now: u16| on_an_expiry((Index::Nifty, date), now);
    let (month, hour) = (
        (Kind::MonthlyExpiry, 15 * 60),
        (Kind::LastHourOfExpiry, 14 * 60 + 30),
    );
    let monthly = date!(2026 - 12 - 29);
    assert_eq!(of(monthly, 600), [month]);
    assert_eq!(of(monthly, 870), [month, hour]);
    assert_eq!(of(monthly, 900), [(Kind::LastHalfHourOfExpiry, 900)]);
    let by_the_auction = date!(2026 - 08 - 25);
    assert_eq!(is_monthly(Index::Nifty, by_the_auction), Some(true));
    assert_eq!(of(by_the_auction, 600), []);
    assert_eq!(of(by_the_auction, 900), [hour]);
}

#[test]
fn a_weekly_expiry_moved_back_over_the_month_s_end_is_no_monthly_one() {
    let of = |date: Date| on_an_expiry((Index::Nifty, date), 600);
    assert_eq!(of(date!(2025 - 04 - 24)), [(Kind::MonthlyExpiry, 900)]);
    assert_eq!(of(date!(2025 - 04 - 30)), []);
}

#[test]
fn what_nobody_had_planned_is_told_from_its_own_minute_on() {
    let unplanned = "RBI policy decision (outside the schedule), 14:00";
    assert!(!is_told_by(839, unplanned) && is_told_by(840, unplanned));
    assert!(!is_told_by(930, "a decision outside the schedule"));
    let by_hand = "Announced on the Day, 10:00";
    assert!(!is_told_by(599, by_hand) && is_told_by(600, by_hand));
    for words in [
        "a decision, 14:00",
        "a decision (brought forward), 10:00",
        "",
    ] {
        assert!(is_told_by(556, words), "{words}");
    }
    let kept_back = AS_ENTERED.lines().filter(|row| !is_told_by(556, row));
    let kept_back: Vec<&str> = kept_back.map(|row| &row[..10]).collect();
    assert_eq!(kept_back, ["2020-03-27", "2020-05-22", "2022-05-04"]);
}

#[test]
fn a_night_is_held_against_the_nights_of_its_own_sort() {
    let dates = crate::whatif::made::weekdays(date!(2022 - 01 - 03), 56);
    let made = dates.iter().map(|date| -> Made {
        let opened = match date.weekday() {
            Weekday::Monday => 102.0,
            _ => 101.0,
        };
        (*date, vec![Some(opened), Some(100.0)], |_| 10.0)
    });
    let table = table(&made.collect::<Vec<Made>>());
    let days = days(&table);
    let nights = Nights::of(&days);
    let night = |kind, percent| Night {
        kind,
        percent,
        vix: 20.0,
    };
    let near = |found: Option<f64>, expected: f64| {
        let found = found.unwrap();
        assert!((found - expected).abs() < 1e-4, "{found} for {expected}");
    };
    near(nights.times(&night(NightKind::Ordinary, -3.0)), 1.5);
    near(nights.times(&night(NightKind::Weekend, 3.0)), 0.75);
    assert_eq!(nights.times(&night(NightKind::Holiday, 9.0)), None);
    let few = Nights::of(&days[..11]);
    assert!(few.times(&night(NightKind::Ordinary, 1.0)).is_none());
}
