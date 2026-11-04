use super::averages::Seeded;
use super::window::Window;

const NEUTRAL_RSI: f64 = 50.0;
const FULL_RSI: f64 = 100.0;

#[derive(Debug, Clone)]
pub(crate) struct Rsi {
    previous: Option<f64>,
    gain: Seeded,
    loss: Seeded,
}

impl Rsi {
    pub(crate) fn new(period: usize) -> Self {
        Self {
            previous: None,
            gain: Seeded::wilder(period),
            loss: Seeded::wilder(period),
        }
    }

    pub(crate) fn push(&mut self, sample: Option<f64>) -> Option<f64> {
        let Some(sample) = sample else {
            self.previous = None;
            self.gain.push(None);
            self.loss.push(None);
            return None;
        };
        let change = sample - self.previous.replace(sample)?;
        let gain = self.gain.push(Some(change.max(0.0)));
        let loss = self.loss.push(Some((-change).max(0.0)));
        Some(strength(gain?, loss?))
    }
}

fn strength(gain: f64, loss: f64) -> f64 {
    match (gain == 0.0, loss == 0.0) {
        (true, true) => NEUTRAL_RSI,
        (false, true) => FULL_RSI,
        _ => FULL_RSI - FULL_RSI / (1.0 + gain / loss),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MacdPart {
    Line,
    Signal,
    Hist,
}

#[derive(Debug, Clone)]
pub(crate) struct Macd {
    fast: Seeded,
    slow: Seeded,
    signal: Seeded,
    part: MacdPart,
}

impl Macd {
    pub(crate) fn new(fast: usize, slow: usize, signal: usize, part: MacdPart) -> Self {
        Self {
            fast: Seeded::ema(fast),
            slow: Seeded::ema(slow),
            signal: Seeded::ema(signal),
            part,
        }
    }

    pub(crate) fn push(&mut self, sample: Option<f64>) -> Option<f64> {
        let fast = self.fast.push(sample);
        let slow = self.slow.push(sample);
        let line = fast.zip(slow).map(|(fast, slow)| fast - slow);
        let signal = self.signal.push(line);
        match self.part {
            MacdPart::Line => line,
            MacdPart::Signal => signal,
            MacdPart::Hist => Some(line? - signal?),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BandPart {
    Mid,
    Upper,
    Lower,
}

#[derive(Debug, Clone)]
pub(crate) struct Bollinger {
    period: usize,
    width: f64,
    window: Window,
    part: BandPart,
}

impl Bollinger {
    pub(crate) fn new(period: usize, width: f64, part: BandPart) -> Self {
        Self {
            period,
            width,
            window: Window::new(period),
            part,
        }
    }

    pub(crate) fn push(&mut self, sample: Option<f64>) -> Option<f64> {
        self.window.push(sample);
        let mid = self.window.mean()?;
        let spread = self.width * self.window.deviation(self.period as f64)?;
        Some(match self.part {
            BandPart::Mid => mid,
            BandPart::Upper => mid + spread,
            BandPart::Lower => mid - spread,
        })
    }
}
