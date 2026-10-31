use crate::archive::check::{Filter, Report, decode_archive};
use crate::archive::layout::Underlying;
use crate::archive::matrix::support::{matrix_day, matrix_file};
use crate::archive::support::fixtures;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use time::macros::date;

fn decoded(root: &str, filter: &Filter) -> Report {
    decode_archive(&fixtures().join(root), filter).unwrap()
}

fn keys(value: &Value) -> BTreeSet<&str> {
    value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect()
}

#[test]
fn the_matrix_folders_decode_whole_and_agree_with_the_manifest() {
    let found = decoded("matrix", &Filter::default());
    assert!(!found.indices_found());
    assert!(found.days.is_empty());
    let sources: Vec<(&str, &str)> = found
        .matrix_days
        .iter()
        .map(|day| (day.source, day.date.as_str()))
        .collect();
    assert_eq!(
        sources,
        [("INDICES_FnO", "2026-10-29"), ("STOCKS", "2026-10-29")]
    );
    for day in &found.matrix_days {
        let want = matrix_day("matrix", day.source);
        assert_eq!(
            Some(day.kept_frames),
            want["kept"].as_array().map(|k| k.len() as u64)
        );
        assert_eq!(Some(day.duplicates), want["duplicates"].as_u64());
        assert_eq!(day.refused_frames, 0);
        assert_eq!(day.error, None);
        assert_eq!(day.schema_versions, [1]);
        let kept = want["kept"].as_array().unwrap();
        assert_eq!(day.first_timestamp_ms, kept[0]["timestamp_ms"].as_u64());
        assert_eq!(
            day.last_timestamp_ms,
            kept[kept.len() - 1]["timestamp_ms"].as_u64()
        );
        let files: Vec<&str> = day.segments.iter().map(|s| s.file.as_str()).collect();
        let listed: Vec<&str> = want["segments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap())
            .collect();
        assert_eq!(files, listed);
        for segment in &day.segments {
            let file = matrix_file(&format!("matrix/{}", segment.file));
            let header = &file["header"];
            let rows = header["rows"].as_array().unwrap();
            assert_eq!(Some(segment.records), file["records"].as_u64());
            assert_eq!(
                Some(segment.data_frames),
                file["tickvault_scan"]["frames"].as_u64()
            );
            assert_eq!(Some(segment.raw_bytes), file["raw_bytes"].as_u64());
            assert_eq!(
                Some(segment.compressed_bytes),
                file["compressed_bytes"].as_u64()
            );
            assert_eq!(segment.rows, Some(rows.len()));
            let futures: u64 = rows.iter().map(|r| r["futures"].as_u64().unwrap()).sum();
            assert_eq!(segment.futures.map(|f| f as u64), Some(futures));
            assert_eq!(segment.tickvault_rate, header["risk_free_rate"].as_f64());
            assert_eq!(
                segment.trading_date.as_deref(),
                header["trading_date"].as_str()
            );
            assert_eq!(
                Some(segment.sequence_resets),
                file["sequence_resets"].as_u64()
            );
            assert_eq!(segment.schema_version, Some(1));
        }
    }
    let totals = &found.totals;
    assert_eq!((totals.files, totals.files_refused), (3, 0));
    assert_eq!((totals.days, totals.days_refused), (2, 0));
    assert_eq!(
        (totals.kept_frames, totals.duplicates, totals.refused_frames),
        (10, 1, 0)
    );
    assert_eq!(totals.data_frames, 11);
    assert_eq!(totals.records, 14);
    assert!(totals.axis_untrusted_days.is_empty());
    let ignored: Vec<(&str, &str)> = found
        .ignored
        .iter()
        .map(|i| (i.path.as_str(), i.reason))
        .collect();
    assert_eq!(
        ignored,
        [("STOCKS/.2026-10-29.bin.zst.q7w1.tmp", "dotfile")]
    );
}

#[test]
fn the_matrix_json_has_its_planned_fields() {
    let value = serde_json::to_value(decoded("matrix", &Filter::default())).unwrap();
    assert_eq!(value["matrix_days"].as_array().map(Vec::len), Some(2));
    let day = &value["matrix_days"][1];
    assert_eq!(day["segments"].as_array().map(Vec::len), Some(2));
    assert_eq!(
        keys(day),
        "source date schema_versions kept_frames duplicates refused_frames first_timestamp_ms \
         last_timestamp_ms raw_bytes decode_ms raw_mb_per_s error segments"
            .split_whitespace()
            .collect()
    );
    assert_eq!(day["source"], "STOCKS");
    assert_eq!(
        keys(&day["segments"][1]),
        "file segment schema_version trading_date rows futures tickvault_rate compressed_bytes \
         raw_bytes records data_frames first_timestamp_ms last_timestamp_ms torn_tail valid_frames \
         refusals sequence_resets decode_ms raw_mb_per_s error"
            .split_whitespace()
            .collect()
    );
    assert_eq!(day["segments"][1]["file"], "STOCKS/2026-10-29.p2.bin.zst");
    assert_eq!(day["segments"][1]["segment"], 2);
    assert_eq!(day["segments"][1]["rows"], 4);
    assert_eq!(day["segments"][1]["futures"], 9);
    assert_eq!(day["segments"][0]["sequence_resets"], 1);
}

#[test]
fn an_underlying_or_a_date_filter_leaves_out_what_it_does_not_name() {
    let nifty = Filter {
        underlying: Underlying::from_name("NIFTY"),
        ..Filter::default()
    };
    assert!(decoded("matrix", &nifty).matrix_days.is_empty());
    let later = Filter {
        from: Some(date!(2026 - 10 - 30)),
        ..Filter::default()
    };
    assert!(decoded("matrix", &later).matrix_days.is_empty());
    let earlier = Filter {
        to: Some(date!(2026 - 10 - 28)),
        ..Filter::default()
    };
    assert!(decoded("matrix", &earlier).matrix_days.is_empty());
    let that_day = Filter {
        from: Some(date!(2026 - 10 - 29)),
        to: Some(date!(2026 - 10 - 29)),
        ..Filter::default()
    };
    assert_eq!(decoded("matrix", &that_day).matrix_days.len(), 2);
}

#[test]
fn a_refused_matrix_file_refuses_its_day_in_the_report() {
    let found = decoded("matrix_broken/unknown_schema", &Filter::default());
    assert_eq!(
        (found.totals.files_refused, found.totals.days_refused),
        (1, 1)
    );
    let value = serde_json::to_value(&found).unwrap();
    let day = &value["matrix_days"][0];
    assert_eq!(day["error"]["kind"], "file_refused");
    assert_eq!(day["segments"][0]["error"]["kind"], "unknown_schema");
    assert_eq!(day["segments"][0]["schema_version"], 2);
    assert_eq!(day["segments"][0]["rows"], json!(null));
    assert_eq!(day["kept_frames"], 0);
    let refused = decoded("matrix_broken/depth_levels", &Filter::default());
    assert_eq!(
        refused.totals.refusals,
        [("depth_levels", 1)].into_iter().collect()
    );
    assert_eq!(refused.totals.files_refused, 0);
    let torn = decoded("matrix_broken/torn_payload", &Filter::default());
    assert_eq!(torn.totals.torn_tails, 1);
}
