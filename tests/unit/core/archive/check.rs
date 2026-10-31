use super::*;
use crate::archive::support::{day, day_file, days, fixtures, manifest, named, named_counts};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use time::macros::date;

fn report(filter: &Filter) -> Report {
    decode_archive(&fixtures().join("archive"), filter).unwrap()
}

fn keys(value: &Value) -> BTreeSet<&str> {
    value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect()
}

fn listed(names: &str) -> BTreeSet<&str> {
    names.split_whitespace().collect()
}

#[test]
fn the_report_over_the_fixture_archive_agrees_with_the_manifest() {
    let found = report(&Filter::default());
    assert!(found.complete());
    let archive_days: Vec<&Value> = days().iter().filter(|d| d["root"] == "archive").collect();
    assert_eq!(found.days.len(), archive_days.len());
    for (reported, expected) in found.days.iter().zip(archive_days) {
        let label = format!("{} {}", reported.underlying, reported.date);
        assert_eq!(
            reported.underlying,
            expected["underlying"].as_str().unwrap()
        );
        assert_eq!(reported.date, expected["date"].as_str().unwrap());
        assert_eq!(
            reported.expiry_date.as_deref(),
            expected["expiry_date"].as_str(),
            "{label}"
        );
        assert_eq!(
            reported.axis_untrusted,
            expected["axis_untrusted"].as_bool().unwrap(),
            "{label}"
        );
        assert_eq!(
            reported.kept_frames,
            expected["kept"].as_array().unwrap().len() as u64
        );
        assert_eq!(
            reported.duplicates,
            expected["duplicates"].as_u64().unwrap(),
            "{label}"
        );
        let refused: u64 = named_counts(&expected["refused"]).values().sum();
        assert_eq!(reported.refused_frames, refused, "{label}");
        let kept = expected["kept"].as_array().unwrap();
        assert_eq!(
            reported.first_timestamp_ms,
            kept.first().and_then(|k| k["timestamp_ms"].as_u64())
        );
        assert_eq!(
            reported.last_timestamp_ms,
            kept.last().and_then(|k| k["timestamp_ms"].as_u64())
        );
        assert!(reported.error.is_none(), "{label}");
        for segment in &reported.segments {
            let written = day_file(expected, &segment.file);
            let tickvault = &written["tickvault_scan"];
            assert_eq!(segment.data_frames, tickvault["frames"].as_u64().unwrap());
            assert_eq!(
                segment.first_timestamp_ms,
                tickvault["first_timestamp_ms"].as_u64()
            );
            assert_eq!(
                segment.last_timestamp_ms,
                tickvault["last_timestamp_ms"].as_u64()
            );
            assert_eq!(
                segment.torn_tail.is_some(),
                tickvault["truncated"].as_bool().unwrap()
            );
            assert_eq!(segment.records, written["records"].as_u64().unwrap());
            assert_eq!(segment.raw_bytes, written["raw_bytes"].as_u64().unwrap());
            assert_eq!(
                segment.compressed_bytes,
                written["compressed_bytes"].as_u64().unwrap()
            );
            assert_eq!(
                segment.sequence_resets,
                written["sequence_resets"].as_u64().unwrap()
            );
            let header = &written["header"];
            assert_eq!(
                segment.schema_version.map(u64::from),
                header["schema_version"].as_u64()
            );
            assert_eq!(
                segment.trading_date.as_deref(),
                header["trading_date"].as_str()
            );
            assert_eq!(
                segment.expiry_date.as_deref(),
                header["expiry_date"].as_str()
            );
            assert_eq!(segment.underlying.as_deref(), header["underlying"].as_str());
            assert_eq!(segment.tickvault_rate, header["risk_free_rate"].as_f64());
        }
    }
}

