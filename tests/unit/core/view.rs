use super::*;
use crate::archive::chain::assembly::{ChainIdentity, DayAssembly};
use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::support::{day, day_identity, fixtures, named, zero_cell};
use crate::clock::{Clock, DaySource};
use crate::registry::bridge::stored_id;
use crate::registry::log::read_log;
use crate::registry::table::Registry;
use serde_json::Value;
use std::fs;
use time::macros::date;

const FIRST_09_01: u64 = 1_788_234_300;
const LAST_09_01: u64 = FIRST_09_01 + 17;

fn registry(file: &str) -> Registry {
    read_log(&fs::read(fixtures().join("registry").join(file)).unwrap()).registry
}

fn opened(day: &Value) -> Arc<DayColumns> {
    let (root, underlying, date) = day_identity(day);
    Arc::new(DayColumns::open(&root, underlying, date, &WIRE_ORDER).unwrap())
}

fn mark(snapshot: &Snapshot<'_>) -> i64 {
    let ltp = snapshot.price(Side::Call, PriceField::Ltp, 0).unwrap();
    (ltp - snapshot.strikes()[0]) / 100
}

fn kept_by_second(day: &Value) -> Vec<(u64, i64)> {
    day["kept"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| {
            (
                k["timestamp_ms"].as_u64().unwrap() / 1000,
                k["mark"].as_i64().unwrap(),
            )
        })
        .collect()
}

#[test]
fn before_its_first_second_a_view_shows_nothing() {
    let mut view = View::new(opened(day("archive", "NIFTY", "2026-09-01")));
    assert_eq!(view.now(), None);
    assert!(view.latest().is_none());
    assert!(view.at(FIRST_09_01).is_none());
    assert_eq!(view.captured().count(), 0);
    view.advance(FIRST_09_01 - 1);
    assert!(view.latest().is_none());
    assert!(view.at(FIRST_09_01).is_none());
    assert_eq!(view.captured().count(), 0);
}

#[test]
fn at_every_second_only_the_frames_at_or_before_it_are_seen() {
    let written = day("archive", "NIFTY", "2026-09-01");
    let kept = kept_by_second(written);
    let mut view = View::new(opened(written));
    for now in FIRST_09_01 - 2..=LAST_09_01 + 2 {
        view.advance(now);
        let visible: Vec<(u64, i64)> = kept.iter().copied().filter(|(s, _)| *s <= now).collect();
        let captured: Vec<(u64, i64)> = view.captured().map(|s| (s.second(), mark(&s))).collect();
        assert_eq!(captured, visible, "{now}");
        let latest = view.latest().map(|s| (s.second(), mark(&s), s.age()));
        let want = visible.last().map(|(s, m)| (*s, *m, now - s));
        assert_eq!(latest, want, "{now}");
        for (second, mark_at) in &kept {
            let found = view.at(*second).map(|s| mark(&s));
            let want = (*second <= now).then_some(*mark_at);
            assert_eq!(found, want, "{now} {second}");
        }
        assert!(view.at(now + 1).is_none(), "{now}");
        assert!(
            view.captured()
                .all(|s| s.second() <= now && s.timestamp_ms() / 1000 <= now)
        );
    }
}

#[test]
fn a_gap_second_has_no_frame_of_its_own_and_shows_the_latest_with_its_age() {
    let mut view = View::new(opened(day("archive", "NIFTY", "2026-09-01")));
    view.advance(FIRST_09_01 + 7);
    assert!(view.at(FIRST_09_01 + 7).is_none());
    let latest = view.latest().unwrap();
    assert_eq!(
        (latest.second(), mark(&latest), latest.age()),
        (FIRST_09_01 + 4, 7, 3)
    );
}

#[test]
fn after_the_day_s_last_frame_it_stays_the_latest_and_ages() {
    let mut view = View::new(opened(day("archive", "NIFTY", "2026-09-01")));
    view.advance(LAST_09_01 + 86_400);
    let latest = view.latest().unwrap();
    assert_eq!(
        (latest.second(), mark(&latest), latest.age()),
        (LAST_09_01, 16, 86_400)
    );
    assert_eq!(view.captured().count(), 13);
}

#[test]
fn a_new_day_s_view_sees_nothing_of_the_day_before_or_the_day_after() {
    let source = DaySource {
        archive: fixtures().join("archive"),
        underlying: named("NIFTY"),
        columns: WIRE_ORDER.to_vec(),
        day_budget_bytes: 160 * 1024 * 1024,
    };
    let days = [
        date!(2026 - 08 - 31),
        date!(2026 - 09 - 01),
        date!(2026 - 10 - 29),
    ];
    let mut clock = Clock::new(source, days);
    let first = clock.next_day().unwrap().1.unwrap();
    let mut before = View::new(first);
    before.advance(FIRST_09_01 + 10);
    let last_of_31 = before.latest().unwrap();
    assert!(
        last_of_31.second() < FIRST_09_01 - 9 * 3600,
        "{}",
        last_of_31.second()
    );
    drop(before);
    let second = clock.next_day().unwrap().1.unwrap();
    let mut after = View::new(second);
    after.advance(FIRST_09_01 - 1);
    assert!(after.latest().is_none());
    assert_eq!(after.captured().count(), 0);
    after.advance(FIRST_09_01);
    assert_eq!(
        after.latest().map(|s| (s.second(), s.age())),
        Some((FIRST_09_01, 0))
    );
    after.advance(FIRST_09_01 + 86_400 * 60);
    assert_eq!(after.latest().map(|s| s.second()), Some(LAST_09_01));
}

