use super::averages::Seeded;
use crate::expr::market::Bar;

const FULL_SCALE: f64 = 100.0;
const UP: f64 = 1.0;
const DOWN: f64 = -1.0;

fn true_range(bar: &Bar, previous_close: Option<f64>) -> f64 {
    let (high, low) = (bar.high as f64, bar.low as f64);
    previous_close.map_or(high - low, |close| {
        (high - low)
            .max((high - close).abs())
            .max((low - close).abs())
    })
}

#[derive(Debug, Clone)]
pub(crate) struct Atr {
    previous_close: Option<f64>,
    average: Seeded,
}

impl Atr {
    pub(crate) fn new(period: usize) -> Self {
        Self {
            previous_close: None,
            average: Seeded::wilder(period),
        }
    }

    pub(crate) fn push(&mut self, bar: &Bar) -> Option<f64> {
        let range = true_range(bar, self.previous_close.replace(bar.close as f64));
        self.average.push(Some(range))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SupertrendPart {
    Line,
    Direction,
}

#[derive(Debug, Clone, Copy)]
struct Bands {
    upper: f64,
    lower: f64,
    close: f64,
}

#[derive(Debug, Clone)]
pub(crate) struct Supertrend {
    atr: Atr,
    multiple: f64,
    previous: Option<Bands>,
    direction: Option<f64>,
    part: SupertrendPart,
}

impl Supertrend {
    pub(crate) fn new(period: usize, multiple: f64, part: SupertrendPart) -> Self {
        Self {
            atr: Atr::new(period),
            multiple,
            previous: None,
            direction: None,
            part,
        }
    }

    pub(crate) fn is_line(&self) -> bool {
        self.part == SupertrendPart::Line
    }

    pub(crate) fn push(&mut self, bar: &Bar) -> Option<f64> {
        let reach = self.multiple * self.atr.push(bar)?;
        let middle = (bar.high as f64 + bar.low as f64) / 2.0;
        let close = bar.close as f64;
        let (upper, lower) = (middle + reach, middle - reach);
        let Some(previous) = self.previous else {
            self.previous = Some(Bands {
                upper,
                lower,
                close,
            });
            return None;
        };
        let bands = Bands {
            upper: if upper < previous.upper || previous.close > previous.upper {
                upper
            } else {
                previous.upper
            },
            lower: if lower > previous.lower || previous.close < previous.lower {
                lower
            } else {
                previous.lower
            },
            close,
        };
        let direction = match self.direction {
            None if close > middle => UP,
            None => DOWN,
            Some(_) if close > previous.upper => UP,
            Some(_) if close < previous.lower => DOWN,
            Some(held) => held,
        };
        self.previous = Some(bands);
        self.direction = Some(direction);
        Some(match self.part {
            SupertrendPart::Direction => direction,
            SupertrendPart::Line if direction == UP => bands.lower,
            SupertrendPart::Line => bands.upper,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AdxPart {
    Adx,
    PlusDi,
    MinusDi,
}

#[derive(Debug, Clone)]
struct WilderSum {
    period: usize,
    seen: usize,
    sum: f64,
}

impl WilderSum {
    fn new(period: usize) -> Self {
        Self {
            period,
            seen: 0,
            sum: 0.0,
        }
    }

    fn push(&mut self, sample: f64) -> Option<f64> {
        self.seen += 1;
        if self.seen <= self.period {
            self.sum += sample;
        } else {
            self.sum += sample - self.sum / self.period as f64;
        }
        (self.seen >= self.period).then_some(self.sum)
    }
}

fn directional_moves(bar: &Bar, previous: &Bar) -> (f64, f64) {
    let up = (bar.high - previous.high) as f64;
    let down = (previous.low - bar.low) as f64;
    let plus = if up > down && up > 0.0 { up } else { 0.0 };
    let minus = if down > up && down > 0.0 { down } else { 0.0 };
    (plus, minus)
}

#[derive(Debug, Clone)]
pub(crate) struct Adx {
    previous: Option<Bar>,
    range: WilderSum,
    plus: WilderSum,
    minus: WilderSum,
    average: Seeded,
    part: AdxPart,
}

impl Adx {
    pub(crate) fn new(period: usize, part: AdxPart) -> Self {
        Self {
            previous: None,
            range: WilderSum::new(period),
            plus: WilderSum::new(period),
            minus: WilderSum::new(period),
            average: Seeded::wilder(period),
            part,
        }
    }

    pub(crate) fn push(&mut self, bar: &Bar) -> Option<f64> {
        let previous = self.previous.replace(*bar)?;
        let (plus, minus) = directional_moves(bar, &previous);
        let range = self
            .range
            .push(true_range(bar, Some(previous.close as f64)));
        let plus = self.plus.push(plus);
        let minus = self.minus.push(minus);
        let range = range.filter(|sum| *sum > 0.0)?;
        let plus_di = FULL_SCALE * plus? / range;
        let minus_di = FULL_SCALE * minus? / range;
        let total = plus_di + minus_di;
        let index = (total > 0.0).then(|| FULL_SCALE * (plus_di - minus_di).abs() / total);
        let adx = self.average.push(index);
        match self.part {
            AdxPart::Adx => adx,
            AdxPart::PlusDi => Some(plus_di),
            AdxPart::MinusDi => Some(minus_di),
        }
    }
}
