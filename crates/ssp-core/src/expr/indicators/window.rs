use std::collections::VecDeque;

#[derive(Debug, Clone)]
pub(crate) struct Window {
    size: usize,
    samples: VecDeque<Option<f64>>,
    unknown: usize,
}

impl Window {
    pub(crate) fn new(size: usize) -> Self {
        Self {
            size,
            samples: VecDeque::new(),
            unknown: 0,
        }
    }

    pub(crate) fn push(&mut self, sample: Option<f64>) {
        if self.samples.len() == self.size && self.samples.pop_front().flatten().is_none() {
            self.unknown -= 1;
        }
        if sample.is_none() {
            self.unknown += 1;
        }
        self.samples.push_back(sample);
    }

    pub(crate) fn known(&self) -> Option<impl Iterator<Item = f64> + Clone + '_> {
        let full = self.samples.len() == self.size && self.unknown == 0;
        full.then(|| self.samples.iter().flatten().copied())
    }

    pub(crate) fn mean(&self) -> Option<f64> {
        Some(self.known()?.sum::<f64>() / self.size as f64)
    }

    pub(crate) fn highest(&self) -> Option<f64> {
        self.known()?.reduce(f64::max)
    }

    pub(crate) fn lowest(&self) -> Option<f64> {
        self.known()?.reduce(f64::min)
    }

    pub(crate) fn deviation(&self, divisor: f64) -> Option<f64> {
        let mean = self.mean()?;
        let squares: f64 = self.known()?.map(|sample| (sample - mean).powi(2)).sum();
        Some((squares / divisor).sqrt())
    }
}
