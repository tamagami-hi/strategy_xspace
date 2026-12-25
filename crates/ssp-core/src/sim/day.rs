use crate::costs::day::DayCharges;
use crate::costs::freeze::Slicing;
use crate::results::entry_iv::EntryIv;
use crate::results::events::Event;
use crate::results::fills::Fill;
use crate::results::floors::FillFloor;
use crate::results::trades::Trade;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayTotals {
    pub trades: i32,
    pub gross_pnl: Option<i64>,
    pub spread_slippage: Option<i64>,
    pub charges: Option<i64>,
    pub booked: DayCharges,
    pub net_pnl: Option<i64>,
    pub max_open_profit: i64,
    pub max_open_loss: i64,
    pub max_profit_ts: Option<i64>,
    pub max_loss_ts: Option<i64>,
    pub first_entry_ts: Option<i64>,
    pub unknown_charges: BTreeSet<&'static str>,
    pub unverified_rates: bool,
    pub charge_rows: BTreeSet<i64>,
    pub brokerage_rows: BTreeSet<i64>,
    pub brokerage_orders: BTreeMap<u32, Slicing>,
}

impl DayTotals {
    pub fn start() -> Self {
        Self {
            trades: 0,
            gross_pnl: Some(0),
            spread_slippage: Some(0),
            charges: None,
            booked: DayCharges::default(),
            net_pnl: None,
            max_open_profit: 0,
            max_open_loss: 0,
            max_profit_ts: None,
            max_loss_ts: None,
            first_entry_ts: None,
            unknown_charges: BTreeSet::new(),
            unverified_rates: false,
            charge_rows: BTreeSet::new(),
            brokerage_rows: BTreeSet::new(),
            brokerage_orders: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Day {
    pub fills: Vec<Fill>,
    pub trades: Vec<Trade>,
    pub events: Vec<Event>,
    pub totals: DayTotals,
    pub floors: BTreeMap<u32, FillFloor>,
    pub entry_ivs: Vec<EntryIv>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    pub realised: Option<i64>,
    pub unrealised: Option<i64>,
    pub open_positions: i16,
}
