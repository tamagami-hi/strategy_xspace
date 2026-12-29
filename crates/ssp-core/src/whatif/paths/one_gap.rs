use crate::whatif::paths::Paths;

impl Paths {
    pub fn with_one_gap(&self, since_the_start: Vec<f64>) -> Self {
        Self {
            fades: self.fades.clone().with_one_gap(since_the_start),
            ..self.clone()
        }
    }

    pub fn without_the(&self, of: usize) -> Self {
        Self {
            fades: self.fades.clone().without(of),
            ..self.clone()
        }
    }

    pub fn with_the_height_of(&self, other: &Self) -> Self {
        Self {
            height: other.height.clone(),
            grown: other.grown.clone(),
            ..self.clone()
        }
    }
}
