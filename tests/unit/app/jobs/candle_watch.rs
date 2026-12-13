use super::*;
use std::fs::{File, FileTimes};
use std::time::Duration;

fn mark(root: &Path, seconds: u64) {
    let file = root.join(CHANGED_FILE);
    std::fs::write(&file, b"{}").unwrap();
    let at = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
    let opened = File::options().write(true).open(&file).unwrap();
    opened.set_times(FileTimes::new().set_modified(at)).unwrap();
}

#[test]
fn the_first_look_only_remembers_and_a_new_mark_is_pending_until_taken() {
    let root = tempfile::tempdir().unwrap();
    let mut watch = CandleWatch::default();
    mark(root.path(), 1_000);
    assert!(!watch.look(root.path()));
    assert!(!watch.look(root.path()));
    mark(root.path(), 2_000);
    assert!(watch.look(root.path()));
    assert!(watch.look(root.path()));
    watch.pending = false;
    assert!(!watch.look(root.path()));
}

#[test]
fn a_mark_that_appears_or_goes_counts_only_when_it_appears() {
    let root = tempfile::tempdir().unwrap();
    let mut watch = CandleWatch::default();
    assert!(!watch.look(root.path()));
    mark(root.path(), 1_000);
    assert!(watch.look(root.path()));
    watch.pending = false;
    std::fs::remove_file(root.path().join(CHANGED_FILE)).unwrap();
    assert!(!watch.look(root.path()));
    mark(root.path(), 1_000);
    assert!(watch.look(root.path()));
}

fn day_file(root: &Path, relative: &str, seconds: u64) {
    let file = root.join(relative);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, b"candles").unwrap();
    let at = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
    let opened = File::options().write(true).open(&file).unwrap();
    opened.set_times(FileTimes::new().set_modified(at)).unwrap();
}

fn at(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
}

#[test]
fn the_newest_day_file_is_read_from_the_timeframe_folders_only() {
    let root = tempfile::tempdir().unwrap();
    assert_eq!(newest_day_file(root.path()), None);
    day_file(
        root.path(),
        "1MIN/INDEX/NSE/NIFTY/2026/2026-10-29.bin.zst",
        1_000,
    );
    day_file(root.path(), "_state/limits.json", 9_000);
    day_file(root.path(), "_raw/NSE/answer.json", 9_000);
    day_file(
        root.path(),
        "1MIN/INDEX/NSE/NIFTY/2026/2026-10-30.bin.zst.partial",
        9_000,
    );
    day_file(root.path(), "1MIN/INDEX/NSE/NIFTY/2026/notes.txt", 9_000);
    mark(root.path(), 9_000);
    assert_eq!(newest_day_file(root.path()), Some(at(1_000)));
    day_file(
        root.path(),
        "5MIN/INDEX/NSE/NIFTY/2026/2026-10-30.bin.zst",
        2_000,
    );
    assert_eq!(newest_day_file(root.path()), Some(at(2_000)));
}

#[test]
fn a_day_file_counts_only_when_it_is_newer_than_the_last_registration() {
    let registered = OffsetDateTime::from_unix_timestamp(1_500).unwrap();
    assert!(!newer_than(None, Some(registered)));
    assert!(!newer_than(Some(at(1_000)), Some(registered)));
    assert!(!newer_than(Some(at(1_500)), Some(registered)));
    assert!(newer_than(Some(at(1_501)), Some(registered)));
    assert!(newer_than(Some(at(1_000)), None));
}

#[test]
fn the_root_is_scanned_once_a_date() {
    let mut watch = CandleWatch::default();
    let friday = time::macros::date!(2026 - 10 - 30);
    assert!(watch.scan_due(friday));
    assert!(!watch.scan_due(friday));
    assert!(watch.scan_due(friday.next_day().unwrap()));
}

#[test]
fn a_change_queues_at_most_once_a_date_and_waits_for_the_next() {
    let mut watch = CandleWatch::default();
    let friday = time::macros::date!(2026 - 10 - 30);
    let saturday = friday.next_day().unwrap();
    assert!(!watch.take(friday));
    watch.pending = true;
    assert!(watch.take(friday));
    assert!(!watch.pending);
    watch.pending = true;
    assert!(!watch.take(friday));
    assert!(watch.pending);
    assert!(watch.take(saturday));
    assert!(!watch.pending);
}
