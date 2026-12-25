pub mod average;
pub mod cells;
pub mod check;
pub mod choose;
pub mod clock;
pub mod cut;
pub mod days;
pub mod errors;
pub mod fast;
pub mod form;
pub mod held;
pub mod judge;
pub mod limits;
pub mod lock;
pub mod make;
pub mod marks;
pub mod measure;
pub mod numbers;
pub mod redraw;
pub mod report;
pub mod rule;
pub mod rules;
pub mod spot;
pub mod threads;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/made.rs"]
pub(crate) mod made;
