use super::*;
use crate::archive::chain::columns::{Column, PriceField, QuantityField, Side};
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::{MatrixKind, Underlying};
use crate::archive::support::fixtures;
use crate::feed::address::parse_address;
use crate::store::codec::Codec;
use crate::store::column::Encoding;
use crate::store::day_source::StoreAccess;
use crate::store::layout::Orientation;
use crate::store::manifest::tests::LIMIT;
use crate::store::publication::{Build, Expected};
use crate::store::transcode::Job;
use crate::store::transcode_day::transcode_day;
use std::fs;
use std::path::{Path, PathBuf};
use time::macros::date;

const BIG: usize = 64 * 1024 * 1024;
const DAY: u64 = 86_400_000;

pub(crate) fn nifty() -> Underlying {
    Underlying::from_name("NIFTY").unwrap()
}

pub(crate) fn feed(archive: PathBuf, cache: Option<&Path>) -> Feed {
    Feed {
        archive,
        store: cache.map(|cache| StoreAccess {
            cache: cache.to_path_buf(),
            limit: BIG,
            allow_untrusted: true,
        }),
    }
}

pub(crate) fn combined(date: &str, parts: &[&str]) -> tempfile::TempDir {
    let archive = tempfile::tempdir().unwrap();
    for (root, folder) in [
        ("archive", "INDICES/NIFTY"),
        ("matrix", "INDICES_FnO"),
        ("matrix", "STOCKS"),
    ] {
        for part in parts {
            let relative = format!("{folder}/{date}{part}.bin.zst");
            let from = fixtures().join(root).join(&relative);
            if from.exists() {
                let to = archive.path().join(&relative);
                fs::create_dir_all(to.parent().unwrap()).unwrap();
                fs::copy(from, to).unwrap();
            }
        }
    }
    archive
}

pub(crate) fn stored(archive: &Path, cache: &Path, date: Date) {
    let build = Build::begin(cache, archive, date, "feed", LIMIT).unwrap();
    let job = Job {
        build: &build,
        encoding: Encoding {
            capacity: 1024,
            orientation: Orientation::SecurityMajor,
            codec: Codec::Lz4,
        },
        limit: BIG,
        stop: &|| false,
    };
    transcode_day(
        &job,
        &crate::scan::support::scan_index(archive),
        1,
        Expected::Absent,
    )
    .unwrap();
}

pub(crate) fn whole_day(date: Date) -> Range {
    let start = (date.midnight().assume_offset(IST).unix_timestamp() * 1000) as u64;
    Range {
        from_ms: start,
        to_ms: start + DAY - 1,
        allow_untrusted: true,
    }
}

pub(crate) fn asked(feed: &Feed, address: &str, origin: Option<Origin>, fields: &[&str]) -> Asked {
    let _ = feed;
    let key = parse_address(address).unwrap();
    let origin = Origin::of(&key, origin).unwrap();
    let fields = fields
        .iter()
        .map(|field| Field::parse(field, &key, origin).unwrap())
        .collect();
    Asked {
        key,
        origin,
        fields,
    }
}

pub(crate) fn first_option(day: &DayColumns, frame: usize) -> String {
    let strike = day.strikes(frame)[0];
    format!("OPT:NSE:NIFTY:{}:{strike}:CE", day.expiry_date()).replace("NSE", "NFO")
}

#[test]
fn an_option_answers_each_second_with_the_archives_values_absent_as_absent() {
    let date = date!(2026 - 09 - 01);
    let archive = combined("2026-09-01", &["", ".p2", ".p3"]);
    let plain = feed(archive.path().to_path_buf(), None);
    let columns = [
        Column::Price(PriceField::Bid),
        Column::Quantity(QuantityField::Volume),
    ];
    let day = DayColumns::open(archive.path(), nifty(), date, &columns).unwrap();
    let address = first_option(&day, 0);
    let one = asked(&plain, &address, None, &["bid", "volume"]);
    let read = plain.read(&[one], whole_day(date)).unwrap();
    assert!(!read.stored);
    assert!(!read.gaps.is_empty());
    let strike = day.strikes(0)[0];
    let mut compared = 0;
    for frame in 0..day.len() {
        let Some(position) = day.strikes(frame).iter().position(|at| *at == strike) else {
            continue;
        };
        let row = read
            .rows
            .iter()
            .find(|row| row.timestamp_ms == day.timestamp_ms(frame))
            .unwrap();
        assert_eq!(
            row.values[0],
            day.price(frame, Side::Call, PriceField::Bid, position)
                .map(Value::Price)
        );
        assert_eq!(
            row.values[1],
            Some(Value::Quantity(day.quantity(
                frame,
                Side::Call,
                QuantityField::Volume,
                position
            )))
        );
        compared += 1;
    }
    assert_eq!(read.rows.len(), compared);
}

