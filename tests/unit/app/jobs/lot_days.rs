use super::*;
use time::macros::date;

fn day_folder(root: &Path, name: &str, with_file: Option<&str>) {
    let folder = root.join("nse").join(name);
    fs::create_dir_all(&folder).unwrap();
    if let Some(file) = with_file {
        fs::write(folder.join(file), b"unread").unwrap();
    }
}

#[test]
fn each_stored_day_not_read_before_is_found_whole_or_partial() {
    let root = tempfile::tempdir().unwrap();
    day_folder(
        root.path(),
        "2026-09-01",
        Some("NSE_FO_contract_01092026.csv.gz"),
    );
    day_folder(
        root.path(),
        "2026-09-02",
        Some("NSE_FO_contract_02092026.csv.gz"),
    );
    day_folder(
        root.path(),
        "2026-09-04.partial",
        Some("NSE_FO_contract_04092026.csv.gz"),
    );
    day_folder(
        root.path(),
        "2026-09-07.partial",
        Some("F_AEL_OPT_CONTRACTS_07092026.csv.gz"),
    );
    let read = BTreeSet::from([date!(2026 - 09 - 02)]);
    let found = unread_files(root.path(), &read).unwrap();
    let days: Vec<(Date, String)> = found
        .iter()
        .map(|file| (file.day, file.name.clone()))
        .collect();
    assert_eq!(
        days,
        [
            (
                date!(2026 - 09 - 01),
                "NSE_FO_contract_01092026.csv.gz".to_string()
            ),
            (
                date!(2026 - 09 - 04),
                "NSE_FO_contract_04092026.csv.gz".to_string()
            ),
        ]
    );
    assert!(
        found[1]
            .path
            .ends_with("2026-09-04.partial/NSE_FO_contract_04092026.csv.gz")
    );
}

#[test]
fn a_whole_day_is_read_before_its_partial_copy() {
    let root = tempfile::tempdir().unwrap();
    day_folder(
        root.path(),
        "2026-09-04.partial",
        Some("NSE_FO_contract_04092026.csv.gz"),
    );
    day_folder(
        root.path(),
        "2026-09-04",
        Some("NSE_FO_contract_04092026.csv.gz"),
    );
    let found = unread_files(root.path(), &BTreeSet::new()).unwrap();
    assert_eq!(found.len(), 1);
    assert!(
        found[0]
            .path
            .ends_with("2026-09-04/NSE_FO_contract_04092026.csv.gz")
    );
}

#[test]
fn a_span_folder_with_no_nse_days_finds_nothing() {
    let root = tempfile::tempdir().unwrap();
    assert!(
        unread_files(root.path(), &BTreeSet::new())
            .unwrap()
            .is_empty()
    );
}
