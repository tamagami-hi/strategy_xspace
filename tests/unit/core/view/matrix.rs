use super::*;
use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::chain::day::DayColumns;
use crate::archive::matrix::support::matrix_day;
use crate::archive::support::{day, fixtures, named};
use crate::clock::sources::{ChainSource, MatrixSource, SourceDays, Sources};
use crate::clock::{Clock, Opens};
use crate::registry::bridge::stored_id;
use crate::registry::log::read_log;
use crate::registry::support::three_roots;
use crate::registry::table::Registry;
use crate::view::Holds;
use crate::view::View;
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;
use time::macros::date;

const DATE: Date = date!(2026 - 10 - 29);

fn sources(root: &Path, with_chain: bool) -> Sources {
    let matrix = |kind, symbols: &[&str]| MatrixSource {
        kind,
        symbols: symbols.iter().map(|symbol| symbol.to_string()).collect(),
        columns: WIRE_ORDER.to_vec(),
    };
    Sources {
        archive: root.to_path_buf(),
        chain: with_chain.then(|| ChainSource {
            underlying: named("NIFTY"),
            columns: WIRE_ORDER.to_vec(),
        }),
        matrices: vec![
            matrix(MatrixKind::IndexFno, &["NIFTY", "SENSEX"]),
            matrix(
                MatrixKind::Stocks,
                &["M&M", "ABB", "RELIANCE", "ZYDUSLIFE", "NOSUCH"],
            ),
        ],
        day_budget_bytes: 160 * 1024 * 1024,
    }
}

fn opened(root: &Path, with_chain: bool) -> Arc<SourceDays> {
    Arc::new(sources(root, with_chain).open(DATE).unwrap())
}

fn golden() -> Registry {
    let log = std::fs::read(fixtures().join("registry/registry.v1.matrix.log")).unwrap();
    read_log(&log).registry
}

fn id_of(ids: &Registry, spelling: &str) -> u32 {
    ids.keys()
        .find(|(_, key)| key.spelling() == spelling)
        .map(|(id, _)| id)
        .unwrap_or_else(|| panic!("{spelling} is not in the golden registry"))
}

fn seconds(kept: &Value) -> Vec<u64> {
    kept.as_array()
        .unwrap()
        .iter()
        .map(|frame| frame["timestamp_ms"].as_u64().unwrap() / 1000)
        .collect()
}

#[test]
fn at_every_second_each_source_shows_only_its_frames_at_or_before_it() {
    let root = three_roots();
    let mut view = View::new(opened(root.path(), true));
    assert!(view.matrix_latest(MatrixKind::Stocks).is_none());
    let chain = seconds(&day("archive", "NIFTY", "2026-10-29")["kept"]);
    let fno = seconds(&matrix_day("matrix", "INDICES_FnO")["kept"]);
    let stocks = seconds(&matrix_day("matrix", "STOCKS")["kept"]);
    assert_eq!((chain.len(), fno.len(), stocks.len()), (3, 3, 7));
    let first = chain[0].min(fno[0]).min(stocks[0]);
    let last = stocks[6].max(fno[2]).max(chain[2]);
    for now in first - 2..=last + 2 {
        view.advance(now);
        for (kind, kept) in [(MatrixKind::IndexFno, &fno), (MatrixKind::Stocks, &stocks)] {
            assert!(
                view.matrix_latest(kind)
                    .is_none_or(|s| s.timestamp_ms() / 1000 <= now),
                "{kind:?} {now}"
            );
            let visible: Vec<u64> = kept.iter().copied().filter(|s| *s <= now).collect();
            assert_eq!(
                view.matrix_latest(kind)
                    .map(|s| (s.kind(), s.second(), s.age())),
                visible.last().map(|s| (kind, *s, now - s)),
                "{kind:?} {now}"
            );
            for second in kept {
                assert_eq!(
                    view.matrix_at(kind, *second).map(|s| s.second()),
                    (*second <= now).then_some(*second),
                    "{kind:?} {now} {second}"
                );
            }
            assert!(view.matrix_at(kind, now + 1).is_none(), "{now}");
        }
        let shown = view.latest().map(|s| s.second());
        let want = chain.iter().copied().rfind(|s| *s <= now);
        assert_eq!(shown, want, "chain {now}");
    }
    view.advance(last + 86_400);
    let ended = view.matrix_latest(MatrixKind::Stocks).unwrap();
    assert_eq!(
        (ended.second(), ended.age()),
        (stocks[6], last + 86_400 - stocks[6])
    );
}

struct Matrices(Vec<MatrixDay>);

