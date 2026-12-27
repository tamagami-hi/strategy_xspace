use super::*;
use crate::replay::whatif::installed::tests::Ready;
use crate::replay::whatif::live_world::{ends, nifty, recorded};
use crate::replay::whatif::whatif_world::{RUNNING as DAY, RUNNING_EXPIRY as EXPIRY};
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
    let found = |compared: usize, differ: usize| Compared {
        minutes_compared: compared,
        minutes_differ: differ,
    };
    assert_eq!(record.compared_with(whole), found(60, 0));
    assert_eq!(record.compared_with(&days[49]), found(60, 10));
    let short = Record::of(&days[49], HOURS(), (ends(31), ends(60)));
    assert_eq!(short.compared_with(whole), found(50, 0));
    assert_eq!(whole.of().underlying, nifty());
}
