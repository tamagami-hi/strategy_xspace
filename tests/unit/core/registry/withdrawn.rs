use super::*;
use crate::registry::handmade::framed;
use crate::registry::log::{LOG_FILE, Tail, read_log};
use crate::registry::register::register_archive;
use crate::registry::support::{fixture_archive, log_file, registered};
use crate::registry::writer::RegistryWriter;
use std::fs;
use time::macros::date;

fn selection(from: Date, to: Date, source: Option<&str>, reason: &str) -> Selection {
    Selection {
        from,
        to,
        source: source.map(str::to_string),
        reason: reason.to_string(),
    }
}

fn named(days: &[WithdrawnDay]) -> Vec<(Date, &str, &str)> {
    days.iter()
        .map(|day| (day.date, day.source.as_str(), day.reason.as_str()))
        .collect()
}

#[test]
fn a_folder_without_the_list_withdraws_nothing() {
    let folder = tempfile::tempdir().unwrap();
    assert_eq!(read_withdrawn(folder.path()), Ok(Withdrawn::default()));
    assert!(!Withdrawn::default().lists(date!(2026 - 11 - 24), "INDICES/NIFTY"));
}

#[test]
fn every_registered_source_day_of_the_range_is_listed_with_its_reason() {
    let (folder, _) = registered(&fixture_archive());
    let range = selection(
        date!(2026 - 08 - 31),
        date!(2026 - 09 - 01),
        None,
        "moved aside",
    );
    let listed = withdraw(folder.path(), &range).unwrap();
    let expected = [
        (date!(2026 - 08 - 31), "INDICES/NIFTY", "moved aside"),
        (date!(2026 - 09 - 01), "INDICES/BANKNIFTY", "moved aside"),
        (date!(2026 - 09 - 01), "INDICES/NIFTY", "moved aside"),
    ];
    assert_eq!(named(&listed.listed), expected);
    assert_eq!(named(&listed.withdrawn.source_days), expected);
    assert_eq!(read_withdrawn(folder.path()), Ok(listed.withdrawn.clone()));
    assert!(
        listed
            .withdrawn
            .lists(date!(2026 - 09 - 01), "INDICES/BANKNIFTY")
    );
    assert!(
        !listed
            .withdrawn
            .lists(date!(2026 - 08 - 27), "INDICES/NIFTY")
    );
    let text = fs::read_to_string(folder.path().join(WITHDRAWN_FILE)).unwrap();
    assert!(text.contains("\"date\": \"2026-08-31\""), "{text}");
    assert!(!folder.path().join(PARTIAL_FILE).exists());
}

#[test]
fn one_source_is_listed_alone_and_listing_it_again_replaces_its_reason() {
    let (folder, _) = registered(&fixture_archive());
    let banknifty = Some("INDICES/BANKNIFTY");
    let first = selection(
        date!(2026 - 09 - 01),
        date!(2026 - 09 - 01),
        banknifty,
        "first",
    );
    withdraw(folder.path(), &first).unwrap();
    let wider = selection(
        date!(2026 - 08 - 27),
        date!(2026 - 10 - 29),
        banknifty,
        "second",
    );
    let again = withdraw(folder.path(), &wider).unwrap();
    assert_eq!(
        named(&again.listed),
        [(date!(2026 - 09 - 01), "INDICES/BANKNIFTY", "second")]
    );
    let nifty = selection(
        date!(2026 - 08 - 27),
        date!(2026 - 08 - 27),
        Some("INDICES/NIFTY"),
        "third",
    );
    let both = withdraw(folder.path(), &nifty).unwrap().withdrawn;
    assert_eq!(
        named(&both.source_days),
        [
            (date!(2026 - 08 - 27), "INDICES/NIFTY", "third"),
            (date!(2026 - 09 - 01), "INDICES/BANKNIFTY", "second"),
        ]
    );
}

