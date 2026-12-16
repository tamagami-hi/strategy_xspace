use super::*;
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::MatrixKind;
use crate::feed::Feed;
use crate::feed::address::Origin;
use crate::feed::series::tests::{asked, combined, feed, first_option, nifty, stored, whole_day};
use std::ops::ControlFlow;
use tempfile::TempDir;
use time::Date;
use time::macros::date;

const DATE: Date = date!(2026 - 10 - 29);
const ONE_CAPTURE: usize = 1;

fn stored_day() -> (TempDir, TempDir) {
    let archive = combined("2026-10-29", &["", ".p2"]);
    let cache = tempfile::tempdir().unwrap();
    stored(archive.path(), cache.path(), DATE);
    (archive, cache)
}

fn walked(feed: &Feed, group: &[Asked], pass_bytes: usize, latest_only: bool) -> Vec<Row> {
    let origin = group[0].origin;
    let held = feed.stored_source(origin, DATE).unwrap();
    let refs: Vec<&Asked> = group.iter().collect();
    let walk = Walk {
        feed,
        origin,
        date: DATE,
        group: &refs,
        range: whole_day(DATE),
        resume_ms: 0,
        pass_bytes,
        latest_only,
    };
    let members = members_of(&walk, &held).unwrap();
    let mut rows = Vec::new();
    read_store(&walk, &held, &members, &mut |row| {
        rows.push(row);
        ControlFlow::Continue(())
    })
    .unwrap();
    rows
}

#[test]
fn a_pass_of_wide_rows_stays_within_its_bytes_and_a_narrow_one_keeps_its_most() {
    let wide_second = 200 * 552;
    let captures = captures_per_pass(wide_second, PASS_BYTES);
    assert!(captures >= 1 && captures * wide_second <= PASS_BYTES);
    assert_eq!(captures_per_pass(104, PASS_BYTES), CAPTURES_PER_PASS);
    assert_eq!(captures_per_pass(PASS_BYTES + 1, PASS_BYTES), 1);
}

#[test]
fn a_snapshot_stops_at_the_newest_capture_that_knows_what_was_asked() {
    let (archive, cache) = stored_day();
    let wrapped = feed(archive.path().to_path_buf(), Some(cache.path()));
    let spot = [asked(&wrapped, "IDX:NSE:NIFTY", None, &["spot_price"])];
    let every_second = walked(&wrapped, &spot, PASS_BYTES, false);
    assert!(every_second.len() > 1);
    let latest = walked(&wrapped, &spot, ONE_CAPTURE, true);
    let newest = every_second.iter().rfind(|row| row.values[0].is_some());
    assert_eq!(latest.first(), newest);
    assert_eq!(latest.len(), 1);
}

#[test]
fn a_store_read_a_capture_at_a_time_gives_the_rows_of_one_pass() {
    let (archive, cache) = stored_day();
    let wrapped = feed(archive.path().to_path_buf(), Some(cache.path()));
    let day = DayColumns::open(archive.path(), nifty(), DATE, &[]).unwrap();
    let group = [
        asked(&wrapped, &first_option(&day, 0), None, &["ltp", "oi"]),
        asked(&wrapped, "IDX:NSE:NIFTY", None, &["spot_price"]),
        asked(&wrapped, "IDX:NSE:INDIAVIX", None, &["vix"]),
    ];
    let whole = walked(&wrapped, &group, PASS_BYTES, false);
    assert!(whole.iter().any(|row| row.instrument == 2));
    assert_eq!(walked(&wrapped, &group, ONE_CAPTURE, false), whole);
}

#[test]
fn a_snapshot_read_a_capture_at_a_time_agrees_with_the_archive_at_every_second() {
    let date = date!(2026 - 09 - 01);
    let archive = combined("2026-09-01", &["", ".p2", ".p3"]);
    let cache = tempfile::tempdir().unwrap();
    stored(archive.path(), cache.path(), date);
    let plain = feed(archive.path().to_path_buf(), None);
    let wrapped = feed(archive.path().to_path_buf(), Some(cache.path()));
    let day = DayColumns::open(archive.path(), nifty(), date, &[]).unwrap();
    let group = |feed: &Feed| {
        vec![
            asked(feed, &first_option(&day, 0), None, &["ltp", "oi"]),
            asked(feed, "IDX:NSE:NIFTY", None, &["spot_price"]),
            asked(feed, "IDX:NSE:INDIAVIX", None, &["vix"]),
        ]
    };
    assert!((0..day.len()).any(|frame| day.spot(frame).is_none()));
    for frame in 0..day.len() {
        let ts_ms = day.timestamp_ms(frame);
        let told = plain.latest_at(&group(&plain), ts_ms, true, PASS_BYTES);
        let found = wrapped.latest_at(&group(&wrapped), ts_ms, true, ONE_CAPTURE);
        let (told, found) = (told.unwrap(), found.unwrap());
        assert!(found.stored && !told.stored);
        assert_eq!(found.latest, told.latest, "{ts_ms}");
    }
}

