use crate::whatif::lock::sha256_hex;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Limits {
    pub worse_by: f64,
    pub least_days: usize,
    pub near_options: f64,
    pub far_options: f64,
    pub far_options_without: f64,
    pub best_days_left_out: usize,
    pub year_left_out: i32,
}

impl Limits {
    pub const PLAN: Self = Self {
        worse_by: 0.05,
        least_days: 20,
        near_options: 0.075,
        far_options: 0.10,
        far_options_without: 0.15,
        best_days_left_out: 2,
        year_left_out: 2020,
    };

    pub fn sha256(&self) -> String {
        sha256_hex(&serde_json::to_vec(self).unwrap_or_default())
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/limits.rs"]
mod tests;
