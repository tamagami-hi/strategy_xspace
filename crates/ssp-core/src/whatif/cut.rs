use crate::archive::chain::columns::Side;
use crate::candles::chain::ChainFrame;
use crate::candles::frame::Cell;
use crate::greeks::implied_volatility;
use crate::whatif::average::{Moment, Settling};

const PAISE: f64 = 100.0;
const LEAST_A_SIDE: usize = 2;
const NEAREST: usize = 5;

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
        Settling::Whole => forward(prices, moment)?,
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
    let (height, tilt) = height_and_tilt(&points).ok_or(NoCut::FewStrikes)?;
    let wings = line(&points, -height).zip(line(&points, height));
    Ok(Cut {
        moment,
        forward,
        forward_gap,
        height,
        tilt,
        curve: wings.map(|(low, high)| (low + high) / 2.0 - height),
        points,
    })
}

pub(super) fn height_and_tilt(points: &[Point]) -> Option<(f64, f64)> {
    let below = points.partition_point(|point| point.x < 0.0);
    if below < LEAST_A_SIDE || points.len() - below < LEAST_A_SIDE {
        return None;
    }
    let height = line(points, 0.0)?;
    let near: Vec<Point> = points
        .iter()
        .filter(|point| point.x.abs() <= height)
        .copied()
        .collect();
    let tilt = match near.len() < 2 {
        true => slope(&points[below - 1..=below]),
        false => slope(&near),
    };
    Some((height, tilt))
}

fn forward(prices: &Prices, moment: Moment) -> Result<(f64, Option<f64>), NoCut> {
    let growth = (moment.rate * moment.years).exp();
    let mut traded: Vec<(f64, f64)> = prices
        .strikes
        .iter()
        .zip(prices.calls.iter().zip(&prices.puts))
        .filter_map(|(strike, (call, put))| Some((*strike, (*call)? - (*put)?)))
        .collect();
    traded.sort_by(|a, b| a.1.abs().total_cmp(&b.1.abs()));
    let implied = |(strike, difference): &(f64, f64)| strike + growth * difference;
    let forward = traded.first().map(implied).ok_or(NoCut::NoForward)?;
    let nearest = traded.get(..NEAREST).map(|nearest| {
        let mut forwards: Vec<f64> = nearest.iter().map(implied).collect();
        forwards.sort_by(f64::total_cmp);
        forwards[NEAREST / 2] - forward
    });
    Ok((forward, nearest))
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
    let above = points.partition_point(|point| point.x < x);
    let high = points.get(above)?;
    if high.x == x {
        return Some(high.sigma);
    }
    let low = points.get(above.checked_sub(1)?)?;
    let share = (x - low.x) / (high.x - low.x);
    Some(low.sigma + share * (high.sigma - low.sigma))
}

fn slope(points: &[Point]) -> f64 {
    let count = points.len() as f64;
    let mean_x = points.iter().map(|point| point.x).sum::<f64>() / count;
    let mean_sigma = points.iter().map(|point| point.sigma).sum::<f64>() / count;
    let (covariance, variance) = points
        .iter()
        .fold((0.0, 0.0), |(covariance, variance), point| {
            let x = point.x - mean_x;
            (
                covariance + x * (point.sigma - mean_sigma),
                variance + x * x,
            )
        });
    covariance / variance
}

impl Cut {
    pub fn at(&self, x: f64) -> Option<f64> {
        line(&self.points, x)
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
