pub mod adjusted;
pub mod cpcv;
pub mod cscv;
pub mod deflated;
pub mod degradation;
pub mod figures;
#[cfg(test)]
#[path = "../../../../tests/unit/core/validation/fixture.rs"]
pub(crate) mod fixture;
mod frame;
pub mod haircut;
pub mod plateau;
pub mod report;
