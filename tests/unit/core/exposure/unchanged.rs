use crate::archive::support::fixtures;
use crate::backtest::support::{Bench, example, fields, files_in};
use crate::metrics::report::METRICS_FILE;
use crate::metrics::support::without_psr_benchmark;
use crate::results::entry_iv::ENTRY_IV_FILE;
use aws_lc_rs::digest::{SHA256, digest};
use serde_json::{Map, Value};
use std::fs;
use std::path::Path;
use time::macros::date;

const HASHED_AT_VERSION: &str = "0.1.0";
const VERSIONED: [&str; 2] = ["run.json", "view.json"];

fn at_hashed_version(name: &str, text: &str) -> String {
    let now = format!("\"ssp_core_version\": \"{}\"", env!("CARGO_PKG_VERSION"));
    assert!(
        text.contains(&now),
        "{name} names the version that wrote it"
    );
    let then = format!("\"ssp_core_version\": \"{HASHED_AT_VERSION}\"");
    text.replace(&now, &then)
}

fn kept_bytes(name: &str, bytes: Vec<u8>) -> Vec<u8> {
    let text = || String::from_utf8(bytes.clone()).unwrap();
    if name.ends_with(METRICS_FILE) {
        return without_psr_benchmark(&text()).into_bytes();
    }
    if VERSIONED.iter().any(|file| name.ends_with(file)) {
        return at_hashed_version(name, &text()).into_bytes();
    }
    bytes
}

fn sha256_of(folder: &Path) -> Map<String, Value> {
    files_in(folder)
        .into_iter()
        .map(|name| {
            let bytes = fs::read(folder.join(&name)).unwrap();
            let kept = kept_bytes(&name, bytes);
            let hex: String = digest(&SHA256, &kept)
                .as_ref()
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect();
            (name, Value::from(hex))
        })
        .collect()
}

#[test]
fn every_file_of_example_a_s_run_keeps_the_bytes_it_had_before_the_attribution() {
    let text = fs::read_to_string(fixtures().join("exposure/example_a_run.sha256.json")).unwrap();
    let kept: Value = serde_json::from_str(&text).unwrap();
    let bench = Bench::examples();
    let (folder, summary) = bench.run(
        &example(),
        fields(date!(2026 - 10 - 26), date!(2026 - 10 - 28)),
    );
    summary.unwrap();
    let mut found = sha256_of(folder.path());
    let added = found.remove(ENTRY_IV_FILE);
    assert!(added.is_some(), "ANA-41 adds {ENTRY_IV_FILE}");
    for name in ["sale_floors.json", "analysis/base/view/fill_ticks.json"] {
        assert!(found.remove(name).is_some(), "SIM-35 adds {name}");
    }
    assert_eq!(found, *kept["files"].as_object().unwrap());
}
