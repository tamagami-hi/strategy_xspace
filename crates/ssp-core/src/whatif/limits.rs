use crate::whatif::lock::sha256_hex;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Limits {
    pub gain_on_all_days: f64,
    pub gain_on_fast_days: f64,
    pub redraws_above_zero: f64,
    pub fast_days_won: f64,
    pub best_days_left_out: usize,
    pub year_left_out: i32,
    pub worst_group: f64,
    pub far_options: f64,
    pub settled_options_count: bool,
    pub wins_by_luck: Option<f64>,
}

impl Limits {
    pub const PLAN: Self = Self {
        gain_on_all_days: 0.05,
        gain_on_fast_days: 0.15,
        redraws_above_zero: 0.95,
        fast_days_won: 0.60,
        best_days_left_out: 2,
        year_left_out: 2020,
        worst_group: 0.05,
        far_options: 0.10,
        settled_options_count: true,
        wins_by_luck: None,
    };
    pub const WITHOUT_SETTLED: Self = Self {
        settled_options_count: false,
        wins_by_luck: Some(0.025),
        ..Self::PLAN
    };

    pub fn sha256(&self) -> String {
        sha256_hex(&serde_json::to_vec(self).unwrap_or_default())
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/limits.rs"]
mod tests;
