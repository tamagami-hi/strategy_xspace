use super::*;
use crate::whatif::past::tests::made;
use std::sync::atomic::{AtomicUsize, Ordering};
use tempfile::TempDir;
use time::macros::date;

fn days(count: usize) -> Vec<(Date, usize)> {
    (0..count).map(|at| (made(at).day.date, at)).collect()
}

fn read(at: &usize) -> ReadDay {
    Ok(made(*at).rows())
}

fn add(path: &Path, count: usize) -> Added {
    add_days(path, &days(count), |_| false, 2, read).unwrap()
}

fn root() -> (TempDir, PathBuf) {
    let root = TempDir::new().unwrap();
    let path = past_file(root.path(), Index::Nifty);
    (root, path)
}

#[test]
fn a_day_the_file_lacks_is_added_and_the_others_are_not_read_again() {
    let (root, path) = root();
    assert!(path.ends_with("whatif/minutes/NIFTY.parquet"));
    let first = add(&path, 2);
    assert_eq!((first.held, first.added.len()), (2, 2));
    let before = read_past(&path).unwrap();
    let asked = AtomicUsize::new(0);
    let counted = |at: &usize| {
        asked.fetch_add(1, Ordering::Relaxed);
        read(at)
    };
    let second = add_days(&path, &days(3), |_| false, 1, counted).unwrap();
    assert_eq!(asked.load(Ordering::Relaxed), 1);
    assert_eq!((second.held, second.added), (3, vec![days(3)[2].0]));
    let after = read_past(&path).unwrap();
    assert_eq!(after[..before.len()], before);
    let whole: Vec<PastMinute> = (0..3).flat_map(|at| made(at).rows().0).collect();
    assert_eq!(after, whole);
    let left = fs::read_dir(root.path().join(PAST_FOLDER)).unwrap().count();
    assert_eq!(left, 1);
}

#[test]
fn nothing_to_add_leaves_the_file_as_it_is() {
    let (_root, path) = root();
    add(&path, 2);
    let written = fs::metadata(&path).unwrap().modified().unwrap();
    let again = add(&path, 2);
    assert_eq!((again.held, again.added), (2, Vec::new()));
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), written);
}

#[test]
fn a_day_that_cannot_be_read_is_absent_and_named_and_asked_again() {
    let (_root, path) = root();
    let refused = |at: &usize| match at {
        1 => Err("short_session".to_string()),
        at => read(at),
    };
    let found = add_days(&path, &days(3), |_| false, 2, refused).unwrap();
    let missing = days(3)[1].0;
    assert_eq!(found.left_out, [(missing, "short_session".to_string())]);
    assert_eq!(found.held, 2);
    assert!(
        read_past(&path)
            .unwrap()
            .iter()
            .all(|row| row.date != missing)
    );
    assert_eq!(add(&path, 3).added, [missing]);
}

#[test]
fn a_file_of_another_kind_is_made_anew_and_says_why() {
    let (_root, path) = root();
    add(&path, 1);
    fs::write(&path, b"not a table").unwrap();
    let found = add(&path, 2);
    assert_eq!((found.held, found.added.len()), (2, 2));
    assert!(found.made_anew.is_some());
    assert_eq!(add(&path, 2).made_anew, None);
}

#[test]
fn a_day_asked_for_again_is_read_again_and_forgotten_if_it_can_no_longer_be_read() {
    let (_root, path) = root();
    add(&path, 2);
    let first = days(1)[0].0;
    let changed = |at: &usize| {
        let (mut rows, missed) = read(at)?;
        rows[0].spot_paise = Some(1);
        Ok((rows, missed))
    };
    let again = |date| date == first;
    let found = add_days(&path, &days(2), again, 1, changed).unwrap();
    assert_eq!(found.added, [first]);
    assert_eq!(read_past(&path).unwrap()[0].spot_paise, Some(1));
    let gone = |_: &usize| Err("no_rate".to_string());
    let found = add_days(&path, &days(2), again, 1, gone).unwrap();
    assert_eq!((found.held, found.left_out.len()), (1, 1));
    assert!(read_past(&path).unwrap().iter().all(|row| row.date > first));
}

#[test]
fn a_folder_that_cannot_be_written_is_an_error_that_names_it() {
    let root = TempDir::new().unwrap();
    fs::write(root.path().join("whatif"), b"").unwrap();
    let path = past_file(root.path(), Index::Nifty);
    let error = add_days(&path, &days(1), |_| false, 1, read).unwrap_err();
    assert!(error.to_string().contains("whatif/minutes"), "{error}");
    assert_eq!(days(1)[0].0, date!(2023 - 03 - 06));
}
