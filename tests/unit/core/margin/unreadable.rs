use crate::margin::store::{Store, amounts, held, read_day, reasons};
use crate::margin::support::{ATM, LOT, MONTHLY};
use crate::results::trades::Trade;
use crate::span::support::{CONTRACT_ELM, DAY, call};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use time::Date;
use time::macros::{date, time};

const FRIDAY: Date = date!(2026 - 11 - 06);
const MONDAY: Date = date!(2026 - 11 - 09);
const SPAN: i64 = 15_600_000;

fn short(date: Date) -> Vec<Trade> {
    let exit = Some((date, time!(10:00), 30_000));
    let entry = (date, time!(09:20), 30_000);
    vec![held(1, call(MONTHLY, ATM), -LOT, entry, exit)]
}

fn looped(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    symlink(path, path).unwrap();
}

fn replaced_by_a_folder(path: &Path) {
    fs::remove_file(path).unwrap();
    fs::create_dir(path).unwrap();
}

fn only(store: &Store, date: Date) -> String {
    let mut found = reasons(&read_day(store, &short(date), date));
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

#[test]
fn a_day_s_folder_that_cannot_be_read_is_unreadable_and_never_no_file() {
    for name in ["2026-11-04", "2026-11-04.partial"] {
        let store = Store::new();
        looped(&store.day(DAY).with_file_name(name));
        let reason = only(&store, DAY);
        let expected = format!("unreadable: {name} could not be read: ");
        assert!(reason.starts_with(&expected), "{reason}");
        assert!(!reason.contains('/'), "{reason}");
    }
}

#[test]
fn a_stand_in_s_folder_that_cannot_be_read_is_unreadable_and_no_older_one_is_tried() {
    let store = Store::new();
    looped(&store.day(FRIDAY));
    store.contract_elm(MONDAY, CONTRACT_ELM);
    let reason = only(&store, MONDAY);
    let expected = "unreadable: 2026-11-06 could not be read: ";
    assert!(reason.starts_with(expected), "{reason}");
}

#[test]
fn a_file_that_cannot_be_read_is_unreadable_and_named() {
    for (file, named) in [
        ("nsccl.20261104.i1.spn.zst", "nsccl.20261104.i1"),
        ("manifest.json", "2026-11-04/manifest.json"),
    ] {
        let store = Store::new();
        store.whole_day(DAY);
        replaced_by_a_folder(&store.day(DAY).join(file));
        let expected = format!("unreadable: {named} could not be read: is a directory");
        assert_eq!(only(&store, DAY), expected);
    }
}

#[test]
fn an_elm_file_that_cannot_be_read_is_unreadable_and_the_span_is_kept() {
    let store = Store::new();
    store.whole_day(DAY);
    let file = "F_AEL_OPT_CONTRACTS_04112026.csv.gz";
    replaced_by_a_folder(&store.day(DAY).join(file));
    let expected = format!("unreadable: {file} could not be read: is a directory");
    assert_eq!(only(&store, DAY), expected);
    let day = read_day(&store, &short(DAY), DAY);
    assert_eq!(amounts(&day), [Some(SPAN), None, Some(0), None]);
}

#[test]
fn a_file_its_manifest_lists_and_the_folder_does_not_hold_is_refused() {
    let store = Store::new();
    store.whole_day(DAY);
    fs::remove_file(store.day(DAY).join("nsccl.20261104.i1.spn.zst")).unwrap();
    let reason = only(&store, DAY);
    assert!(
        reason.starts_with("file_refused: nsccl.20261104.i1: "),
        "{reason}"
    );
}
