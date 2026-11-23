use super::{ElmFile, contract_file, open, stock_file};
use crate::span::refusal::Refusal;
use crate::span::support::{CONTRACT_ELM, DAY, STOCK_ELM, future, hex, symbols};
use flate2::Compression;
use flate2::write::GzEncoder;
use std::fs;
use std::io::Write;
use std::path::Path;
use time::macros::date;

fn zipped(text: &str) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(text.as_bytes()).unwrap();
    encoder.finish().unwrap()
}

fn written(root: &Path, name: String, bytes: &[u8]) -> ElmFile {
    let path = root.join(name);
    fs::write(&path, bytes).unwrap();
    ElmFile {
        path,
        sha256: hex(bytes),
    }
}

#[test]
fn the_names_are_the_trade_date_s() {
    let name = contract_file(date!(2026 - 11 - 05));
    assert_eq!(name, "F_AEL_OPT_CONTRACTS_05112026.csv.gz");
    assert_eq!(stock_file(date!(2026 - 09 - 04)), "ael_04092026.csv");
}

#[test]
fn both_stored_forms_are_read() {
    let root = tempfile::tempdir().unwrap();
    let contracts = written(root.path(), contract_file(DAY), &zipped(CONTRACT_ELM));
    let stocks = written(root.path(), stock_file(DAY), STOCK_ELM.as_bytes());
    let wanted = symbols(&["NIFTY", "M&M"]);
    let november = future(date!(2026 - 11 - 23));
    let day = open(DAY, &wanted, Some(&contracts), Some(&stocks)).unwrap();
    assert_eq!(day.rate_ppm("NIFTY", &november), Some(20_000));
    assert_eq!(day.rate_ppm("M&M", &november), Some(52_500));
    let day = open(DAY, &wanted, None, Some(&stocks)).unwrap();
    assert_eq!(day.rate_ppm("NIFTY", &november), None);
    assert_eq!(day.rate_ppm("M&M", &november), Some(52_500));
}

#[test]
fn a_file_whose_hash_is_not_its_manifest_s_is_refused_by_name() {
    let root = tempfile::tempdir().unwrap();
    let mut stocks = written(root.path(), stock_file(DAY), STOCK_ELM.as_bytes());
    let found = std::mem::replace(&mut stocks.sha256, "0".repeat(64));
    let refused = open(DAY, &symbols(&["M&M"]), None, Some(&stocks)).unwrap_err();
    assert_eq!(refused.file, "ael_04112026.csv");
    let manifest = "0".repeat(64);
    assert_eq!(refused.refusal, Refusal::Hash { found, manifest });
}

#[test]
fn a_compressed_file_cut_short_is_refused_by_name() {
    let root = tempfile::tempdir().unwrap();
    let whole = zipped(CONTRACT_ELM);
    let cut = &whole[..whole.len() - 20];
    let contracts = written(root.path(), contract_file(DAY), cut);
    let refused = open(DAY, &symbols(&["NIFTY"]), Some(&contracts), None).unwrap_err();
    assert_eq!(refused.file, "F_AEL_OPT_CONTRACTS_04112026.csv.gz");
    assert!(matches!(refused.refusal, Refusal::Read(_)), "{refused}");
}

#[test]
fn a_disagreement_names_the_contract_file() {
    let root = tempfile::tempdir().unwrap();
    let contracts = written(root.path(), contract_file(DAY), &zipped(CONTRACT_ELM));
    let other = STOCK_ELM.replace("3.5,1.75,5.25", "3.5,2,5.5");
    let stocks = written(root.path(), stock_file(DAY), other.as_bytes());
    let refused = open(DAY, &symbols(&["M&M"]), Some(&contracts), Some(&stocks)).unwrap_err();
    assert_eq!(refused.file, "F_AEL_OPT_CONTRACTS_04112026.csv.gz");
    assert_eq!(refused.refusal, Refusal::ElmDisagrees("M&M".to_string()));
}
