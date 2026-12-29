use super::*;
use crate::whatif::past::tests::{made, made_on};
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
    let path = past_folder(root.path(), Index::Nifty);
    (root, path)
}

#[test]
fn a_day_the_file_lacks_is_added_and_the_others_are_not_read_again() {
    let (root, path) = root();
    assert!(path.ends_with("whatif/minutes/NIFTY"));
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
    let left = fs::read_dir(root.path().join(PAST_FOLDER).join("NIFTY")).unwrap();
    let left = left.map(|entry| entry.unwrap().file_name());
    let left: BTreeSet<_> = left.collect();
    assert_eq!(
        left,
        BTreeSet::from(["2023.parquet", "years.json"].map(Into::into))
    );
}

#[test]
fn nothing_to_add_leaves_the_file_as_it_is() {
    let (_root, path) = root();
    add(&path, 2);
    let file = path.join("2023.parquet");
    let written = fs::metadata(&file).unwrap().modified().unwrap();
    let again = add(&path, 2);
    assert_eq!((again.held, again.added), (2, Vec::new()));
    assert_eq!(fs::metadata(&file).unwrap().modified().unwrap(), written);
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
    fs::write(path.join("2023.parquet"), b"not a table").unwrap();
    let found = add(&path, 2);
    assert_eq!((found.held, found.added.len()), (2, 2));
    assert!(found.made_anew[0].starts_with("2023: "), "{found:?}");
    assert!(add(&path, 2).made_anew.is_empty());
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
    let path = past_folder(root.path(), Index::Nifty);
    let error = add_days(&path, &days(1), |_| false, 1, read).unwrap_err();
    assert!(error.to_string().contains("whatif/minutes"), "{error}");
    assert_eq!(days(1)[0].0, date!(2023 - 03 - 06));
}

fn over_the_new_year(at: &usize) -> ReadDay {
    Ok(made_on(date!(2022 - 12 - 29), *at).rows())
}

fn around_the_new_year(count: usize) -> Vec<(Date, usize)> {
    let date = |at| made_on(date!(2022 - 12 - 29), at).day.date;
    (0..count).map(|at| (date(at), at)).collect()
}

#[test]
fn a_new_day_is_written_to_the_file_of_its_year_and_no_other_is_touched() {
    let (_root, path) = root();
    let add = |count: usize| {
        let days = around_the_new_year(count);
        add_days(&path, &days, |_| false, 1, over_the_new_year).unwrap()
    };
    assert_eq!(add(3).added.len(), 3);
    let years = past_files(&path).unwrap();
    assert_eq!(years, [2022, 2023].map(|year| year_file(&path, year)));
    let written = |file: &PathBuf| fs::metadata(file).unwrap().modified().unwrap();
    let before = [&years[0], &years[1]].map(written);
    let fourth = add(4);
    assert_eq!((fourth.held, fourth.added.len()), (4, 1));
    assert_eq!(written(&years[0]), before[0]);
    assert_ne!(written(&years[1]), before[1]);
    let rows = read_past(&path).unwrap();
    let whole = (0..4).flat_map(|at| over_the_new_year(&at).unwrap().0);
    assert_eq!(rows, whole.collect::<Vec<PastMinute>>());
    fs::write(&years[0], b"not a table").unwrap();
    let mended = add(4);
    assert_eq!((mended.held, mended.added.len()), (4, 2));
    assert_eq!(read_past(&path).unwrap(), rows);
}

#[test]
fn a_folder_that_lacks_a_year_or_was_never_gone_through_is_not_read() {
    let (_root, path) = root();
    let days = around_the_new_year(4);
    let add = |read: &(dyn Fn(&usize) -> ReadDay + Sync)| {
        add_days(&path, &days, |_| false, 1, read).unwrap()
    };
    let why = || read_past(&path).unwrap_err().to_string();
    let stops = |at: &usize| match at {
        3 => Err(STOPPED.to_string()),
        at => over_the_new_year(at),
    };
    assert_eq!(add(&stops).held, 3);
    assert!(why().contains("no scan has gone through"), "{}", why());
    assert_eq!(add(&over_the_new_year).added.len(), 1);
    assert_eq!(
        read_table_of(&path).unwrap().days_before(Date::MAX).count(),
        4
    );
    let away = path.join("away");
    fs::rename(year_file(&path, 2022), &away).unwrap();
    assert!(why().ends_with("lack years: 2022"), "{}", why());
    assert!(past_files(&path).is_err());
    fs::rename(&away, year_file(&path, 2022)).unwrap();
    assert_eq!(read_past(&path).unwrap().len(), 4 * 376);
}

#[test]
fn a_table_in_one_file_is_read_as_the_folder_of_its_years_is() {
    let (root, path) = root();
    add_days(
        &path,
        &around_the_new_year(4),
        |_| false,
        1,
        over_the_new_year,
    )
    .unwrap();
    let rows = read_past(&path).unwrap();
    let one = root.path().join("one.parquet");
    replace(&one, &rows).unwrap();
    assert_eq!(read_past(&one).unwrap(), rows);
    assert!(read_past(&root.path().join("none")).is_err());
}
