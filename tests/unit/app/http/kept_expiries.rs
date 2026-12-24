use super::*;
use time::macros::date;

fn stamp(bytes: u64) -> Stamp {
    Stamp {
        bytes,
        modified_ns: Some(1_785_200_000_123_456_789),
    }
}

fn opened(file: &Path) -> Days {
    let mut days = Days::default();
    days.load(|| Some(file.to_path_buf()), |_| true);
    days
}

#[test]
fn a_saved_day_reads_back_only_under_the_stamp_it_was_read_at() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("1MIN/NSE/NIFTY.json");
    let day = date!(2026 - 07 - 27);
    let mut days = opened(&file);
    days.hold(day, stamp(10), date!(2026 - 07 - 28));
    assert_eq!(days.unsaved(), Some(file.clone()));
    days.write().unwrap();
    assert_eq!(days.unsaved(), None);
    let again = opened(&file);
    assert_eq!(again.held(day, stamp(10)), Some(date!(2026 - 07 - 28)));
    assert_eq!(again.held(day, stamp(11)), None);
    let later = Stamp {
        modified_ns: Some(1_785_200_000_123_456_790),
        ..stamp(10)
    };
    assert_eq!(again.held(day, later), None);
    assert_eq!(
        fs::read_dir(file.parent().unwrap()).unwrap().count(),
        1,
        "no partial file is left"
    );
}

#[test]
fn nothing_is_unsaved_when_nothing_was_read() {
    let folder = tempfile::tempdir().unwrap();
    assert_eq!(opened(&folder.path().join("NIFTY.json")).unsaved(), None);
}

#[test]
fn a_failed_write_is_said_once_and_tried_again_after_ten_minutes() {
    let (mut retry, begun) = (Retry::default(), Instant::now());
    let after = |minutes: u64| begun + Duration::from_secs(60 * minutes);
    assert!(retry.is_due(begun));
    assert!(retry.failed(begun), "the first failure is said");
    assert!(!retry.is_due(after(9)));
    assert!(retry.is_due(after(10)));
    assert!(!retry.failed(after(10)), "the next is not");
    assert!(!retry.is_due(after(19)));
    retry.worked();
    assert!(retry.is_due(after(11)));
    assert!(retry.failed(after(11)), "one after a success is said again");
}

#[test]
fn a_damaged_or_later_file_is_refused_whole() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("NIFTY.json");
    let day = |expiry: &str, version: u32| {
        format!(
            r#"{{"version":{version},"days":{{"2026-07-27":{{"bytes":10,"modified_ns":1785200000123456789,"expiry":"{expiry}"}}}}}}"#
        )
    };
    let held = |text: String| {
        fs::write(&file, text).unwrap();
        opened(&file).held(date!(2026 - 07 - 27), stamp(10))
    };
    assert_eq!(held(day("2026-07-28", 1)), Some(date!(2026 - 07 - 28)));
    assert_eq!(held(day("2026-07-28", 2)), None);
    assert_eq!(held(day("2026-07-32", 1)), None);
    assert_eq!(held("{\"version\":1".to_string()), None);
}
