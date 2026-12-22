use crate::backtest::days::Simulated;
use crate::backtest::holds::support::{FIRST, LAST, NEXT, document, positional};
use crate::backtest::input::{Extras, RunError, RunSummary};
use crate::backtest::support::{Bench, fields};
use crate::backtest::trials::{Trial, run_trials};
use crate::metrics::value::Value as Figure;
use crate::results::daily::{DAILY_FILE, DailyRow, DayStatus};
use crate::results::events::Event;
use crate::results::support::{key, open_trade};
use crate::results::table::read_table;
use crate::results::trades::{TRADES_FILE, Trade};
use crate::sim::carry::HOLDING_UNCLOSED;
use crate::spec::document::Document;
use crate::spec::values::ParamValues;
use serde_json::json;
use std::collections::BTreeSet;
use std::sync::atomic::AtomicBool;
use tempfile::{TempDir, tempdir};
use time::Date;

struct Walked {
    folder: TempDir,
    summary: RunSummary,
}

impl Walked {
    fn trades(&self) -> Vec<Trade> {
        read_table(&self.folder.path().join(TRADES_FILE)).unwrap()
    }

    fn days(&self) -> Vec<DailyRow> {
        read_table(&self.folder.path().join(DAILY_FILE)).unwrap()
    }

    fn net(&self) -> Option<Figure> {
        self.summary.metrics.net_pnl.value
    }

    fn purge_label(&self) -> Option<&String> {
        let labels = self.summary.metrics.labels.iter();
        labels.into_iter().find(|label| label.contains("held out"))
    }
}

fn every_day() -> Document {
    document(
        json!({ "type": "btst", "exit_next_day_at": "09:16:00" }),
        |_| {},
    )
}

fn with_a_companion() -> Document {
    document(
        json!({ "type": "positional", "entry_dte": 4, "exit_dte": 0, "exit_at": "15:15:00" }),
        |doc| {
            let mut companion = doc["legs"][0].clone();
            companion["id"] = json!("pe_short");
            companion["instrument"]["side"] = json!("PE");
            doc["legs"][0]["risk"]["stop_loss"] = json!({ "type": "pct", "value": 25 });
            doc["legs"][0]["reentry"] =
                json!({ "on": "stop_loss", "type": "re_cost", "max_count": 1 });
            doc["legs"].as_array_mut().unwrap().push(companion);
        },
    )
}

fn walked(
    document: &Document,
    from: Date,
    to: Date,
    embargo: Option<usize>,
) -> Result<Walked, RunError> {
    walked_in("steady", document, from, to, embargo)
}

fn walked_in(
    case: &str,
    document: &Document,
    from: Date,
    to: Date,
    embargo: Option<usize>,
) -> Result<Walked, RunError> {
    let bench = Bench::holds(case);
    let fields = fields(from, to);
    let catalogue = bench.catalogue(&fields);
    let folder = tempdir().unwrap();
    let scratch = tempdir().unwrap();
    let input = bench.input(document, fields, &catalogue, scratch.path());
    let values = ParamValues::new();
    let trials = [Trial {
        values: &values,
        folder: folder.path(),
    }];
    let extras = Extras {
        embargo,
        ..Extras::default()
    };
    let mut found = None;
    run_trials(
        &input,
        &extras,
        &trials,
        1,
        &mut |_| {},
        &mut |_, summary| found = Some(summary.clone()),
        &AtomicBool::new(false),
    )?;
    let summary = found.unwrap();
    Ok(Walked { folder, summary })
}

#[test]
fn a_trade_still_open_when_the_in_sample_ends_is_dropped_and_the_one_before_it_stays() {
    let document = every_day();
    let whole = walked(&document, FIRST, NEXT, None).unwrap();
    let held = whole.trades();
    assert_eq!(held.len(), 2);
    assert_eq!(held[1].entry_date, NEXT);
    assert_eq!(held[1].exit_fill_id, None);
    assert_eq!(whole.net(), None);
    assert_eq!(whole.purge_label(), None);
    assert_eq!(whole.summary.metrics.trades_dropped, None);

    let purged = walked(&document, FIRST, NEXT, Some(1)).unwrap();
    let kept = purged.trades();
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(kept[0].entry_date, FIRST);
    assert!(kept[0].exit_fill_id.is_some());
    assert_eq!(kept[0].gross_pnl, Some(116_350));
    let days = purged.days();
    assert_eq!(
        days.iter().map(|day| day.gross_pnl).collect::<Vec<_>>(),
        [Some(65_000), Some(51_350)]
    );
    assert_eq!(days[1].status, DayStatus::Traded);
    assert_eq!(purged.net(), Some(Figure::Whole(112_350)));
    assert_eq!(
        purged.purge_label(),
        Some(&"1 trade held out from the first spanning trade's decision on".to_string())
    );
    assert_eq!(purged.summary.metrics.trades_dropped, Some(1));
}

#[test]
fn a_purge_holds_out_and_counts_the_companion_closed_inside_and_the_later_trade() {
    let document = with_a_companion();
    let whole = walked_in("reentry", &document, FIRST, NEXT, None).unwrap();
    let held = whole.trades();
    assert_eq!(held.len(), 3, "{held:?}");
    let closed = held.iter().filter(|trade| trade.exit_fill_id.is_some());
    assert_eq!(closed.count(), 1);
    assert_eq!(
        held.iter().filter(|trade| trade.re_entry_count > 0).count(),
        1
    );

    let purged = walked_in("reentry", &document, FIRST, NEXT, Some(4)).unwrap();
    assert!(purged.trades().is_empty());
    assert_eq!(
        purged.purge_label(),
        Some(&"3 trades held out from the first spanning trade's decision on".to_string())
    );
    assert_eq!(purged.summary.metrics.trades_dropped, Some(3));
}

