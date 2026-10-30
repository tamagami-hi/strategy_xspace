use super::*;
use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::support::{day, day_identity, fixtures, named, zero_cell};
use crate::clock::{Clock, DaySource};
use crate::registry::log::read_log;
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
    let ids = registry("registry.v1.log");
    let mut view = View::new(opened(day("archive", "NIFTY", "2026-09-01")), &ids);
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
    let ids = registry("registry.v1.log");
    let mut view = View::new(opened(written), &ids);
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
    let ids = registry("registry.v1.log");
    let mut view = View::new(opened(day("archive", "NIFTY", "2026-09-01")), &ids);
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
    let ids = registry("registry.v1.log");
    let mut view = View::new(opened(day("archive", "NIFTY", "2026-09-01")), &ids);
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
    let ids = registry("registry.v1.log");
    let first = clock.next_day().unwrap().1.unwrap();
    let mut before = View::new(first, &ids);
    before.advance(FIRST_09_01 + 10);
    let last_of_31 = before.latest().unwrap();
    assert!(
        last_of_31.second() < FIRST_09_01 - 9 * 3600,
        "{}",
        last_of_31.second()
    );
    drop(before);
    let second = clock.next_day().unwrap().1.unwrap();
    let mut after = View::new(second, &ids);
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
    let ids = registry("registry.v1.log");
    let mut view = View::new(opened(written), &ids);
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
fn atm_is_the_listed_strike_nearest_the_spot_and_a_tie_takes_the_lower() {
    let strikes = [2_450_000, 2_455_000, 2_460_000];
    assert_eq!(nearest_strike(&strikes, 2_456_706), Some(1));
    assert_eq!(nearest_strike(&strikes, 2_457_500), Some(1));
    assert_eq!(nearest_strike(&strikes, 2_457_501), Some(2));
    assert_eq!(nearest_strike(&strikes, 2_455_000), Some(1));
    assert_eq!(nearest_strike(&strikes, 2_400_000), Some(0));
    assert_eq!(nearest_strike(&strikes, 2_600_000), Some(2));
    assert_eq!(nearest_strike(&[], 2_456_706), None);
    let ids = registry("registry.v1.log");
    let mut view = View::new(opened(day("archive", "NIFTY", "2026-09-01")), &ids);
    view.advance(FIRST_09_01);
    let first = view.latest().unwrap();
    assert_eq!((first.spot(), first.atm()), (Some(2_456_706), Some(1)));
    assert_eq!(first.position_of(2_455_000), Some(1));
    assert_eq!(first.position_of(2_455_001), None);
}

#[test]
fn sensex_s_chain_is_served_under_its_own_ids_with_atm_82000() {
    let ids = registry("registry.v1.sensex.log");
    let mut view = View::new(opened(day("sensex", "SENSEX", "2026-10-29")), &ids);
    assert_eq!((view.spot_id(), view.vix_id()), (Some(246), Some(2)));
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
        assert_eq!(
            (
                chain.security_id(Side::Call, atm),
                chain.security_id(Side::Put, atm)
            ),
            (Some(253), Some(254))
        );
        let ids: Vec<Option<u32>> = (0..7)
            .flat_map(|p| {
                [
                    chain.security_id(Side::Call, p),
                    chain.security_id(Side::Put, p),
                ]
            })
            .collect();
        assert_eq!(ids, (247..=260).map(Some).collect::<Vec<_>>());
    }
}

#[test]
fn nifty_s_chain_is_served_under_the_golden_ids_and_an_unregistered_key_has_none() {
    let ids = registry("registry.v1.log");
    let mut view = View::new(opened(day("archive", "NIFTY", "2026-10-29")), &ids);
    view.advance(1_793_245_500 + 2);
    let chain = view.latest().unwrap();
    let position = chain.position_of(2_420_000).unwrap();
    assert_eq!(chain.security_id(Side::Call, position), Some(72));
    assert_eq!((view.spot_id(), view.vix_id()), (Some(1), Some(2)));
    let empty = Registry::default();
    let mut bare = View::new(opened(day("archive", "NIFTY", "2026-10-29")), &empty);
    bare.advance(1_793_245_500);
    assert_eq!(
        bare.latest().unwrap().security_id(Side::Call, position),
        None
    );
    assert_eq!(bare.spot_id(), None);
}
