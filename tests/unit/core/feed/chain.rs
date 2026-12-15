use super::*;
use crate::archive::chain::assembly::{ChainIdentity, DayAssembly};
use crate::archive::chain::columns::PriceField;
use crate::archive::support::fixtures;
use crate::exchange::Exchange;
use crate::registry::log::read_log;
use crate::store::codec::Codec;
use crate::store::column::Encoding;
use crate::store::day_source::StoreAccess;
use crate::store::layout::Orientation;
use crate::store::transcode::tests::publish;
use crate::tables::Segment;
use std::fs;
use std::sync::Arc;
use time::macros::{date, time};

const BIG: usize = 64 * 1024 * 1024;

fn nifty() -> Underlying {
    Underlying::from_name("NIFTY").unwrap()
}

fn feed(store: Option<StoreAccess>) -> Feed {
    let log = fs::read(fixtures().join("registry/registry.v1.matrix.log")).unwrap();
    Feed {
        archive: fixtures().join("archive"),
        store,
        registry: Arc::new(read_log(&log).registry),
    }
}

fn day_of(date: Date) -> DayColumns {
    DayColumns::open(&fixtures().join("archive"), nifty(), date, &WIRE_ORDER).unwrap()
}

fn query(ts_ms: u64) -> ChainQuery {
    ChainQuery {
        underlying: nifty(),
        ts_ms,
        strikes: Strikes::All,
        greeks: false,
        allow_untrusted: false,
    }
}

fn rate(date: Date) -> RiskFreeRateRow {
    RiskFreeRateRow {
        id: 1,
        effective_from: date,
        rate_ppb: 52_500_000,
    }
}

fn session(date: Date) -> SessionRow {
    SessionRow {
        id: 0,
        exchange: Exchange::Nse,
        segment: Segment::Fo,
        open: time!(09:15),
        close: time!(15:30),
        expiring_index_close: None,
        effective_from: date,
        verified: false,
        on_date: None,
    }
}

#[test]
fn the_chain_at_a_second_is_that_frames_every_field_or_the_frame_before() {
    let date = date!(2026 - 09 - 01);
    let day = day_of(date);
    let answer = feed(None)
        .chain(&query(day.timestamp_ms(3) + 400), &[], &[])
        .unwrap();
    assert_eq!(answer.ts_ms, day.timestamp_ms(3));
    assert_eq!(answer.spot_paise, day.spot(3));
    assert_eq!(answer.vix_x100, day.vix(3));
    assert_eq!(answer.expiry, day.expiry_date());
    assert_eq!(answer.strikes.len(), day.width(3));
    assert!(!answer.stored);
    assert_eq!(answer.forward_paise, None);
    for (position, row) in answer.strikes.iter().enumerate() {
        assert_eq!(row.strike_paise, day.strikes(3)[position]);
        for (column, price) in &row.put.prices {
            let Column::Price(field) = *column else {
                panic!("a quantity among the prices")
            };
            assert_eq!(*price, day.price(3, Side::Put, field, position));
        }
        for (column, quantity) in &row.call.quantities {
            let Column::Quantity(field) = *column else {
                panic!("a price among the quantities")
            };
            assert_eq!(*quantity, day.quantity(3, Side::Call, field, position));
        }
    }
}

#[test]
fn the_store_answers_the_same_chain_as_the_archive() {
    let date = date!(2026 - 10 - 29);
    let cache = tempfile::tempdir().unwrap();
    let encoding = Encoding {
        capacity: 1024,
        orientation: Orientation::SecondMajor,
        codec: Codec::ZstdLevel1,
    };
    let archive = fixtures().join("archive");
    publish(cache.path(), &archive, date, encoding, BIG).unwrap();
    let store = StoreAccess {
        cache: cache.path().to_path_buf(),
        limit: BIG,
        allow_untrusted: true,
    };
    let day = day_of(date);
    let asked = query(day.timestamp_ms(1));
    let from_store = feed(Some(store)).chain(&asked, &[], &[]).unwrap();
    let from_archive = feed(None).chain(&asked, &[], &[]).unwrap();
    assert!(from_store.stored && !from_archive.stored);
    assert_eq!(
        ChainAnswer {
            stored: false,
            ..from_store
        },
        from_archive
    );
}

