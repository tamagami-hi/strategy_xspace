use crate::whatif::cut::Cut;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bending {
    height: f64,
    tilt: f64,
    bend: f64,
    gone: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bent {
    start: f64,
    tilt: f64,
    height: f64,
    grown: f64,
}

impl Bending {
    pub fn of(cut: &Cut, left: f64) -> Option<Self> {
        Some(Self {
            height: cut.height,
            tilt: cut.tilt,
            bend: cut.curve?,
            gone: cut.moment.tau / left,
        })
    }

    pub fn by(self, number: f64) -> Bent {
        let grown = self.gone.powf(number);
        Bent {
            start: self.height,
            tilt: self.tilt,
            height: self.height - (grown - 1.0) * self.bend,
            grown,
        }
    }
}

impl Bent {
    pub fn height(&self) -> f64 {
        self.height
    }

    pub fn noise(&self) -> f64 {
        ((1.0 + self.grown.powi(2)) / 2.0).sqrt()
    }

    pub fn of(&self, x: f64, sigma: f64) -> f64 {
        let lean = self.tilt * x;
        let rest = sigma - self.start - lean;
        self.height + lean * self.grown.sqrt() + rest * self.grown
    }

    pub fn at(&self, cut: &Cut, x: f64) -> Option<f64> {
        Some(self.of(x, cut.at(x)?))
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/bent.rs"]
mod tests;
