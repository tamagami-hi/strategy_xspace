use super::cpcv::{CpcvPaths, PathSharpe};
use super::cscv::Selection;
use super::degradation::Degradation;
use super::haircut::Haircuts;
use super::plateau::Plateau;
use crate::results::ResultsError;
use crate::results::table::{Columns, Table, field, values};
use arrow::array::ArrayRef;
use arrow::datatypes::{DataType, Field, Float64Type, Int32Type};
use serde::Serialize;

pub const VALIDATION_FILE: &str = "validation.json";
pub const CSCV_FILE: &str = "cscv.parquet";
pub const CPCV_FILE: &str = "cpcv.parquet";
pub const SHARPE_OF_PNL: &str = "pnl_no_risk_free_deduction";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Unknown {
    Stopped,
    TrialLeftOut,
    ObjectiveUnknown,
    ConstantSeries,
    TooFewSessions,
    TooFewTrials,
    TooManySplits,
    GroupsNotEven,
    GroupsAboveSessions,
    RaggedSeries,
    NoPValue,
    NoSharpeError,
    SharpeNotPositive,
    NoInSampleSpread,
    OffTheGrid,
    NoNeighbours,
    CarriesPositions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    pub total: usize,
    pub left_out: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Figure<T> {
    pub trials_total: usize,
    pub trials_left_out: usize,
    pub value: Option<T>,
    pub unknown: Option<Unknown>,
}

impl<T> Figure<T> {
    pub fn of(counts: Counts, found: Result<T, Unknown>) -> Self {
        let (value, unknown) = match found {
            Ok(value) => (Some(value), None),
            Err(reason) => (None, Some(reason)),
        };
        Self {
            trials_total: counts.total,
            trials_left_out: counts.left_out,
            value,
            unknown,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Best {
    pub trial_index: i32,
    pub objective_value: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct AdjustedP {
    pub trial_index: i32,
    pub t: f64,
    pub p_value: f64,
    pub holm: f64,
    pub benjamini_hochberg: f64,
    pub benjamini_yekutieli: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct DeflatedSharpe {
    pub probability: f64,
    pub threshold: f64,
    pub sharpe: f64,
    pub benchmark: f64,
    pub trials: usize,
    pub effective_trials: f64,
    pub average_correlation: Option<f64>,
    pub sharpe_variance: f64,
    pub skew: Option<f64>,
    pub kurtosis: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct BacktestLength {
    pub years: f64,
    pub years_available: f64,
    pub annual_sharpe: f64,
    pub effective_trials: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Hurdle {
    pub t: f64,
    pub hurdle: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Overfitting {
    pub pbo: f64,
    pub threshold: f64,
    pub groups: usize,
    pub combinations: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScopeFigures {
    pub window: Option<i32>,
    pub trials_total: usize,
    pub trials_left_out: usize,
    pub family_trials: usize,
    pub family_left_out: usize,
    pub flat_trials: usize,
    pub sessions: usize,
    pub sessions_left_out: usize,
    pub sessions_per_year: Option<f64>,
    pub carries_positions: bool,
    pub best: Option<Best>,
    pub adjusted_p_values: Figure<Vec<AdjustedP>>,
    pub deflated_sharpe: Figure<DeflatedSharpe>,
    pub backtest_length: Figure<BacktestLength>,
    pub haircut: Figure<Haircuts>,
    pub t_hurdle: Figure<Hurdle>,
    pub pbo: Figure<Overfitting>,
    pub degradation: Figure<Degradation>,
    pub out_of_sample_loss: Figure<f64>,
    pub cpcv_paths: Figure<CpcvPaths>,
    pub plateau: Figure<Plateau>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ValidationReport {
    pub sharpe_basis: &'static str,
    pub objective: String,
    pub scopes: Vec<ScopeFigures>,
}

pub fn cscv_file(window: Option<i32>) -> String {
    match window {
        None => CSCV_FILE.to_string(),
        Some(window) => format!("cscv.{window}.parquet"),
    }
}

pub fn cpcv_file(window: Option<i32>) -> String {
    match window {
        None => CPCV_FILE.to_string(),
        Some(window) => format!("cpcv.{window}.parquet"),
    }
}

impl Table for PathSharpe {
    fn fields() -> Vec<Field> {
        vec![
            field("path", DataType::Int32, false),
            field("sharpe", DataType::Float64, false),
        ]
    }

    fn columns(rows: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        Ok(vec![
            values::<Int32Type, _>(rows.iter().map(|row| row.path)),
            values::<Float64Type, _>(rows.iter().map(|row| row.sharpe)),
        ])
    }

    fn rows(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        let path = columns.i32();
        let sharpe = columns.primitive::<Float64Type>();
        let row = |at: usize| Self {
            path: path.value(at),
            sharpe: sharpe.value(at),
        };
        Ok((0..columns.rows()).map(row).collect())
    }
}

impl Table for Selection {
    fn fields() -> Vec<Field> {
        vec![
            field("in_sample", DataType::Float64, false),
            field("out_of_sample", DataType::Float64, false),
            field("logit", DataType::Float64, false),
        ]
    }

    fn columns(rows: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        Ok(vec![
            values::<Float64Type, _>(rows.iter().map(|row| row.in_sample)),
            values::<Float64Type, _>(rows.iter().map(|row| row.out_of_sample)),
            values::<Float64Type, _>(rows.iter().map(|row| row.logit)),
        ])
    }

    fn rows(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        let inside = columns.primitive::<Float64Type>();
        let outside = columns.primitive::<Float64Type>();
        let logit = columns.primitive::<Float64Type>();
        let row = |at: usize| Self {
            in_sample: inside.value(at),
            out_of_sample: outside.value(at),
            logit: logit.value(at),
        };
        Ok((0..columns.rows()).map(row).collect())
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/validation/report.rs"]
mod tests;