impl Holds for Matrices {
    fn date(&self) -> Date {
        DATE
    }

    fn chain(&self) -> Option<&DayColumns> {
        None
    }

    fn matrices(&self) -> &[MatrixDay] {
        &self.0
    }
}

fn spelled(snapshot: &MatrixSnapshot<'_>, row: usize, leg: Leg) -> Option<String> {
    snapshot
        .key(row, leg)
        .map(|key| key.map(|key| key.to_string()).unwrap())
}

#[test]
fn futures_by_slot_and_by_expiry_and_each_spot_by_their_keys() {
    let root = three_roots();
    let days = opened(root.path(), true);
    let ids = golden();
    let mut view = View::new(Arc::clone(&days));
    let fno_kept = seconds(&matrix_day("matrix", "INDICES_FnO")["kept"]);
    view.advance(fno_kept[2]);
    let fno = view.matrix_latest(MatrixKind::IndexFno).unwrap();
    let (nifty, sensex) = (fno.row_of("NIFTY").unwrap(), fno.row_of("SENSEX").unwrap());
    assert_eq!(spelled(&fno, nifty, Leg::Spot).unwrap(), "IDX:NSE:NIFTY");
    for (leg, expiry, spelling) in [
        (
            Leg::FutCurrent,
            date!(2026 - 11 - 24),
            "FUT:NFO:NIFTY:2026-11-24",
        ),
        (
            Leg::FutMid,
            date!(2026 - 12 - 29),
            "FUT:NFO:NIFTY:2026-12-29",
        ),
        (
            Leg::FutFar,
            date!(2027 - 01 - 26),
            "FUT:NFO:NIFTY:2027-01-26",
        ),
    ] {
        assert_eq!(spelled(&fno, nifty, leg).unwrap(), spelling);
        let key = fno.key(nifty, leg).unwrap().unwrap();
        assert_eq!(stored_id(&ids, &key), Some(id_of(&ids, spelling)));
        assert_eq!(fno.expiry(nifty, leg), Some(expiry));
        assert_eq!(fno.leg_of(nifty, expiry), Some(leg));
    }
    assert_eq!(fno.leg_of(nifty, date!(2026 - 12 - 29)), Some(Leg::FutMid));
    assert_eq!(fno.leg_of(nifty, date!(2027 - 02 - 23)), None);
    assert_eq!(spelled(&fno, sensex, Leg::Spot).unwrap(), "IDX:BSE:SENSEX");
    assert_eq!(
        spelled(&fno, sensex, Leg::FutCurrent).unwrap(),
        "FUT:BFO:SENSEX:2026-11-26"
    );
    assert_eq!(fno.key(sensex, Leg::FutFar), None);
    let matrix = days.matrix(MatrixKind::IndexFno).unwrap();
    assert_eq!(
        fno.price(nifty, Leg::FutCurrent, PriceField::Ask),
        matrix.price(2, nifty, Leg::FutCurrent, PriceField::Ask)
    );
    assert!(fno.price(nifty, Leg::FutCurrent, PriceField::Ask).is_some());
    assert_eq!(
        fno.quantity(nifty, Leg::FutMid, QuantityField::BidQty),
        matrix.quantity(2, nifty, Leg::FutMid, QuantityField::BidQty)
    );
    assert!(fno.has_leg(sensex, Leg::FutMid) && !fno.has_leg(sensex, Leg::FutFar));
    let stocks_kept = seconds(&matrix_day("matrix", "STOCKS")["kept"]);
    let mut view = View::new(Arc::clone(&days));
    for (at, abb_listed) in [(stocks_kept[2], true), (stocks_kept[6], false)] {
        view.advance(at);
        let stocks = view.matrix_latest(MatrixKind::Stocks).unwrap();
        let (mm, abb) = (stocks.row_of("M&M").unwrap(), stocks.row_of("ABB").unwrap());
        assert_eq!(spelled(&stocks, mm, Leg::Spot).unwrap(), "EQ:NSE:M&M");
        assert_eq!(
            spelled(&stocks, mm, Leg::FutCurrent).unwrap(),
            "SFUT:NFO:M&M:2026-11-24"
        );
        assert_eq!(stocks.expiry(mm, Leg::FutFar), Some(date!(2027 - 01 - 26)));
        let abb_keys = (
            spelled(&stocks, abb, Leg::Spot),
            spelled(&stocks, abb, Leg::FutCurrent),
        );
        let want = abb_listed.then(|| {
            (
                "EQ:NSE:ABB".to_string(),
                "SFUT:NFO:ABB:2026-11-24".to_string(),
            )
        });
        assert_eq!(abb_keys.0.zip(abb_keys.1), want, "{at}");
    }
    let symbols: Vec<String> = ["M&M", "ABB"].map(String::from).to_vec();
    let bse = MatrixDay::open(root.path(), MatrixKind::Stocks, DATE, &symbols, &WIRE_ORDER)
        .unwrap()
        .with_futures_exchange(Exchange::Bse);
    let mut on_bse = View::new(Matrices(vec![bse]));
    on_bse.advance(stocks_kept[2]);
    let stocks = on_bse.matrix_latest(MatrixKind::Stocks).unwrap();
    let mm = stocks.row_of("M&M").unwrap();
    assert_eq!(
        spelled(&stocks, mm, Leg::FutCurrent).unwrap(),
        "SFUT:BFO:M&M:2026-11-24"
    );
    assert_eq!(spelled(&stocks, mm, Leg::Spot).unwrap(), "EQ:NSE:M&M");
}

