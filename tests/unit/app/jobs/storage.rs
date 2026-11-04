use super::*;
use std::fs;

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn bytes_under_adds_every_file_at_every_depth() {
    let folder = tempfile::tempdir().unwrap();
    write(&folder.path().join("report.json"), "12345");
    write(&folder.path().join("tables/one/two.parquet"), "123");
    assert_eq!(bytes_under(folder.path()).unwrap(), 8);
}

#[test]
fn a_folder_that_is_not_there_holds_no_bytes() {
    let folder = tempfile::tempdir().unwrap();
    assert_eq!(bytes_under(&folder.path().join("gone")).unwrap(), 0);
    assert_eq!(output_bytes(&folder.path().join("gone")), Some(0));
}

#[test]
fn a_folder_that_cannot_be_read_is_an_error_and_never_zero() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("a-file");
    write(&file, "12345");
    assert!(bytes_under(&file).is_err());
    assert_eq!(output_bytes(&file), None);
}

#[test]
fn an_output_folder_leaves_out_only_its_own_view() {
    let folder = tempfile::tempdir().unwrap();
    write(
        &folder.path().join("view/daily.parquet"),
        "the run counts these",
    );
    write(&folder.path().join("report.json"), "12345");
    write(&folder.path().join("tables/view/kept.parquet"), "123");
    assert_eq!(output_bytes(folder.path()), Some(8));
}
