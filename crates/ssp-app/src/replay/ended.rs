use crate::replay::attached::{Attached, plan_of};
use serde_json::{Value, json};
use ssp_core::adjust::filters::{SPECIAL_SESSIONS, dte_of, removed_on, without_day_filters};
use ssp_core::adjust::view::{Adjusted, Run, Stored, adjust};
use ssp_core::backtest::day::DayOutcome;
use ssp_core::backtest::matrix::kind;
use ssp_core::backtest::record::fills_elsewhere;
use ssp_core::backtest::run::base_view_settings;
use ssp_core::backtest::session::exchange;
use ssp_core::costs::charges::Tables;
use ssp_core::metrics::positions::Books;
use ssp_core::metrics::report::BROKERAGE_FLOOR;
use ssp_core::metrics::unknowns::{PlanSeen, Sources, Unknowns, unknowns};
use ssp_core::registry::table::Registry;
use ssp_core::results::daily::DailyRow;
use ssp_core::results::floors::SaleFloors;
use ssp_core::results::settings::{Settings, SpecialSessions, VixAt};
use ssp_core::results::view::RateUsed;
use ssp_core::spec::document::{DteBasis, StrategyType};
use ssp_core::tables::{InstrumentKind, RiskFreeRateRow};
use std::collections::{BTreeMap, BTreeSet};

pub struct Ended {
    pub end: Value,
    pub pnl: Value,
}

fn text(error: impl ToString) -> String {
    error.to_string()
}

fn run_of<'a>(
    attached: &'a Attached,
    registry: &Registry,
    outcome: &DayOutcome,
) -> Result<Run<'a>, String> {
    let document = &attached.document;
    let exchange = exchange(document).map_err(text)?;
    let rate = |row: &RiskFreeRateRow| RateUsed {
        id: row.id,
        effective_from: row.effective_from,
        rate_ppb: row.rate_ppb,
    };
    Ok(Run {
        exchange,
        charged_elsewhere: fills_elsewhere(&outcome.fills, registry, exchange),
        kind: kind(document).map_err(text)?,
        tables: Tables {
            charges: &attached.charges,
            plan: plan_of(attached),
        },
        unverified_rates: outcome.unverified_rates,
        capital_paise: attached.capital_paise,
        benchmark_sharpe: None,
        risk_free_rates: attached.risk_free_rates.iter().map(rate).collect(),
        strategy: attached.strategy.clone(),
        intraday: document.strategy_type == StrategyType::Intraday,
        books: Books::of(document),
        special_days: match outcome.rows.special_sessions.is_empty() {
            true => BTreeSet::new(),
            false => BTreeSet::from([outcome.row.date]),
        },
        floors: SaleFloors {
            floors: outcome.floors.clone(),
        },
        session_dte: (document.dte_basis() == DteBasis::Session)
            .then(|| BTreeMap::from([(outcome.row.date, outcome.session_dte)])),
    })
}

fn left_out_special(settings: &Settings, special: bool) -> Option<Value> {
    let leave_out = settings.special_sessions == SpecialSessions::LeaveOut;
    (special && leave_out)
        .then(|| json!({ "filter": SPECIAL_SESSIONS, "day": "special", "setting": "leave_out" }))
}

fn left_out_by(
    settings: &Settings,
    day: &DailyRow,
    special: bool,
    dte: Option<i16>,
) -> Result<Vec<Value>, String> {
    let set = serde_json::to_value(settings).map_err(text)?;
    let none = Settings::default;
    let vix = settings.vix.as_ref().and_then(|vix| match vix.at {
        VixAt::Entry => day.vix_entry,
        VixAt::DayOpen => day.vix_open,
    });
    let each = [
        (
            Settings {
                excluded_dates: settings.excluded_dates.clone(),
                ..none()
            },
            json!(day.date.to_string()),
        ),
        (
            Settings {
                dte: settings.dte.clone(),
                ..none()
            },
            json!(dte),
        ),
        (
            Settings {
                weekdays: settings.weekdays.clone(),
                ..none()
            },
            json!(day.weekday.name()),
        ),
        (
            Settings {
                vix: settings.vix.clone(),
                ..none()
            },
            json!(vix),
        ),
        (
            Settings {
                regimes: settings.regimes.clone(),
                ..none()
            },
            json!(day.regime_labels),
        ),
    ];
    let named = each.into_iter().filter_map(|(alone, value)| {
        let filter = removed_on(&alone, day, false, dte)?;
        Some(json!({ "filter": filter, "day": value, "setting": set[filter] }))
    });
    Ok(left_out_special(settings, special)
        .into_iter()
        .chain(named)
        .collect())
}

fn floored(metrics: &Value) -> bool {
    metrics["labels"]
        .as_array()
        .is_some_and(|labels| labels.contains(&json!(BROKERAGE_FLOOR)))
}

pub fn unended_pnl() -> Value {
    json!({
        "realised_paise": null,
        "unrealised_paise": 0,
        "charges_paise": null,
        "slippage_paise": null,
        "slippage_pct_paise": null,
    })
}

fn viewed(
    attached: &Attached,
    outcome: &DayOutcome,
    adjusted: Adjusted,
    run_kind: InstrumentKind,
) -> Result<(Value, Unknowns), String> {
    let Adjusted {
        days,
        trades,
        mut metrics,
        ..
    } = adjusted;
    metrics.labels.extend(attached.labels.iter().cloned());
    let metrics = serde_json::to_value(metrics).map_err(text)?;
    let sources = Sources {
        days: &days,
        trades: &trades,
        fills: &outcome.fills,
        events: &outcome.events,
    };
    let seen = plan_of(attached).map(|plan| PlanSeen { plan, run_kind });
    let unknown = unknowns(&sources, seen, &metrics);
    Ok((metrics, unknown))
}

pub fn ended_of(
    attached: &Attached,
    registry: &Registry,
    outcome: &DayOutcome,
) -> Result<Ended, String> {
    let document = &attached.document;
    let run = run_of(attached, registry, outcome)?;
    let stored = Stored {
        fills: &outcome.fills,
        trades: &outcome.trades,
        days: std::slice::from_ref(&outcome.row),
        path: &outcome.path,
    };
    let settings = base_view_settings(document, attached.settings.special_sessions);
    let special = run.special_days.contains(&outcome.row.date);
    let dte = dte_of(run.session_dte.as_ref(), &outcome.row);
    let base = adjust(&stored, &settings, &run);
    let (summary, unknown) = viewed(attached, outcome, base, run.kind)?;
    let traded = adjust(&stored, &without_day_filters(&settings), &run);
    let (traded, traded_unknown) = viewed(attached, outcome, traded, run.kind)?;
    let value = |key: &str| traded[key]["value"].clone();
    let end = json!({
        "summary": summary,
        "unknown": unknown,
        "traded": {
            "net_pnl_paise": value("net_pnl"),
            "gross_pnl_paise": value("gross_pnl"),
            "charges_paise": value("charges"),
            "trades": value("trades"),
            "labels": traded["labels"],
        },
        "traded_unknown": traded_unknown,
        "left_out_by": left_out_by(&settings, &outcome.row, special, dte)?,
    });
    let pnl = json!({
        "realised_paise": value("gross_pnl"),
        "unrealised_paise": 0,
        "charges_paise": value("charges"),
        "slippage_paise": value("slippage_measured"),
        "slippage_pct_paise": value("slippage_pct"),
        "brokerage_at_least": floored(&traded),
    });
    Ok(Ended { end, pnl })
}
