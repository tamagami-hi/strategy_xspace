use super::{OpenError, Stored};
use crate::span::name::Kind;
use crate::span::refusal::Refusal;
use crate::span::support::{BEGIN_OF_DAY, DAY, name_of, read};
use aws_lc_rs::digest::{SHA256, digest};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

fn hex(bytes: &[u8]) -> String {
    let digest = digest(&SHA256, bytes);
    digest.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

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
    BTreeSet::from(["NIFTY".to_string()])
}

#[test]
fn a_stored_file_is_parsed_once_and_then_read_from_its_compact_table() {
    let root = tempfile::tempdir().unwrap();
    let stored = stored(root.path(), BEGIN_OF_DAY);
    let first = stored.open(&nifty()).unwrap();
    let whole = read(BEGIN_OF_DAY).unwrap();
    assert_eq!(first.commodities.keys().collect::<Vec<_>>(), ["NIFTY"]);
    assert_eq!(first.commodities["NIFTY"], whole.commodities["NIFTY"]);
    fs::remove_file(&stored.source).unwrap();
    assert_eq!(stored.open(&nifty()).unwrap(), first);
    let stock = BTreeSet::from(["M&M".to_string()]);
    let other = stored.open(&stock).unwrap();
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
    let first = stored.open(&nifty()).unwrap();
    let whole = fs::read(&stored.table).unwrap();
    let mut broken = whole.clone();
    broken[20] ^= 0x10;
    fs::write(&stored.table, &broken).unwrap();
    assert_eq!(stored.open(&nifty()).unwrap(), first);
    assert_eq!(fs::read(&stored.table).unwrap(), whole);
}

#[test]
fn a_file_whose_hash_is_not_its_manifest_s_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let mut stored = stored(root.path(), BEGIN_OF_DAY);
    let found = std::mem::replace(&mut stored.sha256, "0".repeat(64));
    let error = stored.open(&nifty()).unwrap_err();
    let manifest = "0".repeat(64);
    assert!(
        matches!(&error, OpenError::Refused(refusal) if *refusal == Refusal::Hash { found, manifest }),
        "{error}"
    );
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
    assert!(
        matches!(&error, OpenError::Refused(Refusal::Read(_))),
        "{error}"
    );
}

#[test]
fn a_file_that_is_not_there_is_refused_and_a_table_that_cannot_be_kept_is_an_error() {
    let root = tempfile::tempdir().unwrap();
    let mut missing = stored(root.path(), BEGIN_OF_DAY);
    missing.source = root.path().join("nsccl.20261104.i2.spn.zst");
    let error = missing.open(&nifty()).unwrap_err();
    assert!(
        matches!(&error, OpenError::Refused(Refusal::Read(_))),
        "{error}"
    );
    let mut blocked = stored(root.path(), BEGIN_OF_DAY);
    blocked.table = blocked.source.join("tables").join("i1.v1.span");
    let error = blocked.open(&nifty()).unwrap_err();
    assert!(matches!(&error, OpenError::Table { .. }), "{error}");
}
