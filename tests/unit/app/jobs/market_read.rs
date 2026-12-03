use super::stored_days;
use serde_json::{Value, json};
use ssp_core::exposure::step::StepError;
use ssp_core::margin::rows::{MARGIN_FILE, MarginRecord, RECORD_FILE, STORED_DAYS};
use ssp_core::margin::stored::write_days;
use ssp_core::results::daily::DAILY_FILE;
use ssp_core::results::json::read_json;
use ssp_core::results::trades::TRADES_FILE;
use ssp_core::results::view::{VIEW_DIR, VIEW_FILE};
use ssp_core::span::folder::SpanFolder;
use std::fs;

fn record() -> MarginRecord {
    MarginRecord {
        view: "base".to_string(),
        underlying: "NIFTY".to_string(),
        exchange: "NSE".to_string(),
        days_held: 0,
        days_unknown: 0,
        days_lost: 0,
        files: Vec::new(),
        decisions: Vec::new(),
        not_modelled: Vec::new(),
        ssp_core_version: "the test's".to_string(),
    }
}

fn view() -> tempfile::TempDir {
    let view = tempfile::tempdir().unwrap();
    for name in [VIEW_FILE, DAILY_FILE, TRADES_FILE] {
        fs::write(view.path().join(name), name).unwrap();
    }
    view
}

#[test]
fn the_margin_is_published_with_its_stored_days_in_one_step() {
    let (view, out) = (view(), tempfile::tempdir().unwrap());
    let stored = json!({"stored_from": "2026-10-26", "stored_to": "2026-10-28"});
    write_days(view.path(), out.path(), &record(), &[], &stored).unwrap();
    let published = out.path().join(VIEW_DIR);
    let kept: Value = read_json(&published.join(STORED_DAYS)).unwrap();
    assert_eq!(kept, stored);
    let kept: MarginRecord = read_json(&published.join(RECORD_FILE)).unwrap();
    assert_eq!(kept, record());
    assert!(published.join(MARGIN_FILE).is_file());
}

fn stored() -> Value {
    json!({"stored_from": null, "stored_to": null})
}

fn partial(out: &tempfile::TempDir) -> std::path::PathBuf {
    out.path().join(format!(".{VIEW_DIR}.partial"))
}

#[test]
fn a_write_that_fails_publishes_no_margin_and_leaves_no_partial_folder() {
    let (view, out) = (view(), tempfile::tempdir().unwrap());
    fs::remove_file(view.path().join(TRADES_FILE)).unwrap();
    let failed = write_days(view.path(), out.path(), &record(), &[], &stored());
    assert!(matches!(failed, Err(StepError::Io(_))), "{failed:?}");
    assert!(!out.path().join(VIEW_DIR).exists());
    assert!(!partial(&out).exists());
}

#[test]
fn a_stale_partial_folder_is_gone_before_the_margin_is_written() {
    let (view, out) = (view(), tempfile::tempdir().unwrap());
    fs::create_dir(partial(&out)).unwrap();
    fs::write(partial(&out).join("stale.json"), "{}").unwrap();
    write_days(view.path(), out.path(), &record(), &[], &stored()).unwrap();
    assert!(!out.path().join(VIEW_DIR).join("stale.json").exists());
    assert!(!partial(&out).exists());
}

#[test]
fn a_span_folder_whose_days_cannot_be_listed_stores_no_range() {
    let place = tempfile::tempdir().unwrap();
    let not_a_folder = place.path().join("published");
    fs::write(&not_a_folder, "a file where the SPAN folder should be").unwrap();
    let folder = SpanFolder::new(not_a_folder, place.path().join("tables"));
    assert!(folder.dates().is_err());
    let none = json!({"stored_from": null, "stored_to": null});
    assert_eq!(stored_days(&folder), none);
}
