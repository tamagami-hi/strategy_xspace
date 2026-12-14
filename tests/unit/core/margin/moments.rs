use super::{DayBook, Hours, Marks, Moment, Stay, held_between};
use crate::clock::unix_second;
use crate::margin::files::Shelf;
use crate::margin::position::Position;
use crate::margin::store::{Store, held};
use crate::margin::support::{ATM, LOT, MONTHLY, NEXT_MONTHLY};
use crate::results::trades::Trade;
use crate::span::name::Kind;
use crate::span::support::{BEGIN_OF_DAY, DAY, call, future, put, symbols};
use std::cell::Cell;
use time::macros::time;

fn hours() -> Hours {
    Hours {
        open: unix_second(DAY, time!(09:15)),
        close: unix_second(DAY, time!(15:40)),
    }
}

fn store() -> Store {
    let store = Store::new();
    store.whole_day(DAY);
    let worse = BEGIN_OF_DAY.replace("<a>-2100.00</a>", "<a>-2300.00</a>");
    store.span_of(
        DAY,
        Kind::Intraday2,
        "202611041102",
        "2026-11-04T11:05",
        &worse,
    );
    store.span(DAY, Kind::Intraday3, "202611041231", "2026-11-04T12:33");
    store
}

fn busy_day() -> Vec<Trade> {
    let at = |time, price| (DAY, time, price);
    vec![
        held(
            1,
            call(MONTHLY, ATM),
            -LOT,
            at(time!(09:20), 30_000),
            Some(at(time!(12:00), 31_000)),
        ),
        held(
            2,
            put(MONTHLY, ATM),
            -LOT,
            at(time!(09:21), 24_000),
            Some(at(time!(14:00), 22_000)),
        ),
        held(
            3,
            call(MONTHLY, 2_550_000),
            2 * LOT,
            at(time!(09:22), 2_000),
            None,
        ),
        held(
            4,
            future(MONTHLY),
            LOT,
            at(time!(10:00), 2_406_000),
            Some(at(time!(13:00), 2_410_000)),
        ),
        held(
            5,
            future(NEXT_MONTHLY),
            -LOT,
            at(time!(10:00), 2_420_000),
            None,
        ),
    ]
}

fn moments(trades: &[Trade]) -> (Vec<Moment>, Option<i64>) {
    let store = store();
    let folder = store.folder();
    let positions: Vec<Position> = trades
        .iter()
        .map(|t| Position::of(t, crate::exchange::UnderlyingKind::Index).unwrap())
        .collect();
    let stays = || -> Vec<Stay<'_>> {
        let stay = |position| Stay::of(position, DAY, hours());
        positions.iter().map(stay).collect()
    };
    let shelf = Shelf {
        folder: &folder,
        holidays: &[],
        warned: &Cell::new(false),
    };
    let between = held_between(&stays());
    let wanted = symbols(&["NIFTY"]);
    let clearing = shelf.open(DAY, &wanted, between);
    let found = DayBook::new(DAY, stays(), Some(&clearing)).moments();
    let day = DayBook::new(DAY, stays(), Some(&clearing)).finish(Marks::default());
    (found, day.m_t)
}

#[test]
fn the_day_s_margin_is_at_or_above_every_moment_s_and_is_one_of_them() {
    let (moments, m_t) = moments(&busy_day());
    let totals: Vec<i64> = moments.iter().map(|m| m.total().unwrap()).collect();
    assert!(totals.iter().all(|total| *total <= m_t.unwrap()));
    assert!(totals.contains(&m_t.unwrap()));
    assert!(totals.iter().any(|total| *total < m_t.unwrap()));
}

#[test]
fn the_moments_are_the_fills_and_the_new_files_while_something_is_held() {
    let (moments, _) = moments(&busy_day());
    let midnight = unix_second(DAY, time!(00:00));
    let minutes: Vec<u64> = moments.iter().map(|m| (m.second - midnight) / 60).collect();
    let at = |hour: u64, minute: u64| hour * 60 + minute;
    let expected = [
        at(9, 20),
        at(9, 21),
        at(9, 22),
        at(10, 0),
        at(11, 6),
        at(12, 0),
        at(12, 34),
        at(13, 0),
        at(14, 0),
    ];
    assert_eq!(minutes, expected);
    let (flat, _) = moments_of_a_morning();
    assert_eq!(flat.len(), 2);
}

fn moments_of_a_morning() -> (Vec<Moment>, Option<i64>) {
    let exit = Some((DAY, time!(10:00), 30_000));
    let entry = (DAY, time!(09:20), 30_000);
    moments(&[held(1, call(MONTHLY, ATM), -LOT, entry, exit)])
}

#[test]
fn a_flat_book_blocks_no_span_and_no_elm() {
    let (moments, m_t) = moments_of_a_morning();
    assert_eq!((moments[1].span, moments[1].elm), (Some(0), Some(0)));
    assert_eq!(moments[1].total(), Some(0));
    assert_eq!(m_t, Some(15_600_000 + 3_120_000));
}

#[test]
fn an_expiring_option_with_no_known_exit_leaves_at_the_close() {
    let open = held(1, call(DAY, ATM), -LOT, (DAY, time!(09:20), 30_000), None);
    let position = Position::of(&open, crate::exchange::UnderlyingKind::Index).unwrap();
    let stay = Stay::of(&position, DAY, hours());
    assert_eq!(*held_between(&[stay]).end(), hours().close);
    let carried = held(
        1,
        call(MONTHLY, ATM),
        -LOT,
        (DAY, time!(09:20), 30_000),
        None,
    );
    let position = Position::of(&carried, crate::exchange::UnderlyingKind::Index).unwrap();
    let stay = Stay::of(&position, DAY, hours());
    assert_eq!(*held_between(&[stay]).end(), u64::MAX);
}
