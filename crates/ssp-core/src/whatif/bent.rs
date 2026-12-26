use crate::whatif::cut::Cut;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bent<'a> {
    cut: &'a Cut,
    height: f64,
    grown: f64,
}

impl<'a> Bent<'a> {
    pub fn new(cut: &'a Cut, left: f64, number: f64) -> Option<Self> {
        Some(Self::grown(
            cut,
            cut.curve?,
            (cut.moment.tau / left).powf(number),
        ))
    }

    fn grown(cut: &'a Cut, bend: f64, grown: f64) -> Self {
        Self {
            cut,
            height: cut.height - (grown - 1.0) * bend,
            grown,
        }
    }

    pub fn height(&self) -> f64 {
        self.height
    }

    pub fn noise(&self) -> f64 {
        ((1.0 + self.grown.powi(2)) / 2.0).sqrt()
    }

    pub fn at(&self, x: f64) -> Option<f64> {
        let lean = self.cut.tilt * x;
        let rest = self.cut.at(x)? - self.cut.height - lean;
        Some(self.height + lean * self.grown.sqrt() + rest * self.grown)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/bent.rs"]
mod tests;
