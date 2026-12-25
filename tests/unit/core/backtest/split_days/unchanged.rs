use super::held::trial_of;
use super::seconds::{BOTH, Seconds, within};
use super::support::*;
use super::techm;
use crate::backtest::input::Extras;
use crate::backtest::ohlc_stock_support::{equity, future};
use crate::backtest::ohlc_support::{OhlcBench, candles, entering_on, ohlc_fields, run_week};
use crate::backtest::run::run_with;
use crate::backtest::support::{Bench, example, fields, read_only};
use crate::candles::path::PathOrder;
use crate::splits::{SplitEvent, StockSplit};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use tempfile::TempDir;
use time::Date;
use time::macros::date;

const WEEK: (Date, Date) = (date!(2026 - 07 - 27), date!(2026 - 07 - 31));
const EXAMPLES: (Date, Date) = (date!(2026 - 10 - 26), date!(2026 - 10 - 30));

fn others() -> [StockSplit; 4] {
    let named = |split: StockSplit, first_day| StockSplit { first_day, ..split };
    let event = |event, first_day| StockSplit {
        event: Some(event),
        ..named(twentyfold(true), first_day)
    };
    [
        named(twentyfold(true), date!(2026 - 07 - 29)),
        event(SplitEvent::Demerger, date!(2026 - 07 - 30)),
        event(SplitEvent::Rights, date!(2026 - 10 - 29)),
        named(twentyfold(true), date!(2026 - 10 - 30)),
    ]
}

fn same(one: &Path, other: &Path) {
    let (one, other) = (named_from(one), named_from(other));
    assert!(one.len() > 8, "{:?}", one.keys());
    assert!(one.keys().eq(other.keys()));
    for (file, bytes) in &one {
        assert!(*bytes == other[file], "{} differs", file.display());
    }
}

fn index_per_second(rows: &[StockSplit]) -> TempDir {
    let (bench, document) = (Bench::examples(), example());
    let fields = fields(EXAMPLES.0, EXAMPLES.1);
    let catalogue = bench.catalogue(&fields).with_splits(rows);
    let folder = tempfile::tempdir().unwrap();
    let input = bench.input(&document, fields, &catalogue, folder.path());
    let quiet = AtomicBool::new(false);
    run_with(&input, &Extras::default(), &mut |_| {}, &quiet).unwrap();
    folder
}

fn index_on_candles(rows: &[StockSplit]) -> TempDir {
    let (bench, root) = (OhlcBench::new(), run_week());
    let fields = ohlc_fields(WEEK.0, WEEK.1);
    let catalogue = bench.catalogue(&root, &fields).with_splits(rows);
    let document = read_only(&entering_on("time >= 09:30:00 and spot > 0"));
    let candles = candles(&root, PathOrder::Adverse);
    let (folder, ran) = bench.run_with_catalogue(&document, fields, &candles, &catalogue);
    ran.unwrap();
    folder
}

#[test]
fn an_index_run_writes_the_same_files_whatever_stock_has_a_confirmed_split() {
    for ran in [index_per_second, index_on_candles] {
        same(ran(&[]).path(), ran(&others()).path());
    }
}

#[test]
fn a_stock_without_a_row_writes_the_same_files_whatever_other_stock_has_one() {
    let seconds = Seconds::new();
    for legs in [json!([future()]), json!([equity()])] {
        let document = within(legs);
        for hybrid in [false, true] {
            let ran = |rows: &[StockSplit]| seconds.ran(&document, BOTH, rows, hybrid);
            same(ran(&[]).folder.path(), ran(&others()).folder.path());
        }
    }
    let stock = techm();
    for legs in [json!([future()]), json!([equity()])] {
        let document = overnight("TECHM", legs);
        let ran = |rows: &[StockSplit]| stock.ran(&document, (TECHM[1], TECHM[5]), rows);
        same(ran(&[]).folder.path(), ran(&others()).folder.path());
        let trial = |rows: &[StockSplit]| trial_of(&stock, &document, rows).0;
        same(trial(&[]).path(), trial(&others()).path());
    }
}

fn unnamed(value: Value, said: &str) -> Value {
    match value {
        Value::Object(members) => {
            let own = members.into_iter().filter(|(name, _)| name != "splits");
            own.map(|(name, value)| (name, unnamed(value, said)))
                .collect()
        }
        Value::Array(items) => {
            let kept = items.into_iter().filter(|item| item != said);
            kept.map(|item| unnamed(item, said)).collect()
        }
        other => other,
    }
}

#[test]
fn a_proposed_split_changes_no_file_but_for_its_naming() {
    let stock = techm();
    let range = (TECHM[1], TECHM[5]);
    let said = "a bonus of TECHM on 2026-11-30 is proposed and not confirmed";
    for (legs, held) in [
        (json!([future()]), false),
        (json!([equity(), future()]), true),
    ] {
        let document = match held {
            true => overnight("TECHM", legs),
            false => intraday("TECHM", legs),
        };
        let plain = stock.ran(&document, range, &[]);
        let ran = stock.ran(&document, range, &[bonus(false)]);
        let is_new = |label: &&String| !plain.labels.contains(label);
        let added: Vec<&String> = ran.labels.iter().filter(is_new).collect();
        assert_eq!(added, [said]);
        assert_eq!(ran.record.splits, Some(vec![bonus(false)]));
        let (one, other) = (
            named_from(plain.folder.path()),
            named_from(ran.folder.path()),
        );
        assert!(one.keys().eq(other.keys()));
        for (file, bytes) in &one {
            if file.extension().is_none_or(|kind| kind != "json") {
                assert!(*bytes == other[file], "{} differs", file.display());
                continue;
            }
            let read = |bytes: &[u8]| unnamed(serde_json::from_slice(bytes).unwrap(), said);
            assert_eq!(read(bytes), read(&other[file]), "{}", file.display());
        }
    }
    let document = intraday("TECHM", json!([future()]));
    let unnamed_kind = StockSplit {
        kind: None,
        ..bonus(false)
    };
    let ran = stock.ran(&document, range, &[unnamed_kind]);
    let said_so = "a split or bonus of TECHM on 2026-11-30 is proposed and not confirmed";
    assert!(ran.labels.iter().any(|label| label == said_so));
    let after = stock.ran(&document, (TECHM[4], TECHM[5]), &[bonus(false)]);
    assert!(!after.labels.iter().any(|label| label == said));
}
