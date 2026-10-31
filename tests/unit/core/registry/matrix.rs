use crate::archive::layout::MatrixKind;
use crate::archive::matrix::support::matrix_day;
use crate::archive::support::{fixtures, manifest, named};
use crate::registry::rebuild::rebuild_check;
use crate::registry::register::register_archive;
use crate::registry::support::{
    ARCHIVE_FILES, archive_copy, archive_days, copy_into, expected, expected_with, log_file,
    logged, registered, three_roots, three_roots_days,
};
use crate::registry::writer::RegistryWriter;
use serde_json::Value;
use std::fs;
use time::Date;
use time::macros::date;

const OCTOBER_29: Date = date!(2026 - 10 - 29);

fn naming_case(case: &str) -> &'static Value {
    manifest()["matrix_names"]["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|found| found["case"] == case)
        .unwrap_or_else(|| panic!("{case} is not a naming case"))
}

fn with_naming_cases(cases: &[&str]) -> tempfile::TempDir {
    let archive = archive_copy(&ARCHIVE_FILES);
    let paths: Vec<&str> = cases
        .iter()
        .map(|case| naming_case(case)["path"].as_str().unwrap())
        .collect();
    copy_into(archive.path(), &paths);
    archive
}

#[test]
fn the_matrix_days_register_after_the_chains_with_the_keys_the_manifest_derives() {
    let archive = three_roots();
    let (folder, registration) = registered(archive.path());
    let (chains, matrices) = three_roots_days();
    let want = expected_with(&chains, &matrices);
    let (keys, days) = logged(folder.path());
    assert_eq!(keys, want.keys);
    assert_eq!(days, want.days);
    assert_eq!(
        (
            registration.dates,
            registration.source_days,
            registration.new_keys
        ),
        (4, 8, 281)
    );
    let registered: Vec<(MatrixKind, Date)> = registration
        .matrix_registered
        .iter()
        .map(|day| (day.kind, day.date))
        .collect();
    assert_eq!(
        registered,
        [
            (MatrixKind::IndexFno, OCTOBER_29),
            (MatrixKind::Stocks, OCTOBER_29)
        ]
    );
    assert!(registration.matrix_refused.is_empty());
    assert!(registration.matrix_unclassified.is_empty());
    assert_eq!(registration.registered.len(), 6);
}

#[test]
fn each_row_gives_its_spot_then_its_futures_under_the_keys_the_plan_spells() {
    let (folder, _) = registered(three_roots().path());
    let (keys, days) = logged(folder.path());
    let id = |key: &str| keys.iter().position(|found| found == key).map(|at| at + 1);
    assert_eq!(keys.len(), 281);
    assert_eq!(id("IDX:NSE:NIFTY"), Some(1));
    assert_eq!(id("FUT:NFO:NIFTY:2026-11-24"), Some(261));
    assert_eq!(id("FUT:NFO:NIFTY:2027-01-26"), Some(263));
    assert_eq!(id("FUT:NFO:BANKNIFTY:2026-11-24"), Some(264));
    assert_eq!(id("FUT:BFO:SENSEX:2026-11-26"), Some(267));
    assert_eq!(id("FUT:BFO:SENSEX:2026-12-31"), Some(268));
    assert_eq!(id("EQ:NSE:M&M"), Some(269));
    assert_eq!(id("FUT:NFO:M&M:2026-11-24"), Some(270));
    assert_eq!(id("EQ:NSE:RELIANCE"), Some(273));
    assert_eq!(id("EQ:NSE:ZYDUSLIFE"), Some(277));
    assert_eq!(id("FUT:NFO:ZYDUSLIFE:2026-12-29"), Some(279));
    assert_eq!(id("EQ:NSE:ABB"), Some(280));
    assert_eq!(id("FUT:NFO:ABB:2026-11-24"), Some(281));
    let index_fno = &days[6];
    assert_eq!(
        (
            index_fno.source.as_str(),
            index_fno.expiry_date.as_str(),
            index_fno.axis_untrusted
        ),
        ("INDICES_FnO", "", false)
    );
    assert_eq!(
        index_fno.ids,
        [1, 27, 246, 261, 262, 263, 264, 265, 266, 267, 268]
    );
    let stocks = &days[7];
    assert_eq!(
        (stocks.source.as_str(), stocks.frames, stocks.duplicates),
        ("STOCKS", 7, 1)
    );
    assert_eq!(stocks.ids, (269..=281).collect::<Vec<u32>>());
    let segments: Vec<(&str, u64)> = stocks
        .segments
        .iter()
        .map(|segment| (segment.name.as_str(), segment.frames))
        .collect();
    assert_eq!(
        segments,
        [("2026-10-29.bin.zst", 5), ("2026-10-29.p2.bin.zst", 3)]
    );
}

#[test]
fn the_merge_s_order_not_the_files_assigns_the_matrix_ids() {
    let archive = archive_copy(&[]);
    fs::create_dir_all(archive.path().join("INDICES")).unwrap();
    let stocks = archive.path().join("STOCKS");
    fs::create_dir_all(&stocks).unwrap();
    let source = fixtures().join("matrix/STOCKS");
    fs::copy(
        source.join("2026-10-29.p2.bin.zst"),
        stocks.join("2026-10-29.bin.zst"),
    )
    .unwrap();
    fs::copy(
        source.join("2026-10-29.bin.zst"),
        stocks.join("2026-10-29.p2.bin.zst"),
    )
    .unwrap();
    let (folder, _) = registered(archive.path());
    let want = expected_with(&[], &[matrix_day("matrix", "STOCKS")]);
    let (keys, _) = logged(folder.path());
    assert_eq!(keys, want.keys);
    assert_eq!(keys[..2], ["EQ:NSE:M&M", "FUT:NFO:M&M:2026-11-24"]);
}

