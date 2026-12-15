use crate::adjust::view::{Adjusted, Run, Stored, adjust, base_settings};
use crate::backtest::days::Simulated;
use crate::backtest::record::{RUN_FILE, RunRecord};
use crate::backtest::support::{Bench, edited, fields, strategy};
use crate::costs::charges::Tables;
use crate::costs::support::seeded_charges;
use crate::exchange::Exchange;
use crate::metrics::positions::Books;
use crate::results::daily::DayStatus;
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::floors::SaleFloors;
use crate::results::json::read_json;
use crate::results::settings::Settings;
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::tables::{DayKind, HolidayRow, InstrumentKind};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use time::Date;
use time::macros::date;

const FIRST: Date = date!(2026 - 10 - 19);
const LAST: Date = date!(2026 - 10 - 28);

fn bench(holidays: Vec<HolidayRow>) -> Bench {
    let mut bench = Bench::examples();
    bench.holidays = holidays;
    bench
}

fn expiry_moved_to_monday() -> Vec<HolidayRow> {
    vec![HolidayRow {
        date: date!(2026 - 10 - 27),
        exchange: Exchange::Nse,
        kind: DayKind::Holiday,
    }]
}

fn on_basis(basis: Option<&str>, edit: impl FnOnce(&mut Value)) -> Document {
    edited(|json| {
        if let Some(basis) = basis {
            json["dte_basis"] = json!(basis);
        }
        edit(json);
    })
}

fn dte_filtered(basis: Option<&str>, list: &[i16]) -> Document {
    on_basis(basis, |json| json["filters"]["dte"] = json!(list))
}

fn view(simulated: &Simulated, settings: &Settings) -> Adjusted {
    let run = Run {
        exchange: Exchange::Nse,
        charged_elsewhere: Default::default(),
        kind: InstrumentKind::IndexOption,
        tables: Tables {
            charges: seeded_charges(),
            plan: None,
        },
        unverified_rates: simulated.unverified_rates,
        capital_paise: Some(50_000_000),
        benchmark_sharpe: None,
        risk_free_rates: Vec::new(),
        strategy: strategy().clone(),
        intraday: true,
        books: Books::one(),
        special_days: Default::default(),
        floors: SaleFloors::default(),
        session_dte: simulated.session_dte.clone(),
    };
    let stored = Stored {
        fills: &simulated.fills,
        trades: &simulated.trades,
        days: &simulated.days,
        path: &[],
    };
    adjust(&stored, settings, &run)
}

fn removed_by_dte(adjusted: &Adjusted) -> Vec<Date> {
    adjusted
        .days
        .iter()
        .filter(|day| day.removed_by.as_deref() == Some("dte"))
        .map(|day| day.day.date)
        .collect()
}

fn filtered_inside(simulated: &Simulated) -> Vec<Date> {
    simulated
        .days
        .iter()
        .filter(|day| day.status == DayStatus::Filtered)
        .map(|day| day.date)
        .collect()
}

#[test]
fn a_session_dte_filter_counts_sessions_after_the_run_and_inside_it_alike() {
    let bench = bench(expiry_moved_to_monday());
    let document = dte_filtered(Some("session"), &[0, 3]);
    let after = bench.simulate(&document, fields(FIRST, LAST), None);
    let inside = bench.simulate(
        &document,
        fields(FIRST, LAST),
        Some(&base_settings(&document)),
    );
    let removed = [
        date!(2026 - 10 - 19),
        date!(2026 - 10 - 22),
        date!(2026 - 10 - 23),
        date!(2026 - 10 - 28),
    ];
    assert_eq!(
        removed_by_dte(&view(&after, &base_settings(&document))),
        removed
    );
    assert_eq!(filtered_inside(&inside), removed);
    let counted: BTreeMap<Date, Option<i16>> = [
        (date!(2026 - 10 - 19), Some(1)),
        (date!(2026 - 10 - 20), Some(0)),
        (date!(2026 - 10 - 21), Some(3)),
        (date!(2026 - 10 - 22), Some(2)),
        (date!(2026 - 10 - 23), Some(1)),
        (date!(2026 - 10 - 26), Some(0)),
        (date!(2026 - 10 - 28), Some(4)),
    ]
    .into();
    assert_eq!(after.session_dte, Some(counted));
}

#[test]
fn a_document_without_a_basis_keeps_calendar_dte_and_records_no_sessions() {
    let bench = bench(expiry_moved_to_monday());
    let document = dte_filtered(None, &[0, 3]);
    let after = bench.simulate(&document, fields(FIRST, LAST), None);
    let calendar = [
        date!(2026 - 10 - 19),
        date!(2026 - 10 - 21),
        date!(2026 - 10 - 22),
        date!(2026 - 10 - 23),
        date!(2026 - 10 - 26),
        date!(2026 - 10 - 28),
    ];
    assert_eq!(
        removed_by_dte(&view(&after, &base_settings(&document))),
        calendar
    );
    assert_eq!(after.session_dte, None);
    let named = dte_filtered(Some("calendar"), &[0, 3]);
    let named = bench.simulate(&named, fields(FIRST, LAST), None);
    assert_eq!(named.days, after.days);
    assert_eq!(named.session_dte, None);
}

#[test]
fn the_expression_s_dte_reads_the_strategy_s_basis_and_the_run_keeps_its_count() {
    let entered = |basis: Option<&str>| {
        let document = on_basis(basis, |json| {
            json["timing"]["entry"] = json!({ "between": ["09:30:00", "14:20:00"] });
            json["entry"] = json!({ "type": "condition", "expr": "dte == 0 and time >= 10:00:00", "max_entries": 1 });
        });
        let bench = bench(expiry_moved_to_monday());
        let (folder, ran) = bench.run(&document, fields(FIRST, LAST));
        ran.unwrap();
        let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
        let dates: BTreeSet<Date> = fills.iter().map(|fill| fill.date).collect();
        let record: RunRecord = read_json(&folder.path().join(RUN_FILE)).unwrap();
        (dates.into_iter().collect::<Vec<Date>>(), record.session_dte)
    };
    let (calendar, none) = entered(None);
    assert_eq!(calendar, []);
    assert_eq!(none, None);
    let (session, counted) = entered(Some("session"));
    assert_eq!(session, [date!(2026 - 10 - 26)]);
    assert_eq!(counted.unwrap()[&date!(2026 - 10 - 23)], Some(1));
}

#[test]
fn a_year_with_no_holiday_rows_reads_session_dte_unknown_and_names_it() {
    let document = dte_filtered(Some("session"), &[0, 1, 2, 3, 4, 5, 6]);
    let after = bench(Vec::new()).simulate(&document, fields(FIRST, LAST), None);
    let session = after.session_dte.clone().unwrap();
    assert_eq!(session[&date!(2026 - 10 - 20)], Some(0));
    assert_eq!(session[&date!(2026 - 10 - 21)], None);
    let kept: Vec<Date> = view(&after, &base_settings(&document))
        .days
        .iter()
        .filter(|day| day.kept)
        .map(|day| day.day.date)
        .collect();
    assert_eq!(kept, [date!(2026 - 10 - 20)]);
    let unknown: Vec<(Date, Value)> = after
        .events
        .iter()
        .filter(|event| event.kind == "session_dte_unknown")
        .map(|event| (event.date, serde_json::from_str(&event.detail).unwrap()))
        .collect();
    assert_eq!(unknown.len(), 6, "{unknown:?}");
    assert_eq!(
        unknown[0],
        (
            date!(2026 - 10 - 19),
            json!({ "cause": "no_holiday_rows", "exchange": "NSE", "years": [2026] })
        )
    );
}