#[test]
fn a_stock_s_view_has_no_chain_and_still_shows_its_matrices() {
    let root = three_roots();
    let mut view = View::new(opened(root.path(), false));
    let stocks = seconds(&matrix_day("matrix", "STOCKS")["kept"]);
    view.advance(stocks[0] - 1);
    assert!(view.matrix_latest(MatrixKind::Stocks).is_none());
    view.advance(stocks[3]);
    assert!(view.latest().is_none());
    assert!(view.at(stocks[3]).is_none());
    assert_eq!(view.captured().count(), 0);
    let shown = view.matrix_latest(MatrixKind::Stocks);
    assert_eq!(shown.map(|s| (s.second(), s.age())), Some((stocks[3], 0)));
}

#[test]
fn matrix_prices_of_zero_are_unknown_and_quantities_of_zero_are_values() {
    let root = three_roots();
    let mut view = View::new(opened(root.path(), false));
    let first = 1_793_245_500;
    view.advance(first + 3);
    let stocks = view.matrix_at(MatrixKind::Stocks, first + 1).unwrap();
    let mm = stocks.row_of("M&M").unwrap();
    let reliance = stocks.row_of("RELIANCE").unwrap();
    assert_eq!(stocks.price(reliance, Leg::Spot, PriceField::Ltp), None);
    assert_eq!(
        stocks.price(mm, Leg::Spot, PriceField::Ltp),
        Some(100_102_000)
    );
    assert_eq!(
        stocks.quantity(mm, Leg::FutCurrent, QuantityField::Volume),
        Some(0)
    );
    let later = view.matrix_latest(MatrixKind::Stocks).unwrap();
    let abb = later.row_of("ABB").unwrap();
    assert_eq!(
        later.price(abb, Leg::FutCurrent, PriceField::OhlcClose),
        None
    );
    assert_eq!(later.quantity(abb, Leg::Spot, QuantityField::Oi), Some(0));
    let fno = view.matrix_latest(MatrixKind::IndexFno).unwrap();
    let sensex = fno.row_of("SENSEX").unwrap();
    assert_eq!(fno.price(sensex, Leg::Spot, PriceField::OhlcOpen), None);
    assert_eq!(
        fno.price(sensex, Leg::Spot, PriceField::Ltp),
        Some(100_303_000)
    );
}

#[test]
fn unused_slots_and_symbols_absent_from_the_visible_frame_stay_unknown() {
    let root = three_roots();
    let mut view = View::new(opened(root.path(), false));
    let kept = seconds(&matrix_day("matrix", "STOCKS")["kept"]);
    for (frame, second) in kept.into_iter().enumerate() {
        view.advance(second);
        let stocks = view.matrix_latest(MatrixKind::Stocks).unwrap();
        assert_eq!(stocks.row_of("TCS"), None);
        let zydus = stocks.row_of("ZYDUSLIFE").unwrap();
        let nosuch = stocks.row_of("NOSUCH").unwrap();
        let abb = stocks.row_of("ABB").unwrap();
        let mut absent = vec![(zydus, Leg::FutFar)];
        absent.extend(Leg::ALL.map(|leg| (nosuch, leg)));
        if !(2..=4).contains(&frame) {
            absent.extend(Leg::ALL.map(|leg| (abb, leg)));
        }
        for (row, leg) in absent {
            assert!(!stocks.has_leg(row, leg), "{frame} {row} {leg:?}");
            assert_eq!(stocks.key(row, leg), None);
            assert_eq!(stocks.expiry(row, leg), None);
            for field in PriceField::ALL {
                assert_eq!(stocks.price(row, leg, field), None, "{frame} {field:?}");
            }
            for field in QuantityField::ALL {
                assert_eq!(stocks.quantity(row, leg, field), None, "{frame} {field:?}");
            }
        }
        assert_eq!(stocks.leg_of(zydus, date!(2027 - 01 - 26)), None);
        assert_eq!(stocks.leg_of(nosuch, date!(2026 - 11 - 24)), None);
    }
}

