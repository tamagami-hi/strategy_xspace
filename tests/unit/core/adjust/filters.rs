use super::*;
use crate::adjust::support::gap;
use crate::results::settings::DayOfWeek;
use std::collections::BTreeMap;
use time::macros::date;

fn day(dte: Option<i16>, vix_open: Option<i64>, vix_entry: Option<i64>, entered: bool) -> DailyRow {
    let mut row = gap(date!(2026 - 10 - 29));
    row.status = if entered {
        DayStatus::Traded
    } else {
        DayStatus::NoTrade
    };
    row.dte_nearest = dte;
    row.vix_open = vix_open;
    row.vix_entry = vix_entry;
    row.first_entry_ts = entered.then_some(1);
    row
}

fn vix(op: VixOp, value: i64, at: VixAt) -> Settings {
    Settings {
        vix: Some(VixFilter {
            op,
            value_x100: value,
            at,
            origin: None,
        }),
        ..Settings::default()
    }
}

#[test]
fn day_start_filters_remove_a_day_whether_or_not_it_traded() {
    let dte = Settings {
        dte: Some(vec![0, 1, 2]),
        ..Settings::default()
    };
    assert_eq!(removed_by(&dte, &day(Some(1), None, None, true)), None);
    assert_eq!(removed_by(&dte, &day(Some(5), None, None, true)), Some(DTE));
    assert_eq!(
        removed_by(&dte, &day(Some(5), None, None, false)),
        Some(DTE)
    );
    assert_eq!(removed_by(&dte, &day(None, None, None, true)), Some(DTE));
    let weekdays = Settings {
        weekdays: Some(vec![DayOfWeek::Mon, DayOfWeek::Tue]),
        ..Settings::default()
    };
    assert_eq!(
        removed_by(&weekdays, &day(Some(1), None, None, true)),
        Some(WEEKDAYS)
    );
    let excluded = Settings {
        excluded_dates: Some(vec![date!(2026 - 10 - 29)]),
        dte: Some(vec![9]),
        ..Settings::default()
    };
    assert_eq!(
        removed_by(&excluded, &day(Some(1), None, None, true)),
        Some(EXCLUDED_DATES)
    );
}

#[test]
fn vix_keeps_a_day_strictly_above_or_below_and_never_one_at_the_value_or_unknown() {
    let above = vix(VixOp::Above, 1_500, VixAt::DayOpen);
    assert_eq!(
        removed_by(&above, &day(None, Some(1_501), None, true)),
        None
    );
    assert_eq!(
        removed_by(&above, &day(None, Some(1_500), None, true)),
        Some(VIX)
    );
    assert_eq!(removed_by(&above, &day(None, None, None, false)), Some(VIX));
    let below = vix(VixOp::Below, 1_500, VixAt::DayOpen);
    assert_eq!(
        removed_by(&below, &day(None, Some(1_499), None, true)),
        None
    );
    assert_eq!(
        removed_by(&below, &day(None, Some(1_501), None, true)),
        Some(VIX)
    );
}

#[test]
fn an_entry_time_filter_judges_a_day_with_an_entry_and_leaves_a_day_without_one() {
    let at_entry = vix(VixOp::Above, 1_500, VixAt::Entry);
    assert_eq!(
        removed_by(&at_entry, &day(None, Some(9_999), Some(1_400), true)),
        Some(VIX)
    );
    assert_eq!(
        removed_by(&at_entry, &day(None, Some(9_999), Some(1_600), true)),
        None
    );
    assert_eq!(removed_by(&at_entry, &day(None, None, None, false)), None);
    let regimes = Settings {
        regimes: Some(BTreeMap::from([(
            "vix_bucket".to_string(),
            vec!["low".to_string()],
        )])),
        ..Settings::default()
    };
    let mut labelled = day(None, None, None, true);
    assert_eq!(removed_by(&regimes, &labelled), Some(REGIMES));
    labelled
        .regime_labels
        .insert("vix_bucket".to_string(), "low".to_string());
    assert_eq!(removed_by(&regimes, &labelled), None);
    assert_eq!(removed_by(&regimes, &day(None, None, None, false)), None);
}

#[test]
fn a_gap_is_never_removed_and_never_kept() {
    let dte = Settings {
        dte: Some(vec![0]),
        ..Settings::default()
    };
    let missing = gap(date!(2026 - 10 - 30));
    assert_eq!(removed_by(&dte, &missing), None);
    assert!(!kept(missing.status, None));
    assert!(kept(DayStatus::NoTrade, None));
    assert!(!kept(DayStatus::Traded, Some(DTE)));
}
