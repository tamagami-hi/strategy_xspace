use crate::archive::support::fixtures;
use crate::backtest::support::{Bench, example, fields, files_in};
use aws_lc_rs::digest::{SHA256, digest};
use serde_json::{Map, Value};
use std::fs;
use std::path::Path;
use time::macros::date;

fn sha256_of(folder: &Path) -> Map<String, Value> {
    files_in(folder)
        .into_iter()
        .map(|name| {
            let bytes = fs::read(folder.join(&name)).unwrap();
            let hex: String = digest(&SHA256, &bytes)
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
    assert_eq!(
        sha256_of(folder.path()),
        *kept["files"].as_object().unwrap()
    );
}
