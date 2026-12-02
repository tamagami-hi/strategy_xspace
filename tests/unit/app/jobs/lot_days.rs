use super::*;
use std::collections::{BTreeMap, HashMap};
use time::macros::date;

fn day_folder(root: &Path, name: &str, file: Option<(&str, &[u8])>) {
    let folder = root.join("nse").join(name);
    fs::create_dir_all(&folder).unwrap();
    if let Some((file, bytes)) = file {
        fs::write(folder.join(file), bytes).unwrap();
    }
}

fn sha(bytes: &[u8]) -> Option<String> {
    Some(hex(&digest(&SHA256, bytes)))
}

fn found(root: &Path, read: &BTreeMap<Date, Option<String>>) -> Vec<(Date, String, bool)> {
    let mut seen = HashMap::new();
    files_to_read(root, read, &mut seen)
        .unwrap()
        .into_iter()
        .map(|file| (file.day, file.name, file.partial))
        .collect()
}

#[test]
fn each_stored_day_not_read_before_is_found_whole_or_partial() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path();
    day_folder(
        path,
        "2026-09-01",
        Some(("NSE_FO_contract_01092026.csv.gz", b"one")),
    );
    day_folder(
        path,
        "2026-09-02",
        Some(("NSE_FO_contract_02092026.csv.gz", b"two")),
    );
    day_folder(
        path,
        "2026-09-04.partial",
        Some(("NSE_FO_contract_04092026.csv.gz", b"four")),
    );
    day_folder(
        path,
        "2026-09-07.partial",
        Some(("F_AEL_OPT_CONTRACTS_07092026.csv.gz", b"x")),
    );
    let read = BTreeMap::from([(date!(2026 - 09 - 02), sha(b"two"))]);
    assert_eq!(
        found(path, &read),
        [
            (
                date!(2026 - 09 - 01),
                "NSE_FO_contract_01092026.csv.gz".to_string(),
                false
            ),
            (
                date!(2026 - 09 - 04),
                "NSE_FO_contract_04092026.csv.gz".to_string(),
                true
            ),
        ]
    );
}

#[test]
fn a_day_read_before_is_found_again_when_its_file_changes() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path();
    day_folder(
        path,
        "2026-09-02",
        Some(("NSE_FO_contract_02092026.csv.gz", b"whole")),
    );
    let read = BTreeMap::from([(date!(2026 - 09 - 02), sha(b"cut"))]);
    let mut seen = HashMap::new();
    let again = files_to_read(path, &read, &mut seen).unwrap();
    assert_eq!(again.len(), 1);
    assert_eq!(Some(again[0].sha256.clone()), sha(b"whole"));
    let kept = BTreeMap::from([(date!(2026 - 09 - 02), sha(b"whole"))]);
    assert!(files_to_read(path, &kept, &mut seen).unwrap().is_empty());
}

#[test]
fn a_whole_day_is_read_before_its_partial_copy() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path();
    day_folder(
        path,
        "2026-09-04.partial",
        Some(("NSE_FO_contract_04092026.csv.gz", b"cut")),
    );
    day_folder(
        path,
        "2026-09-04",
        Some(("NSE_FO_contract_04092026.csv.gz", b"whole")),
    );
    let mut seen = HashMap::new();
    let files = files_to_read(path, &BTreeMap::new(), &mut seen).unwrap();
    assert_eq!(files.len(), 1);
    assert!(!files[0].partial);
    assert!(
        files[0]
            .path
            .ends_with("2026-09-04/NSE_FO_contract_04092026.csv.gz")
    );
}

#[test]
fn an_unreadable_day_folder_is_skipped_and_the_others_are_found() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path();
    day_folder(
        path,
        "2026-09-01",
        Some(("NSE_FO_contract_01092026.csv.gz", b"one")),
    );
    std::os::unix::fs::symlink("2026-09-02", path.join("nse/2026-09-02")).unwrap();
    day_folder(
        path,
        "2026-09-03",
        Some(("NSE_FO_contract_03092026.csv.gz", b"three")),
    );
    let days: Vec<Date> = found(path, &BTreeMap::new())
        .into_iter()
        .map(|file| file.0)
        .collect();
    assert_eq!(days, [date!(2026 - 09 - 01), date!(2026 - 09 - 03)]);
}

#[test]
fn a_span_folder_with_no_nse_days_finds_nothing() {
    let root = tempfile::tempdir().unwrap();
    assert!(found(root.path(), &BTreeMap::new()).is_empty());
}
