use crate::whatif::paths::Paths;

impl Paths {
    pub fn with_one_gap(&self, since_the_start: Vec<f64>) -> Self {
        Self {
            fades: self.fades.clone().with_one_gap(since_the_start),
            ..self.clone()
        }
    }
}
