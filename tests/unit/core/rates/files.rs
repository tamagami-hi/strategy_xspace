use super::files::{Basis, CHANGES, OBSERVATIONS, digests, parse, read};
use super::refusal::Place;
use std::fs;
use std::path::{Path, PathBuf};
use time::macros::{date, datetime};

fn fixture(case: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/rates")
        .join(case)
}

fn changed(text: &str, from: &str, to: &str) -> String {
    assert!(text.contains(from), "the fixture has no {from}");
    text.replacen(from, to, 1)
}

fn agree_changes() -> String {
    fs::read_to_string(fixture("agree").join(CHANGES)).unwrap()
}

#[test]
fn the_tools_folder_reads_whole() {
    let folder = read(&fixture("agree")).unwrap();
    let files = &folder.files;
    assert_eq!(files.changes.len(), 1);
    let change = &files.changes[0];
    assert_eq!(change.rate_ppb, 55_000_000);
    assert_eq!(change.effective_from, Some(date!(2026 - 10 - 07)));
    assert_eq!(change.basis, Basis::MpcDecision);
    assert_eq!(change.previous_ppb, 52_500_000);
    assert_eq!(change.last_week_before, date!(2026 - 10 - 02));
    assert_eq!(change.first_week_at_rate, date!(2026 - 10 - 09));
    assert_eq!(change.evidence["mpc_decisions_between"][0], "2026-10-07");
    assert_eq!(files.observations.len(), 1);
    let seen = &files.observations[0];
    assert_eq!(seen.observed_on, date!(2026 - 12 - 08));
    assert_eq!(seen.week_ended, date!(2026 - 11 - 27));
    assert_eq!(seen.rate_ppb, 55_000_000);
    assert!(
        seen.source_url
            .ends_with("dbie-wss5-export-2026-12-08.xlsx")
    );
    assert_eq!(seen.fetched_at, datetime!(2026-12-08 03:07:12.060 UTC));
    assert!(seen.sha256.starts_with("bc00960d"));
    assert_eq!(folder.changes_text, agree_changes());
    assert_eq!(folder.digests, digests(&fixture("agree")));
}

#[test]
fn an_undated_change_reads_with_no_date() {
    let folder = read(&fixture("undated")).unwrap();
    let change = &folder.files.changes[0];
    assert_eq!(change.basis, Basis::UnknownDate);
    assert_eq!(change.effective_from, None);
}

#[test]
fn every_observation_is_read_in_its_order() {
    let folder = read(&fixture("forward")).unwrap();
    let weeks: Vec<_> = folder
        .files
        .observations
        .iter()
        .map(|seen| seen.week_ended)
        .collect();
    assert_eq!(weeks, [date!(2026 - 10 - 23), date!(2026 - 11 - 27)]);
}

#[test]
fn no_observations_file_is_no_observations() {
    let files = parse(&agree_changes(), None).unwrap();
    assert!(files.observations.is_empty());
    assert_eq!(files.changes.len(), 1);
}

#[test]
fn no_folder_or_no_changes_is_refused() {
    let missing = read(&fixture("no-such-case")).unwrap_err();
    assert_eq!(missing.file, CHANGES);
    assert_eq!(missing.place, Place::Whole);
    let dir = tempfile::tempdir().unwrap();
    fs::copy(
        fixture("agree").join(OBSERVATIONS),
        dir.path().join(OBSERVATIONS),
    )
    .unwrap();
    let refused = read(dir.path()).unwrap_err();
    assert_eq!(refused.file, CHANGES);
    assert!(refused.problem.contains("no such file"), "{refused}");
}

#[test]
fn a_torn_last_line_refuses_the_folder() {
    let refused = read(&fixture("torn")).unwrap_err();
    assert_eq!(refused.file, OBSERVATIONS);
    assert_eq!(refused.place, Place::Line(2));
    assert!(refused.problem.contains("no newline"), "{refused}");
}

#[test]
fn bad_json_refuses_the_folder() {
    let refused = read(&fixture("badjson")).unwrap_err();
    assert_eq!(refused.file, CHANGES);
    assert!(matches!(refused.place, Place::Line(_)), "{refused}");
    let observations = "{\"observed_on\":\n";
    let refused = parse(&agree_changes(), Some(observations)).unwrap_err();
    assert_eq!(
        (refused.file, refused.place),
        (OBSERVATIONS, Place::Line(1))
    );
}