#[test]
fn a_walk_answers_every_frame_of_its_range_the_same_from_either_side_and_can_stop() {
    let date = date!(2026 - 10 - 29);
    let cache = tempfile::tempdir().unwrap();
    let encoding = Encoding {
        capacity: 1024,
        orientation: Orientation::SecurityMajor,
        codec: Codec::Lz4,
    };
    let archive = fixtures().join("archive");
    publish(cache.path(), &archive, date, encoding, BIG).unwrap();
    let store = StoreAccess {
        cache: cache.path().to_path_buf(),
        limit: BIG,
        allow_untrusted: true,
    };
    let day = day_of(date);
    let walk = ChainWalk {
        underlying: nifty(),
        strikes: Strikes::Atm(1),
        range: Range {
            from_ms: day.timestamp_ms(1),
            to_ms: day.timestamp_ms(day.len() - 1),
            allow_untrusted: false,
        },
    };
    let collect = |feed: &Feed| {
        let mut seen = Vec::new();
        feed.walk_chain(&walk, &mut |chain| {
            seen.push(chain);
            ControlFlow::Continue(())
        })
        .unwrap();
        seen
    };
    let from_archive = collect(&feed(None));
    let from_store = collect(&feed(Some(store)));
    assert_eq!(from_archive.len(), day.len() - 1);
    assert_eq!(from_archive[0].ts_ms, day.timestamp_ms(1));
    assert!(from_store.iter().all(|chain| chain.stored));
    let unstored: Vec<ChainAnswer> = from_store
        .into_iter()
        .map(|chain| ChainAnswer {
            stored: false,
            ..chain
        })
        .collect();
    assert_eq!(unstored, from_archive);
    let mut count = 0;
    feed(None)
        .walk_chain(&walk, &mut |_| {
            count += 1;
            ControlFlow::Break(())
        })
        .unwrap();
    assert_eq!(count, 1);
}

#[test]
fn atm_keeps_n_strikes_each_side_of_the_money_within_the_axis() {
    let date = date!(2026 - 10 - 29);
    let day = day_of(date);
    let mut asked = query(day.timestamp_ms(0));
    asked.strikes = Strikes::Atm(1);
    let answer = feed(None).chain(&asked, &[], &[]).unwrap();
    assert_eq!(answer.strikes.len(), 3);
    let spot = answer.spot_paise.unwrap();
    let middle = answer.strikes[1].strike_paise;
    let nearest = day
        .strikes(0)
        .iter()
        .min_by_key(|strike| (**strike - spot).abs())
        .unwrap();
    assert_eq!(middle, *nearest);
    asked.strikes = Strikes::Atm(10_000);
    let wide = feed(None).chain(&asked, &[], &[]).unwrap();
    assert_eq!(wide.strikes.len(), day.width(0));
    asked.strikes = Strikes::Atm(usize::MAX);
    let widest = feed(None).chain(&asked, &[], &[]).unwrap();
    assert_eq!(widest.strikes.len(), day.width(0));
}

#[test]
fn greeks_without_a_rate_in_force_name_it_and_a_chain_that_asks_none_has_none() {
    let date = date!(2026 - 10 - 29);
    let day = day_of(date);
    let mut asked = query(day.timestamp_ms(0));
    let unasked = feed(None).chain(&asked, &[], &[]).unwrap();
    assert!(unasked.strikes.iter().all(|row| row.call.greeks.is_none()));
    asked.greeks = true;
    let answer = feed(None).chain(&asked, &[], &[]).unwrap();
    assert_eq!(answer.forward_paise, None);
    let no_rate = Some(Err(Unknown::NoRiskFreeRate));
    assert!(
        answer
            .strikes
            .iter()
            .all(|row| row.call.greeks == no_rate && row.put.greeks == no_rate)
    );
    let answer = feed(None)
        .chain(&asked, &[rate(date)], &[session(date)])
        .unwrap();
    assert!(answer.forward_paise.is_some());
}

type Quote = (Side, usize, Option<i64>, Option<i64>);

