use super::files::{RateFiles, read};
use super::plan::{Disagreement, Seen, plan};
use crate::tables::RiskFreeRateRow;
use std::path::Path;
use time::Date;
use time::macros::date;

fn files(case: &str) -> RateFiles {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/rates")
        .join(case);
    read(&dir).unwrap().files
}

fn rows(given: &[(i64, Date, i64)]) -> Vec<RiskFreeRateRow> {
    given
        .iter()
        .map(|&(id, effective_from, rate_ppb)| RiskFreeRateRow {
            id,
            effective_from,
            rate_ppb,
        })
        .collect()
}

const R525: i64 = 52_500_000;
const R550: i64 = 55_000_000;
const R575: i64 = 57_500_000;
const R600: i64 = 60_000_000;
const CUT: Date = date!(2025 - 12 - 05);
const RAISE: Date = date!(2026 - 10 - 07);

fn entered(rows: &mut Vec<RiskFreeRateRow>, files: &RateFiles) {
    let planned = plan(rows, files);
    for change in planned.enter {
        let id = rows.len() as i64 + 1;
        let effective_from = change.effective_from.unwrap();
        rows.push(RiskFreeRateRow {
            id,
            effective_from,
            rate_ppb: change.rate_ppb,
        });
    }
}

#[test]
fn a_change_a_row_matches_agrees_and_so_does_every_week() {
    let table = rows(&[(1, CUT, R525), (2, RAISE, R550)]);
    let planned = plan(&table, &files("agree"));
    assert!(planned.enter.is_empty());
    assert_eq!(planned.agree.len(), 1);
    assert_eq!(
        (planned.agree[0].effective_from, planned.agree[0].row_id),
        (RAISE, 2)
    );
    assert!(
        planned.disagreements.is_empty(),
        "{:?}",
        planned.disagreements
    );
    assert!(planned.undated.is_empty());
}

#[test]
fn a_change_after_the_latest_row_is_entered() {
    let table = rows(&[(1, CUT, R525)]);
    let planned = plan(&table, &files("forward"));
    assert_eq!(planned.enter.len(), 1);
    assert_eq!(planned.enter[0].effective_from, Some(RAISE));
    assert_eq!(planned.enter[0].rate_ppb, R550);
    assert!(
        planned.disagreements.is_empty(),
        "{:?}",
        planned.disagreements
    );
}

#[test]
fn a_change_before_the_latest_row_is_not_entered_and_said() {
    let table = rows(&[(1, CUT, R525), (2, date!(2026 - 12 - 04), R600)]);
    let planned = plan(&table, &files("history"));
    assert!(planned.enter.is_empty());
    assert!(planned.disagreements.contains(&Disagreement::NotEntered {
        effective_from: RAISE,
        rbi_ppb: R550,
    }));
    let late = planned.disagreements.iter().find(|found| {
        matches!(found, Disagreement::Observed { week_ended, .. } if *week_ended == date!(2026 - 11 - 27))
    });
    let Some(Disagreement::Observed {
        rbi_ppb, row, seen, ..
    }) = late
    else {
        panic!(
            "the week of 2026-11-27 is no disagreement: {:?}",
            planned.disagreements
        );
    };
    assert_eq!((*rbi_ppb, *seen), (R550, Seen::Observation));
    assert_eq!(
        row.as_ref().map(|row| (row.id, row.rate_ppb)),
        Some((Some(1), R525))
    );
}

#[test]
fn a_row_on_the_changes_date_with_another_rate_is_said_and_kept() {
    let table = rows(&[(1, CUT, R525), (2, RAISE, R575)]);
    let planned = plan(&table, &files("same_date"));
    assert!(planned.enter.is_empty());
    assert!(planned.agree.is_empty());
    assert!(planned.disagreements.contains(&Disagreement::SameDate {
        effective_from: RAISE,
        row_id: 2,
        row_ppb: R575,
        rbi_ppb: R550,
    }));
}