#[test]
fn a_missing_field_is_named() {
    let text = changed(&agree_changes(), "\"basis\": \"mpc_decision\",", "");
    let refused = parse(&text, None).unwrap_err();
    assert_eq!(refused.place, Place::Entry(1));
    assert_eq!(refused.field, Some("basis"));
    let line = fs::read_to_string(fixture("agree").join(OBSERVATIONS)).unwrap();
    let line = changed(&line, "\"week_ended\":\"2026-11-27\",", "");
    let refused = parse(&agree_changes(), Some(&line)).unwrap_err();
    assert_eq!(refused.place, Place::Line(1));
    assert_eq!(refused.field, Some("week_ended"));
}

#[test]
fn a_rate_that_is_no_decimal_percentage_is_refused() {
    for bad in ["\"5.5\"", "-5.5", "101", "5.123456789", "null"] {
        let text = changed(
            &agree_changes(),
            "\"rate_pct\": 5.5",
            &format!("\"rate_pct\": {bad}"),
        );
        let refused = parse(&text, None).unwrap_err();
        assert_eq!(refused.field, Some("rate_pct"), "{bad}: {refused}");
    }
    let text = changed(
        &agree_changes(),
        "\"previous_pct\": 5.25",
        "\"previous_pct\": true",
    );
    assert_eq!(
        parse(&text, None).unwrap_err().field,
        Some("evidence.previous_pct")
    );
}

#[test]
fn a_date_that_is_none_is_refused() {
    let text = changed(
        &agree_changes(),
        "\"2026-10-07\",\n    \"basis",
        "\"2026-02-30\",\n    \"basis",
    );
    assert_eq!(
        parse(&text, None).unwrap_err().field,
        Some("effective_from")
    );
    let text = changed(
        &agree_changes(),
        "\"week_ended\": \"2026-10-02\"",
        "\"week_ended\": \"02/10/2026\"",
    );
    let refused = parse(&text, None).unwrap_err();
    assert_eq!(refused.field, Some("evidence.last_week_before.week_ended"));
}

#[test]
fn a_basis_must_be_known_and_agree_with_its_date() {
    let text = changed(&agree_changes(), "\"mpc_decision\"", "\"press_release\"");
    assert_eq!(parse(&text, None).unwrap_err().field, Some("basis"));
    let text = changed(&agree_changes(), "\"mpc_decision\"", "\"unknown_date\"");
    assert_eq!(
        parse(&text, None).unwrap_err().field,
        Some("effective_from")
    );
    let undated = fs::read_to_string(fixture("undated").join(CHANGES)).unwrap();
    let text = changed(&undated, "\"unknown_date\"", "\"mpc_decision\"");
    assert_eq!(
        parse(&text, None).unwrap_err().field,
        Some("effective_from")
    );
}

#[test]
fn one_date_with_two_rates_is_refused() {
    let one = agree_changes();
    let entry = one
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim();
    let other = changed(entry, "\"rate_pct\": 5.5", "\"rate_pct\": 5.75");
    let refused = parse(&format!("[{entry}, {other}]"), None).unwrap_err();
    assert_eq!(refused.place, Place::Entry(2));
    assert_eq!(refused.field, Some("effective_from"));
    assert!(refused.problem.contains("2026-10-07"), "{refused}");
    assert!(parse(&format!("[{entry}, {entry}]"), None).is_ok());
}

#[test]
fn a_refusal_names_its_file_place_and_field() {
    let text = changed(&agree_changes(), "\"rate_pct\": 5.5", "\"rate_pct\": -1");
    let refused = parse(&text, None).unwrap_err().to_string();
    assert!(
        refused.starts_with("changes.json entry 1, rate_pct: "),
        "{refused}"
    );
}

#[test]
fn the_digests_are_the_files_sha256_and_none_for_a_missing_file() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(digests(dir.path()).changes, None);
    fs::write(dir.path().join(CHANGES), "[]\n").unwrap();
    let found = digests(dir.path());
    let empty = "37517e5f3dc66819f61f5a7bb8ace1921282415f10551d2defa5c3eb0985b570";
    assert_eq!(found.changes.as_deref(), Some(empty));
    assert_eq!(found.observations, None);
}
