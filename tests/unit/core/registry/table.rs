use super::*;
use crate::registry::error::BadRecord;
use crate::registry::handmade::{batch, call, index, three_batches};
use crate::registry::key::Key;
use crate::registry::record::{AttributeRecord, KeyRecord, Record};
use time::macros::date;

fn applied(batches: &[Batch]) -> Registry {
    let mut registry = Registry::default();
    for batch in batches {
        registry.apply_batch(batch).unwrap();
    }
    registry
}

fn refused(batches: &[Batch]) -> BadRecord {
    let mut registry = Registry::default();
    for batch in batches {
        if let Err(error) = registry.apply_batch(batch) {
            return error;
        }
    }
    panic!("every batch applied")
}

fn attribute(id: u32) -> Record {
    Record::Attribute(AttributeRecord {
        id,
        name: "lot_size".to_string(),
        value: "75".to_string(),
        first_date: None,
        last_date: None,
    })
}

#[test]
fn applied_batches_give_the_ids_the_keys_and_the_registered_days() {
    let registry = applied(&three_batches());
    assert_eq!(registry.assigned(), 7);
    assert_eq!(registry.id(&Key::IndexSpot(index("NIFTY"))), Some(1));
    assert_eq!(registry.id(&Key::IndiaVix), Some(2));
    assert_eq!(registry.id(&call("NIFTY", 2_425_000)), None);
    assert_eq!(registry.key(7), Some(&call("NIFTY", 2_420_000)));
    assert_eq!(registry.key(0), None);
    assert_eq!(registry.key(8), None);
    assert!(registry.is_registered(date!(2026 - 09 - 01), "INDICES/BANKNIFTY"));
    assert!(!registry.is_registered(date!(2026 - 09 - 01), "INDICES/NIFTY"));
    let ids: Vec<u32> = registry.keys().map(|(id, _)| id).collect();
    assert_eq!(ids, (1..=7).collect::<Vec<_>>());
    assert_eq!(
        registry.keys().nth(4).map(|(_, key)| key),
        Some(&Key::IndexSpot(index("BANKNIFTY")))
    );
}

#[test]
fn first_and_last_day_seen_come_from_the_day_records() {
    let registry = applied(&three_batches());
    let seen = |id| registry.days_seen(id);
    assert_eq!(
        seen(1),
        Some((date!(2026 - 08 - 27), date!(2026 - 10 - 29)))
    );
    assert_eq!(
        seen(2),
        Some((date!(2026 - 08 - 27), date!(2026 - 10 - 29)))
    );
    assert_eq!(
        seen(3),
        Some((date!(2026 - 08 - 27), date!(2026 - 08 - 27)))
    );
    assert_eq!(
        seen(5),
        Some((date!(2026 - 09 - 01), date!(2026 - 09 - 01)))
    );
    assert_eq!(seen(8), None);
    assert_eq!(seen(0), None);
}

#[test]
fn an_older_day_added_later_moves_an_id_s_first_day_back() {
    let mut batches = three_batches();
    batches.push(batch(date!(2026 - 08 - 03), "INDICES/NIFTY", &[], &[1, 4]));
    let registry = applied(&batches);
    assert_eq!(
        registry.days_seen(1),
        Some((date!(2026 - 08 - 03), date!(2026 - 10 - 29)))
    );
    assert_eq!(
        registry.days_seen(4),
        Some((date!(2026 - 08 - 03), date!(2026 - 08 - 27)))
    );
}

#[test]
fn ids_run_one_two_three_with_no_gap_or_repeat() {
    let day = date!(2026 - 08 - 27);
    let nifty = Key::IndexSpot(index("NIFTY"));
    let gap = batch(
        day,
        "INDICES/NIFTY",
        &[(1, nifty.clone()), (3, Key::IndiaVix)],
        &[1, 3],
    );
    assert_eq!(
        refused(&[gap]),
        BadRecord::IdOutOfOrder { id: 3, expected: 2 }
    );
    let repeat = batch(
        day,
        "INDICES/NIFTY",
        &[(1, nifty.clone()), (1, Key::IndiaVix)],
        &[1],
    );
    assert_eq!(
        refused(&[repeat]),
        BadRecord::IdOutOfOrder { id: 1, expected: 2 }
    );
    let zero = batch(day, "INDICES/NIFTY", &[(0, nifty)], &[]);
    assert_eq!(
        refused(&[zero]),
        BadRecord::IdOutOfOrder { id: 0, expected: 1 }
    );
}

