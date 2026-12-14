use crate::adjust::view::{Adjusted, Run, Stored, adjust, base_settings};
use crate::backtest::days::Simulated;
use crate::backtest::input::Extras;
use crate::backtest::support::{Bench, edited, fields, strategy};
use crate::clock::unix_second;
use crate::costs::brokerage::Plan;
use crate::costs::charges::Tables;
use crate::costs::support::{plans, seeded_charges};
use crate::exchange::Exchange;
use crate::metrics::positions::Books;
use crate::registry::market::MarketRow;
use crate::results::daily::DayStatus;
use crate::results::fills::{Fill, FillReason};
use crate::results::settings::Settings;
use crate::spec::document::Document;
use crate::tables::InstrumentKind;
use serde_json::{Value, json};
use time::macros::{date, time};
use time::{Date, Time};

const FIRST: Date = date!(2026 - 10 - 19);
const LAST: Date = date!(2026 - 10 - 28);

fn view(simulated: &Simulated, settings: &Settings) -> Adjusted {
    let run = Run {
        exchange: Exchange::Nse,
        charged_elsewhere: Default::default(),
        kind: InstrumentKind::IndexOption,
        tables: Tables {
            charges: seeded_charges(),
            plan: Some(Plan {
                name: "flat 20",
                rows: plans(),
                freezes: crate::costs::freeze::Freezes::NONE,
            }),
        },
        unverified_rates: simulated.unverified_rates,
        capital_paise: Some(50_000_000),
        benchmark_sharpe: None,
        risk_free_rates: Vec::new(),
        strategy: strategy().clone(),
        intraday: true,
        books: Books::one(),
        special_days: Default::default(),
        floors: crate::results::floors::SaleFloors::default(),
        session_dte: None,
    };
    let stored = Stored {
        fills: &simulated.fills,
        trades: &simulated.trades,
        days: &simulated.days,
        path: &[],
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
    both_ways_with(bench, document, &Extras::default())
}

fn both_ways_with(bench: &Bench, document: &Document, extras: &Extras<'_>) -> (Adjusted, Adjusted) {
    let settings = base_settings(document);
    let range = fields(FIRST, LAST);
    let after = bench.simulate_with(document, range, None, extras);
    let inside = bench.simulate_with(document, range, Some(&settings), extras);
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
    let aside: Vec<Date> = inside
        .days
        .iter()
        .filter(|day| day.status == DayStatus::Filtered)
        .map(|day| day.date)
        .collect();
    let filled_aside: Vec<(Date, u16, i64)> = inside
        .fills
        .iter()
        .filter(|fill| aside.contains(&fill.date))
        .map(|fill| (fill.date, fill.leg, fill.decision_ts))
        .collect();
    assert_eq!(filled_aside, []);
    (after_view, inside_view)
}

fn sessions_before() -> Vec<MarketRow> {
    (0..21)
        .map(|index| MarketRow {
            date: date!(2026 - 09 - 01) + time::Duration::days(index),
            spot_open: None,
            spot_close: None,
            vix_open: None,
            vix_close: Some(1_400 + index * 10),
            realised_var_1s: None,
            atm_iv_open: None,
            atm_iv_close: None,
        })
        .collect()
}

#[test]
fn a_regime_filter_after_the_run_gives_exactly_the_same_filter_inside_it() {
    use DayStatus::{Filtered, Traded};
    let bench = Bench::examples();
    let rows = sessions_before();
    let extras = Extras {
        market_rows: &rows,
        ..Extras::default()
    };
    let document = filtered(json!({
        "dte": null, "weekdays": null, "vix": null, "excluded_dates": null,
        "regimes": { "vix_bucket": ["mid", "high"] }
    }));
    let (after, inside) = both_ways_with(&bench, &document, &extras);
    let want = [
        (date!(2026 - 10 - 19), Traded),
        (date!(2026 - 10 - 20), Traded),
        (date!(2026 - 10 - 21), Traded),
        (date!(2026 - 10 - 22), Filtered),
        (date!(2026 - 10 - 23), Filtered),
        (date!(2026 - 10 - 26), Traded),
        (date!(2026 - 10 - 28), Traded),
    ];
    assert_eq!(statuses(&after), want);
    assert_eq!(statuses(&inside), want);
    let labels: Vec<Option<&str>> = after
        .days
        .iter()
        .map(|view| view.day.regime_labels.get("vix_bucket").map(String::as_str))
        .collect();
    assert_eq!(
        labels,
        [
            Some("high"),
            Some("mid"),
            Some("mid"),
            None,
            Some("low"),
            Some("mid"),
            Some("high")
        ]
    );
}

#[test]
fn a_regime_filter_with_no_market_rows_keeps_no_entered_day() {
    use DayStatus::Filtered;
    let bench = Bench::examples();
    let document = filtered(json!({
        "dte": null, "weekdays": null, "vix": null, "excluded_dates": null,
        "regimes": { "trend": ["up", "down", "flat"] }
    }));
    let settings = base_settings(&document);
    let after = view(
        &bench.simulate(&document, fields(FIRST, LAST), None),
        &settings,
    );
    assert!(
        statuses(&after)
            .iter()
            .all(|(_, status)| *status == Filtered || *status == DayStatus::NoTrade)
    );
}

#[test]
fn a_vix_filter_at_the_entry_and_a_dte_filter_after_the_run_give_exactly_the_same_filters_inside_it()
 {
    use DayStatus::{Filtered, Traded};
    let bench = Bench::examples();
    let document = filtered(json!({
        "dte": [0, 1, 2, 3, 4, 5, 6], "weekdays": null, "regimes": null, "excluded_dates": null,
        "vix": { "op": "above", "value_x100": 1500, "at": "entry" }
    }));
    let (after, inside) = both_ways(&bench, &document);
    let want = [
        (date!(2026 - 10 - 19), Traded),
        (date!(2026 - 10 - 20), Filtered),
        (date!(2026 - 10 - 21), Filtered),
        (date!(2026 - 10 - 22), Filtered),
        (date!(2026 - 10 - 23), Filtered),
        (date!(2026 - 10 - 26), Traded),
        (date!(2026 - 10 - 28), Traded),
    ];
    assert_eq!(statuses(&after), want);
    assert_eq!(statuses(&inside), want);
    assert_eq!(after.record.removed_days.get("vix"), Some(&4));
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

#[test]
fn a_filter_that_removes_every_day_reads_the_same_index_figures_and_labels_both_ways() {
    let bench = Bench::examples();
    let every_day: Vec<String> = (0..=(LAST - FIRST).whole_days())
        .map(|day| (FIRST + time::Duration::days(day)).to_string())
        .collect();
    let document = filtered(json!({
        "dte": null, "vix": null, "regimes": null, "weekdays": null,
        "excluded_dates": every_day
    }));
    let (after, inside) = both_ways(&bench, &document);
    assert_eq!(after.metrics.beta_index.value, None);
    assert_eq!(inside.metrics.beta_index.value, None);
    assert_eq!(after.metrics.labels, inside.metrics.labels);
}

#[test]
fn a_range_entry_whose_first_trigger_fails_the_vix_stands_aside_though_a_later_one_would_pass() {
    use DayStatus::{Filtered, NoTrade, Traded};
    let bench = Bench::examples();
    let day = date!(2026 - 10 - 26);
    let document = edited(|json| {
        json["timing"]["entry"] = json!({ "between": ["09:20:00", "09:30:00"] });
        json["timing"]["exit_time"] = Value::from("09:45:00");
        json["parameters"] = json!({});
        json["overall_risk"] = Value::Null;
        json["filters"] = json!({
            "dte": null, "weekdays": null, "regimes": null, "excluded_dates": null,
            "vix": { "op": "above", "value_x100": 1525, "at": "entry" }
        });
        let moves = [("pct_down", json!(0.09)), ("pct_up", json!(5))];
        for (leg, (kind, value)) in moves.into_iter().enumerate() {
            let leg = &mut json["legs"][leg];
            leg["risk"]["stop_loss"] = Value::Null;
            leg["reentry"] = Value::Null;
            leg["momentum"] = json!({ "type": kind, "value": value });
        }
    });
    let ms = |at: Time| unix_second(day, at) as i64 * 1000;
    let unfiltered = bench.simulate(&document, fields(day, day), None);
    let entries: Vec<(u16, i64)> = unfiltered
        .fills
        .iter()
        .filter(|fill| fill.reason == FillReason::Entry)
        .map(|fill| (fill.leg, fill.decision_ts))
        .collect();
    assert_eq!(
        entries,
        [(0, ms(time!(09:20:01))), (1, ms(time!(09:24:12)))]
    );
    let stored = &unfiltered.days[0];
    assert_eq!(
        (stored.status, stored.first_entry_ts, stored.vix_entry),
        (Traded, Some(ms(time!(09:20:01))), Some(1_525))
    );
    let (after, inside) = both_ways(&bench, &document);
    let want = [
        (date!(2026 - 10 - 19), Traded),
        (date!(2026 - 10 - 20), NoTrade),
        (date!(2026 - 10 - 21), Filtered),
        (date!(2026 - 10 - 22), Filtered),
        (date!(2026 - 10 - 23), Filtered),
        (day, Filtered),
        (date!(2026 - 10 - 28), NoTrade),
    ];
    assert_eq!(statuses(&after), want);
    assert_eq!(statuses(&inside), want);
    assert_eq!(after.record.removed_days.get("vix"), Some(&4));
}