#[test]
fn rewinding_recomputes_each_source_and_an_uncaptured_second_is_a_gap() {
    let root = three_roots();
    let mut view = View::new(opened(root.path(), true));
    let first = 1_793_245_500;
    for now in [first + 6, first + 3, first - 1, first + 1, first, first + 8] {
        view.advance(now);
        for kind in [MatrixKind::IndexFno, MatrixKind::Stocks] {
            let kept = seconds(&matrix_day("matrix", kind.folder())["kept"]);
            let want = kept.into_iter().rfind(|second| *second <= now);
            let shown = view.matrix_latest(kind);
            assert_eq!(shown.map(|s| s.second()), want, "{kind:?} {now}");
            assert_eq!(shown.map(|s| s.age()), want.map(|s| now - s));
            assert!(view.matrix_at(kind, now + 1).is_none());
            assert!(view.matrix_at(kind, first + 7).is_none());
        }
        let kept = seconds(&day("archive", "NIFTY", "2026-10-29")["kept"]);
        let want = kept.into_iter().rfind(|second| *second <= now);
        assert_eq!(view.latest().map(|s| s.second()), want, "chain {now}");
        assert_eq!(view.latest().map(|s| s.age()), want.map(|s| now - s));
    }
}

#[test]
fn a_sources_view_sees_only_the_day_the_clock_handed_out() {
    let root = three_roots();
    let days = [date!(2026 - 08 - 31), date!(2026 - 09 - 01), DATE];
    let chain_only = Sources {
        matrices: Vec::new(),
        ..sources(root.path(), true)
    };
    let mut clock = Clock::new(chain_only, days);
    let mut before = View::new(clock.next_day().unwrap().1.unwrap());
    let next_first = 1_788_234_300;
    before.advance(next_first + 10);
    assert!(before.latest().unwrap().second() < next_first);
    assert_eq!(before.latest().unwrap().date(), days[0]);
    assert!(before.at(next_first).is_none());
    drop(before);
    let mut after = View::new(clock.next_day().unwrap().1.unwrap());
    after.advance(next_first - 1);
    assert!(after.latest().is_none());
    after.advance(next_first);
    assert_eq!(after.latest().map(|s| s.date()), Some(days[1]));
    after.advance(1_793_245_500);
    assert_eq!(after.latest().unwrap().second(), next_first + 17);
    for kind in [MatrixKind::IndexFno, MatrixKind::Stocks] {
        assert!(after.matrix_latest(kind).is_none());
        assert!(after.matrix_at(kind, 1_793_245_500).is_none());
    }
    let mut matrices = View::new(opened(root.path(), true));
    matrices.advance(next_first + 17);
    assert!(matrices.latest().is_none());
    assert_eq!(matrices.captured().count(), 0);
    for kind in [MatrixKind::IndexFno, MatrixKind::Stocks] {
        assert!(matrices.matrix_latest(kind).is_none());
        assert!(matrices.matrix_at(kind, next_first).is_none());
    }
}

#[test]
fn an_untraded_future_s_or_stock_s_last_price_is_unknown_and_an_index_spot_keeps_its_own() {
    let root = three_roots();
    let mut view = View::new(opened(root.path(), false));
    let first = 1_793_245_500;
    view.advance(first + 3);
    let stocks = view.matrix_at(MatrixKind::Stocks, first + 1).unwrap();
    let mm = stocks.row_of("M&M").unwrap();
    assert!(stocks.price(mm, Leg::FutCurrent, PriceField::Ltp).is_some());
    assert_eq!(
        stocks.traded_price(mm, Leg::FutCurrent, PriceField::Ltp),
        None
    );
    assert_eq!(
        stocks.traded_price(mm, Leg::Spot, PriceField::Ltp),
        Some(100_102_000)
    );
    let fno = view.matrix_latest(MatrixKind::IndexFno).unwrap();
    let sensex = fno.row_of("SENSEX").unwrap();
    assert_eq!(
        fno.traded_price(sensex, Leg::Spot, PriceField::Ltp),
        Some(100_303_000)
    );
}
