use super::*;
use crate::replay::whatif::installed::tests::Ready;
use crate::replay::whatif::live_world::{ends, nifty, recorded};
use crate::replay::whatif::whatif_days::{RUNNING as DAY, RUNNING_EXPIRY as EXPIRY};
use ssp_core::live::minute::Minute;
use std::sync::Arc;

const HOURS: fn() -> Hours = || Hours {
    open: ends(0),
    close: ends(360),
};

fn made(first: u64, last: u64) -> (Record, Vec<RunningDay>, Arc<Ready>) {
    let ready = Ready::following();
    let days = recorded(&ready.world.archive());
    let day = &days[last as usize];
    let record = Record::of(day, HOURS(), (ends(first), ends(last)));
    (record, days, ready)
}

#[test]
fn a_record_names_the_last_picture_and_is_read_again_as_it_was_written() {
    let (record, ..) = made(31, 345);
    let folder = tempfile::tempdir().unwrap();
    let live = folder.path().join("live");
    assert_eq!(Record::read_all(&live), Vec::new());
    record.write(&live).unwrap();
    assert_eq!(Record::read_all(&live), std::slice::from_ref(&record));
    let named = json!({"underlying": "NIFTY", "date": DAY.to_string(),
        "minute_ts": ends(345) * 1_000, "archive": null});
    assert_eq!(record.view(), named);
    assert_eq!((record.expiry, record.first), (EXPIRY, ends(31)));
    let bytes = fs::read(live.join("NIFTY.json")).unwrap();
    assert!(bytes.len() < 6 * 1_024, "{} bytes", bytes.len());
    let kept: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(kept["checksums"].as_array().unwrap().len(), 345);
    let files = fs::read_dir(&live).unwrap().count();
    assert_eq!(files, 1, "no part of a file is left beside it");
}

#[test]
fn a_file_that_is_not_a_record_is_passed_over() {
    let (record, ..) = made(31, 40);
    let folder = tempfile::tempdir().unwrap();
    record.write(folder.path()).unwrap();
    fs::write(folder.path().join("SENSEX.json"), "{\"version\":1}").unwrap();
    fs::write(folder.path().join("BANKNIFTY.partial"), "half").unwrap();
    let mut later: Value =
        serde_json::from_slice(&fs::read(folder.path().join("NIFTY.json")).unwrap()).unwrap();
    assert_eq!(Record::read_all(folder.path()).len(), 1);
    later["version"] = json!(2);
    fs::write(folder.path().join("NIFTY.json"), later.to_string()).unwrap();
    assert_eq!(Record::read_all(folder.path()), Vec::new());
}

#[test]
fn the_minutes_used_are_compared_and_one_that_the_other_day_lacks_differs() {
    let (record, days, _ready) = made(31, 60);
    let whole = days.last().unwrap();
    let counts = |record: &Record, archived: &RunningDay| {
        let found = record.compared_with(archived, None);
        (found.minutes_compared, found.minutes_differ)
    };
    assert_eq!(counts(&record, whole), (60, 0));
    assert_eq!(counts(&record, &days[49]), (60, 10));
    let short = Record::of(&days[49], HOURS(), (ends(31), ends(60)));
    assert_eq!(counts(&short, whole), (50, 0));
    assert_eq!(whole.of().underlying, nifty());
}

#[test]
fn the_prices_that_live_used_are_held_against_the_archive_s_and_no_others() {
    let (record, days, _ready) = made(31, 60);
    let whole = days.last().unwrap();
    let all = record.compared_with(whole, Some(whole)).prices.unwrap();
    assert!(all.same > 2 * 60);
    let same = Apart {
        same: all.same,
        ..Apart::default()
    };
    assert_eq!(all, same);
    let half = record.compared_with(whole, Some(&days[29])).prices.unwrap();
    assert!(half.same < all.same);
    let mut other = RunningDay::begun(*whole.of());
    for minute in whole.minutes() {
        other.add(Minute {
            ends: minute.ends,
            source: minute.source,
            opened: minute.opened,
            index: minute.index.map(|index| index + 7),
            vix: minute.vix,
            strikes: Arc::clone(&minute.strikes),
            calls: minute.calls.clone(),
            puts: minute.puts.clone(),
            rows: Arc::clone(&minute.rows),
        });
    }
    let moved = record.compared_with(&other, Some(whole));
    assert_eq!((moved.minutes_compared, moved.minutes_differ), (60, 60));
    let prices = moved.prices.unwrap();
    assert_eq!((prices.within_five_ticks, prices.beyond), (60, 0));
    assert_eq!(prices.same, all.same - 60);
    let largest = prices.largest.unwrap();
    assert_eq!(largest.archive_x100 - largest.live_x100, 7);
    assert_eq!(largest.minute_ts, ends(1) * 1_000);
    let not_what_live_used = record.compared_with(whole, Some(&other));
    assert_eq!(not_what_live_used.minutes_differ, 0);
    assert_eq!(not_what_live_used.prices, Some(same));
}

#[test]
fn without_the_recorder_s_day_equal_minutes_have_the_same_prices_and_others_none() {
    let (record, days, _ready) = made(31, 60);
    let whole = days.last().unwrap();
    let alone = record.compared_with(whole, None);
    assert_eq!(alone, record.compared_with(whole, Some(whole)));
    assert_eq!(record.compared_with(&days[49], None).prices, None);
}

#[test]
fn a_comparison_of_an_earlier_version_is_read_without_its_prices() {
    let (record, days, _ready) = made(31, 40);
    let folder = tempfile::tempdir().unwrap();
    let whole = days.last().unwrap();
    let compared = record.compared_with(whole, Some(whole));
    let record = Record {
        archive: Some(compared),
        ..record
    };
    record.write(folder.path()).unwrap();
    let file = folder.path().join("NIFTY.json");
    assert_eq!(
        Record::read_all(folder.path()),
        std::slice::from_ref(&record)
    );
    let mut kept: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    kept["archive"].as_object_mut().unwrap().remove("prices");
    fs::write(&file, kept.to_string()).unwrap();
    let read = Record::read_all(folder.path()).pop().unwrap();
    let without = Compared {
        prices: None,
        ..compared
    };
    assert_eq!(read.archive, Some(without));
}
