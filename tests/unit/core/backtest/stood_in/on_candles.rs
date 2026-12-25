use super::support::*;
use crate::backtest::input::RunError;
use crate::backtest::ohlc_support::{
    FRIDAY, MONDAY, OhlcBench, candles, ohlc_fields, put_credit, run_week,
};
use crate::backtest::support::read_only;
use crate::candles::path::PathOrder;
use crate::spec::document::Document;
use crate::tables::{ChargeRow, LotSizeRow};
use std::path::Path;
use tempfile::TempDir;
use time::Date;
use time::macros::date;

const AUGUST: Date = date!(2026 - 08 - 05);

fn overnight() -> Document {
    let mut json = put_credit();
    json["overall_risk"] = serde_json::Value::Null;
    json["strategy_type"] = serde_json::json!({ "type": "positional", "entry_dte": 1, "exit_dte": 0, "exit_at": "15:10:00" });
    json["timing"]["exit_time"] = serde_json::Value::Null;
    json["timing"]["no_reentry_after"] = serde_json::Value::Null;
    read_only(&json)
}

fn rows_from(date: Date) -> OhlcBench {
    let mut bench = OhlcBench::new();
    bench.charges = charges_from(&bench.charges, date);
    bench.lot_sizes = lots_from(&bench.lot_sizes, "NIFTY", date);
    bench
}

fn own_rows() -> OhlcBench {
    rows_from(date!(2018 - 01 - 01))
}

fn ran(bench: &OhlcBench, document: &Document) -> (TempDir, Vec<String>) {
    let root = run_week();
    let walked = candles(&root, PathOrder::Adverse);
    let (folder, summary) = bench.run(document, ohlc_fields(MONDAY, FRIDAY), &walked);
    (folder, summary.unwrap().metrics.labels)
}

#[test]
fn a_run_before_the_first_rows_trades_their_lot_and_pays_their_charges_and_names_both() {
    let document = read_only(&put_credit());
    let (own, _) = ran(&own_rows(), &document);
    let (folder, labels) = ran(&rows_from(AUGUST), &document);
    let filled = fills(folder.path());
    assert!(filled.len() >= 16, "{}", filled.len());
    assert!(
        filled
            .iter()
            .all(|fill| fill.quantity == 65 && fill.charges.total().is_some())
    );
    assert_eq!(filled, fills(own.path()));
    assert_eq!(
        stood(&labels),
        [
            "Stand-in lot size: NIFTY options 65, really from the contract expiring 2026-08-05, used for contracts expiring 2026-07-28 to 2026-08-04",
            "Stand-in charges: NIFTY, NSE index options, really from 2026-08-05, used for the days 2026-07-27 to 2026-07-31: STT 0.15% (sell), STT on exercise 0.15% (buy), exchange charges 0.0355299%, SEBI fee 0.0001%, stamp duty 0.003% (buy), IPFT 0.0000001%, GST 18%",
        ]
    );
}

#[test]
fn a_run_on_stand_ins_differs_from_one_on_its_own_rows_only_by_naming_them() {
    for document in [read_only(&put_credit()), overnight()] {
        let (own, plain) = ran(&own_rows(), &document);
        let (folder, _) = ran(&rows_from(AUGUST), &document);
        assert_eq!(stood(&plain), Vec::<&str>::new());
        assert_eq!(record(own.path()).stand_ins, None);
        same_but_for_the_naming(own.path(), folder.path());
        let named = record(folder.path()).stand_ins.unwrap();
        assert_eq!((named.lot_sizes.len(), named.charges.len()), (1, 7));
    }
}

#[test]
fn only_what_lacks_a_row_is_stood_in_and_a_date_with_its_own_uses_it() {
    let document = read_only(&put_credit());
    let mut bench = own_rows();
    let row = bench.lot_sizes.iter().find(|row| row.underlying == "NIFTY");
    let row = row.unwrap().clone();
    bench.lot_sizes.retain(|row| row.underlying != "NIFTY");
    bench.lot_sizes.push(LotSizeRow {
        lot_size: 50,
        first_expiry: date!(2026 - 08 - 04),
        ..row
    });
    let wednesday = date!(2026 - 07 - 29);
    let sebi = |row: &&mut ChargeRow| row.component.name() == "sebi_fee";
    for row in bench.charges.iter_mut().filter(sebi) {
        row.effective_from = wednesday;
    }
    let (folder, labels) = ran(&bench, &document);
    assert_eq!(
        stood(&labels),
        [
            "Stand-in lot size: NIFTY options 50, really from the contract expiring 2026-08-04, used for the contract expiring 2026-07-28",
            "Stand-in charge: NIFTY, NSE index options, really from 2026-07-29, used for the days 2026-07-27 to 2026-07-28: SEBI fee 0.0001%",
        ]
    );
    assert!(fills(folder.path()).iter().all(|fill| fill.quantity == 50));
}

#[test]
fn a_run_with_no_row_to_take_is_refused_as_before_and_writes_nothing() {
    let document = read_only(&put_credit());
    let root = run_week();
    let walked = candles(&root, PathOrder::Adverse);
    let refused = |edit: &dyn Fn(&mut OhlcBench)| {
        let mut bench = rows_from(AUGUST);
        edit(&mut bench);
        let (folder, result) = bench.run(&document, ohlc_fields(MONDAY, FRIDAY), &walked);
        assert!(empty(folder.path()));
        match result.unwrap_err() {
            RunError::NotBacktestable(reasons) => {
                let codes = reasons.iter().map(|reason| reason.code);
                codes.collect::<Vec<_>>()
            }
            other => panic!("{other}"),
        }
    };
    assert_eq!(refused(&|bench| bench.lot_sizes.clear()), ["no_lot_size"]);
    assert_eq!(refused(&|bench| bench.charges.clear()), ["no_charge_rate"]);
    let closed = |bench: &mut OhlcBench| {
        for row in &mut bench.sessions {
            row.effective_from = AUGUST;
        }
    };
    assert_eq!(refused(&closed), ["no_session"]);
}

fn empty(folder: &Path) -> bool {
    std::fs::read_dir(folder).unwrap().next().is_none()
}

#[test]
fn a_run_whose_catalogue_was_built_before_an_older_row_was_entered_reads_the_row_and_names_nothing()
{
    let document = read_only(&put_credit());
    let root = run_week();
    let walked = candles(&root, PathOrder::Adverse);
    let fields = ohlc_fields(MONDAY, FRIDAY);
    let stale = rows_from(AUGUST).catalogue(&root, &fields);
    for first in [date!(2018 - 01 - 01), date!(2026 - 07 - 27)] {
        let entered = rows_from(first);
        let run = |catalogue| {
            let (folder, summary) =
                entered.run_with_catalogue(&document, fields, &walked, catalogue);
            (folder, summary.unwrap().metrics.labels)
        };
        let (folder, labels) = run(&stale);
        assert_eq!(record(folder.path()).stand_ins, None, "{first}");
        assert!(!fills(folder.path()).is_empty(), "{first}");
        let (own, plain) = run(&entered.catalogue(&root, &fields));
        same_but_for_the_naming(own.path(), folder.path());
        assert_eq!(labels, plain, "{first}");
    }
}
