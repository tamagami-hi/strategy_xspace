use crate::replay::grid::{candle_grid, grid_view};
use crate::replay::series::chain_view;
use crate::replay::stock::{STOCKS, StockDay};
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::PriceField;
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::archive::layout::{MatrixKind, Underlying};
use ssp_core::archive::matrix::columns::Leg;
use ssp_core::candles::replay_day::CandleReplayDay;
use ssp_core::exchange::INDIA_VIX;
use ssp_core::view::matrix::MatrixSnapshot;
use ssp_core::view::{Holds, View};
use std::sync::{Arc, Weak};
use time::Date;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Watched {
    Index(Underlying),
    Stock(String),
}

#[derive(Debug, Clone)]
pub enum ReplayDay {
    Chain(Arc<DayColumns>),
    Stock(Arc<StockDay>),
    Candles(Arc<CandleReplayDay>),
}

#[derive(Debug, Clone)]
pub enum HeldDay {
    Chain(Weak<DayColumns>),
    Stock(Weak<StockDay>),
    Candles(Weak<CandleReplayDay>),
}

const ONE_SECOND: u64 = 1;

impl ReplayDay {
    pub fn seconds(&self) -> Vec<u64> {
        match self {
            Self::Chain(day) => (0..day.len()).map(|frame| day.second(frame)).collect(),
            Self::Stock(day) => day.seconds(),
            Self::Candles(day) => day.seconds(),
        }
    }

    pub fn step_seconds(&self) -> u64 {
        match self {
            Self::Chain(_) | Self::Stock(_) => ONE_SECOND,
            Self::Candles(day) => day.step_seconds(),
        }
    }

    pub fn grid_view(&self, seconds: &[u64]) -> Value {
        match self {
            Self::Chain(_) | Self::Stock(_) => grid_view(seconds),
            Self::Candles(day) => candle_grid(seconds, day.step_seconds()),
        }
    }

    pub fn chain_view(&self) -> Value {
        match self {
            Self::Chain(day) => chain_view(day),
            Self::Stock(_) => Value::Null,
            Self::Candles(day) => match day.expiry() {
                Some(expiry) if day.has_chain() => json!({
                    "expiry": expiry.to_string(),
                    "strikes": day.strikes(),
                }),
                _ => Value::Null,
            },
        }
    }

    pub fn date(&self) -> Date {
        match self {
            Self::Chain(day) => day.date(),
            Self::Stock(day) => day.days().date(),
            Self::Candles(day) => day.days().date(),
        }
    }

    pub fn held(&self) -> HeldDay {
        match self {
            Self::Chain(day) => HeldDay::Chain(Arc::downgrade(day)),
            Self::Stock(day) => HeldDay::Stock(Arc::downgrade(day)),
            Self::Candles(day) => HeldDay::Candles(Arc::downgrade(day)),
        }
    }
}

impl HeldDay {
    pub fn step_seconds(&self) -> u64 {
        self.upgrade().map_or(ONE_SECOND, |day| day.step_seconds())
    }

    pub fn upgrade(&self) -> Option<ReplayDay> {
        match self {
            Self::Chain(day) => day.upgrade().map(ReplayDay::Chain),
            Self::Stock(day) => day.upgrade().map(ReplayDay::Stock),
            Self::Candles(day) => day.upgrade().map(ReplayDay::Candles),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priced {
    Chain,
    Stock {
        row: usize,
    },
    Spots {
        kind: MatrixKind,
        vix: Option<usize>,
    },
}

const SPOT_ROW: usize = 0;

impl Priced {
    pub fn of_day(day: &ReplayDay) -> Self {
        match day {
            ReplayDay::Chain(_) => Self::Chain,
            ReplayDay::Stock(stock) => Self::Stock { row: stock.row() },
            ReplayDay::Candles(candles) => Self::of_candles(candles),
        }
    }

    pub fn of_candles(day: &CandleReplayDay) -> Self {
        let days = day.days();
        let Some(matrix) = days.matrices().first().filter(|_| !day.has_chain()) else {
            return Self::Chain;
        };
        Self::Spots {
            kind: matrix.kind(),
            vix: matrix.row_of(INDIA_VIX),
        }
    }

    pub fn spot_at<D: Holds>(self, view: &View<D>, second: u64) -> Option<i64> {
        match self {
            Self::Chain => view.at(second).and_then(|snapshot| snapshot.spot()),
            Self::Stock { row } => view
                .matrix_at(STOCKS, second)
                .and_then(|snapshot| snapshot.price(row, Leg::Spot, PriceField::Ltp)),
            Self::Spots { kind, .. } => view
                .matrix_at(kind, second)
                .and_then(|snapshot| snapshot.price(SPOT_ROW, Leg::Spot, PriceField::Ltp)),
        }
    }

    pub fn spot_by<D: Holds>(self, view: &View<D>, second: u64) -> Option<i64> {
        let (kind, row) = match self {
            Self::Chain => {
                let latest = view.latest()?;
                let columns = latest.columns();
                return columns.spot(columns.at_or_before(second)?);
            }
            Self::Stock { row } => (STOCKS, row),
            Self::Spots { kind, .. } => (kind, SPOT_ROW),
        };
        let snapshot = view.matrix_by(kind, second)?;
        snapshot.price(row, Leg::Spot, PriceField::Ltp)
    }

    pub fn spot_and_vix<D: Holds>(self, view: &View<D>) -> (Option<i64>, Option<i64>) {
        match self {
            Self::Chain => {
                let latest = view.latest();
                (
                    latest.and_then(|snapshot| snapshot.spot()),
                    latest.and_then(|snapshot| snapshot.vix()),
                )
            }
            Self::Stock { row } => {
                let latest = view.matrix_latest(STOCKS);
                let spot =
                    latest.and_then(|snapshot| snapshot.price(row, Leg::Spot, PriceField::Ltp));
                (spot, None)
            }
            Self::Spots { kind, vix } => {
                let latest = view.matrix_latest(kind);
                let price = |row| {
                    let price = |snapshot: &MatrixSnapshot<'_>| {
                        snapshot.price(row, Leg::Spot, PriceField::Ltp)
                    };
                    latest.as_ref().and_then(price)
                };
                (price(SPOT_ROW), vix.and_then(price))
            }
        }
    }
}
