use super::*;
use crate::archive::source::opens;
use crate::candles::support::copied;
use crate::whatif::held::tests::{rows, what_if};
use crate::whatif::past_file::{past_folder, read_past};
use crate::whatif::past_table::PastTable;
use std::collections::BTreeSet;
use tempfile::TempDir;
use time::macros::date;

fn add(data: &Path, root: &Path, index: Index) -> Result<Added, NotAdded> {
    let rows = rows();
    let path = past_folder(data, index);
    add_free_days(
        &path,
        (root, index),
        rows.tables(),
        |_| false,
        (2, &|| false),
    )
}

#[test]
fn every_free_day_is_held_and_no_locked_file_is_opened() {
    let (data, root) = (TempDir::new().unwrap(), copied(&what_if()));
    let found = add(data.path(), root.path(), Index::Nifty).unwrap();
    let free = [
        date!(2020 - 12 - 29),
        date!(2020 - 12 - 30),
        date!(2020 - 12 - 31),
        date!(2021 - 01 - 05),
        date!(2021 - 01 - 06),
        date!(2021 - 01 - 07),
        date!(2025 - 01 - 02),
    ];
    assert_eq!(found.added, free);
    let opened = opens::take(root.path()).into_keys();
    let opened: BTreeSet<String> = opened.map(|path| path.display().to_string()).collect();
    assert!(
        opened.iter().all(|path| !path.contains("/2024-")),
        "{opened:?}"
    );
    let held = read_past(&past_folder(data.path(), Index::Nifty)).unwrap();
    let table = PastTable::of(&held);
    let days: Vec<(Date, u16)> = table
        .days_before(date!(2021 - 01 - 07))
        .map(|day| (day.date(), day.days_left()))
        .collect();
    let left = [2, 1, 0, 2, 1];
    assert_eq!(days, free.into_iter().zip(left).collect::<Vec<_>>());
    let day = table.days_before(date!(2020 - 12 - 30)).next().unwrap();
    let ten = 10 * 60;
    assert!(day.spot_paise(ten).is_some() && day.vix_x100(ten).is_some());
    assert!(day.smile(ten).is_some() && day.gap(ten).is_some());
}

#[test]
fn a_day_without_its_vix_keeps_its_index_and_smile_and_the_file_is_named() {
    let (data, root) = (TempDir::new().unwrap(), copied(&what_if()));
    let vix = "1MIN/INDEX/NSE/INDIAVIX/2021/2021-01-06.bin.zst";
    std::fs::remove_file(root.path().join(vix)).unwrap();
    let found = add(data.path(), root.path(), Index::Nifty).unwrap();
    assert_eq!(found.held, 7);
    let named = found
        .missed
        .iter()
        .find(|(reason, _)| reason.starts_with("vix_"));
    assert_eq!(
        named.map(|(_, count)| *count),
        Some(1),
        "{:?}",
        found.missed
    );
    let held = read_past(&past_folder(data.path(), Index::Nifty)).unwrap();
    let of_day = held.iter().filter(|row| row.date == date!(2021 - 01 - 06));
    let of_day: Vec<_> = of_day.collect();
    assert_eq!(of_day.len(), 376);
    assert!(of_day.iter().all(|row| row.vix_x100.is_none()));
    assert!(of_day.iter().any(|row| row.smile.is_some()));
}

#[test]
fn a_locked_index_adds_nothing_and_a_folder_that_is_not_there_is_refused() {
    let (data, root) = (TempDir::new().unwrap(), copied(&what_if()));
    let found = add(data.path(), root.path(), Index::Sensex).unwrap();
    assert_eq!((found.held, found.added), (0, Vec::new()));
    assert!(!past_folder(data.path(), Index::Sensex).exists());
    let error = add(data.path(), Path::new("/no/such/candles"), Index::Nifty);
    assert!(error.unwrap_err().to_string().contains("/no/such/candles"));
}

#[test]
fn a_run_that_is_stopped_reads_no_day_and_the_next_one_goes_on() {
    let (data, root) = (TempDir::new().unwrap(), copied(&what_if()));
    let rows = rows();
    let path = past_folder(data.path(), Index::Nifty);
    let place = (root.path(), Index::Nifty);
    let found = add_free_days(&path, place, rows.tables(), |_| false, (1, &|| true)).unwrap();
    let stopped = found
        .left_out
        .iter()
        .filter(|(_, reason)| reason == "stopped");
    assert_eq!((found.held, stopped.count()), (0, 7));
    assert_eq!(add(data.path(), root.path(), Index::Nifty).unwrap().held, 7);
}
