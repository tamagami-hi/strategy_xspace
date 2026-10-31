use super::*;
use crate::archive::layout::{MatrixKind, matrix_day_files};
use crate::archive::matrix::scan::scan_matrix_day;
use crate::registry::log::read_log;
use crate::registry::matrix::{MatrixDerived, derive_matrix};
use crate::registry::rebuild::rebuild_check;
use crate::registry::record::{AttributeRecord, Batch, DayRecord};
use crate::registry::support::{
    expected_with, log_file, matrix_instruments, registered, three_roots, three_roots_days,
};
use crate::registry::writer::RegistryWriter;
use serde_json::Value;
use std::collections::HashMap;
use time::macros::date;

type Seen = (u32, String, String, String);

fn expected_attributes(keys: &[String], matrices: &[&Value]) -> Vec<Seen> {
    let id = |key: &str| keys.iter().position(|found| found == key).unwrap() as u32 + 1;
    let mut latest: HashMap<(u32, &str), String> = HashMap::new();
    let mut records = Vec::new();
    for day in matrices {
        let date = day["date"].as_str().unwrap();
        for (key, values) in matrix_instruments(day) {
            for (name, value) in values {
                let at = (id(&key), name);
                if latest.get(&at) != Some(&value) {
                    latest.insert(at, value.clone());
                    records.push((at.0, name.to_string(), value, date.to_string()));
                }
            }
        }
    }
    records
}

fn written(batches: &[Batch]) -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    let mut writer = RegistryWriter::open(folder.path()).unwrap();
    writer.append(batches).unwrap();
    folder
}

#[test]
fn each_instrument_s_kite_token_and_lot_size_are_recorded_once_as_tickvault_reads_them() {
    let (folder, _) = registered(three_roots().path());
    let read = read_log(&log_file(folder.path()));
    let (chains, matrices) = three_roots_days();
    let want = expected_attributes(&expected_with(&chains, &matrices).keys, &matrices);
    let logged: Vec<Seen> = read
        .batches
        .iter()
        .flat_map(|batch| batch.attributes.iter().map(move |seen| (batch, seen)))
        .map(|(batch, seen)| {
            assert_eq!(
                (seen.first_date, seen.last_date),
                (Some(batch.day.date), Some(batch.day.date))
            );
            let date = batch.day.date.to_string();
            (seen.id, seen.name.clone(), seen.value.clone(), date)
        })
        .collect();
    assert_eq!(logged, want);
    assert_eq!(logged.len(), 45);
    let registry = &read.registry;
    assert_eq!(registry.attribute(269, KITE_TOKEN), Some("519937"));
    assert_eq!(registry.attribute(269, LOT_SIZE), Some("1"));
    assert_eq!(registry.attribute(270, KITE_TOKEN), Some("14200001"));
    assert_eq!(registry.attribute(270, LOT_SIZE), Some("200"));
    assert_eq!(registry.attribute(1, KITE_TOKEN), Some("256265"));
    assert_eq!(registry.attribute(1, LOT_SIZE), None);
    assert_eq!(registry.attribute(2, KITE_TOKEN), None);
}

#[test]
fn a_value_is_recorded_again_only_when_it_differs_from_the_last_one() {
    let archive = three_roots();
    let (folder, _) = registered(archive.path());
    let mut registry = read_log(&log_file(folder.path())).registry;
    let later = date!(2026 - 10 - 30);
    registry
        .apply_batch(&Batch {
            keys: Vec::new(),
            attributes: vec![AttributeRecord {
                id: 269,
                name: KITE_TOKEN.to_string(),
                value: "519936".to_string(),
                first_date: Some(later),
                last_date: Some(later),
            }],
            day: DayRecord {
                date: later,
                source: "STOCKS".to_string(),
                segments: Vec::new(),
                expiry_date: None,
                frames: 0,
                duplicates: 0,
                refused: 0,
                axis_untrusted: false,
                ids: vec![269],
            },
        })
        .unwrap();
    assert_eq!(registry.attribute(269, KITE_TOKEN), Some("519936"));
    let files = matrix_day_files(archive.path(), MatrixKind::Stocks, date!(2026 - 10 - 29))
        .unwrap()
        .unwrap();
    let derived = derive_matrix(&scan_matrix_day(&files), &registry).unwrap();
    let MatrixDerived::Batch(batch) = derived else {
        panic!("the day was not derived: {derived:?}");
    };
    assert!(batch.keys.is_empty());
    let found: Vec<(u32, &str, &str)> = batch
        .attributes
        .iter()
        .map(|seen| (seen.id, seen.name.as_str(), seen.value.as_str()))
        .collect();
    assert_eq!(found, [(269, KITE_TOKEN, "519937")]);
}

#[test]
fn the_rebuild_finds_an_attribute_the_archive_does_not_give() {
    let archive = three_roots();
    let (folder, _) = registered(archive.path());
    let mut batches = read_log(&log_file(folder.path())).batches;
    assert_eq!(batches[7].day.source, "STOCKS");
    assert_eq!(batches[7].attributes.len(), 26);
    batches[7].attributes[0].value = "1".to_string();
    let rebuild = rebuild_check(archive.path(), written(&batches).path());
    assert_eq!((rebuild.source_days, rebuild.keys), (7, 268));
    let difference = rebuild.difference.unwrap();
    assert_eq!(difference.source.as_deref(), Some("STOCKS"));
    assert!(
        difference.detail.starts_with("the batch's attributes is"),
        "{}",
        difference.detail
    );
}
