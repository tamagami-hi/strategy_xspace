use super::ResultsError;
use super::table::{Columns, Table, field, optional, strings, values};
use arrow::array::{Array, ArrayRef, BooleanArray};
use arrow::datatypes::{DataType, Field, Int32Type};
use std::sync::Arc;

pub const SUMMARY_FILE: &str = "summary.parquet";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrialSummary {
    pub run_id: String,
    pub trial_index: i32,
    pub is_oos: Option<bool>,
    pub window_index: Option<i32>,
    pub parameters: String,
    pub metrics: String,
}

impl Table for TrialSummary {
    fn fields() -> Vec<Field> {
        vec![
            field("run_id", DataType::Utf8, false),
            field("trial_index", DataType::Int32, false),
            field("is_oos", DataType::Boolean, true),
            field("window_index", DataType::Int32, true),
            field("parameters", DataType::Utf8, false),
            field("metrics", DataType::Utf8, false),
        ]
    }

    fn columns(rows: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        let is_oos: BooleanArray = rows.iter().map(|row| row.is_oos).collect();
        Ok(vec![
            strings(rows.iter().map(|row| row.run_id.as_str())),
            values::<Int32Type, _>(rows.iter().map(|row| row.trial_index)),
            Arc::new(is_oos),
            optional::<Int32Type, _>(rows.iter().map(|row| row.window_index)),
            strings(rows.iter().map(|row| row.parameters.as_str())),
            strings(rows.iter().map(|row| row.metrics.as_str())),
        ])
    }

    fn rows(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        let (run_id, trial_index, is_oos) = (columns.strings(), columns.i32(), columns.bools());
        let (window, parameters, metrics) = (columns.i32(), columns.strings(), columns.strings());
        let row = |at: usize| Self {
            run_id: run_id.value(at).to_string(),
            trial_index: trial_index.value(at),
            is_oos: (!is_oos.is_null(at)).then(|| is_oos.value(at)),
            window_index: (!window.is_null(at)).then(|| window.value(at)),
            parameters: parameters.value(at).to_string(),
            metrics: metrics.value(at).to_string(),
        };
        Ok((0..columns.rows()).map(row).collect())
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/results/summary.rs"]
mod tests;
