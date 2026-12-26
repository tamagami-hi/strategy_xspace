#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Told {
    pub(super) level: f64,
    pub(super) by: f64,
    pub(super) along: f64,
    pub(super) grown: f64,
}

impl Told {
    pub fn at(&self, answer: f64) -> f64 {
        (self.level + answer * self.by * self.along) * self.grown
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/told.rs"]
mod tests;
