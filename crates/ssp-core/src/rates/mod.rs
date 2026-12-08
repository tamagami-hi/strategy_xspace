pub mod files;
pub mod plan;
pub mod refusal;

#[cfg(test)]
#[path = "../../../../tests/unit/core/rates/files.rs"]
mod files_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/rates/plan.rs"]
mod plan_tests;
