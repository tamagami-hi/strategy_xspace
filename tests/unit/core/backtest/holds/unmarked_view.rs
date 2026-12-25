use super::unmarked::{TRADED, held, levels, untraded_on};
use super::unpriced_support::*;
use crate::adjust::counted::CountedOn;
use crate::adjust::view::{Adjusted, Run, Stored, adjust_run};
use crate::backtest::record::{RUN_FILE, RunRecord};
use crate::backtest::support::{Bench, fields};
use crate::exposure::support::{attribute, base_of, rates};
use crate::margin::store::{Store, walked};
use crate::margin::stored::read_view;
use crate::metrics::unknowns::{MEASURED_SLIPPAGE, Sources, causes};
use crate::results::daily::{DAILY_FILE, DailyRow, DayStatus};
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::json::read_json;
use crate::results::path::{PATH_FILE, Stretch};
use crate::results::settings::{Settings, SlippageScope, VixAt, VixFilter, VixOp};
use crate::results::table::read_table;
use crate::results::trades::{TRADES_FILE, Trade};
use crate::results::view::ViewDay;
use serde_json::{Value, json};
use std::path::Path;
use tempfile::TempDir;
use time::{Date, Time};

const AT_ENTRY: i64 = 1_500;

struct Files {
    folder: TempDir,
    fills: Vec<Fill>,
    trades: Vec<Trade>,
    days: Vec<DailyRow>,
    path: Vec<Stretch>,
    record: RunRecord,
}

fn bench(entry_traded: bool) -> Bench {
    bench_of(&DAYS[..4], move |date: Date, clock: Time| {
        let untraded = untraded_on(DAYS[0])(date, clock);
        Priced {
            call: levels(&[])(date, clock).call,
            volume: match entry_traded {
                true => QUIET.volume,
                false => untraded.volume,
            },
            vix: match date == DAYS[0] {
                true => AT_ENTRY,
                false => QUIET.vix,
            },
            ..untraded
        }
    })
}

fn stored_run(entry_traded: bool) -> Files {
    let run = bench(entry_traded).run(&held(1, |_| {}), fields(DAYS[0], DAYS[3]));
    let (folder, summary) = run;
    summary.unwrap();
    let at = folder.path();
    Files {
        fills: read_table(&at.join(FILLS_FILE)).unwrap(),
        trades: read_table(&at.join(TRADES_FILE)).unwrap(),
        days: read_table(&at.join(DAILY_FILE)).unwrap(),
        path: read_table(&at.join(PATH_FILE)).unwrap(),
        record: read_json(&at.join(RUN_FILE)).unwrap(),
        folder,
    }
}

fn adjusted(files: &Files, settings: &Settings) -> Adjusted {
    let stored = Stored {
        fills: &files.fills,
        trades: &files.trades,
        days: &files.days,
        path: &files.path,
    };
    let run = Run {
        intraday: false,
        ..crate::adjust::support::run(true)
    };
    adjust_run(&stored, settings, &run, &files.record)
}

fn totals(view: &Adjusted) -> [Option<i64>; 4] {
    let kept = || view.days.iter().filter(|day| day.kept);
    [
        kept().map(|day| day.day.gross_pnl).sum(),
        kept().map(|day| day.day.charges).sum(),
        kept().map(|day| day.pct_slippage.or(Some(0))).sum(),
        kept().map(|day| day.day.net_pnl).sum(),
    ]
}

fn moved(scope: SlippageScope) -> Settings {
    Settings {
        slippage_pct_ppb: Some(5_000_000),
        slippage_scope: scope,
        ..Settings::default()
    }
}

#[test]
fn every_view_of_such_a_run_adds_up_as_it_would_with_the_entry_day_marked() {
    let (unmarked, marked) = (stored_run(false), stored_run(true));
    assert_eq!(unmarked.days[0].status, DayStatus::NoData);
    for settings in [
        Settings::default(),
        moved(SlippageScope::EveryFill),
        moved(SlippageScope::EntryOnly),
    ] {
        let (found, whole) = (adjusted(&unmarked, &settings), adjusted(&marked, &settings));
        let every = totals(&found);
        assert!(every.iter().all(Option::is_some), "{every:?}");
        assert_eq!(every, totals(&whole));
        assert_eq!(found.trades.len(), 1);
        let nets = |view: &Adjusted| view.trades[0].trade.net_pnl;
        assert_eq!(nets(&found), nets(&whole));
        let (own, other) = (&found.metrics, &whole.metrics);
        assert_eq!(own.net_pnl.value, other.net_pnl.value);
        assert_eq!(own.charges_by_component, other.charges_by_component);
        assert_eq!(own.trades.value, other.trades.value);
        let drawdown = &found.metrics.intraday_max_drawdown;
        assert!(drawdown.value.is_some(), "{drawdown:?}");
        assert_eq!((found.record.kept_days, found.record.gap_days), (3, 1));
    }
}

