use crate::check_attribution::AttributionCheck;
use serde::Serialize;
use serde_json::{Value, json};
use ssp_core::backtest::RunError;
use ssp_core::backtest::input::{LeftOut, RowsUsed};
use ssp_core::catalogue::object::Reason;
use ssp_core::metrics::report::Metrics;
use ssp_core::results::settings::Settings;
use std::collections::BTreeSet;

#[derive(Debug, Serialize)]
pub struct Report {
    pub archive: String,
    pub registry: String,
    pub strategy: String,
    pub version: &'static str,
    pub underlying: Option<String>,
    pub date_from: String,
    pub date_to: String,
    pub days_total: Option<u32>,
    pub days_traded: Option<u32>,
    pub left_out: Vec<LeftOut>,
    pub refused: Option<Refused>,
    pub base: Option<Viewed>,
    pub adjustment: Option<Adjustment>,
    pub attribution: Option<AttributionCheck>,
    pub rows: Option<RowsUsed>,
    pub unknown_charges: BTreeSet<String>,
    pub largest_day: Option<LargestDay>,
    pub day_budget_bytes: usize,
    pub timing: Timing,
    pub peak_rss_kib: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct Refused {
    pub code: &'static str,
    pub message: String,
    pub reasons: Vec<Reason>,
    pub issues: Vec<Value>,
}

impl Refused {
    pub fn of(error: &RunError) -> Self {
        let (code, reasons, issues) = match error {
            RunError::Invalid(issues) => {
                let issues = issues
                    .iter()
                    .map(|issue| {
                        json!({"path": issue.path, "problem": issue.code, "message": issue.message})
                    })
                    .collect();
                ("invalid", Vec::new(), issues)
            }
            RunError::NotBacktestable(reasons) => ("not_backtestable", reasons.clone(), Vec::new()),
            RunError::Unsupported(_) => ("unsupported", Vec::new(), Vec::new()),
            RunError::CatalogueRange { .. } => ("catalogue_range", Vec::new(), Vec::new()),
            RunError::OverBudget { .. } => ("over_budget", Vec::new(), Vec::new()),
            RunError::Archive(_) => ("archive", Vec::new(), Vec::new()),
            RunError::DayFailed { .. } => ("day_failed", Vec::new(), Vec::new()),
            RunError::Results(_) => ("results", Vec::new(), Vec::new()),
            RunError::Stopped => ("stopped", Vec::new(), Vec::new()),
        };
        Self {
            code,
            message: error.to_string(),
            reasons,
            issues,
        }
    }

    pub fn other(code: &'static str, message: String) -> Self {
        Self {
            code,
            message,
            reasons: Vec::new(),
            issues: Vec::new(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Viewed {
    pub metrics: Metrics,
}

#[derive(Debug, Serialize)]
pub struct Adjustment {
    pub settings: Settings,
    pub metrics: Metrics,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct LargestDay {
    #[serde(with = "ssp_core::results::settings::iso_date")]
    pub date: time::Date,
    pub bytes: usize,
}

#[derive(Debug, Default, Serialize)]
pub struct Timing {
    pub run_ms: Option<f64>,
    pub adjust_ms: Option<f64>,
    pub measure_ms: Option<f64>,
    pub wall_ms: f64,
}