#[test]
fn a_position_held_from_days_before_the_end_leaves_no_mark_in_the_in_sample() {
    let document = positional(4, 0, "09:25:00");
    let whole = walked(&document, FIRST, NEXT, None).unwrap();
    assert_eq!(whole.days()[0].gross_pnl, Some(65_000));
    let purged = walked(&document, FIRST, NEXT, Some(4)).unwrap();
    assert!(purged.trades().is_empty());
    let days = purged.days();
    assert_eq!(
        days.iter().map(|day| day.gross_pnl).collect::<Vec<_>>(),
        [Some(0), Some(0)]
    );
    assert_eq!(purged.net(), Some(Figure::Whole(0)));
}

#[test]
fn a_trade_that_closes_inside_the_in_sample_is_not_purged() {
    let document = positional(4, 1, "09:16:00");
    let purged = walked(&document, FIRST, LAST, Some(3)).unwrap();
    assert_eq!(purged.trades().len(), 1);
    assert_eq!(purged.purge_label(), None);
    assert_eq!(purged.summary.metrics.trades_dropped, Some(0));
    assert!(purged.net().is_some());
}

#[test]
fn a_hold_longer_than_the_embargo_stops_the_trials_naming_both() {
    let document = positional(4, 1, "09:16:00");
    let error = walked(&document, FIRST, LAST, Some(0)).err().unwrap();
    assert_eq!(
        error.to_string(),
        "an embargo of 0 sessions is under the longest holding of 1"
    );
}

#[test]
fn a_purges_reruns_never_take_the_waves_days_back() {
    let bench = Bench::holds("steady");
    let document = every_day();
    let fields = fields(FIRST, NEXT);
    let catalogue = bench.catalogue(&fields);
    let (folder, scratch) = (tempdir().unwrap(), tempdir().unwrap());
    let input = bench.input(&document, fields, &catalogue, scratch.path());
    let values = ParamValues::new();
    let trials = [Trial {
        values: &values,
        folder: folder.path(),
    }];
    let extras = Extras {
        embargo: Some(1),
        ..Extras::default()
    };
    let mut days = Vec::new();
    run_trials(
        &input,
        &extras,
        &trials,
        1,
        &mut |step| days.push((step.trials_done, step.days_done)),
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .unwrap();
    assert!(days.windows(2).all(|pair| pair[0] <= pair[1]), "{days:?}");
    assert_eq!(days.last(), Some(&(1, 2)));
}

#[test]
fn a_btst_exit_purges_by_leg_and_key() {
    let on = |trade_id: u32, held: &str| Trade {
        leg: 0,
        key: key(held),
        exit_fill_id: None,
        ..open_trade(trade_id)
    };
    let (first, second) = (
        "OPT:NFO:NIFTY:2026-08-04:2500000:CE",
        "OPT:NFO:NIFTY:2026-08-04:2500000:PE",
    );
    let unclosed = Event {
        ts: 0,
        date: FIRST,
        kind: HOLDING_UNCLOSED.to_string(),
        leg: Some(0),
        key: Some(key(first)),
        detail: "{}".to_string(),
    };
    let simulated = Simulated {
        trades: vec![on(1, first), on(2, second)],
        events: vec![unclosed],
        ..Default::default()
    };
    assert_eq!(super::open_at_the_end(&simulated), BTreeSet::from([1]));
}

#[test]
fn a_purges_rerun_decodes_each_day_once_per_round() {
    use crate::archive::source::opens::take;
    use crate::archive::support::fixtures;
    use crate::candles::support::copied;
    let held = copied(&fixtures().join("examples/holds/steady"));
    let root = held.path().to_path_buf();
    let mut bench = Bench::written(held);
    for charge in &mut bench.charges {
        charge.rate_ppb = 0;
    }
    let document = every_day();
    let fields = fields(FIRST, NEXT);
    let catalogue = bench.catalogue(&fields);
    let scratch = tempdir().unwrap();
    let input = bench.input(&document, fields, &catalogue, scratch.path());
    let values = ParamValues::new();
    let folders: Vec<TempDir> = (0..3).map(|_| tempdir().unwrap()).collect();
    let trials: Vec<Trial<'_>> = folders
        .iter()
        .map(|folder| Trial {
            values: &values,
            folder: folder.path(),
        })
        .collect();
    let extras = Extras {
        embargo: Some(1),
        ..Extras::default()
    };
    take(&root);
    let mut dropped = Vec::new();
    let stop = AtomicBool::new(false);
    let mut done = |_, summary: &RunSummary| dropped.push(summary.metrics.trades_dropped);
    run_trials(&input, &extras, &trials, 1, &mut |_| {}, &mut done, &stop).unwrap();
    assert_eq!(dropped, [Some(1); 3]);
    let decodes: Vec<u32> = take(&root)
        .into_iter()
        .filter(|(path, _)| path.starts_with("INDICES"))
        .map(|(_, count)| count.decodes())
        .collect();
    assert!(!decodes.is_empty());
    assert!(decodes.iter().all(|decodes| *decodes == 2), "{decodes:?}");
}
