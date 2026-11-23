use super::{SpanFolder, after};
use crate::exchange::Exchange;
use crate::margin::store::Store;
use crate::span::name::Kind;
use crate::span::refusal::Refusal;
use crate::span::support::{CONTRACT_ELM, DAY};
use serde_json::json;
use std::fs;
use std::os::unix::fs::symlink;
use time::macros::{date, datetime};

const NSE: Exchange = Exchange::Nse;

fn refusal(folder: &SpanFolder) -> Refusal {
    let refused = folder.day(NSE, DAY).unwrap_err();
    assert_eq!(refused.file, "2026-11-04/manifest.json");
    refused.refusal
}

#[test]
fn a_day_s_files_are_its_manifest_s_in_the_order_of_their_kinds() {
    let store = Store::new();
    store.span(DAY, Kind::Intraday2, "202611041102", "2026-11-04T11:05");
    store.span(DAY, Kind::EndOfDay, "202611041700", "2026-11-04T17:00");
    store.whole_day(DAY);
    store.note(DAY, json!({ "file": "FOVOLT_04112026.csv", "sha256": "0" }));
    let day = store.folder().day(NSE, DAY).unwrap().unwrap();
    let kinds: Vec<Kind> = day.spans.iter().map(|published| published.kind()).collect();
    assert_eq!(kinds, [Kind::BeginOfDay, Kind::Intraday2, Kind::EndOfDay]);
    let contracts = day.contract_elm.unwrap();
    assert_eq!(contracts.name(), "F_AEL_OPT_CONTRACTS_04112026.csv.gz");
    assert_eq!(day.stock_elm.unwrap().name(), "ael_04112026.csv");
    let table = &day.spans[1].stored.table;
    let tail = "tables/nse/2026-11-04/nsccl.20261104.i2.v1.span";
    assert!(table.ends_with(tail), "{}", table.display());
}

#[test]
fn a_partial_day_is_read_and_a_complete_one_before_it() {
    let store = Store::new();
    store.whole_day(DAY);
    let partial = store.published().join("nse").join("2026-11-04.partial");
    fs::rename(store.day(DAY), &partial).unwrap();
    let day = store.folder().day(NSE, DAY).unwrap().unwrap();
    assert!(day.spans[0].stored.source.starts_with(&partial));
    store.whole_day(DAY);
    let day = store.folder().day(NSE, DAY).unwrap().unwrap();
    assert!(day.spans[0].stored.source.starts_with(store.day(DAY)));
}

#[test]
fn a_folder_that_cannot_be_read_is_held_and_unreadable_and_a_missing_one_is_neither() {
    let store = Store::new();
    let path = store.day(DAY);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    symlink(&path, &path).unwrap();
    let folder = store.folder();
    assert!(folder.holds(NSE, DAY));
    let refused = folder.day(NSE, DAY).unwrap_err();
    assert_eq!(refused.file, "2026-11-04");
    assert!(
        matches!(&refused.refusal, Refusal::Unreadable(_)),
        "{refused}"
    );
    assert_eq!(folder.dates(NSE).unwrap(), [DAY]);
    fs::remove_file(&path).unwrap();
    symlink(path.with_file_name("gone"), &path).unwrap();
    assert!(!folder.holds(NSE, DAY));
    assert_eq!(folder.day(NSE, DAY), Ok(None));
    assert_eq!(folder.dates(NSE).unwrap(), []);
}

#[test]
fn a_day_with_no_folder_holds_nothing_and_no_iccl_file_is_read() {
    let store = Store::new();
    store.whole_day(DAY);
    let folder = store.folder();
    assert!(folder.holds(NSE, DAY));
    assert_eq!(folder.day(NSE, date!(2026 - 11 - 05)), Ok(None));
    assert!(!folder.holds(Exchange::Bse, DAY));
    assert_eq!(folder.day(Exchange::Bse, DAY), Ok(None));
}

#[test]
fn a_file_counts_only_once_the_minute_of_the_later_of_its_two_stamps_is_over() {
    let store = Store::new();
    store.span(DAY, Kind::Intraday2, "202611041102", "2026-11-04T11:05");
    let day = store.folder().day(NSE, DAY).unwrap().unwrap();
    let second = |moment| after(moment);
    assert_eq!(
        second(datetime!(2026-11-04 11:05)),
        second(datetime!(2026-11-04 11:04)) + 60
    );
    assert_eq!(second(datetime!(1970-01-01 05:30)), 60);
    let published = &day.spans[0];
    assert_eq!(published.earliest(), second(datetime!(2026-11-04 11:05)));
    let earlier = published.in_force(datetime!(2026-11-04 11:02));
    assert_eq!(earlier, second(datetime!(2026-11-04 11:05)));
    let later = published.in_force(datetime!(2026-11-04 11:10));
    assert_eq!(later, second(datetime!(2026-11-04 11:10)));
}

#[test]
fn a_manifest_that_is_missing_malformed_or_another_day_s_is_refused() {
    let store = Store::new();
    fs::create_dir_all(store.day(DAY)).unwrap();
    assert!(matches!(refusal(&store.folder()), Refusal::Read(_)));
    let manifest = store.day(DAY).join("manifest.json");
    fs::write(&manifest, "{").unwrap();
    assert!(matches!(refusal(&store.folder()), Refusal::Malformed(_)));
    fs::write(&manifest, r#"{ "date": "2026-11-05", "files": [] }"#).unwrap();
    let found = date!(2026 - 11 - 05);
    assert_eq!(
        refusal(&store.folder()),
        Refusal::Date { found, named: DAY }
    );
}

#[test]
fn a_span_file_of_another_day_or_with_no_zip_time_is_refused() {
    let store = Store::new();
    store.contract_elm(DAY, CONTRACT_ELM);
    store.note(
        DAY,
        json!({ "file": "nsccl.20261103.i1.spn.zst", "sha256": "0", "zippedAt": "2026-11-02T22:00" }),
    );
    let found = date!(2026 - 11 - 03);
    assert_eq!(
        refusal(&store.folder()),
        Refusal::Date { found, named: DAY }
    );
    for (zipped, refused) in [
        (
            json!(null),
            Refusal::Incomplete(
                "nsccl.20261104.i1.spn.zst".to_string(),
                "zip time in its manifest",
            ),
        ),
        (
            json!("2026-11-04"),
            Refusal::Value {
                what: "the zip time",
                of: "nsccl.20261104.i1.spn.zst".to_string(),
                found: "2026-11-04".to_string(),
                wanted: "a moment written YYYY-MM-DDThh:mm",
            },
        ),
    ] {
        let store = Store::new();
        store.contract_elm(DAY, CONTRACT_ELM);
        let entry =
            json!({ "file": "nsccl.20261104.i1.spn.zst", "sha256": "0", "zippedAt": zipped });
        store.note(DAY, entry);
        assert_eq!(refusal(&store.folder()), refused);
    }
}
