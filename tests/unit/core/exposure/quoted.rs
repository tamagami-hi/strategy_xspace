use super::support::{Bench, FIRST, document, rows};
use crate::backtest::support::read_only;
use crate::exposure::support::{attribute_in, base_of, row_on};
use serde_json::json;

#[test]
fn a_future_s_one_greek_is_delta_on_its_own_mid_and_it_needs_no_rate() {
    let bench = Bench::new("regular");
    let (folder, result) = bench.run(&document(false, "current"), FIRST);
    result.unwrap();
    let (fills, _, _) = rows(&folder);
    let stored = base_of(folder.path());
    let read = attribute_in(&bench.archive, &stored, &[], &bench.sessions);
    let row = row_on(&read.attributed, FIRST);
    assert_eq!(row.unknown, None, "{row:?}");
    assert_eq!(
        (row.gamma, row.theta, row.vega),
        (Some(0), Some(0), Some(0))
    );
    assert_eq!(row.residual, Some(0));
    assert_eq!(row.unread, Some(0));
    assert_eq!(row.risk_free_rate_id, None);
    let (entry_mid, exit_mid) = (10_011, 10_031);
    assert_eq!((fills[0].fill_price, fills[1].fill_price), (10_010, 10_032));
    assert_eq!(row.delta, Some(-65 * (exit_mid - entry_mid)));
    assert_eq!(
        row.execution,
        Some(-65 * (entry_mid - 10_010) - 65 * (10_032 - exit_mid))
    );
    assert_eq!(row.gross_pnl, Some(-65 * (10_032 - 10_010)));
    let book = read.attributed.book.first().unwrap();
    assert_eq!(book.delta, Some(-65.0));
    assert_eq!(book.forward_paise, Some(entry_mid as f64));
    assert_eq!(
        (book.gamma, book.theta, book.vega),
        (Some(0.0), Some(0.0), Some(0.0))
    );
}

#[test]
fn an_equity_s_one_greek_is_delta_on_its_own_mid() {
    let bench = Bench::with_equity("regular");
    let mut json = serde_json::to_value(document(true, "current")).unwrap();
    json["legs"][0]["instrument"] = json!({ "type": "equity" });
    let (folder, result) = bench.run(&read_only(&json), FIRST);
    result.unwrap();
    let stored = base_of(folder.path());
    let read = attribute_in(&bench.archive, &stored, &[], &bench.sessions);
    let row = row_on(&read.attributed, FIRST);
    assert_eq!(row.unknown, None, "{row:?}");
    assert_eq!(
        (row.gamma, row.theta, row.vega),
        (Some(0), Some(0), Some(0))
    );
    assert_eq!(row.residual, Some(0));
    let (entry_mid, exit_mid) = (20_011, 20_031);
    assert_eq!(row.delta, Some(-5 * (exit_mid - entry_mid)));
    let lost = (entry_mid - 20_010) + (20_032 - exit_mid);
    assert_eq!(row.execution, Some(-5 * lost));
}