#[test]
fn a_snapshot_of_a_matrix_depth_from_the_store_agrees_with_the_archive() {
    let (archive, cache) = stored_day();
    let plain = feed(archive.path().to_path_buf(), None);
    let wrapped = feed(archive.path().to_path_buf(), Some(cache.path()));
    let index_fno = Some(Origin::Matrix(MatrixKind::IndexFno));
    let fields = ["ltp", "bid_qty", "depth"];
    let (start, end) = (whole_day(DATE).from_ms, whole_day(DATE).to_ms);
    let group = |feed: &Feed| vec![asked(feed, "IDX:NSE:NIFTY", index_fno, &fields)];
    for ts_ms in [start + 34_000_000, end] {
        let told = plain.latest_at(&group(&plain), ts_ms, true, PASS_BYTES);
        let found = wrapped.latest_at(&group(&wrapped), ts_ms, true, ONE_CAPTURE);
        assert_eq!(found.unwrap().latest, told.unwrap().latest);
    }
}

fn atm_call(day: &DayColumns, frame: usize) -> String {
    let spot = day.spot(frame).unwrap();
    let strike = *day
        .strikes(frame)
        .iter()
        .min_by_key(|strike| (**strike - spot).unsigned_abs())
        .unwrap();
    format!("OPT:NFO:NIFTY:{}:{strike}:CE", day.expiry_date())
}

#[test]
fn a_stored_v2_day_answers_as_the_archive() {
    let (archive, cache) = stored_day();
    let plain = feed(archive.path().to_path_buf(), None);
    let wrapped = feed(archive.path().to_path_buf(), Some(cache.path()));
    let day = DayColumns::open(archive.path(), nifty(), DATE, &[]).unwrap();
    let frame = (0..day.len()).find(|at| day.spot(*at).is_some()).unwrap();
    let call = atm_call(&day, frame);
    let group = |feed: &Feed| {
        vec![
            asked(feed, "IDX:NSE:NIFTY", None, &["spot_price"]),
            asked(feed, &call, None, &["ltp", "oi"]),
        ]
    };
    let told = plain.read(&group(&plain), whole_day(DATE)).unwrap();
    let found = wrapped.read(&group(&wrapped), whole_day(DATE)).unwrap();
    assert!(found.stored && !told.stored);
    for instrument in 0..2 {
        assert!(
            told.rows.iter().any(|row| {
                row.instrument == instrument && row.values.iter().any(Option::is_some)
            })
        );
    }
    assert_eq!(found.rows, told.rows);
    assert_eq!(found.gaps, told.gaps);
}

#[test]
fn a_key_the_stored_day_lacks_reads_the_archive() {
    let (archive, cache) = stored_day();
    let plain = feed(archive.path().to_path_buf(), None);
    let wrapped = feed(archive.path().to_path_buf(), Some(cache.path()));
    let other = DayColumns::open(
        &crate::archive::support::fixtures().join("archive"),
        nifty(),
        date!(2026 - 09 - 01),
        &[],
    )
    .unwrap();
    let call = first_option(&other, 0);
    let held = wrapped
        .stored_source(asked(&wrapped, &call, None, &["ltp"]).origin, DATE)
        .unwrap();
    let key = crate::instrument::InstrumentKey::parse(&call).unwrap();
    assert!(held.grid().keys().slot(&key).is_none());
    let found = wrapped
        .read(&[asked(&wrapped, &call, None, &["ltp"])], whole_day(DATE))
        .unwrap();
    let told = plain
        .read(&[asked(&plain, &call, None, &["ltp"])], whole_day(DATE))
        .unwrap();
    assert!(!found.stored);
    assert_eq!(found, told);
}
