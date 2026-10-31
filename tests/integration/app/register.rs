use crate::process::run_to_exit;
use serde_json::{Value, json};
use std::fs::{self, File};
use std::path::{Path, PathBuf};

const BINARY: &str = env!("CARGO_BIN_EXE_ssp-app");
const LOG: &str = "registry.v1.log";

pub(crate) fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn archive(root: &str) -> String {
    fixtures().join(root).display().to_string()
}

pub(crate) fn archive_without(left_out: &str) -> tempfile::TempDir {
    let copy = tempfile::tempdir().unwrap();
    let indices = fixtures().join("archive").join("INDICES");
    for folder in fs::read_dir(&indices).unwrap() {
        let folder = folder.unwrap().path();
        let underlying = folder.file_name().unwrap().to_string_lossy().into_owned();
        let target = copy.path().join("INDICES").join(&underlying);
        fs::create_dir_all(&target).unwrap();
        for file in fs::read_dir(&folder).unwrap() {
            let name = file.unwrap().file_name().to_string_lossy().into_owned();
            if !name.starts_with('.') && format!("{underlying}/{name}") != left_out {
                fs::copy(folder.join(&name), target.join(&name)).unwrap();
            }
        }
    }
    copy
}

pub(crate) fn register(archive: &str, registry: &Path) -> (Option<i32>, Value, String) {
    let registry = registry.display().to_string();
    let args = [
        "check",
        "register",
        "--archive",
        archive,
        "--registry",
        &registry,
    ];
    let output = run_to_exit(BINARY, &args, &[]);
    let report = serde_json::from_slice(&output.stdout).unwrap_or(Value::Null);
    (
        output.status.code(),
        report,
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn record_offsets(bytes: &[u8]) -> Vec<usize> {
    let mut offsets = Vec::new();
    let mut offset = 16;
    while offset < bytes.len() {
        offsets.push(offset);
        let length = u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
        offset += 8 + length as usize;
    }
    offsets
}

#[test]
fn the_fixture_archive_registers_and_the_rebuild_reproduces_it() {
    let folder = tempfile::tempdir().unwrap();
    let (code, report, stderr) = register(&archive("archive"), folder.path());
    assert_eq!(code, Some(0), "{stderr}");
    assert_eq!(report["indices_found"], true);
    assert_eq!(
        report["registered"],
        json!({"dates": 4, "source_days": 5, "new_keys": 245})
    );
    assert_eq!(report["already_registered"], 0);
    assert_eq!(report["refused"], json!([]));
    assert_eq!(report["unclassified"], json!([]));
    let registered: Vec<(&str, &str)> = report["registered_source_days"]
        .as_array()
        .unwrap()
        .iter()
        .map(|day| {
            (
                day["underlying"].as_str().unwrap(),
                day["date"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        registered,
        [
            ("NIFTY", "2026-08-27"),
            ("NIFTY", "2026-08-31"),
            ("BANKNIFTY", "2026-09-01"),
            ("NIFTY", "2026-09-01"),
            ("NIFTY", "2026-10-29"),
        ]
    );
    assert_eq!(report["ignored"][0]["reason"], "dotfile");
    assert_eq!(report["ids"]["total"], 245);
    let groups: Vec<(&str, &str, u64, u64, u64)> = report["ids"]["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|group| {
            (
                group["underlying"].as_str().unwrap(),
                group["kind"].as_str().unwrap(),
                group["ids"].as_u64().unwrap(),
                group["first_id"].as_u64().unwrap(),
                group["last_id"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        groups,
        [
            ("BANKNIFTY", "index_option", 14, 28, 41),
            ("BANKNIFTY", "index_spot", 1, 27, 27),
            ("INDIAVIX", "india_vix", 1, 2, 2),
            ("NIFTY", "index_option", 228, 3, 245),
            ("NIFTY", "index_spot", 1, 1, 1),
        ]
    );
    let vix = &report["ids"]["groups"][2];
    assert_eq!(vix["first_key"], "IDX:NSE:INDIAVIX");
    assert_eq!(
        (&vix["first_day_seen"], &vix["last_day_seen"]),
        (&json!("2026-08-27"), &json!("2026-10-29"))
    );
    let bytes = fs::metadata(folder.path().join(LOG)).unwrap().len();
    assert_eq!(report["log"]["bytes"], bytes);
    assert_eq!(
        report["log"]["file"],
        folder.path().join(LOG).display().to_string()
    );
    assert_eq!(
        report["log"]["records"],
        json!({"key": 245, "day": 5, "attribute": 0})
    );
    assert_eq!(report["log"]["truncated_bytes"], 0);
    assert!(report["log"]["created_unix_ms"].as_u64().unwrap() > 1_700_000_000_000);
    assert_eq!(report["rebuild"]["reproduced"], true);
    assert_eq!(
        (
            &report["rebuild"]["source_days"],
            &report["rebuild"]["keys"]
        ),
        (&json!(5), &json!(245))
    );
    assert!(report["rebuild"]["difference"].is_null());
    assert!(report["peak_rss_kib"].as_u64().unwrap() > 0);
    for phase in ["register_ms", "rebuild_ms", "wall_ms"] {
        assert!(report["timing"][phase].as_f64().unwrap() >= 0.0, "{phase}");
    }
    assert!(
        stderr.contains(
            "check register: 5 source-days on 4 dates registered (0 already, 0 refused, \
             0 unclassified), 245 new keys, 245 ids"
        ),
        "{stderr}"
    );
    assert!(
        stderr.contains("rebuild reproduced over 5 source-days"),
        "{stderr}"
    );
}

#[test]
fn a_second_run_registers_nothing_and_leaves_the_file_unchanged() {
    let folder = tempfile::tempdir().unwrap();
    assert_eq!(register(&archive("archive"), folder.path()).0, Some(0));
    let before = fs::read(folder.path().join(LOG)).unwrap();
    let (code, report, stderr) = register(&archive("archive"), folder.path());
    assert_eq!(code, Some(0), "{stderr}");
    assert_eq!(
        report["registered"],
        json!({"dates": 0, "source_days": 0, "new_keys": 0})
    );
    assert_eq!(report["already_registered"], 5);
    assert_eq!(report["registered_source_days"], json!([]));
    assert_eq!(report["rebuild"]["reproduced"], true);
    assert_eq!(fs::read(folder.path().join(LOG)).unwrap(), before);
}

#[test]
fn a_registry_folder_that_does_not_exist_or_is_not_named_is_a_usage_error() {
    let parent = tempfile::tempdir().unwrap();
    let missing = parent.path().join("registry");
    let (code, report, stderr) = register(&archive("archive"), &missing);
    assert_eq!(code, Some(2), "{stderr}");
    assert!(report.is_null());
    assert!(stderr.contains("does not exist"), "{stderr}");
    assert!(stderr.contains("usage: ssp-app"), "{stderr}");
    assert!(!missing.exists());
    let fixture = archive("archive");
    let output = run_to_exit(BINARY, &["check", "register", "--archive", &fixture], &[]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("check register needs --registry"),
        "{stderr}"
    );
}

#[test]
fn a_registry_with_a_bad_record_is_refused_and_left_unchanged() {
    let folder = tempfile::tempdir().unwrap();
    assert_eq!(register(&archive("archive"), folder.path()).0, Some(0));
    let path = folder.path().join(LOG);
    let mut bytes = fs::read(&path).unwrap();
    let middle = record_offsets(&bytes)[30];
    bytes[middle + 12] ^= 0x01;
    fs::write(&path, &bytes).unwrap();
    let (code, report, stderr) = register(&archive("archive"), folder.path());
    assert_eq!(code, Some(1), "{stderr}");
    assert!(report.is_null());
    assert!(stderr.contains(&format!("offset {middle}")), "{stderr}");
    assert_eq!(fs::read(&path).unwrap(), bytes);
}

#[test]
fn a_held_lock_refuses_the_registry() {
    let folder = tempfile::tempdir().unwrap();
    let lock = File::create(folder.path().join("registry.lock")).unwrap();
    lock.try_lock().unwrap();
    let (code, report, stderr) = register(&archive("archive"), folder.path());
    assert_eq!(code, Some(1), "{stderr}");
    assert!(report.is_null());
    assert!(stderr.contains("locked"), "{stderr}");
    assert!(!folder.path().join(LOG).exists());
    lock.unlock().unwrap();
}

#[test]
fn a_day_refused_whole_exits_1_and_is_listed() {
    let folder = tempfile::tempdir().unwrap();
    let (code, report, stderr) = register(&archive("broken/segments_disagree"), folder.path());
    assert_eq!(code, Some(1), "{stderr}");
    let refused = &report["refused"];
    assert_eq!(refused.as_array().unwrap().len(), 1);
    assert_eq!(
        (&refused[0]["underlying"], &refused[0]["date"]),
        (&json!("NIFTY"), &json!("2026-09-02"))
    );
    assert_eq!(refused[0]["error"]["kind"], "segments_disagree");
    assert!(
        refused[0]["error"]["detail"]
            .as_str()
            .unwrap()
            .contains("2026-09-15")
    );
    assert_eq!(report["registered"]["source_days"], 0);
    assert_eq!(report["log"]["bytes"], 16);
    assert_eq!(report["rebuild"]["reproduced"], true);
    assert!(
        stderr.contains("(0 already, 1 refused, 0 unclassified)"),
        "{stderr}"
    );
}

#[test]
fn a_rebuild_that_differs_exits_1_and_names_the_day() {
    let folder = tempfile::tempdir().unwrap();
    assert_eq!(register(&archive("archive"), folder.path()).0, Some(0));
    let before = fs::read(folder.path().join(LOG)).unwrap();
    let without = archive_without("NIFTY/2026-10-29.bin.zst");
    let (code, report, stderr) = register(&without.path().display().to_string(), folder.path());
    assert_eq!(code, Some(1), "{stderr}");
    assert_eq!(
        report["registered"],
        json!({"dates": 0, "source_days": 0, "new_keys": 0})
    );
    assert_eq!(report["already_registered"], 4);
    assert_eq!(report["refused"], json!([]));
    assert_eq!(report["ids"]["total"], 245);
    let rebuild = &report["rebuild"];
    assert_eq!(rebuild["reproduced"], false);
    assert_eq!(
        (&rebuild["source_days"], &rebuild["keys"]),
        (&json!(4), &json!(43))
    );
    let difference = &rebuild["difference"];
    assert_eq!(
        (&difference["date"], &difference["source"]),
        (&json!("2026-10-29"), &json!("INDICES/NIFTY"))
    );
    assert!(
        difference["detail"]
            .as_str()
            .unwrap()
            .contains("no INDICES/NIFTY file for 2026-10-29"),
        "{difference}"
    );
    assert!(
        stderr.contains("rebuild differs over 4 source-days"),
        "{stderr}"
    );
    assert_eq!(fs::read(folder.path().join(LOG)).unwrap(), before);
}

#[test]
fn an_unclassified_index_is_listed_and_leaves_the_exit_code_alone() {
    let copy = archive_without("");
    let folder = copy.path().join("INDICES/NIFTYNXT50");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("2026-10-29.bin.zst"), b"").unwrap();
    let registry = tempfile::tempdir().unwrap();
    let (code, report, stderr) = register(&copy.path().display().to_string(), registry.path());
    assert_eq!(code, Some(0), "{stderr}");
    assert_eq!(
        report["unclassified"],
        json!([{"source": "INDICES/NIFTYNXT50", "underlying": "NIFTYNXT50", "date": "2026-10-29"}])
    );
    assert_eq!(report["refused"], json!([]));
    assert_eq!(report["ids"]["total"], 245);
    assert_eq!(report["rebuild"]["reproduced"], true);
    assert!(
        stderr.contains("(0 already, 0 refused, 1 unclassified)"),
        "{stderr}"
    );
}

#[test]
fn an_archive_without_indices_exits_1_and_creates_no_registry() {
    let empty = tempfile::tempdir().unwrap();
    let folder = tempfile::tempdir().unwrap();
    let (code, report, stderr) = register(&empty.path().display().to_string(), folder.path());
    assert_eq!(code, Some(1), "{stderr}");
    assert_eq!(report["indices_found"], false);
    assert!(report["log"].is_null());
    assert!(report["rebuild"].is_null());
    assert!(stderr.contains("no INDICES folder"), "{stderr}");
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
}
