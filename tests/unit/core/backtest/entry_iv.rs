use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::backtest::conditions::condition;
use crate::backtest::input::Extras;
use crate::backtest::support::{Bench, fields, opening_second};
use crate::greeks::frame_pricing;
use crate::registry::table::Registry;
use crate::results::entry_iv::{ENTRY_IV_FILE, EntryIv, read_entry_ivs};
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::tables::RiskFreeRateRow;
use crate::view::View;
use std::sync::Arc;
use time::Date;
use time::macros::date;

const DAY: Date = date!(2026 - 10 - 19);

fn rates() -> Vec<RiskFreeRateRow> {
    vec![RiskFreeRateRow {
        id: 7,
        effective_from: DAY,
        rate_ppb: 65_000_000,
    }]
}

fn atm_iv_at(bench: &Bench, rates: &[RiskFreeRateRow], ts: i64) -> Option<f64> {
    let columns = Arc::new(
        DayColumns::open(
            &bench.archive,
            Underlying::from_name("NIFTY").unwrap(),
            DAY,
            &WIRE_ORDER,
        )
        .unwrap(),
    );
    let ids = Registry::default();
    let mut view = View::new(columns, &ids);
    view.advance((ts / 1000) as u64);
    let chain = view.latest()?;
    frame_pricing(&chain, rates, &bench.sessions)
        .ok()?
        .atm_iv(&chain)
}

fn at_nine_twenty() -> Document {
    condition(
        ["09:20:00", "14:20:00"],
        "spot > 0 and time >= 09:20:00",
        1,
        &[],
        |_| {},
    )
}

#[test]
fn a_run_keeps_the_atm_iv_at_each_opening_fill_s_second() {
    let bench = Bench::examples();
    let rates = rates();
    let extras = Extras {
        risk_free_rates: &rates,
        ..Extras::default()
    };
    let (folder, summary) = bench.run_with(&at_nine_twenty(), fields(DAY, DAY), &extras);
    summary.unwrap();
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let kept: Vec<EntryIv> = read_table(&folder.path().join(ENTRY_IV_FILE)).unwrap();
    let opening: Vec<(u32, i64)> = fills
        .iter()
        .filter(|fill| fill.opens)
        .map(|fill| (fill.fill_id, fill.ts))
        .collect();
    assert_eq!(opening.len(), 2);
    let read: Vec<(u32, i64)> = kept.iter().map(|row| (row.fill_id, row.ts)).collect();
    assert_eq!(read, opening);
    for row in &kept {
        let expected = atm_iv_at(&bench, &rates, row.ts).unwrap();
        let found = row.atm_iv.unwrap();
        assert!((found - expected).abs() < 1e-12, "{found} {expected}");
        assert!(found > 0.0 && found < 2.0, "{found}");
    }
}

#[test]
fn with_no_risk_free_rate_the_atm_iv_at_entry_is_kept_unknown() {
    let bench = Bench::archive();
    let document = opening_second("NIFTY");
    let day = fields(date!(2026 - 10 - 29), date!(2026 - 10 - 29));
    let (folder, summary) = bench.run(&document, day);
    summary.unwrap();
    let kept: Vec<EntryIv> = read_table(&folder.path().join(ENTRY_IV_FILE)).unwrap();
    assert_eq!(kept.len(), 2);
    assert!(kept.iter().all(|row| row.atm_iv.is_none()), "{kept:?}");
    assert_eq!(read_entry_ivs(folder.path()).unwrap(), kept);
}

#[test]
fn a_run_written_before_has_no_entry_iv_and_reads_as_none_kept() {
    let folder = tempfile::tempdir().unwrap();
    assert_eq!(read_entry_ivs(folder.path()).unwrap(), Vec::new());
}
