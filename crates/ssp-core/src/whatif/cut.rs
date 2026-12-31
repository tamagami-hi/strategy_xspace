use crate::archive::chain::columns::Side;
use crate::candles::chain::ChainFrame;
use crate::candles::frame::Cell;
use crate::greeks::implied_volatility;
use crate::whatif::average::{Moment, Settling};

const PAISE: f64 = 100.0;
const LEAST_A_SIDE: usize = 2;
const NEAREST: usize = 5;
const TILT_WITHIN_HEIGHTS: f64 = 2.0;
const FAR_OUT: f64 = 1e6;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Prices {
    pub strikes: Vec<f64>,
    pub calls: Vec<Option<f64>>,
    pub puts: Vec<Option<f64>>,
}

impl Prices {
    pub fn traded(frame: &ChainFrame) -> Self {
        let price = |cell: &Cell| {
            cell.volume().filter(|traded| *traded > 0)?;
            let paise = cell.close().filter(|paise| *paise > 0)?;
            Some(paise as f64 / PAISE)
        };
        Self {
            strikes: frame
                .strikes
                .iter()
                .map(|strike| *strike as f64 / PAISE)
                .collect(),
            calls: frame.calls.iter().map(price).collect(),
            puts: frame.puts.iter().map(price).collect(),
        }
    }

    pub fn of(&self, side: Side) -> &[Option<f64>] {
        match side {
            Side::Call => &self.calls,
            Side::Put => &self.puts,
        }
    }

    fn place(&self, strike: f64) -> Option<usize> {
        let listed = |held: &f64| held.total_cmp(&strike);
        self.strikes.binary_search_by(listed).ok()
    }

    pub fn lists(&self, strike: f64) -> bool {
        self.place(strike).is_some()
    }

    pub fn price(&self, side: Side, strike: f64) -> Option<f64> {
        self.of(side).get(self.place(strike)?).copied().flatten()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub sigma: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cut {
    pub moment: Moment,
    pub forward: f64,
    pub forward_gap: Option<f64>,
    pub points: Vec<Point>,
    pub height: f64,
    pub tilt: f64,
    pub curve: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, thiserror::Error)]
pub enum NoCut {
    #[error("no strike's call and put both traded")]
    NoForward,
    #[error("fewer than two strikes traded on a side of the forward")]
    FewStrikes,
    #[error("nothing is left of the option's life")]
    Expired,
}

impl NoCut {
    pub fn name(self) -> &'static str {
        match self {
            Self::NoForward => "no_forward",
            Self::FewStrikes => "few_strikes",
            Self::Expired => "expired",
        }
    }
}

pub fn cut(prices: &Prices, moment: Moment) -> Result<Cut, NoCut> {
    if !(moment.tau > 0.0 && moment.years > 0.0) {
        return Err(NoCut::Expired);
    }
    let (forward, forward_gap) = match moment.settling {
        Settling::Whole => {
            let growth = (moment.rate * moment.years).exp();
            let implied = implied_forward(prices, growth).ok_or(NoCut::NoForward)?;
            (implied.forward, Some(implied.gap))
        }
        Settling::Part { .. } => (moment.index, None),
    };
    let points: Vec<Point> = prices
        .strikes
        .iter()
        .enumerate()
        .filter_map(|(at, strike)| {
            let strike = moment.settling.strike(*strike);
            let side = match strike < forward {
                true => Side::Put,
                false => Side::Call,
            };
            let price = prices.of(side)[at]? / moment.settling.share();
            (strike > 0.0).then(|| point(side, forward, strike, moment, price))?
        })
        .collect();
    Cut::through(points, moment, (forward, forward_gap)).ok_or(NoCut::FewStrikes)
}

fn curve(points: &[Point], height: f64) -> Option<f64> {
    let (low, high) = line(points, -height).zip(line(points, height))?;
    Some((low + high) / 2.0 - height)
}

pub(super) fn bend_in_heights(points: &[Point]) -> Option<f64> {
    let (height, _) = height_and_tilt(points)?;
    Some(curve(points, height)? / height)
}

pub(super) fn height_and_tilt(points: &[Point]) -> Option<(f64, f64)> {
    let below = points.partition_point(|point| point.x < 0.0);
    if below < LEAST_A_SIDE || points.len() - below < LEAST_A_SIDE {
        return None;
    }
    let height = line(points, 0.0)?;
    Some((height, tilt(points, height)))
}