#[test]
fn a_range_or_a_source_the_log_does_not_hold_is_refused_and_nothing_is_written() {
    let (folder, _) = registered(&fixture_archive());
    let cases = [
        selection(date!(2026 - 11 - 24), date!(2026 - 11 - 24), None, "SRC-9"),
        selection(
            date!(2026 - 08 - 27),
            date!(2026 - 10 - 29),
            Some("INDICES/SENSEX"),
            "absent",
        ),
    ];
    for case in cases {
        let refused = withdraw(folder.path(), &case);
        let Err(WithdrawError::NoneRegistered(what)) = refused else {
            panic!("{refused:?}");
        };
        assert!(what.contains(&case.from.to_string()), "{what}");
        assert!(!folder.path().join(WITHDRAWN_FILE).exists());
    }
}

#[test]
fn a_writer_holding_the_registry_refuses_the_list_until_it_lets_go() {
    let (folder, _) = registered(&fixture_archive());
    let day = selection(date!(2026 - 10 - 29), date!(2026 - 10 - 29), None, "held");
    let writer = RegistryWriter::open(folder.path()).unwrap();
    let refused = withdraw(folder.path(), &day);
    assert!(
        matches!(
            refused,
            Err(WithdrawError::Registry(RegistryError::Locked(_)))
        ),
        "{refused:?}"
    );
    assert!(!folder.path().join(WITHDRAWN_FILE).exists());
    drop(writer);
    assert_eq!(withdraw(folder.path(), &day).unwrap().listed.len(), 1);
}

#[test]
fn a_list_that_does_not_parse_or_names_a_day_without_a_reason_is_refused_by_name() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(WITHDRAWN_FILE);
    let blank = r#"{"source_days":[{"date":"2026-11-24","source":"INDICES/NIFTY","reason":" "}]}"#;
    let bad_date =
        r#"{"source_days":[{"date":"2026-13-01","source":"INDICES/NIFTY","reason":"x"}]}"#;
    for (text, problem) in [
        ("{", "does not parse"),
        (bad_date, "does not parse"),
        (blank, "INDICES/NIFTY 2026-11-24 without a reason"),
    ] {
        fs::write(&path, text).unwrap();
        let detail = read_withdrawn(folder.path()).unwrap_err();
        assert!(detail.contains(WITHDRAWN_FILE), "{detail}");
        assert!(detail.contains(problem), "{detail}");
    }
    let later = r#"{"source_days":[{"date":"2026-11-24","source":"INDICES/NIFTY","reason":"SRC-9","by":"x"}],"note":"y"}"#;
    fs::write(&path, later).unwrap();
    let read = read_withdrawn(folder.path()).unwrap();
    assert_eq!(
        named(&read.source_days),
        [(date!(2026 - 11 - 24), "INDICES/NIFTY", "SRC-9")]
    );
}

#[test]
fn the_writer_leaves_a_list_beside_the_log_alone_where_a_new_record_kind_is_refused() {
    let (folder, _) = registered(&fixture_archive());
    let day = selection(date!(2026 - 10 - 29), date!(2026 - 10 - 29), None, "beside");
    withdraw(folder.path(), &day).unwrap();
    let list = fs::read(folder.path().join(WITHDRAWN_FILE)).unwrap();
    let before = log_file(folder.path());
    let mut writer = RegistryWriter::open(folder.path()).unwrap();
    assert_eq!(writer.opened().truncated_bytes, 0);
    let registration = register_archive(&fixture_archive(), &mut writer).unwrap();
    assert_eq!(registration.already_registered, 5);
    drop(writer);
    assert_eq!(log_file(folder.path()), before);
    assert_eq!(read_log(&before).tail, Tail::Clean);
    assert_eq!(fs::read(folder.path().join(WITHDRAWN_FILE)).unwrap(), list);
    let mut with_kind_4 = before.clone();
    with_kind_4.extend_from_slice(&framed(&[4, 0]));
    fs::write(folder.path().join(LOG_FILE), &with_kind_4).unwrap();
    let refused = RegistryWriter::open(folder.path()).unwrap_err();
    assert_eq!(refused.kind(), "refused", "{refused}");
}
