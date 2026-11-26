use crate::replay::series::chain_view;
use crate::replay::stock::{STOCKS, StockDay};
use serde_json::Value;
use ssp_core::archive::chain::columns::PriceField;
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::archive::layout::Underlying;
use ssp_core::archive::matrix::columns::Leg;
use ssp_core::view::{Holds, View};
use std::sync::{Arc, Weak};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Watched {
    Index(Underlying),
    Stock(String),
}

#[derive(Debug, Clone)]
pub enum ReplayDay {
    Chain(Arc<DayColumns>),
    Stock(Arc<StockDay>),
}

#[derive(Debug, Clone)]
pub enum HeldDay {
    Chain(Weak<DayColumns>),
    Stock(Weak<StockDay>),
}

impl ReplayDay {
    pub fn seconds(&self) -> Vec<u64> {
        match self {
            Self::Chain(day) => (0..day.len()).map(|frame| day.second(frame)).collect(),
            Self::Stock(day) => day.seconds(),
        }
    }

    pub fn chain_view(&self) -> Value {
        match self {
            Self::Chain(day) => chain_view(day),
            Self::Stock(_) => Value::Null,
        }
    }

    pub fn held(&self) -> HeldDay {
        match self {
            Self::Chain(day) => HeldDay::Chain(Arc::downgrade(day)),
            Self::Stock(day) => HeldDay::Stock(Arc::downgrade(day)),
        }
    }
}

impl HeldDay {
    pub fn upgrade(&self) -> Option<ReplayDay> {
        match self {
            Self::Chain(day) => day.upgrade().map(ReplayDay::Chain),
            Self::Stock(day) => day.upgrade().map(ReplayDay::Stock),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priced {
    Chain,
    Stock { row: usize },
}

impl Priced {
    pub fn spot_at<D: Holds>(self, view: &View<'_, D>, second: u64) -> Option<i64> {
        match self {
            Self::Chain => view.at(second).and_then(|snapshot| snapshot.spot()),
            Self::Stock { row } => view
                .matrix_at(STOCKS, second)
                .and_then(|snapshot| snapshot.price(row, Leg::Spot, PriceField::Ltp)),
        }
    }

    pub fn spot_and_vix<D: Holds>(self, view: &View<'_, D>) -> (Option<i64>, Option<i64>) {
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
        }
    }
}