fn tilt(points: &[Point], height: f64) -> f64 {
    let mut nearest: Vec<Point> = points.to_vec();
    nearest.sort_by(|a, b| a.x.abs().total_cmp(&b.x.abs()));
    let reach = TILT_WITHIN_HEIGHTS * height;
    let within = nearest.partition_point(|point| point.x.abs() <= reach);
    nearest.truncate(within.max(NEAREST));
    slope_beside_a_bend(&nearest, height)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Implied {
    pub(super) forward: f64,
    pub(super) gap: f64,
    pub(super) strikes: usize,
}

pub(super) fn implied_forward(prices: &Prices, growth: f64) -> Option<Implied> {
    let mut traded: Vec<(f64, f64)> = prices
        .strikes
        .iter()
        .zip(prices.calls.iter().zip(&prices.puts))
        .filter_map(|(strike, (call, put))| Some((*strike, (*call)? - (*put)?)))
        .collect();
    traded.sort_by(|a, b| a.1.abs().total_cmp(&b.1.abs()));
    let implied = |(strike, difference): &(f64, f64)| strike + growth * difference;
    let closest = traded.first().map(implied)?;
    let mut nearest: Vec<f64> = traded.iter().take(NEAREST).map(implied).collect();
    nearest.sort_by(f64::total_cmp);
    let (low, high) = (nearest[(nearest.len() - 1) / 2], nearest[nearest.len() / 2]);
    let forward = (low + high) / 2.0;
    Some(Implied {
        forward,
        gap: closest - forward,
        strikes: nearest.len(),
    })
}

fn point(side: Side, forward: f64, strike: f64, moment: Moment, price: f64) -> Option<Point> {
    let yearly =
        implied_volatility(side, forward, strike, moment.years, moment.rate, price).ok()?;
    Some(Point {
        x: (strike / forward).ln() / moment.tau.sqrt(),
        sigma: yearly * (moment.years / moment.tau).sqrt(),
    })
}

fn line(points: &[Point], x: f64) -> Option<f64> {
    drawn(points, x, |point| Some(point.sigma))
}

fn drawn(points: &[Point], x: f64, read: impl Fn(&Point) -> Option<f64>) -> Option<f64> {
    let above = points.partition_point(|point| point.x < x);
    let high = points.get(above)?;
    if high.x == x {
        return read(high);
    }
    let low = points.get(above.checked_sub(1)?)?;
    let share = (x - low.x) / (high.x - low.x);
    let (low, high) = (read(low)?, read(high)?);
    Some(low + share * (high - low))
}

fn slope_beside_a_bend(points: &[Point], height: f64) -> f64 {
    let count = points.len() as f64;
    let place = |point: &Point| point.x / height;
    let mean = |of: &dyn Fn(&Point) -> f64| points.iter().map(of).sum::<f64>() / count;
    let line = mean(&place);
    let bend = mean(&|point| place(point).powi(2));
    let sigma = mean(&|point| point.sigma);
    let sum = |of: &dyn Fn(f64, f64, f64) -> f64| {
        let off = |point: &Point| {
            let x = place(point);
            of(x - line, x * x - bend, point.sigma - sigma)
        };
        points.iter().map(off).sum::<f64>()
    };
    let (lines, bends, both) = (
        sum(&|line, _, _| line * line),
        sum(&|_, bend, _| bend * bend),
        sum(&|line, bend, _| line * bend),
    );
    let along_line = sum(&|line, _, sigma| line * sigma);
    let along_bend = sum(&|_, bend, sigma| bend * sigma);
    (along_line * bends - along_bend * both) / (lines * bends - both * both) / height
}

impl Cut {
    pub(super) fn through(
        points: Vec<Point>,
        moment: Moment,
        (forward, forward_gap): (f64, Option<f64>),
    ) -> Option<Self> {
        let (height, tilt) = height_and_tilt(&points)?;
        Some(Self {
            moment,
            forward,
            forward_gap,
            height,
            tilt,
            curve: curve(&points, height),
            points,
        })
    }

    pub(super) fn read(&self) -> impl Iterator<Item = &Point> {
        let points = self.points.iter();
        points.filter(|point| point.x.abs() < FAR_OUT)
    }

    pub fn at(&self, x: f64) -> Option<f64> {
        line(&self.points, x)
    }

    pub fn level_beyond(&self) -> Self {
        let at = |x: f64| move |point: &Point| Point { x, ..*point };
        let below = self.points.first().map(at(-FAR_OUT));
        let above = self.points.last().map(at(FAR_OUT));
        let held = below.into_iter().chain(self.points.iter().copied());
        Self {
            points: held.chain(above).collect(),
            ..self.clone()
        }
    }

    pub fn drawn_at(&self, x: f64, read: impl Fn(f64) -> Option<f64>) -> Option<f64> {
        drawn(&self.points, x, |point| read(point.x))
    }

    pub fn place(&self, strike: f64) -> Option<f64> {
        self.moment.place(strike, self.forward)
    }

    pub fn settles_at(&self) -> f64 {
        self.moment.settling.forward(self.forward)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/cut.rs"]
pub(crate) mod tests;