#[test]
fn nothing_after_to_is_answered_and_the_store_and_the_archive_agree_exactly() {
    let date = date!(2026 - 10 - 29);
    let archive = combined("2026-10-29", &["", ".p2"]);
    let cache = tempfile::tempdir().unwrap();
    stored(archive.path(), cache.path(), date);
    let (plain, wrapped) = (
        feed(archive.path().to_path_buf(), None),
        feed(archive.path().to_path_buf(), Some(cache.path())),
    );
    let day = DayColumns::open(archive.path(), nifty(), date, &[]).unwrap();
    let option = first_option(&day, 0);
    let index_fno = Some(Origin::Matrix(MatrixKind::IndexFno));
    let build = |feed: &Feed| {
        vec![
            asked(feed, &option, None, &["ltp", "oi"]),
            asked(feed, "IDX:NSE:NIFTY", None, &["spot_price"]),
            asked(
                feed,
                "IDX:NSE:NIFTY",
                index_fno,
                &["ltp", "bid_qty", "depth"],
            ),
            asked(feed, "IDX:NSE:INDIAVIX", None, &["vix"]),
        ]
    };
    let mut range = whole_day(date);
    let archive_read = plain.read(&build(&plain), range).unwrap();
    let store_read = wrapped.read(&build(&wrapped), range).unwrap();
    assert!(store_read.stored && !archive_read.stored);
    assert_eq!(store_read.rows, archive_read.rows);
    assert_eq!(store_read.gaps, archive_read.gaps);
    assert!(store_read.rows.iter().any(|row| row.instrument == 2));
    let cut = day.timestamp_ms(1);
    range.to_ms = cut;
    for read in [
        plain.read(&build(&plain), range).unwrap(),
        wrapped.read(&build(&wrapped), range).unwrap(),
    ] {
        assert!(!read.rows.is_empty());
        assert!(read.rows.iter().all(|row| row.timestamp_ms <= cut));
    }
}

#[test]
fn a_key_is_answered_by_the_stored_day_that_holds_it_as_the_archive_answers_it() {
    let date = date!(2026 - 10 - 29);
    let archive = combined("2026-10-29", &["", ".p2"]);
    let cache = tempfile::tempdir().unwrap();
    stored(archive.path(), cache.path(), date);
    let wrapped = feed(archive.path().to_path_buf(), Some(cache.path()));
    let day = DayColumns::open(archive.path(), nifty(), date, &[]).unwrap();
    let option = first_option(&day, 0);
    let known = asked(&wrapped, &option, None, &["ltp"]);
    let from_store = wrapped.read(&[known], whole_day(date)).unwrap();
    assert!(from_store.stored && !from_store.rows.is_empty());
    let plain = feed(archive.path().to_path_buf(), None);
    let one = asked(&plain, &option, None, &["ltp"]);
    let read = plain.read(&[one], whole_day(date)).unwrap();
    assert!(!read.stored);
    assert_eq!(read.rows, from_store.rows);
}

#[test]
fn a_key_the_stored_day_does_not_hold_sends_its_whole_group_to_the_archive() {
    let date = date!(2026 - 10 - 29);
    let archive = combined("2026-10-29", &["", ".p2"]);
    let cache = tempfile::tempdir().unwrap();
    stored(archive.path(), cache.path(), date);
    let wrapped = feed(archive.path().to_path_buf(), Some(cache.path()));
    let today = DayColumns::open(archive.path(), nifty(), date, &[]).unwrap();
    let elsewhere = DayColumns::open(
        &fixtures().join("archive"),
        nifty(),
        date!(2026 - 09 - 01),
        &[],
    )
    .unwrap();
    let listed = asked(&wrapped, &first_option(&today, 0), None, &["ltp"]);
    let absent = asked(&wrapped, &first_option(&elsewhere, 0), None, &["ltp"]);
    let alone = std::slice::from_ref(&listed);
    let from_store = wrapped.read(alone, whole_day(date)).unwrap();
    assert!(from_store.stored);
    let read = wrapped.read(&[listed, absent], whole_day(date)).unwrap();
    assert!(!read.stored);
    assert_eq!(read.rows, from_store.rows);
}

