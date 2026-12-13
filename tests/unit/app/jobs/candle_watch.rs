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
