use super::*;
use ssp_core::tables::DayKind;
use time::macros::{date, datetime};

fn read(source: &str, day: Date, lots: i32, error: Option<&str>) -> FileRead {
    FileRead {
        source: source.to_string(),
        day,
        file_name: format!("{source}.csv"),
        file_sha256: Some("ab".to_string()),
        read_at: datetime!(2026-12-02 09:00 +05:30),
        lots,
        error: error.map(str::to_string),
    }
}

#[test]
fn every_market_day_from_the_first_read_to_today_is_listed_with_each_source() {
    let files = [
        read("nse", date!(2026 - 11 - 26), 800, None),
        read("nse", date!(2026 - 11 - 27), 0, Some("no FUTSTK row")),
        read("dhan", date!(2026 - 11 - 27), 1100, None),
    ];
    let holidays = [HolidayRow {
        date: date!(2026 - 11 - 30),
        exchange: Exchange::Nse,
        kind: DayKind::Holiday,
    }];
    let days = covered_days(
        &files,
        &[(date!(2026 - 11 - 27), 2)],
        &holidays,
        date!(2026 - 12 - 01),
    );
    let listed: Vec<(Date, bool, bool, i64)> = days
        .iter()
        .map(|day| {
            (
                day.date,
                day.nse.is_some(),
                day.dhan.is_some(),
                day.disagreements,
            )
        })
        .collect();
    assert_eq!(
        listed,
        [
            (date!(2026 - 11 - 26), true, false, 0),
            (date!(2026 - 11 - 27), true, true, 2),
            (date!(2026 - 12 - 01), false, false, 0),
        ]
    );
    let refused = days[1].view();
    assert_eq!(refused["nse"]["error"], "no FUTSTK row");
    assert_eq!(refused["dhan"]["lots"], 1100);
    assert_eq!(refused["market_day"], true);
}

#[test]
fn a_file_read_on_a_day_off_is_listed_as_no_market_day() {
    let files = [read("nse", date!(2026 - 11 - 28), 10, None)];
    let days = covered_days(&files, &[], &[], date!(2026 - 11 - 28));
    assert_eq!(days.len(), 1);
    assert!(!days[0].market_day);
}

#[test]
fn nothing_read_lists_nothing() {
    assert!(covered_days(&[], &[], &[], date!(2026 - 12 - 01)).is_empty());
}

#[test]
fn dhan_stands_on_a_day_its_file_was_read_and_nse_on_a_day_only_nse_s_was() {
    let files = [
        read("nse", date!(2026 - 11 - 26), 800, None),
        read("nse", date!(2026 - 11 - 27), 800, None),
        read("dhan", date!(2026 - 11 - 27), 1100, None),
        read("nse", date!(2026 - 12 - 01), 800, None),
        read("dhan", date!(2026 - 12 - 01), 0, Some("no OPTIDX row")),
        read("nse", date!(2026 - 12 - 02), 0, Some("no FUTSTK row")),
    ];
    let days = covered_days(&files, &[], &[], date!(2026 - 12 - 03));
    let stands: Vec<(Date, Value)> = days
        .iter()
        .map(|day| (day.date, day.view()["stands"].clone()))
        .collect();
    assert_eq!(
        stands,
        [
            (date!(2026 - 11 - 26), Value::from("nse")),
            (date!(2026 - 11 - 27), Value::from("dhan")),
            (date!(2026 - 11 - 30), Value::Null),
            (date!(2026 - 12 - 01), Value::from("nse")),
            (date!(2026 - 12 - 02), Value::Null),
            (date!(2026 - 12 - 03), Value::Null),
        ]
    );
}