#[test]
fn the_run_s_own_day_table_and_its_base_view_agree_on_the_charges_moved() {
    let files = stored_run(false);
    let view = files.folder.path().join("analysis/base/view");
    let view: Vec<ViewDay> = read_table(&view.join(DAILY_FILE)).unwrap();
    let raw = files.days.iter().map(|day| (day.charges, day.net_pnl));
    let raw: Vec<_> = raw.collect();
    let viewed = view.iter().map(|day| (day.day.charges, day.day.net_pnl));
    assert_eq!(raw, viewed.collect::<Vec<_>>());
    assert!(files.days[1].charges > Some(0));
}

#[test]
fn the_record_names_the_day_and_a_run_with_none_names_no_such_key() {
    let read = |entry_traded: bool| -> Value {
        let files = stored_run(entry_traded);
        let text = std::fs::read_to_string(files.folder.path().join(RUN_FILE));
        serde_json::from_str(&text.unwrap()).unwrap()
    };
    let named = &read(false)["left_out"][0];
    assert_eq!(named["date"], json!(DAYS[0].to_string()));
    assert_eq!(named["counted_on"], json!(DAYS[1].to_string()));
    assert_eq!(read(true)["left_out"], json!([]));
}

#[test]
fn a_vix_filter_at_the_entry_reads_the_entry_s_vix_on_the_day_that_counts_it() {
    let files = stored_run(false);
    let above = |value_x100: i64| Settings {
        vix: Some(VixFilter {
            op: VixOp::Above,
            value_x100,
            at: VixAt::Entry,
            origin: None,
        }),
        ..Settings::default()
    };
    let kept = adjusted(&files, &above(AT_ENTRY - 1));
    assert_eq!((kept.days[1].kept, kept.trades.len()), (true, 1));
    let removed = adjusted(&files, &above(AT_ENTRY));
    assert_eq!(removed.days[1].removed_by.as_deref(), Some("vix"));
    assert_eq!(removed.trades, []);
    assert_eq!(removed.days[1].day.charges, Some(0));
    assert_eq!(removed.days[1].day.status, DayStatus::Filtered);
}

#[test]
fn what_is_unknown_of_a_fill_counted_later_is_still_named_on_its_own_date() {
    let files = stored_run(false);
    let view = adjusted(&files, &Settings::default());
    assert_eq!(view.days[1].day.spread_slippage, None);
    let counted = CountedOn::of(&files.record.left_out);
    let sources = Sources {
        days: &view.days,
        trades: &view.trades,
        fills: &files.fills,
        events: &[],
        counted_on: &counted,
    };
    let found = causes(&sources, None);
    let unseen = found.iter().find(|cause| cause.part == MEASURED_SLIPPAGE);
    let unseen = unseen.expect("the entry's price before its trade is unknown");
    assert_eq!((unseen.fills, unseen.first_day), (Some(1), DAYS[0]));
}

fn margins(folder: &Path) -> (usize, Vec<Date>) {
    let view = read_view(folder, &folder.join("analysis/base/view")).unwrap();
    let read = walked(&Store::new(), &view.trades, &view.days);
    (read.lost, read.days.iter().map(|day| day.date).collect())
}

#[test]
fn the_margin_report_counts_the_day_as_lost_and_attribution_measures_nothing_over_it() {
    let files = stored_run(false);
    let folder = files.folder.path();
    assert_eq!(margins(folder), (1, DAYS[1..4].to_vec()));
    assert_eq!(margins(stored_run(true).folder.path()).0, 0);
    let rows = attribute(&bench(false).archive, &base_of(folder), &rates());
    let rows = rows.attributed.rows;
    let read: Vec<(Date, Option<&str>)> = rows
        .iter()
        .map(|row| (row.date, row.unknown.as_deref()))
        .collect();
    let expected = [
        (DAYS[1], Some("no_carried_value")),
        (DAYS[2], None),
        (DAYS[3], None),
    ];
    assert_eq!(read, expected);
    assert_eq!(rows[0].charges, files.days[1].charges);
    assert!(files.days[1..].iter().all(|day| day.status == TRADED));
}