#[test]
fn a_range_of_two_days_or_backwards_is_refused_and_an_unarchived_day_is_no_data() {
    let plain = feed(fixtures().join("archive"), None);
    let date = date!(2026 - 10 - 29);
    let mut range = whole_day(date);
    let one = asked(&plain, "IDX:NSE:NIFTY", None, &["spot_price"]);
    range.to_ms += DAY;
    assert_eq!(
        plain
            .read(std::slice::from_ref(&one), range)
            .unwrap_err()
            .code(),
        "span_too_large"
    );
    let mut range = whole_day(date);
    std::mem::swap(&mut range.from_ms, &mut range.to_ms);
    assert_eq!(
        plain
            .read(std::slice::from_ref(&one), range)
            .unwrap_err()
            .code(),
        "bad_time"
    );
    let range = whole_day(date!(2026 - 10 - 30));
    assert_eq!(plain.read(&[one], range).unwrap_err().code(), "no_data");
}

#[test]
fn an_untrusted_day_answers_409_unless_asked_and_then_says_so() {
    let date = date!(2026 - 08 - 27);
    let plain = feed(fixtures().join("archive"), None);
    let one = asked(&plain, "IDX:NSE:NIFTY", None, &["spot_price"]);
    let mut range = whole_day(date);
    let read = plain.read(std::slice::from_ref(&one), range).unwrap();
    assert!(read.axis_untrusted);
    range.allow_untrusted = false;
    assert_eq!(
        plain.read(&[one], range).unwrap_err().code(),
        "axis_untrusted"
    );
}

#[test]
fn a_snapshot_is_the_latest_known_value_at_or_before_ts_with_its_own_time() {
    let date = date!(2026 - 09 - 01);
    let archive = combined("2026-09-01", &["", ".p2", ".p3"]);
    let plain = feed(archive.path().to_path_buf(), None);
    let day = DayColumns::open(archive.path(), nifty(), date, &[]).unwrap();
    let blank = (0..day.len())
        .find(|frame| day.spot(*frame).is_none())
        .unwrap();
    let one = asked(&plain, "IDX:NSE:NIFTY", None, &["spot_price"]);
    let snapshot = plain
        .snapshot(&[one], day.timestamp_ms(blank), true)
        .unwrap();
    let (value_ts, value) = snapshot.latest[0][0].clone().unwrap();
    assert_eq!(value_ts, day.timestamp_ms(blank - 1));
    assert_eq!(value, Value::Price(day.spot(blank - 1).unwrap()));
}

#[test]
fn gaps_list_the_seconds_between_captured_ones() {
    assert_eq!(
        gaps_of([10, 11, 14, 16].into_iter()),
        [
            Gap {
                from_ms: 12_000,
                to_ms: 13_999
            },
            Gap {
                from_ms: 15_000,
                to_ms: 15_999
            }
        ]
    );
    assert!(gaps_of(std::iter::empty()).is_empty());
}

#[test]
fn a_selector_takes_each_key_to_its_place_in_its_source() {
    let key = |text: &str| parse_address(text).unwrap();
    let fno = Origin::Matrix(MatrixKind::IndexFno);
    let spot = key("IDX:NSE:NIFTY");
    assert_eq!(Selector::of(&spot, Origin::Chain(nifty())), Selector::Spot);
    assert_eq!(
        Selector::of(&spot, fno),
        Selector::Leg {
            symbol: "NIFTY".to_string(),
            expiry: None
        }
    );
    assert_eq!(
        Selector::of(&key("IDX:NSE:INDIAVIX"), Origin::Chain(nifty())),
        Selector::Vix
    );
    assert_eq!(
        Selector::of(
            &key("OPT:NFO:NIFTY:2026-11-03:2420000:PE"),
            Origin::Chain(nifty())
        ),
        Selector::Option {
            expiry: Some(date!(2026 - 11 - 03)),
            strike_paise: 2_420_000,
            side: Side::Put
        }
    );
    assert_eq!(
        Selector::of(
            &key("SFUT:NFO:M&M:2026-11-24"),
            Origin::Matrix(MatrixKind::Stocks)
        ),
        Selector::Leg {
            symbol: "M&M".to_string(),
            expiry: Some(date!(2026 - 11 - 24))
        }
    );
}
