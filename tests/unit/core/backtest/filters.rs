use crate::adjust::view::{Adjusted, Run, Stored, adjust, base_settings};
use crate::backtest::days::Simulated;
use crate::backtest::support::{Bench, edited, fields, strategy};
use crate::costs::brokerage::Plan;
use crate::costs::charges::Tables;
use crate::costs::support::{plans, seeded_charges};
use crate::exchange::Exchange;
use crate::results::daily::DayStatus;
use crate::results::fills::Fill;
use crate::results::settings::Settings;
use crate::spec::document::Document;
use crate::tables::InstrumentKind;
use serde_json::{Value, json};
use time::Date;
use time::macros::date;

const FIRST: Date = date!(2026 - 10 - 19);
const LAST: Date = date!(2026 - 10 - 28);

fn view(simulated: &Simulated, settings: &Settings) -> Adjusted {
    let run = Run {
        exchange: Exchange::Nse,
        kind: InstrumentKind::IndexOption,
        tables: Tables {
            charges: seeded_charges(),
            plan: Some(Plan {
                name: "flat 20",
                rows: plans(),
            }),
        },
        unverified_rates: simulated.unverified_rates,
        capital_paise: Some(50_000_000),
        risk_free_rates: Vec::new(),
        strategy: strategy().clone(),
    };
    let stored = Stored {
        fills: &simulated.fills,
        trades: &simulated.trades,
        days: &simulated.days,
    };
    adjust(&stored, settings, &run)
}

type DayLine = (
    Date,
    DayStatus,
    i32,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
);

fn days(adjusted: &Adjusted) -> Vec<DayLine> {
    adjusted
        .days
        .iter()
        .map(|d| {
            let day = &d.day;
            (
                day.date,
                day.status,
                day.trades,
                day.gross_pnl,
                day.spread_slippage,
                day.charges,
                day.net_pnl,
                d.pct_slippage,
            )
        })
        .collect()
}

fn kept_fills(adjusted: &Adjusted, simulated: &Simulated) -> Vec<Fill> {
    let kept: Vec<Date> = adjusted
        .days
        .iter()
        .filter(|d| d.kept)
        .map(|d| d.day.date)
        .collect();
    simulated
        .fills
        .iter()
        .filter(|fill| kept.contains(&fill.date))
        .map(|fill| Fill {
            fill_id: 0,
            ..fill.clone()
        })
        .collect()
}

fn filtered(filters: Value) -> Document {
    edited(|json| json["filters"] = filters)
}

fn statuses(adjusted: &Adjusted) -> Vec<(Date, DayStatus)> {
    adjusted
        .days
        .iter()
        .map(|d| (d.day.date, d.day.status))
        .collect()
}

fn both_ways(bench: &Bench, document: &Document) -> (Adjusted, Adjusted) {
    let settings = base_settings(document);
    let range = fields(FIRST, LAST);
    let after = bench.simulate(document, range, None);
    let inside = bench.simulate(document, range, Some(&settings));
    let unfiltered = Settings {
        slippage_pct_ppb: settings.slippage_pct_ppb,
        ..Settings::default()
    };
    let after_view = view(&after, &settings);
    let inside_view = view(&inside, &unfiltered);
    assert_eq!(days(&after_view), days(&inside_view));
    assert_eq!(
        kept_fills(&after_view, &after),
        kept_fills(&inside_view, &inside)
    );
    assert_eq!(after_view.metrics, inside_view.metrics);
    (after_view, inside_view)
}

#[test]
fn a_vix_filter_at_the_entry_and_a_dte_filter_after_the_run_give_exactly_the_same_filters_inside_it()
 {
    use DayStatus::{Filtered, NoTrade, Traded};
    let bench = Bench::examples();
    let document = filtered(json!({
        "dte": [0, 1, 2, 3, 4, 5, 6], "weekdays": null, "regimes": null, "excluded_dates": null,
        "vix": { "op": "above", "value_x100": 1500, "at": "entry" }
    }));
    let (after, inside) = both_ways(&bench, &document);
    let want = [
        (date!(2026 - 10 - 19), Traded),
        (date!(2026 - 10 - 20), NoTrade),
        (date!(2026 - 10 - 21), Filtered),
        (date!(2026 - 10 - 22), Filtered),
        (date!(2026 - 10 - 23), Filtered),
        (date!(2026 - 10 - 26), Traded),
        (date!(2026 - 10 - 28), Traded),
    ];
    assert_eq!(statuses(&after), want);
    assert_eq!(statuses(&inside), want);
    assert_eq!(after.record.removed_days.get("vix"), Some(&3));
    assert_eq!(after.metrics.days_total.n, 7);
}

#[test]
fn a_vix_filter_at_the_open_and_a_dte_list_remove_days_before_they_trade_on_both_paths() {
    use DayStatus::{Filtered, Traded};
    let bench = Bench::examples();
    let document = filtered(json!({
        "dte": [1, 4, 6], "weekdays": null, "regimes": null, "excluded_dates": null,
        "vix": { "op": "below", "value_x100": 1600, "at": "day_open" }
    }));
    let (after, _) = both_ways(&bench, &document);
    assert_eq!(
        statuses(&after),
        [
            (date!(2026 - 10 - 19), Traded),
            (date!(2026 - 10 - 20), Filtered),
            (date!(2026 - 10 - 21), Traded),
            (date!(2026 - 10 - 22), Filtered),
            (date!(2026 - 10 - 23), Traded),
            (date!(2026 - 10 - 26), Traded),
            (date!(2026 - 10 - 28), Filtered),
        ]
    );
    assert_eq!(after.record.removed_days.get("dte"), Some(&2));
    assert_eq!(after.record.removed_days.get("vix"), Some(&1));
}

#[test]
fn weekdays_and_excluded_dates_after_the_run_equal_them_inside_it() {
    let bench = Bench::examples();
    let document = filtered(json!({
        "dte": null, "vix": null, "regimes": null,
        "weekdays": ["mon", "wed", "thu"], "excluded_dates": ["2026-10-26"]
    }));
    let (after, _) = both_ways(&bench, &document);
    let kept: Vec<Date> = after
        .days
        .iter()
        .filter(|d| d.kept)
        .map(|d| d.day.date)
        .collect();
    assert_eq!(
        kept,
        [
            date!(2026 - 10 - 19),
            date!(2026 - 10 - 21),
            date!(2026 - 10 - 22),
            date!(2026 - 10 - 28)
        ]
    );
    assert_eq!(after.record.removed_days.get("excluded_dates"), Some(&1));
    assert_eq!(after.record.removed_days.get("weekdays"), Some(&2));
}
