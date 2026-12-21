use super::window::Window;

#[derive(Debug, Clone)]
pub(crate) struct Sma {
    window: Window,
}

impl Sma {
    pub(crate) fn new(period: usize) -> Self {
        Self {
            window: Window::new(period),
        }
    }

    pub(crate) fn push(&mut self, sample: Option<f64>) -> Option<f64> {
        self.window.push(sample);
        self.window.mean()
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Deviation {
    period: usize,
    window: Window,
}

impl Deviation {
    pub(crate) fn new(period: usize) -> Self {
        Self {
            period,
            window: Window::new(period),
        }
    }

    pub(crate) fn push(&mut self, sample: Option<f64>) -> Option<f64> {
        self.window.push(sample);
        self.window.deviation((self.period - 1) as f64)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Wma {
    period: usize,
    window: Window,
}

impl Wma {
    pub(crate) fn new(period: usize) -> Self {
        Self {
            period,
            window: Window::new(period),
        }
    }

    pub(crate) fn push(&mut self, sample: Option<f64>) -> Option<f64> {
        self.window.push(sample);
        let weighted: f64 = self
            .window
            .known()?
            .enumerate()
            .map(|(position, value)| (position + 1) as f64 * value)
            .sum();
        let weights = (self.period * (self.period + 1)) as f64 / 2.0;
        Some(weighted / weights)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Seeded {
    period: usize,
    weight: f64,
    sum: f64,
    count: usize,
    value: Option<f64>,
}

impl Seeded {
    fn new(period: usize, weight: f64) -> Self {
        Self {
            period,
            weight,
            sum: 0.0,
            count: 0,
            value: None,
        }
    }

    pub(crate) fn ema(period: usize) -> Self {
        Self::new(period, 2.0 / (period as f64 + 1.0))
    }

    pub(crate) fn wilder(period: usize) -> Self {
        Self::new(period, 1.0 / period as f64)
    }

    pub(crate) fn push(&mut self, sample: Option<f64>) -> Option<f64> {
        let Some(sample) = sample else {
            *self = Self::new(self.period, self.weight);
            return None;
        };
        self.value = match self.value {
            Some(value) => Some(self.weight * sample + (1.0 - self.weight) * value),
            None => {
                self.sum += sample;
                self.count += 1;
                (self.count == self.period).then(|| self.sum / self.period as f64)
            }
        };
        self.value
    }
}
