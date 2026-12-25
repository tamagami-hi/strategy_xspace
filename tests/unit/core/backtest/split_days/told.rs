use super::scaled::{DAYS, FUTURE, NOVEMBER, RANGE, TRADED, doubled, stock_at, straddle};
use super::support::*;
use crate::adjust::view::{Stored, adjust_run};
use crate::archive::chain::columns::PriceField;
use crate::archive::matrix::columns::Leg;
use crate::backtest::ohlc_stock_support::{equity, future};
use crate::backtest::record::RUN_FILE;
use crate::backtest::scaled_days::ScaledDays;
use crate::exposure::attribution::{Attributed, Attribution, Given, STEP_SECONDS};
use crate::exposure::day::Market;
use crate::exposure::minutes::{MinuteBasis, MinuteDays, Mixed};
use crate::exposure::step::ViewPart;
use crate::exposure::stored::StoredView;
use crate::exposure::support::{base_of, parts_sum, rates, row_on};
use crate::exposure::walk::walk;
use crate::results::path::{PATH_FILE, Stretch};
use crate::results::settings::Settings;
use crate::results::table::read_table;
use crate::splits::StockSplit;
use serde_json::{Value, json};
use std::sync::atomic::AtomicBool;

const LABEL: &str = "TECHM's share prices are put back as traded on 2 days: × 2, before its 1:1 bonus of 2026-11-30";

fn scaled(new_shares: i64) -> Vec<ScaledDays> {
    vec![ScaledDays {
        from: DAYS[0],
        to: DAYS[1],
        days: 2,
        new_shares,
        old_shares: 1,
        first_day: (new_shares > 1).then_some(TECHM[4]),
    }]
}

fn labels_with_put_back(labels: &[String]) -> Vec<&String> {
    let said = labels.iter();
    said.filter(|label| label.contains("put back")).collect()
}

#[test]
fn a_run_names_the_factor_it_used_and_the_days_it_used_it_on() {
    let ran = doubled().ran(&straddle(), RANGE, &[bonus(true)]);
    assert_eq!(ran.record.share_scales, Some(scaled(2)));
    assert_eq!(labels_with_put_back(&ran.labels), [LABEL]);
    let adjusted = {
        let path: Vec<Stretch> = read_table(&ran.folder.path().join(PATH_FILE)).unwrap();
        let (fills, trades, days) = (ran.fills(), ran.trades(), ran.days());
        let stored = Stored {
            fills: &fills,
            trades: &trades,
            days: &days,
            path: &path,
        };
        let run = crate::adjust::support::run(true);
        adjust_run(&stored, &Settings::default(), &run, &ran.record)
    };
    assert_eq!(labels_with_put_back(&adjusted.metrics.labels), [LABEL]);
}

#[test]
fn a_file_kept_as_it_was_is_recorded_at_one_and_no_label_says_put_back() {
    let stock = stock_at(1.0, &[(NOVEMBER, FUTURE, 0)]);
    let ran = stock.ran(&straddle(), RANGE, &[bonus(true)]);
    assert_eq!(ran.record.share_scales, Some(scaled(1)));
    assert!(labels_with_put_back(&ran.labels).is_empty());
}

#[test]
fn a_run_that_scales_nothing_writes_no_such_key() {
    let stock = doubled();
    let shares = intraday("TECHM", json!([equity()]));
    let rows: [&[StockSplit]; 2] = [&[], &[bonus(true)]];
    for (document, rows) in [(&straddle(), rows[0]), (&shares, rows[1])] {
        let ran = stock.ran(document, RANGE, rows);
        let text = std::fs::read_to_string(ran.folder.path().join(RUN_FILE)).unwrap();
        let written: Value = serde_json::from_str(&text).unwrap();
        assert!(written.get("share_scales").is_none());
        assert_eq!(ran.record.share_scales, None);
    }
}

fn attributed(stock: &Stock, stored: &StoredView) -> Attributed {
    let empty = tempfile::tempdir().unwrap();
    let rates = rates();
    let mut part = Attribution::new(Given {
        view: "base",
        kind: stored.kind,
        trades: &stored.trades,
        days: &stored.days,
        market: Market {
            exchange: stored.exchange,
            rates: &rates,
            sessions: &stock.bench.sessions,
            step_seconds: STEP_SECONDS,
        },
        minutes: MinuteBasis {
            folder: true,
            iv: stored.iv,
        },
    });
    let opened = part.dates();
    let source = Mixed {
        seconds: stored.sources(empty.path()),
        minutes: Some(stored.minute_days(stock.root.path(), stored.iv)),
    };
    let stop = AtomicBool::new(false);
    walk(source, opened, &mut part, &mut |_, _| {}, &stop).unwrap();
    part.finish()
}

#[test]
fn attribution_reads_the_shares_by_the_run_s_own_factor() {
    let stock = doubled();
    let document = intraday("TECHM", json!([equity(), future()]));
    let ran = stock.ran(&document, RANGE, &[bonus(true)]);
    let stored = base_of(ran.folder.path());
    let attributed = attributed(&stock, &stored);
    let row = row_on(&attributed, DAYS[0]);
    assert_eq!(row.unknown, None, "{row:?}");
    let gross = ran.days()[0].gross_pnl.unwrap();
    assert_eq!(parts_sum(row) + row.residual.unwrap(), gross);
    let held = StoredView {
        share_scales: Vec::new(),
        ..stored.clone()
    };
    let days = stored.minute_days(stock.root.path(), None);
    let spot = |days: &MinuteDays| {
        let day = days.open(DAYS[0]).unwrap();
        day.matrices()[0].price(0, 0, Leg::Spot, PriceField::Ltp)
    };
    assert_eq!(spot(&days), Some(TRADED));
    assert_eq!(
        spot(&held.minute_days(stock.root.path(), None)),
        Some(TRADED / 2)
    );
    let options = StoredView {
        share_scales: stored.share_scales.clone(),
        ..base_of(stock.ran(&straddle(), RANGE, &[bonus(true)]).folder.path())
    };
    let day = options
        .minute_days(stock.root.path(), None)
        .open(DAYS[0])
        .unwrap();
    assert_eq!(day.chain().unwrap().spot(0), Some(TRADED));
}
