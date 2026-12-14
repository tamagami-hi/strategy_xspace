use super::day::Held;
use crate::results::events::Event;
use crate::results::fills::Fill;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayState {
    pub second: Option<u64>,
    pub positions: Vec<Held>,
    pub realised: Option<i64>,
    pub unrealised: Option<i64>,
    pub charges: Option<i64>,
    pub slippage: Option<i64>,
    pub pct_slippage: Option<i64>,
    pub brokerage_floor: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewSince {
    pub fills: Vec<Fill>,
    pub events: Vec<Event>,
}
