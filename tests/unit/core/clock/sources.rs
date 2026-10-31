use super::*;
use crate::archive::chain::columns::{PriceField, QuantityField};
use crate::archive::chain::plan::{files_of_day, plan_day};
use crate::archive::error::DayError;
use crate::archive::matrix::plan::{matrix_files_of_day, plan_matrix_day};
use crate::archive::support::{day, named};
use crate::clock::Clock;
use crate::registry::support::three_roots;
use std::path::Path;
use std::sync::Arc;
use time::macros::date;

const SHARE: usize = 160 * 1024 * 1024;
const EXAMPLE_A: [Column; 5] = [
    Column::Price(PriceField::Ltp),
    Column::Price(PriceField::Bid),
    Column::Price(PriceField::Ask),
    Column::Quantity(QuantityField::BidQty),
    Column::Quantity(QuantityField::AskQty),
];
const BOTH: Date = date!(2026 - 10 - 29);

fn nifty() -> ChainSource {
    ChainSource {
        underlying: named("NIFTY"),
        columns: EXAMPLE_A.to_vec(),
    }
}

fn matrix(kind: MatrixKind, symbols: &[&str]) -> MatrixSource {
    MatrixSource {
        kind,
        symbols: symbols.iter().map(|symbol| symbol.to_string()).collect(),
        columns: EXAMPLE_A.to_vec(),
    }
}

fn sources(archive: &Path, chain: Option<ChainSource>, budget: usize) -> Sources {
    Sources {
        archive: archive.to_path_buf(),
        chain,
        matrices: vec![
            matrix(MatrixKind::IndexFno, &["NIFTY"]),
            matrix(MatrixKind::Stocks, &["M&M"]),
        ],
        day_budget_bytes: budget,
    }
}

fn kept(underlying: &str, date: &str) -> usize {
    day("archive", underlying, date)["kept"]
        .as_array()
        .unwrap()
        .len()
}

#[test]
fn a_date_opens_its_chain_and_its_matrices_together() {
    let root = three_roots();
    let mut clock = Clock::new(sources(root.path(), Some(nifty()), SHARE), [BOTH]);
    let (date, opened) = clock.next_day().unwrap();
    let days = opened.unwrap();
    assert_eq!((date, days.date()), (BOTH, BOTH));
    let chain = days.chain().unwrap();
    assert_eq!(
        (chain.underlying(), chain.date(), chain.len()),
        (named("NIFTY"), BOTH, kept("NIFTY", "2026-10-29"))
    );
    let lengths: Vec<(MatrixKind, Date, usize, Vec<String>)> = days
        .matrices()
        .iter()
        .map(|day| (day.kind(), day.date(), day.len(), day.symbols().to_vec()))
        .collect();
    assert_eq!(
        lengths,
        [
            (MatrixKind::IndexFno, BOTH, 3, vec!["NIFTY".to_string()]),
            (MatrixKind::Stocks, BOTH, 7, vec!["M&M".to_string()]),
        ]
    );
    assert_eq!(
        days.matrix(MatrixKind::Stocks).map(|day| day.len()),
        Some(7)
    );
    let only_matrices = sources(root.path(), None, SHARE);
    let days = only_matrices.open(BOTH).unwrap();
    assert!(days.chain().is_none());
    assert_eq!(days.matrices().len(), 2);
}

#[test]
fn a_date_without_one_of_its_sources_is_refused_naming_it() {
    let root = three_roots();
    let earlier = date!(2026 - 09 - 01);
    let mut clock = Clock::new(sources(root.path(), Some(nifty()), SHARE), [earlier, BOTH]);
    let (date, refused) = clock.next_day().unwrap();
    assert_eq!(
        (date, refused.map(|days| days.date())),
        (
            earlier,
            Err(ClockError::Day(DayError::Missing {
                underlying: "INDICES_FnO".to_string(),
                date: earlier
            }))
        )
    );
    assert!(clock.next_day().unwrap().1.is_ok());
    let no_chain = sources(root.path(), Some(nifty()), SHARE).open(date!(2026 - 10 - 28));
    assert_eq!(
        no_chain.map(|days| days.date()).map_err(|e| e.to_string()),
        Err("no NIFTY file for 2026-10-28".to_string())
    );
}

#[test]
fn one_budget_holds_every_source_of_a_date() {
    let root = three_roots();
    let chain = plan_day(
        files_of_day(root.path(), named("NIFTY"), BOTH).unwrap(),
        &EXAMPLE_A,
    )
    .unwrap();
    let mut bytes = chain.heap_bytes();
    for source in &sources(root.path(), None, SHARE).matrices {
        let files = matrix_files_of_day(root.path(), source.kind, BOTH).unwrap();
        bytes += plan_matrix_day(files, &source.symbols, &source.columns)
            .unwrap()
            .heap_bytes();
    }
    let tight = sources(root.path(), Some(nifty()), bytes - 1).open(BOTH);
    assert_eq!(
        tight.map(|days| days.date()),
        Err(ClockError::OverBudget {
            bytes,
            budget: bytes - 1
        })
    );
    let enough = sources(root.path(), Some(nifty()), bytes)
        .open(BOTH)
        .unwrap();
    assert_eq!(enough.heap_bytes(), bytes);
}

#[test]
fn the_prefetched_day_is_handed_out_only_when_the_clock_reaches_it() {
    let root = three_roots();
    let days = [date!(2026 - 08 - 31), date!(2026 - 09 - 01), BOTH];
    let chain_only = Sources {
        matrices: Vec::new(),
        ..sources(root.path(), Some(nifty()), SHARE)
    };
    let mut clock = Clock::new(chain_only, days);
    let first = clock.next_day().unwrap().1.unwrap();
    assert_eq!(clock.open_days(), 2);
    let chain = first.chain().unwrap();
    assert_eq!((first.date(), chain.date()), (days[0], days[0]));
    let next_midnight = crate::clock::unix_second(days[1], time::macros::time!(00:00));
    assert!((0..chain.len()).all(|frame| chain.second(frame) < next_midnight));
    let second = clock.next_day().unwrap().1.unwrap();
    assert_eq!(clock.open_days(), 1, "a third day was prefetched");
    assert_eq!(second.date(), days[1]);
    let (first_weak, second_weak) = (Arc::downgrade(&first), Arc::downgrade(&second));
    drop((first, second));
    assert_eq!(
        (first_weak.strong_count(), second_weak.strong_count()),
        (0, 0)
    );
    assert_eq!(clock.next_day().unwrap().1.unwrap().date(), BOTH);
    assert!(clock.next_day().is_none());
}
