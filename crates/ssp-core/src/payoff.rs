use crate::metrics::stats::distribution::normal_cdf;

pub const SPAN: f64 = 0.08;
pub const STEPS: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    Call { strike: f64 },
    Put { strike: f64 },
    Linear { carry: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Position {
    pub shape: Shape,
    pub units: f64,
    pub entry: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Extreme {
    Bounded(f64),
    Unbounded,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Interval {
    pub from: f64,
    pub to: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Payoff {
    pub positions: Vec<Position>,
    pub booked: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lognormal {
    pub forward: f64,
    pub sigma: f64,
    pub years: f64,
}

impl Shape {
    fn value(self, spot: f64) -> f64 {
        match self {
            Self::Call { strike } => (spot - strike).max(0.0),
            Self::Put { strike } => (strike - spot).max(0.0),
            Self::Linear { carry } => carry * spot,
        }
    }

    fn rise(self) -> f64 {
        match self {
            Self::Call { .. } => 1.0,
            Self::Put { .. } => 0.0,
            Self::Linear { carry } => carry,
        }
    }

    fn kink(self) -> Option<f64> {
        match self {
            Self::Call { strike } | Self::Put { strike } => Some(strike),
            Self::Linear { .. } => None,
        }
    }
}

impl Payoff {
    pub fn at_expiry(&self, spot: f64) -> f64 {
        let each = self.positions.iter();
        self.booked
            + each
                .map(|held| held.units * (held.shape.value(spot) - held.entry))
                .sum::<f64>()
    }

    fn points(&self) -> Vec<f64> {
        let mut points: Vec<f64> = self
            .positions
            .iter()
            .filter_map(|held| held.shape.kink())
            .filter(|strike| *strike > 0.0)
            .collect();
        points.push(0.0);
        points.sort_by(f64::total_cmp);
        points.dedup();
        points
    }

    fn rise_above(&self) -> f64 {
        let each = self.positions.iter();
        each.map(|held| held.units * held.shape.rise()).sum()
    }

    pub fn max_profit(&self) -> Extreme {
        match self.rise_above() > 0.0 {
            true => Extreme::Unbounded,
            false => Extreme::Bounded(self.extreme(f64::max)),
        }
    }

    pub fn max_loss(&self) -> Extreme {
        match self.rise_above() < 0.0 {
            true => Extreme::Unbounded,
            false => Extreme::Bounded(self.extreme(f64::min)),
        }
    }

    fn extreme(&self, pick: fn(f64, f64) -> f64) -> f64 {
        let values = self.points().into_iter().map(|spot| self.at_expiry(spot));
        values.reduce(pick).unwrap_or(self.booked)
    }

    pub fn profitable(&self) -> Vec<Interval> {
        let points = self.points();
        let mut found: Vec<Interval> = Vec::new();
        for pair in points.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            let (start, end) = (self.at_expiry(from), self.at_expiry(to));
            let crossing = || from + start * (to - from) / (start - end);
            let interval = match (start > 0.0, end > 0.0) {
                (true, true) => Some((from, Some(to))),
                (true, false) => Some((from, Some(crossing()))),
                (false, true) => Some((crossing(), Some(to))),
                (false, false) => None,
            };
            if let Some((from, to)) = interval {
                joined(&mut found, Interval { from, to });
            }
        }
        if let Some(tail) = self.tail(points.last().copied().unwrap_or(0.0)) {
            joined(&mut found, tail);
        }
        found
    }

    fn tail(&self, from: f64) -> Option<Interval> {
        let (start, rise) = (self.at_expiry(from), self.rise_above());
        let crossing = from - start / rise;
        match (start > 0.0, rise) {
            (true, rise) if rise >= 0.0 => Some(Interval { from, to: None }),
            (true, _) => Some(Interval {
                from,
                to: Some(crossing),
            }),
            (false, rise) if rise > 0.0 => Some(Interval {
                from: crossing,
                to: None,
            }),
            (false, _) => None,
        }
    }

    pub fn breakevens(&self) -> Vec<f64> {
        let mut edges = Vec::new();
        for interval in self.profitable() {
            if interval.from > 0.0 {
                edges.push(interval.from);
            }
            edges.extend(interval.to);
        }
        edges
    }
}

fn joined(found: &mut Vec<Interval>, next: Interval) {
    match found.last_mut() {
        Some(last) if last.to == Some(next.from) => last.to = next.to,
        _ => found.push(next),
    }
}

pub fn risk_reward(profit: Extreme, loss: Extreme) -> Option<f64> {
    match (profit, loss) {
        (Extreme::Bounded(profit), Extreme::Bounded(loss)) if profit > 0.0 && loss < 0.0 => {
            Some(profit / -loss)
        }
        _ => None,
    }
}

impl Lognormal {
    fn below(&self, spot: Option<f64>) -> f64 {
        match spot {
            None => 1.0,
            Some(spot) if spot <= 0.0 => 0.0,
            Some(spot) => {
                let spread = self.sigma * self.years.sqrt();
                let drift = self.sigma * self.sigma * self.years / 2.0;
                normal_cdf(((spot / self.forward).ln() + drift) / spread)
            }
        }
    }

    pub fn chance(&self, interval: &Interval) -> f64 {
        self.below(interval.to) - self.below(Some(interval.from))
    }
}

pub fn pop(payoff: &Payoff, lognormal: &Lognormal) -> f64 {
    let each = payoff.profitable();
    each.iter().map(|interval| lognormal.chance(interval)).sum()
}

pub fn spot_range(centre: f64) -> Vec<f64> {
    let step = 2.0 * SPAN / STEPS as f64;
    (0..=STEPS)
        .map(|at| centre * (1.0 - SPAN + step * at as f64))
        .collect()
}

#[cfg(test)]
#[path = "../../../tests/unit/core/payoff.rs"]
mod tests;
