use crate::margin::store::{Store, amounts, held, read_day, reasons};
use crate::margin::support::{ATM, LOT, MONTHLY};
use crate::results::trades::Trade;
use crate::span::name::Kind;
use crate::span::support::{CONTRACT_ELM, DAY, call};
use std::fs;
use time::Date;
use time::macros::{date, time};

const FRIDAY: Date = date!(2026 - 11 - 06);
const MONDAY: Date = date!(2026 - 11 - 09);
const MARGIN: i64 = 15_600_000 + 3_120_000;

fn short(date: Date) -> Vec<Trade> {
    let exit = Some((date, time!(10:00), 30_000));
    let entry = (date, time!(09:20), 30_000);
    vec![held(1, call(MONTHLY, ATM), -LOT, entry, exit)]
}

fn left_partial(store: &Store, date: Date) {
    let folder = store.day(date);
    fs::rename(&folder, folder.with_file_name(format!("{date}.partial"))).unwrap();
}

#[test]
fn a_day_stored_only_in_part_is_margined_and_says_so() {
    let store = Store::new();
    store.whole_day(DAY);
    let whole = read_day(&store, &short(DAY), DAY);
    assert!(!whole.partial);
    assert!(whole.files.iter().all(|file| !file.partial));
    left_partial(&store, DAY);
    let day = read_day(&store, &short(DAY), DAY);
    assert_eq!(amounts(&day), amounts(&whole));
    assert_eq!(day.m_t, Some(MARGIN));
    assert!(day.partial);
    assert_eq!(day.files.len(), 3);
    assert!(day.files.iter().all(|file| file.partial));
}

#[test]
fn a_stand_in_out_of_a_partial_session_marks_the_day_and_only_its_own_file() {
    let store = Store::new();
    store.span(FRIDAY, Kind::EndOfDay, "202611061700", "2026-11-06T17:00");
    left_partial(&store, FRIDAY);
    store.contract_elm(MONDAY, CONTRACT_ELM);
    let day = read_day(&store, &short(MONDAY), MONDAY);
    assert_eq!((day.m_t, day.prior_eod), (Some(MARGIN), true));
    assert!(day.partial);
    let partial = |name: &str| {
        let found = day.files.iter().find(|read| read.file.starts_with(name));
        found.unwrap().partial
    };
    assert!(partial("nsccl.20261106.s"));
    assert!(!partial("F_AEL_OPT_CONTRACTS_09112026"));
}

#[test]
fn a_partial_day_with_no_file_in_force_is_unknown_and_still_says_it_is_partial() {
    let store = Store::new();
    store.contract_elm(DAY, CONTRACT_ELM);
    left_partial(&store, DAY);
    let day = read_day(&store, &short(DAY), DAY);
    assert_eq!(
        reasons(&day),
        ["no_file: no SPAN file was in force for NIFTY"]
    );
    assert!(day.partial);
}