#[test]
fn an_index_fno_day_listing_an_unclassified_index_waits_whole_and_adds_nothing() {
    let case = naming_case("unclassified");
    assert_eq!(case["expect"]["registration"], "unclassified");
    let archive = with_naming_cases(&["unclassified"]);
    let (folder, registration) = registered(archive.path());
    let waiting: Vec<(MatrixKind, Date, Vec<&str>)> = registration
        .matrix_unclassified
        .iter()
        .map(|day| {
            let names = day.underlyings.iter().map(|name| name.name()).collect();
            (day.kind, day.date, names)
        })
        .collect();
    let names: Vec<&str> = case["expect"]["underlyings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|name| name.as_str().unwrap())
        .collect();
    assert_eq!(waiting, [(MatrixKind::IndexFno, OCTOBER_29, names)]);
    assert!(registration.matrix_registered.is_empty());
    assert!(registration.matrix_refused.is_empty());
    let want = expected(&archive_days());
    assert_eq!(logged(folder.path()), (want.keys, want.days));
    let rebuild = rebuild_check(archive.path(), folder.path());
    assert_eq!(
        (rebuild.difference, rebuild.source_days, rebuild.keys),
        (None, 5, 245)
    );
    let mut writer = RegistryWriter::open(folder.path()).unwrap();
    let again = register_archive(archive.path(), &mut writer).unwrap();
    assert_eq!(
        (again.matrix_unclassified.len(), again.already_registered),
        (1, 5)
    );
    assert_eq!(named("NIFTYNXT50").name(), "NIFTYNXT50");
}

#[test]
fn a_matrix_row_no_key_can_hold_refuses_its_day_and_adds_nothing() {
    let archive = with_naming_cases(&["not_a_name", "colon"]);
    let (folder, registration) = registered(archive.path());
    let refused: Vec<(MatrixKind, &str, String)> = registration
        .matrix_refused
        .iter()
        .map(|day| (day.kind, day.error.kind(), day.error.to_string()))
        .collect();
    let expect = |case: &str| naming_case(case)["expect"]["kind"].as_str().unwrap();
    assert_eq!(
        refused,
        [
            (
                MatrixKind::IndexFno,
                expect("not_a_name"),
                "INDICES_FnO/2026-10-29.bin.zst lists the index \"NIFTY 50\", which is not \
                 an underlying's name of capital letters and digits"
                    .to_string()
            ),
            (
                MatrixKind::Stocks,
                expect("colon"),
                "STOCKS/2026-10-29.bin.zst lists the tradingsymbol \"M:M\", which is empty \
                 or holds a colon, so no key can hold it"
                    .to_string()
            ),
        ]
    );
    assert!(registration.matrix_registered.is_empty());
    let want = expected(&archive_days());
    assert_eq!(logged(folder.path()), (want.keys, want.days));
}

#[test]
fn a_refused_matrix_file_refuses_its_day_and_adds_nothing() {
    let archive = archive_copy(&ARCHIVE_FILES);
    copy_into(
        archive.path(),
        &["matrix_broken/unknown_schema/STOCKS/2026-10-29.bin.zst"],
    );
    let (folder, registration) = registered(archive.path());
    let refused: Vec<(MatrixKind, Date, &str)> = registration
        .matrix_refused
        .iter()
        .map(|day| (day.kind, day.date, day.error.kind()))
        .collect();
    assert_eq!(refused, [(MatrixKind::Stocks, OCTOBER_29, "file_refused")]);
    let want = expected(&archive_days());
    assert_eq!(logged(folder.path()), (want.keys, want.days));
}

#[test]
fn the_rebuild_derives_the_matrix_days_again_and_names_one_it_cannot() {
    let archive = three_roots();
    let (folder, _) = registered(archive.path());
    let rebuild = rebuild_check(archive.path(), folder.path());
    assert_eq!(
        (rebuild.difference, rebuild.source_days, rebuild.keys),
        (None, 8, 281)
    );
    fs::remove_file(archive.path().join("STOCKS/2026-10-29.p2.bin.zst")).unwrap();
    let rebuild = rebuild_check(archive.path(), folder.path());
    assert_eq!((rebuild.source_days, rebuild.keys), (7, 268));
    let difference = rebuild.difference.unwrap();
    assert_eq!(
        (difference.date, difference.source.as_deref()),
        (Some(OCTOBER_29), Some("STOCKS"))
    );
    assert!(
        difference
            .detail
            .contains("the batch's number of new keys is 13 in the log and 11"),
        "{}",
        difference.detail
    );
    fs::remove_file(archive.path().join("STOCKS/2026-10-29.bin.zst")).unwrap();
    let detail = rebuild_check(archive.path(), folder.path())
        .difference
        .unwrap()
        .detail;
    assert!(
        detail.contains("the archive has no STOCKS file for 2026-10-29"),
        "{detail}"
    );
}

#[test]
fn a_registered_matrix_day_is_counted_and_appends_nothing() {
    let archive = three_roots();
    let (folder, _) = registered(archive.path());
    let before = log_file(folder.path());
    let mut writer = RegistryWriter::open(folder.path()).unwrap();
    let again = register_archive(archive.path(), &mut writer).unwrap();
    assert_eq!(
        (again.dates, again.source_days, again.already_registered),
        (0, 0, 8)
    );
    assert!(again.matrix_registered.is_empty());
    drop(writer);
    assert_eq!(log_file(folder.path()), before);
}
