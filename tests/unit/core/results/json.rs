use super::*;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sample {
    days: u32,
    names: BTreeMap<String, i64>,
}

fn sample() -> Sample {
    Sample {
        days: 61,
        names: BTreeMap::from([("b".to_string(), 2), ("a".to_string(), 1)]),
    }
}

#[test]
fn a_json_file_carries_ssp_schema_2_and_reads_back() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("metrics.json");
    write_json(&path, &sample()).unwrap();
    let value: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(value["ssp_schema"], Value::from(2));
    assert_eq!(read_json::<Sample>(&path).unwrap(), sample());
}

#[test]
fn the_same_value_writes_the_same_bytes() {
    let folder = tempfile::tempdir().unwrap();
    let (first, second) = (folder.path().join("a.json"), folder.path().join("b.json"));
    write_json(&first, &sample()).unwrap();
    write_json(&second, &sample()).unwrap();
    assert_eq!(fs::read(&first).unwrap(), fs::read(&second).unwrap());
}

#[test]
fn another_or_a_missing_ssp_schema_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("view.json");
    fs::write(&path, r#"{"ssp_schema": 1, "days": 1, "names": {}}"#).unwrap();
    let refused = read_json::<Sample>(&path).unwrap_err();
    assert!(
        matches!(&refused, ResultsError::UnknownSchema { found, expected: 2 } if found == "1"),
        "{refused}"
    );
    fs::write(&path, r#"{"days": 1, "names": {}}"#).unwrap();
    assert!(matches!(
        read_json::<Sample>(&path),
        Err(ResultsError::NoSchema)
    ));
    fs::write(&path, "[1]").unwrap();
    assert!(matches!(
        read_json::<Sample>(&path),
        Err(ResultsError::NotAnObject)
    ));
    assert!(matches!(
        write_json(&path, &[1, 2]),
        Err(ResultsError::NotAnObject)
    ));
}
