pub mod after;
pub mod after_report;
pub mod alone;
pub mod average;
pub mod back;
pub mod between;
pub mod cells;
pub mod check;
pub mod choose;
pub mod clock;
pub mod cut;
pub mod days;
pub mod decay;
pub mod decay_report;
pub mod dials_report;
pub mod errors;
pub mod fast;
pub mod form;
pub mod held;
pub mod inputs;
pub mod judge;
pub mod limits;
pub mod lock;
pub mod make;
pub mod marks;
pub mod measure;
pub mod memory;
pub mod nights;
pub mod numbers;
pub mod openings;
pub mod own;
pub mod past_day;
pub mod quotes;
pub mod redraw;
pub mod report;
pub mod rule;
pub mod rules;
pub mod search;
pub mod span;
pub mod spot;
mod spots;
pub mod spreads;
pub mod still;
pub mod threads;
pub mod times;
pub mod two_clocks;
pub mod verdicts;
pub mod versions;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/made.rs"]
pub(crate) mod made;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/quoted.rs"]
pub(crate) mod quoted;