#[test]
fn the_totals_sum_the_days_and_name_the_untrusted_ones() {
    let found = report(&Filter::default());
    let totals = &found.totals;
    assert_eq!((totals.files, totals.files_refused), (6, 0));
    assert_eq!((totals.days, totals.days_refused), (5, 0));
    assert_eq!(
        (totals.kept_frames, totals.duplicates, totals.refused_frames),
        (37, 4, 6)
    );
    assert_eq!(
        totals.refusals,
        [("header_axis_mismatch", 6)].into_iter().collect()
    );
    assert_eq!(totals.torn_tails, 0);
    let records: u64 = found
        .days
        .iter()
        .flat_map(|d| &d.segments)
        .map(|s| s.records)
        .sum();
    assert_eq!(totals.records, records);
    assert_eq!(totals.data_frames, records - 6);
    assert_eq!(
        totals.axis_untrusted_days,
        [(
            "NIFTY".to_string(),
            vec!["2026-08-27".to_string(), "2026-08-31".to_string()]
        )]
        .into_iter()
        .collect()
    );
    let compressed: u64 = manifest()["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["root"] == "archive")
        .map(|f| f["compressed_bytes"].as_u64().unwrap())
        .sum();
    assert_eq!(totals.compressed_bytes, compressed);
    assert!(totals.decode_ms > 0.0);
    assert!(totals.raw_mb_per_s.is_some_and(|rate| rate > 0.0));
}

#[test]
fn the_dotfile_is_listed_as_ignored() {
    let found = report(&Filter::default());
    assert_eq!(found.ignored.len(), 1);
    assert_eq!(
        found.ignored[0].path,
        "INDICES/NIFTY/.2026-10-29.bin.zst.k3j2.tmp"
    );
    assert_eq!(found.ignored[0].reason, "dotfile");
}

#[test]
fn the_filters_choose_the_underlying_and_the_inclusive_dates() {
    let dates = |filter: Filter| -> Vec<String> {
        report(&filter)
            .days
            .iter()
            .map(|d| format!("{} {}", d.underlying, d.date))
            .collect()
    };
    let nifty = Some(named("NIFTY"));
    assert_eq!(
        dates(Filter {
            underlying: Some(named("BANKNIFTY")),
            ..Filter::default()
        }),
        ["BANKNIFTY 2026-09-01"]
    );
    assert_eq!(
        dates(Filter {
            from: Some(date!(2026 - 09 - 01)),
            ..Filter::default()
        }),
        [
            "BANKNIFTY 2026-09-01",
            "NIFTY 2026-09-01",
            "NIFTY 2026-10-29"
        ]
    );
    assert_eq!(
        dates(Filter {
            to: Some(date!(2026 - 08 - 31)),
            ..Filter::default()
        }),
        ["NIFTY 2026-08-27", "NIFTY 2026-08-31"]
    );
    let one = Filter {
        underlying: nifty,
        from: Some(date!(2026 - 09 - 01)),
        to: Some(date!(2026 - 09 - 01)),
    };
    assert_eq!(dates(one), ["NIFTY 2026-09-01"]);
    let filtered = report(&Filter {
        underlying: nifty,
        from: Some(date!(2026 - 08 - 28)),
        to: None,
    });
    let value = serde_json::to_value(&filtered).unwrap();
    assert_eq!(
        value["filter"],
        json!({"underlying": "NIFTY", "from": "2026-08-28", "to": null})
    );
}

#[test]
fn an_underlying_without_a_folder_is_refused_before_anything_is_read() {
    let error = decode_archive(
        &fixtures().join("archive"),
        &Filter {
            underlying: Some(named("SENSEX")),
            ..Filter::default()
        },
    )
    .unwrap_err();
    assert_eq!(
        error.to_string(),
        "the archive has no folder INDICES/SENSEX"
    );
}

#[test]
fn a_root_without_indices_gives_an_empty_report_that_is_not_complete() {
    let empty = tempfile::tempdir().unwrap();
    let found = decode_archive(empty.path(), &Filter::default()).unwrap();
    assert!(found.days.is_empty());
    assert!(!found.complete());
    assert!(!found.indices_found());
}

#[test]
fn a_refused_file_and_a_refused_day_make_the_report_incomplete() {
    for (case, error) in [
        ("zstd_truncated", "file_refused"),
        ("segments_disagree", "segments_disagree"),
    ] {
        let found = decode_archive(
            &fixtures().join(format!("broken/{case}")),
            &Filter::default(),
        )
        .unwrap();
        assert!(!found.complete(), "{case}");
        assert_eq!(found.totals.days_refused, 1);
        assert_eq!(found.days[0].error.as_ref().map(|e| e.kind), Some(error));
        assert_eq!(found.days[0].kept_frames, 0);
        let expected = day(&format!("broken/{case}"), "NIFTY", "2026-09-02");
        assert_eq!(
            found.days[0].axis_untrusted,
            expected["axis_untrusted"].as_bool().unwrap()
        );
    }
    let truncated = decode_archive(
        &fixtures().join("broken/zstd_truncated"),
        &Filter::default(),
    )
    .unwrap();
    let segment = &truncated.days[0].segments[0];
    assert_eq!(segment.error.as_ref().map(|e| e.kind), Some("read"));
    assert_eq!(truncated.totals.files_refused, 1);
}

#[test]
fn a_torn_tail_is_reported_with_its_place() {
    let found =
        decode_archive(&fixtures().join("broken/torn_payload"), &Filter::default()).unwrap();
    assert!(found.complete());
    assert_eq!(found.totals.torn_tails, 1);
    let value = serde_json::to_value(&found.days[0].segments[0]).unwrap();
    assert_eq!(
        value["torn_tail"],
        json!({"offset": 13_821, "declared_len": 1_524, "available": 1_428})
    );
}

#[test]
fn the_json_has_the_planned_fields_and_dates_as_strings() {
    let value = serde_json::to_value(report(&Filter::default())).unwrap();
    assert_eq!(
        keys(&value),
        listed("archive version filter days matrix_days ignored totals")
    );
    assert_eq!(value["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(keys(&value["filter"]), listed("underlying from to"));
    let day = &value["days"][2];
    assert_eq!(
        keys(day),
        listed(
            "underlying date expiry_date axis_untrusted schema_versions kept_frames duplicates \
             refused_frames first_timestamp_ms last_timestamp_ms raw_bytes decode_ms raw_mb_per_s \
             error segments"
        )
    );
    assert_eq!(
        (day["date"].clone(), day["expiry_date"].clone()),
        (json!("2026-08-31"), json!("2026-09-01"))
    );
    assert_eq!(day["schema_versions"], json!([1, 2]));
    assert_eq!(
        keys(&day["segments"][1]),
        listed(
            "file segment schema_version trading_date underlying expiry_date tickvault_rate \
             compressed_bytes raw_bytes records data_frames first_timestamp_ms last_timestamp_ms \
             torn_tail valid_frames refusals sequence_resets decode_ms raw_mb_per_s error"
        )
    );
    assert_eq!(
        day["segments"][1]["file"],
        "INDICES/NIFTY/2026-08-31.p2.bin.zst"
    );
    assert_eq!(day["segments"][1]["segment"], 2);
    assert_eq!(day["segments"][1]["trading_date"], "2026-08-31");
    assert_eq!(keys(&value["ignored"][0]), listed("path reason"));
    assert_eq!(
        keys(&value["totals"]),
        listed(
            "files files_refused days days_refused records data_frames kept_frames duplicates \
             refused_frames refusals torn_tails axis_untrusted_days compressed_bytes raw_bytes \
             decode_ms raw_mb_per_s"
        )
    );
    assert_eq!(
        value["days"][1]["segments"][0]["refusals"],
        json!({"header_axis_mismatch": 6})
    );
    let refused =
        decode_archive(&fixtures().join("broken/date_mismatch"), &Filter::default()).unwrap();
    let refused = serde_json::to_value(refused).unwrap();
    assert_eq!(keys(&refused["days"][0]["error"]), listed("kind detail"));
    assert_eq!(
        refused["days"][0]["segments"][0]["error"]["kind"],
        "header_mismatch"
    );
}
