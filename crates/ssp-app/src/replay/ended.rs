use crate::replay::attached::{Attached, plan_of};
use serde_json::{Value, json};
use ssp_core::adjust::filters::{removed_by, without_day_filters};
use ssp_core::adjust::view::{Run, Stored, adjust};
use ssp_core::backtest::day::DayOutcome;
use ssp_core::backtest::matrix::kind;
use ssp_core::backtest::run::{base_adjusted, base_view_settings};
use ssp_core::backtest::session::exchange;
use ssp_core::costs::charges::Tables;
use ssp_core::metrics::report::OPTIMISTIC_FILLS;
use ssp_core::metrics::unknowns::{PlanSeen, Sources, unknowns};
use ssp_core::results::daily::DailyRow;
use ssp_core::results::settings::{Settings, VixAt};
use ssp_core::results::view::RateUsed;
use ssp_core::spec::document::StrategyType;
use ssp_core::tables::RiskFreeRateRow;

pub struct Ended {
    pub end: Value,
    pub pnl: Value,
}

fn text(error: impl ToString) -> String {
    error.to_string()
}

fn run_of<'a>(attached: &'a Attached, outcome: &DayOutcome) -> Result<Run<'a>, String> {
    let document = &attached.document;
    let rate = |row: &RiskFreeRateRow| RateUsed {
        id: row.id,
        effective_from: row.effective_from,
        rate_ppb: row.rate_ppb,
    };
    Ok(Run {
        exchange: exchange(document).map_err(text)?,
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
    })
}

fn left_out_by(settings: &Settings, day: &DailyRow) -> Result<Vec<Value>, String> {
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
            json!(day.dte_nearest),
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
        let filter = removed_by(&alone, day)?;
        Some(json!({ "filter": filter, "day": value, "setting": set[filter] }))
    });
    Ok(named.collect())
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

pub fn ended_of(attached: &Attached, outcome: &DayOutcome) -> Result<Ended, String> {
    let document = &attached.document;
    let run = run_of(attached, outcome)?;
    let stored = Stored {
        fills: &outcome.fills,
        trades: &outcome.trades,
        days: std::slice::from_ref(&outcome.row),
        path: &outcome.path,
    };
    let adjusted = base_adjusted(&stored, document, &run);
    let mut metrics = adjusted.metrics;
    if attached.optimistic {
        metrics.labels.push(OPTIMISTIC_FILLS.to_string());
    }
    let metrics = serde_json::to_value(metrics).map_err(text)?;
    let sources = Sources {
        days: &adjusted.days,
        trades: &adjusted.trades,
        fills: &outcome.fills,
        events: &outcome.events,
    };
    let seen = plan_of(attached).map(|plan| PlanSeen {
        plan,
        run_kind: run.kind,
    });
    let unknown = unknowns(&sources, seen, &metrics);
    let settings = base_view_settings(document);
    let traded = adjust(&stored, &without_day_filters(&settings), &run).metrics;
    let traded = serde_json::to_value(traded).map_err(text)?;
    let value = |key: &str| traded[key]["value"].clone();
    let end = json!({
        "summary": metrics,
        "unknown": unknown,
        "traded": {
            "net_pnl_paise": value("net_pnl"),
            "gross_pnl_paise": value("gross_pnl"),
            "charges_paise": value("charges"),
            "trades": value("trades"),
        },
        "left_out_by": left_out_by(&settings, &outcome.row)?,
    });
    let pnl = json!({
        "realised_paise": value("gross_pnl"),
        "unrealised_paise": 0,
        "charges_paise": value("charges"),
        "slippage_paise": value("slippage_measured"),
        "slippage_pct_paise": value("slippage_pct"),
    });
    Ok(Ended { end, pnl })
}
