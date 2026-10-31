use crate::register::{archive_without, fixtures, register};
use serde_json::{Value, json};
use std::fs;

fn copy_beside(archive: &tempfile::TempDir, files: &[(&str, &str)]) {
    for (from, to) in files {
        let target = archive.path().join(to);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::copy(fixtures().join(from), target).unwrap();
    }
}

pub(crate) fn three_roots() -> tempfile::TempDir {
    let archive = archive_without("");
    copy_beside(
        &archive,
        &[
            (
                "sensex/INDICES/SENSEX/2026-10-29.bin.zst",
                "INDICES/SENSEX/2026-10-29.bin.zst",
            ),
            (
                "matrix/INDICES_FnO/2026-10-29.bin.zst",
                "INDICES_FnO/2026-10-29.bin.zst",
            ),
            (
                "matrix/STOCKS/2026-10-29.bin.zst",
                "STOCKS/2026-10-29.bin.zst",
            ),
            (
                "matrix/STOCKS/2026-10-29.p2.bin.zst",
                "STOCKS/2026-10-29.p2.bin.zst",
            ),
            (
                "matrix/STOCKS/.2026-10-29.bin.zst.q7w1.tmp",
                "STOCKS/.2026-10-29.bin.zst.q7w1.tmp",
            ),
        ],
    );
    archive
}

fn group<'a>(report: &'a Value, underlying: &str, kind: &str) -> &'a Value {
    report["ids"]["groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|group| group["underlying"] == underlying && group["kind"] == kind)
        .unwrap_or_else(|| panic!("no group {underlying} {kind}"))
}

#[test]
fn the_matrices_register_after_the_chains_and_the_rebuild_reproduces_them() {
    let archive = three_roots();
    let registry = tempfile::tempdir().unwrap();
    let (code, report, stderr) = register(&archive.path().display().to_string(), registry.path());
    assert_eq!(code, Some(0), "{stderr}");
    assert_eq!(
        report["registered"],
        json!({"dates": 4, "source_days": 8, "new_keys": 281})
    );
    let days = report["registered_source_days"].as_array().unwrap();
    assert_eq!(days.len(), 8);
    assert_eq!(
        days[6..],
        [
            json!({"source": "INDICES_FnO", "date": "2026-10-29"}),
            json!({"source": "STOCKS", "date": "2026-10-29"}),
        ]
    );
    assert_eq!(
        days[5],
        json!({"source": "INDICES/SENSEX", "underlying": "SENSEX", "date": "2026-10-29"})
    );
    assert_eq!(report["ids"]["total"], 281);
    let ranges = [
        ("NIFTY", "index_future", 3, 261, 263),
        ("SENSEX", "index_future", 2, 267, 268),
        ("M&M", "stock", 1, 269, 269),
        ("M&M", "stock_future", 3, 270, 272),
        ("ABB", "stock_future", 1, 281, 281),
    ];
    for (underlying, kind, ids, first, last) in ranges {
        let found = group(&report, underlying, kind);
        assert_eq!(
            (&found["ids"], &found["first_id"], &found["last_id"]),
            (&json!(ids), &json!(first), &json!(last)),
            "{underlying} {kind}"
        );
    }
    assert_eq!(group(&report, "M&M", "stock")["first_key"], "EQ:NSE:M&M");
    assert_eq!(
        report["log"]["records"],
        json!({"key": 281, "day": 8, "attribute": 45})
    );
    assert_eq!(
        report["ignored"],
        json!([{"path": "STOCKS/.2026-10-29.bin.zst.q7w1.tmp", "reason": "dotfile"}])
    );
    assert_eq!(report["rebuild"]["reproduced"], true);
    assert_eq!(
        (
            &report["rebuild"]["source_days"],
            &report["rebuild"]["keys"]
        ),
        (&json!(8), &json!(281))
    );
    assert!(
        stderr.contains(
            "check register: 8 source-days on 4 dates registered (0 already, 0 refused, \
             0 unclassified), 281 new keys, 281 ids"
        ),
        "{stderr}"
    );
}

#[test]
fn a_refused_or_unclassified_matrix_day_is_listed_by_its_source() {
    let archive = archive_without("");
    copy_beside(
        &archive,
        &[
            (
                "matrix_names/colon/STOCKS/2026-10-29.bin.zst",
                "STOCKS/2026-10-29.bin.zst",
            ),
            (
                "matrix_names/unclassified/INDICES_FnO/2026-10-29.bin.zst",
                "INDICES_FnO/2026-10-29.bin.zst",
            ),
        ],
    );
    let registry = tempfile::tempdir().unwrap();
    let (code, report, stderr) = register(&archive.path().display().to_string(), registry.path());
    assert_eq!(code, Some(1), "{stderr}");
    let refused = &report["refused"];
    assert_eq!(refused.as_array().unwrap().len(), 1);
    assert_eq!(
        (&refused[0]["source"], &refused[0]["date"]),
        (&json!("STOCKS"), &json!("2026-10-29"))
    );
    assert!(refused[0]["underlying"].is_null());
    assert_eq!(refused[0]["error"]["kind"], "not_a_tradingsymbol");
    assert_eq!(
        report["unclassified"],
        json!([{"source": "INDICES_FnO", "date": "2026-10-29", "underlyings": ["NIFTYNXT50"]}])
    );
    assert_eq!(report["ids"]["total"], 245);
    assert_eq!(report["rebuild"]["reproduced"], true);
    assert!(
        stderr.contains("(0 already, 1 refused, 1 unclassified)"),
        "{stderr}"
    );
}