#[test]
fn the_rate_found_wrong_on_2026_12_08_is_an_observed_disagreement() {
    let table = rows(&[(1, CUT, R550), (2, RAISE, R550)]);
    let planned = plan(&table, &files("observed"));
    assert!(planned.enter.is_empty());
    assert_eq!(planned.agree.len(), 1);
    let observed: Vec<_> = planned
        .disagreements
        .iter()
        .map(|found| match found {
            Disagreement::Observed {
                week_ended,
                rbi_ppb,
                row,
                seen,
            } => (
                *week_ended,
                *rbi_ppb,
                row.as_ref().map(|row| row.rate_ppb),
                *seen,
            ),
            other => panic!("not observed: {other:?}"),
        })
        .collect();
    assert_eq!(
        observed,
        [(date!(2026 - 10 - 02), R525, Some(R550), Seen::Evidence)]
    );
}

#[test]
fn a_week_with_no_rate_in_force_is_said() {
    let table = rows(&[(1, date!(2026 - 10 - 05), R525)]);
    let planned = plan(&table, &files("agree"));
    let none = Disagreement::Observed {
        week_ended: date!(2026 - 10 - 02),
        rbi_ppb: R525,
        row: None,
        seen: Seen::Evidence,
    };
    assert!(
        planned.disagreements.contains(&none),
        "{:?}",
        planned.disagreements
    );
}

#[test]
fn an_undated_change_is_never_entered_until_a_row_falls_in_its_window() {
    let mut table = rows(&[(1, CUT, R525)]);
    let undated = files("undated");
    let planned = plan(&table, &undated);
    assert!(planned.enter.is_empty());
    assert_eq!(planned.undated.len(), 1);
    assert_eq!(planned.undated[0].resolved_by, None);
    assert_eq!(planned.undated[0].change.rate_ppb, R550);
    table.push(RiskFreeRateRow {
        id: 2,
        effective_from: date!(2026 - 10 - 02),
        rate_ppb: R550,
    });
    assert_eq!(plan(&table, &undated).undated[0].resolved_by, None);
    table[1].effective_from = date!(2026 - 10 - 09);
    assert_eq!(plan(&table, &undated).undated[0].resolved_by, Some(2));
    table[1].rate_ppb = R575;
    assert_eq!(plan(&table, &undated).undated[0].resolved_by, None);
}

#[test]
fn with_an_empty_table_every_dated_change_is_entered() {
    let planned = plan(&[], &files("forward"));
    assert_eq!(planned.enter.len(), 1);
    assert!(planned.agree.is_empty());
}

#[test]
fn the_same_files_planned_again_enter_nothing() {
    for (case, given) in [
        ("forward", vec![(1, CUT, R525)]),
        ("agree", vec![]),
        ("undated", vec![(1, CUT, R525)]),
    ] {
        let mut table = rows(&given);
        let read = files(case);
        entered(&mut table, &read);
        let again = plan(&table, &read);
        assert!(again.enter.is_empty(), "{case}: {:?}", again.enter);
    }
}

#[test]
fn a_change_entered_now_counts_for_the_weeks_it_covers() {
    let table = rows(&[(1, CUT, R525)]);
    let planned = plan(&table, &files("forward"));
    let weeks_at_the_raise = planned.disagreements.iter().any(
        |found| matches!(found, Disagreement::Observed { week_ended, .. } if *week_ended >= RAISE),
    );
    assert!(!weeks_at_the_raise, "{:?}", planned.disagreements);
}

#[test]
fn a_plan_reads_as_json_with_its_dates_as_text() {
    let planned = plan(
        &rows(&[(1, CUT, R525), (2, RAISE, R575)]),
        &files("same_date"),
    );
    let value = serde_json::to_value(&planned).unwrap();
    let first = &value["disagreements"][0];
    assert_eq!(
        (first["kind"].as_str(), first["effective_from"].as_str()),
        (Some("same_date"), Some("2026-10-07"))
    );
    let entered = serde_json::to_value(plan(&[], &files("undated")).undated).unwrap();
    assert_eq!(
        entered[0]["change"]["effective_from"],
        serde_json::Value::Null
    );
    assert_eq!(entered[0]["change"]["last_week_before"], "2026-10-02");
    assert_eq!(entered[0]["change"]["basis"], "unknown_date");
}