#[test]
fn a_key_appears_once() {
    let day = date!(2026 - 08 - 27);
    let nifty = Key::IndexSpot(index("NIFTY"));
    let twice = batch(
        day,
        "INDICES/NIFTY",
        &[(1, nifty.clone()), (2, nifty)],
        &[1, 2],
    );
    assert_eq!(
        refused(&[twice]),
        BadRecord::KeyRepeated {
            key: "IDX:NSE:NIFTY".to_string(),
            id: 1
        }
    );
    let mut batches = three_batches();
    batches.push(batch(
        date!(2026 - 10 - 30),
        "INDICES/NIFTY",
        &[(8, Key::IndiaVix)],
        &[8],
    ));
    assert_eq!(
        refused(&batches),
        BadRecord::KeyRepeated {
            key: "IDX:NSE:INDIAVIX".to_string(),
            id: 2
        }
    );
}

#[test]
fn an_attribute_names_an_id_already_assigned() {
    let mut registry = applied(&three_batches());
    assert_eq!(registry.apply(&attribute(7)), Ok(()));
    assert_eq!(
        registry.apply(&attribute(8)),
        Err(BadRecord::UnassignedId(8))
    );
    assert_eq!(
        registry.apply(&attribute(0)),
        Err(BadRecord::UnassignedId(0))
    );
}

#[test]
fn a_day_record_lists_assigned_ids_and_every_id_its_batch_added() {
    let day = date!(2026 - 08 - 27);
    let nifty = Key::IndexSpot(index("NIFTY"));
    let unassigned = batch(day, "INDICES/NIFTY", &[(1, nifty.clone())], &[1, 2]);
    assert_eq!(refused(&[unassigned]), BadRecord::UnassignedId(2));
    let missing = batch(
        day,
        "INDICES/NIFTY",
        &[(1, nifty), (2, Key::IndiaVix)],
        &[1],
    );
    assert_eq!(refused(&[missing]), BadRecord::DayMissesId(2));
    let mut batches = three_batches();
    batches.push(batch(
        date!(2026 - 10 - 30),
        "INDICES/NIFTY",
        &[(8, call("NIFTY", 2_425_000))],
        &[1, 2],
    ));
    assert_eq!(refused(&batches), BadRecord::DayMissesId(8));
}

#[test]
fn a_date_and_source_are_registered_once() {
    let mut batches = three_batches();
    batches.push(batch(date!(2026 - 09 - 01), "INDICES/BANKNIFTY", &[], &[2]));
    assert_eq!(
        refused(&batches),
        BadRecord::DayRepeated(date!(2026 - 09 - 01), "INDICES/BANKNIFTY".to_string())
    );
    batches.pop();
    batches.push(batch(date!(2026 - 09 - 01), "INDICES/NIFTY", &[], &[1, 2]));
    assert_eq!(applied(&batches).assigned(), 7);
}

#[test]
fn the_keys_of_an_unfinished_batch_are_discarded() {
    let batches = three_batches();
    let mut registry = applied(&batches[..2]);
    let key = KeyRecord {
        id: 7,
        key: call("NIFTY", 2_420_000),
    };
    registry.apply(&Record::Key(key.clone())).unwrap();
    assert_eq!(registry.id(&key.key), Some(7));
    registry.discard_unfinished();
    assert_eq!(registry.assigned(), 6);
    assert_eq!(registry.id(&key.key), None);
    assert_eq!(registry.key(7), None);
    registry.apply_batch(&batches[2]).unwrap();
    assert_eq!(registry.assigned(), 7);
    assert_eq!(
        registry.days_seen(7),
        Some((date!(2026 - 10 - 29), date!(2026 - 10 - 29)))
    );
}

#[test]
fn each_day_record_s_ids_are_kept_by_its_source_and_its_date() {
    let registry = applied(&three_batches());
    let nifty: Vec<(time::Date, Vec<u32>)> = registry
        .source_days("INDICES/NIFTY")
        .map(|(date, ids)| (date, ids.to_vec()))
        .collect();
    assert_eq!(
        nifty,
        [
            (date!(2026 - 08 - 27), vec![1, 2, 3, 4]),
            (date!(2026 - 10 - 29), vec![1, 2, 7])
        ]
    );
    let banknifty: Vec<(time::Date, Vec<u32>)> = registry
        .source_days("INDICES/BANKNIFTY")
        .map(|(date, ids)| (date, ids.to_vec()))
        .collect();
    assert_eq!(banknifty, [(date!(2026 - 09 - 01), vec![2, 5, 6])]);
    assert_eq!(registry.source_days("INDICES/NIFT").count(), 0);
    assert_eq!(registry.source_days("STOCKS").count(), 0);
}
