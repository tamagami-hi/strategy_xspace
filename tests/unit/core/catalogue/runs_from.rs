#[path = "runs_from_stocks.rs"]
mod stocks;

use super::*;
use crate::backtest::support::{lot_sizes, sessions};
use crate::candles::calendar::chain_days_at;
use crate::candles::names::Place;
use crate::candles::support::{candle_fixtures, copied};
use crate::catalogue::build::Query;
use crate::catalogue::candles::{ChainExpiry, ReadExpiry, candle_catalogue};
use crate::catalogue::object::Catalogue;
use crate::costs::support::seeded_charges;
use crate::tables::{ChargeBasis, ChargeRow, InstrumentKind, LotSizeRow, SessionRow};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use time::macros::date;

#[derive(Debug, Clone)]
struct Rows {
    lots: Vec<LotSizeRow>,
    charges: Vec<ChargeRow>,
    sessions: Vec<SessionRow>,
}

impl Rows {
    fn seeded() -> Self {
        Self {
            lots: lot_sizes(),
            charges: seeded_charges().to_vec(),
            sessions: sessions(),
        }
    }

    fn inputs<'a>(&'a self, root: &'a Path, timeframe: Timeframe) -> CandleInputs<'a> {
        CandleInputs {
            root,
            timeframe,
            lot_sizes: &self.lots,
            charges: &self.charges,
            sessions: &self.sessions,
            expiries: &ReadExpiry,
        }
    }

    fn lots_from(self, first_expiry: Date) -> Self {
        let mut seen = BTreeSet::new();
        let kept = self.lots.into_iter();
        let kept = kept.filter(|row| seen.insert((row.underlying.clone(), row.instrument_kind)));
        let lots = kept.map(|row| LotSizeRow {
            first_expiry,
            ..row
        });
        Self {
            lots: lots.collect(),
            ..self
        }
    }

    fn charges_from(self, kinds: &[InstrumentKind], from: Date) -> Self {
        let mut seen = BTreeSet::new();
        let (moved, mut charges): (Vec<ChargeRow>, Vec<ChargeRow>) = self
            .charges
            .into_iter()
            .partition(|row| kinds.contains(&row.instrument_kind));
        let named = |row: &ChargeRow| {
            let settles = row.basis == ChargeBasis::SettlementValue;
            (
                row.exchange,
                row.instrument_kind,
                row.component,
                row.side,
                settles,
            )
        };
        let once = moved.into_iter().filter(|row| seen.insert(named(row)));
        charges.extend(once.map(|row| ChargeRow {
            effective_from: from,
            ..row
        }));
        Self { charges, ..self }
    }

    fn sessions_from(self, effective_from: Date) -> Self {
        let mut seen = BTreeSet::new();
        let kept = self.sessions.into_iter();
        let kept = kept.filter(|row| seen.insert((row.exchange, row.segment)));
        let sessions = kept.map(|row| SessionRow {
            effective_from,
            ..row
        });
        Self {
            sessions: sessions.collect(),
            ..self
        }
    }
}

const INDEX_OPTION: [InstrumentKind; 1] = [InstrumentKind::IndexOption];

fn nifty() -> Underlying {
    Underlying::from_name("NIFTY").unwrap()
}

fn read_expiries(root: &Path, days: &BTreeMap<Date, Timeframe>) -> BTreeMap<Date, Date> {
    let held = days
        .iter()
        .filter(|(_, folder)| **folder == Timeframe::MINUTE);
    let named = |date: &Date| {
        let relative = format!("1MIN/CHAIN/NSE/NIFTY/{}/{date}.bin.zst", date.year());
        let place = Place::of_relative(Path::new(&relative)).unwrap();
        Some((*date, ReadExpiry.expiry(root, &place)?))
    };
    held.filter_map(|(date, _)| named(date)).collect()
}

fn index_first(rows: &Rows, root: &Path, timeframe: Timeframe) -> Option<Date> {
    let chain = chain_days_at(root, "NIFTY", timeframe).unwrap();
    let known = read_expiries(root, &chain);
    let found = index_runs_from(&rows.inputs(root, timeframe), nifty(), &chain, &known);
    assert_eq!(found.keys().copied().collect::<Vec<_>>(), [OPTIONS]);
    found[OPTIONS]
}

fn first_accepted(
    days: impl Iterator<Item = Date>,
    instrument: &str,
    over: impl Fn(&Query) -> Catalogue,
) -> Option<Date> {
    let accepted = |from: &Date| {
        let catalogue = over(&Query {
            from: Some(*from),
            ..Query::default()
        });
        let listed = catalogue.underlyings[0].instruments.iter();
        let mut wanted = listed.filter(|entry| entry.instrument == instrument);
        let found = wanted.next().unwrap();
        found.backtestable == Some(true) && found.stand_ins.is_empty()
    };
    let mut days = days;
    days.find(accepted)
}

