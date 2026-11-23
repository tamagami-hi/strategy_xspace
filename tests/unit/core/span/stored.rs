use super::Stored;
use crate::span::name::Kind;
use crate::span::refusal::Refusal;
use crate::span::support::{BEGIN_OF_DAY, DAY, hex, name_of, read, symbols};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

fn stored(root: &Path, text: &str) -> Stored {
    let name = name_of(DAY, Kind::BeginOfDay);
    let bytes = zstd::encode_all(text.as_bytes(), 3).unwrap();
    let source = root.join(name.to_string());
    fs::write(&source, &bytes).unwrap();
    Stored {
        name,
        source,
        sha256: hex(&bytes),
        table: root.join("tables").join("nse").join("i1.v1.span"),
    }
}

fn nifty() -> BTreeSet<String> {
    symbols(&["NIFTY"])
}

#[test]
fn a_stored_file_is_parsed_once_and_then_read_from_its_compact_table() {
    let root = tempfile::tempdir().unwrap();
    let stored = stored(root.path(), BEGIN_OF_DAY);
    let first = stored.open(&nifty()).unwrap().table;
    let whole = read(BEGIN_OF_DAY).unwrap();
    assert_eq!(first.commodities.keys().collect::<Vec<_>>(), ["NIFTY"]);
    assert_eq!(first.commodities["NIFTY"], whole.commodities["NIFTY"]);
    fs::remove_file(&stored.source).unwrap();
    assert_eq!(stored.open(&nifty()).unwrap().table, first);
    let stock = symbols(&["M&M"]);
    let other = stored.open(&stock).unwrap().table;
    assert_eq!(other.commodities["M&M"], whole.commodities["M&M"]);
    let names: Vec<_> = fs::read_dir(stored.table.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, ["i1.v1.span"]);
}

#[test]
fn a_damaged_compact_table_is_made_again_from_its_file() {
    let root = tempfile::tempdir().unwrap();
    let stored = stored(root.path(), BEGIN_OF_DAY);
    let first = stored.open(&nifty()).unwrap().table;
    let whole = fs::read(&stored.table).unwrap();
    let mut broken = whole.clone();
    broken[20] ^= 0x10;
    fs::write(&stored.table, &broken).unwrap();
    assert_eq!(stored.open(&nifty()).unwrap().table, first);
    assert_eq!(fs::read(&stored.table).unwrap(), whole);
}

#[test]
fn a_file_whose_hash_is_not_its_manifest_s_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let mut stored = stored(root.path(), BEGIN_OF_DAY);
    let found = std::mem::replace(&mut stored.sha256, "0".repeat(64));
    let error = stored.open(&nifty()).unwrap_err();
    let manifest = "0".repeat(64);
    assert_eq!(error, Refusal::Hash { found, manifest });
    assert!(!stored.table.exists());
}

#[test]
fn a_compressed_file_cut_short_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let mut stored = stored(root.path(), BEGIN_OF_DAY);
    let bytes = fs::read(&stored.source).unwrap();
    let cut = &bytes[..bytes.len() - 20];
    fs::write(&stored.source, cut).unwrap();
    stored.sha256 = hex(cut);
    let error = stored.open(&nifty()).unwrap_err();
    assert!(matches!(&error, Refusal::Read(_)), "{error}");
}

#[test]
fn a_file_that_is_not_there_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let mut missing = stored(root.path(), BEGIN_OF_DAY);
    missing.source = root.path().join("nsccl.20261104.i2.spn.zst");
    let refused = missing.open(&nifty()).unwrap_err();
    assert!(matches!(&refused, Refusal::Read(_)), "{refused}");
}

#[test]
fn a_table_that_cannot_be_kept_still_gives_the_parsed_file_and_says_why() {
    let root = tempfile::tempdir().unwrap();
    let kept = stored(root.path(), BEGIN_OF_DAY);
    let mut blocked = kept.clone();
    blocked.table = blocked.source.join("tables").join("i1.v1.span");
    let opened = blocked.open(&nifty());
    assert!(opened.is_ok(), "{opened:?}");
    let opened = opened.unwrap();
    let said = opened.unkept.unwrap();
    assert!(said.contains("i1.v1.span"), "{said}");
    let whole = kept.open(&nifty()).unwrap();
    assert_eq!(whole.unkept, None);
    assert_eq!(opened.table, whole.table);
}

#[test]
fn a_dead_write_s_leftover_goes_when_its_table_is_next_written_and_no_other_does() {
    let root = tempfile::tempdir().unwrap();
    let stored = stored(root.path(), BEGIN_OF_DAY);
    let folder = stored.table.parent().unwrap();
    fs::create_dir_all(folder).unwrap();
    for name in [
        ".i1.v1.span.1-0.partial",
        ".i1.v1.span.77-12.partial",
        ".i2.v1.span.1-0.partial",
        "i1.v1.span.note",
    ] {
        fs::write(folder.join(name), "half").unwrap();
    }
    assert_eq!(stored.open(&nifty()).unwrap().unkept, None);
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    let left = [".i2.v1.span.1-0.partial", "i1.v1.span", "i1.v1.span.note"];
    assert_eq!(names, left);
}