#[test]
fn a_price_of_0_is_unknown_and_a_quantity_of_0_is_a_value() {
    let written = day("archive", "NIFTY", "2026-09-01");
    let mut view = View::new(opened(written));
    view.advance(FIRST_09_01 + 3);
    let no_spot = view.latest().unwrap();
    assert_eq!((no_spot.spot(), no_spot.vix()), (None, Some(1_240)));
    assert_eq!(no_spot.atm(), None);
    view.advance(FIRST_09_01 + 4);
    assert_eq!(view.latest().unwrap().vix(), None);
    view.advance(FIRST_09_01 + 11);
    let file = &crate::archive::support::file("archive/INDICES/NIFTY/2026-09-01.bin.zst");
    let frames = file["frames"].as_array().unwrap();
    let eighth = view.at(FIRST_09_01 + 10).unwrap();
    assert!(zero_cell(&frames[7], "put", "bid", 4));
    assert_eq!(eighth.price(Side::Put, PriceField::Bid, 4), None);
    assert!(eighth.price(Side::Put, PriceField::Bid, 3).is_some());
    let ninth = view.at(FIRST_09_01 + 11).unwrap();
    assert!(zero_cell(&frames[8], "call", "volume", 2));
    assert_eq!(ninth.quantity(Side::Call, QuantityField::Volume, 2), 0);
}

#[test]
fn a_snapshot_s_atm_is_the_listed_strike_nearest_its_spot() {
    let mut view = View::new(opened(day("archive", "NIFTY", "2026-09-01")));
    view.advance(FIRST_09_01);
    let first = view.latest().unwrap();
    assert_eq!((first.spot(), first.atm()), (Some(2_456_706), Some(1)));
    assert_eq!(first.position_of(2_455_000), Some(1));
    assert_eq!(first.position_of(2_455_001), None);
}

#[test]
fn sensex_s_chain_is_served_under_its_own_keys_with_atm_82000() {
    let ids = registry("registry.v1.sensex.log");
    let mut view = View::new(opened(day("sensex", "SENSEX", "2026-10-29")));
    let first = 1_793_245_500;
    for (k, now) in (first..first + 3).enumerate() {
        view.advance(now);
        let chain = view.latest().unwrap();
        assert_eq!(chain.second(), now);
        let axis: Vec<i64> = (0..7).map(|step| 8_170_000 + 10_000 * step).collect();
        assert_eq!(chain.strikes(), axis);
        assert_eq!(chain.spot(), Some(8_204_501 + k as i64));
        let atm = chain.atm().unwrap();
        assert_eq!(chain.strikes()[atm], 8_200_000);
        let spelled = |side| chain.key(side, atm).unwrap().to_string();
        assert_eq!(
            (spelled(Side::Call), spelled(Side::Put)),
            (
                "OPT:BFO:SENSEX:2026-10-29:8200000:CE".to_string(),
                "OPT:BFO:SENSEX:2026-10-29:8200000:PE".to_string()
            )
        );
        let stored: Vec<Option<u32>> = (0..7)
            .flat_map(|p| [Side::Call, Side::Put].map(|side| chain.key(side, p)))
            .map(|key| stored_id(&ids, &key.unwrap()))
            .collect();
        assert_eq!(stored, (247..=260).map(Some).collect::<Vec<_>>());
    }
}

fn spelled_chain(chain: &Snapshot<'_>, prefix: &str) {
    let expiry = chain.expiry_date();
    for (position, strike) in chain.strikes().iter().enumerate() {
        for (side, name) in [(Side::Call, "CE"), (Side::Put, "PE")] {
            assert_eq!(
                chain.key(side, position).map(|key| key.to_string()),
                Ok(format!("{prefix}:{expiry}:{strike}:{name}"))
            );
        }
    }
}

#[test]
fn a_snapshot_names_each_strike_by_its_days_key() {
    let mut view = View::new(opened(day("archive", "NIFTY", "2026-10-29")));
    view.advance(1_793_245_500 + 2);
    let chain = view.latest().unwrap();
    assert_eq!(chain.expiry_date(), date!(2026 - 11 - 03));
    spelled_chain(&chain, "OPT:NFO:NIFTY");
    let position = chain.position_of(2_420_000).unwrap();
    let key = chain.key(Side::Call, position).unwrap();
    assert_eq!(key.to_string(), "OPT:NFO:NIFTY:2026-11-03:2420000:CE");
    assert_eq!(stored_id(&registry("registry.v1.log"), &key), Some(72));
    let mut sensex = View::new(opened(day("sensex", "SENSEX", "2026-10-29")));
    sensex.advance(1_793_245_500);
    spelled_chain(&sensex.latest().unwrap(), "OPT:BFO:SENSEX");
}

#[test]
fn a_snapshot_of_a_sixteen_letter_underlying_is_out_of_range_naming_name() {
    let long = "ABCDEFGHIJKLMNOP";
    assert_eq!(long.len(), 16);
    let identity = ChainIdentity {
        underlying: named(long),
        date: date!(2026 - 10 - 29),
        expiry_date: date!(2026 - 11 - 03),
        axis_untrusted: false,
        duplicates: 0,
        refused_frames: 0,
    };
    let frames = std::iter::once((1_793_245_500_000, 0));
    let mut assembly = DayAssembly::new(identity, &WIRE_ORDER, frames, &[&[2_420_000]]);
    assembly.allocate();
    let mut view = View::new(Arc::new(assembly.finish()));
    view.advance(1_793_245_500);
    let chain = view.latest().unwrap();
    for side in [Side::Call, Side::Put] {
        let refused = chain.key(side, 0).unwrap_err();
        assert_eq!(refused, KeyError::OutOfRange { field: "name" });
        assert_eq!(refused.code(), "key_out_of_range");
    }
}