fn index_accepted(rows: &Rows, root: &Path, timeframe: Timeframe) -> Option<Date> {
    let days = chain_days_at(root, "NIFTY", timeframe).unwrap().into_keys();
    let inputs = rows.inputs(root, timeframe);
    first_accepted(days, OPTIONS, |query| {
        candle_catalogue(&inputs, nifty(), query, 0)
    })
}

#[test]
fn an_index_runs_from_the_first_chain_day_the_catalogue_runs_on_its_own_rows() {
    let root = candle_fixtures().join("RUN");
    let thursday = date!(2026 - 07 - 30);
    let without = |rows: Rows| Rows {
        lots: Vec::new(),
        ..rows
    };
    let cases = [
        (Rows::seeded(), Some(date!(2026 - 07 - 27))),
        (
            Rows::seeded().lots_from(date!(2026 - 07 - 28)),
            Some(date!(2026 - 07 - 27)),
        ),
        (
            Rows::seeded().lots_from(date!(2026 - 08 - 04)),
            Some(date!(2026 - 07 - 29)),
        ),
        (
            Rows::seeded().charges_from(&INDEX_OPTION, thursday),
            Some(thursday),
        ),
        (Rows::seeded().sessions_from(thursday), Some(thursday)),
        (
            Rows::seeded()
                .lots_from(date!(2026 - 08 - 04))
                .charges_from(&INDEX_OPTION, thursday),
            Some(thursday),
        ),
        (Rows::seeded().lots_from(date!(2026 - 08 - 05)), None),
        (
            Rows::seeded().charges_from(&INDEX_OPTION, date!(2026 - 08 - 01)),
            None,
        ),
        (without(Rows::seeded()), None),
    ];
    for (at, (rows, expected)) in cases.iter().enumerate() {
        let accepted = index_accepted(rows, &root, Timeframe::MINUTE);
        assert_eq!(accepted, *expected, "case {at}: the catalogue itself");
        let first = index_first(rows, &root, Timeframe::MINUTE);
        assert_eq!(first, *expected, "case {at}");
    }
}

#[test]
fn an_older_row_moves_the_first_day_back() {
    let root = candle_fixtures().join("RUN");
    let late = Rows::seeded().lots_from(date!(2026 - 08 - 04));
    let mut older = late.clone();
    older.lots.push(LotSizeRow {
        id: 99,
        first_expiry: date!(2026 - 07 - 28),
        ..lot_sizes()[1].clone()
    });
    let first = |rows: &Rows| index_first(rows, &root, Timeframe::MINUTE);
    assert_eq!(first(&late), Some(date!(2026 - 07 - 29)));
    assert_eq!(first(&older), Some(date!(2026 - 07 - 27)));
}

#[test]
fn a_chain_whose_header_is_not_read_needs_no_lot_as_in_the_catalogue() {
    let held = copied(&candle_fixtures().join("RUN"));
    let unread = "1MIN/CHAIN/NSE/NIFTY/2026/2026-07-28.bin.zst";
    fs::write(held.path().join(unread), b"not a candle file").unwrap();
    let rows = Rows::seeded().lots_from(date!(2026 - 08 - 04));
    let expected = Some(date!(2026 - 07 - 28));
    let accepted = index_accepted(&rows, held.path(), Timeframe::MINUTE);
    assert_eq!(accepted, expected);
    let first = index_first(&rows, held.path(), Timeframe::MINUTE);
    assert_eq!(first, expected);
}

#[test]
fn a_coarser_run_counts_the_days_its_own_folder_holds_by_their_own_expiry() {
    let root = candle_fixtures().join("RUN_5M");
    let five = Timeframe::of_minutes(5).unwrap();
    let friday = Some(date!(2026 - 07 - 24));
    assert_eq!(index_first(&Rows::seeded(), &root, five), friday);
    let later = Rows::seeded().lots_from(date!(2026 - 07 - 29));
    assert_eq!(index_accepted(&later, &root, five), None);
    assert_eq!(index_first(&later, &root, five), None);
    let monday = Rows::seeded().charges_from(&INDEX_OPTION, date!(2026 - 07 - 27));
    let expected = Some(date!(2026 - 07 - 27));
    assert_eq!(index_accepted(&monday, &root, five), expected);
    assert_eq!(index_first(&monday, &root, five), expected);
}
