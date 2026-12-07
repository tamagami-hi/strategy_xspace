use crate::register::{archive_without, fixtures, register};
use serde_json::json;
use std::fs;

const LIST: &str = "withdrawn.v1.json";

#[test]
fn check_register_takes_a_listed_source_day_as_withdrawn_and_says_how_many() {
    let folder = tempfile::tempdir().unwrap();
    let archive = fixtures().join("archive").display().to_string();
    assert_eq!(register(&archive, folder.path()).0, Some(0));
    let without = archive_without("NIFTY/2026-10-29.bin.zst");
    let without = without.path().display().to_string();
    let (code, report, stderr) = register(&without, folder.path());
    assert_eq!(code, Some(1), "{stderr}");
    assert_eq!(report["rebuild"]["withdrawn"], 0);
    let day = json!({"date": "2026-10-29", "source": "INDICES/NIFTY", "reason": "moved aside"});
    let list = json!({ "source_days": [day] }).to_string();
    fs::write(folder.path().join(LIST), list).unwrap();
    let (code, report, stderr) = register(&without, folder.path());
    assert_eq!(code, Some(0), "{stderr}");
    let rebuild = &report["rebuild"];
    assert_eq!(rebuild["reproduced"], true);
    assert_eq!(
        (
            &rebuild["source_days"],
            &rebuild["keys"],
            &rebuild["withdrawn"]
        ),
        (&json!(4), &json!(43), &json!(1))
    );
    assert!(
        stderr.contains("rebuild reproduced over 4 source-days, 1 taken as withdrawn"),
        "{stderr}"
    );
}