fn quoted_chain(strikes: &[i64], quotes: &[Quote]) -> ChainAnswer {
    let date = date!(2026 - 10 - 29);
    let identity = ChainIdentity {
        underlying: nifty(),
        date,
        expiry_date: date!(2026 - 11 - 03),
        axis_untrusted: false,
        duplicates: 0,
        refused_frames: 0,
    };
    let frames = std::iter::once((1_793_245_500_500, 0));
    let mut assembly = DayAssembly::new(identity, &WIRE_ORDER, frames, &[strikes]);
    assembly.allocate();
    assembly.set_spot(0, Some(2_455_000));
    for &(side, position, bid, ask) in quotes {
        assembly.set_price(0, side, PriceField::Bid, position, bid);
        assembly.set_price(0, side, PriceField::Ask, position, ask);
    }
    let plain = feed(None);
    let mut asked = query(1_793_245_500_500);
    asked.greeks = true;
    answer(
        assembly.finish(),
        &plain.registry,
        &asked,
        &[rate(date)],
        &[session(date)],
        (false, true),
    )
    .unwrap()
}

#[test]
fn a_quote_inside_its_bounds_gets_its_iv_and_delta_from_the_rate_in_force() {
    let answered = quoted_chain(
        &[2_450_000],
        &[
            (Side::Call, 0, Some(59_900), Some(60_100)),
            (Side::Put, 0, Some(49_900), Some(50_100)),
        ],
    );
    let call = answered.strikes[0].call.greeks.unwrap().unwrap();
    let put = answered.strikes[0].put.greeks.unwrap().unwrap();
    assert!(call.iv > 0.0 && put.iv > 0.0);
    assert!(call.delta > 0.0 && put.delta < 0.0);
    assert!(answered.forward_paise.unwrap() > 2_450_000);
}

#[test]
fn a_strike_with_no_greeks_carries_the_cause_beside_them() {
    let answered = quoted_chain(
        &[2_300_000, 2_450_000],
        &[
            (Side::Call, 0, Some(100_000), Some(120_000)),
            (Side::Put, 0, None, Some(200)),
            (Side::Call, 1, Some(59_900), Some(60_100)),
            (Side::Put, 1, Some(49_900), Some(50_100)),
        ],
    );
    let deep = &answered.strikes[0];
    assert_eq!(deep.call.greeks, Some(Err(Unknown::UnderIntrinsic)));
    assert_eq!(deep.put.greeks, Some(Err(Unknown::NoBid)));
    assert!(matches!(answered.strikes[1].call.greeks, Some(Ok(_))));
}

#[test]
fn before_the_first_frame_an_unarchived_date_and_an_untrusted_day_are_refused() {
    let day = day_of(date!(2026 - 10 - 29));
    assert_eq!(
        feed(None)
            .chain(&query(day.timestamp_ms(0) - 1), &[], &[])
            .unwrap_err()
            .code(),
        "no_data"
    );
    let unarchived = day.timestamp_ms(0) + 86_400_000;
    assert_eq!(
        feed(None)
            .chain(&query(unarchived), &[], &[])
            .unwrap_err()
            .code(),
        "no_data"
    );
    let untrusted = day_of(date!(2026 - 08 - 27));
    let mut asked = query(untrusted.timestamp_ms(0));
    assert_eq!(
        feed(None).chain(&asked, &[], &[]).unwrap_err().code(),
        "axis_untrusted"
    );
    asked.allow_untrusted = true;
    assert!(feed(None).chain(&asked, &[], &[]).unwrap().axis_untrusted);
}

#[test]
fn strikes_are_all_or_atm_and_nothing_else() {
    assert_eq!(Strikes::parse("all"), Ok(Strikes::All));
    assert_eq!(Strikes::parse("atm±10"), Ok(Strikes::Atm(10)));
    assert_eq!(Strikes::parse("atm+-5"), Ok(Strikes::Atm(5)));
    assert_eq!(Strikes::parse("atm").unwrap_err().code(), "bad_request");
}

#[test]
fn atm_strikes_of_a_spot_off_the_axis_are_refused_naming_why() {
    let banknifty = Underlying::from_name("BANKNIFTY").unwrap();
    let day = DayColumns::open(
        &fixtures().join("archive"),
        banknifty,
        date!(2026 - 09 - 01),
        &WIRE_ORDER,
    )
    .unwrap();
    let mut asked = query(day.timestamp_ms(0));
    asked.underlying = banknifty;
    asked.strikes = Strikes::Atm(1);
    let refused = feed(None).chain(&asked, &[], &[]);
    let Err(FeedError::NoData(words)) = refused else {
        panic!("not refused: {refused:?}");
    };
    assert!(words.contains("more than half a strike gap beyond the listed strikes"));
    asked.strikes = Strikes::All;
    let all = feed(None).chain(&asked, &[], &[]).unwrap();
    assert_eq!(all.strikes.len(), day.width(0));
}
