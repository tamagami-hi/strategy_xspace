use crate::replay::book::Contract;
use crate::replay::day::ReplayDay;
use crate::replay::grid::MILLIS;
use crate::replay::manual::Manual;
use crate::replay::payoff::{Figures, priced};
use crate::replay::payoff_market::{Cause, Market, Tables};
use ssp_core::archive::chain::columns::Side;
use ssp_core::candles::replay_day::CandleReplayDay;
use ssp_core::view::Snapshot;
use std::sync::Arc;

const NO_CHAIN: &str = "the day has no option chain";
const NO_FRAME: &str = "no chain frame is captured by the second";

#[derive(Debug, Clone)]
pub enum OptionPricing {
    Chain,
    Candles(Arc<CandleReplayDay>),
    NoChain,
}

impl OptionPricing {
    pub fn of(day: &ReplayDay) -> Self {
        match day {
            ReplayDay::Chain(_) => Self::Chain,
            ReplayDay::Candles(day) => Self::Candles(Arc::clone(day)),
            ReplayDay::Stock(_) => Self::NoChain,
        }
    }
}

pub(in crate::replay) fn options_held(manual: &Manual<'_>, second: u64) -> Vec<(Side, i64)> {
    let book = manual.book_at(second);
    let options = book
        .legs()
        .iter()
        .filter_map(|leg| match leg.instrument.contract {
            Contract::Option { side, strike_paise } => Some((side, strike_paise)),
            Contract::Future => None,
        });
    options.collect()
}

fn market_at(manual: &Manual<'_>, chain: Option<Snapshot<'_>>, second: u64) -> Market {
    let rows = manual.rows();
    let tables = Tables {
        rates: &rows.rates,
        sessions: &rows.sessions,
        date: rows.date,
        exchange: rows.exchange,
    };
    let unpriced = |code, words| Market::unpriced(second * MILLIS, &Cause::new(code, words));
    match &rows.pricing {
        OptionPricing::Chain => match chain {
            Some(snapshot) => Market::of_frame(&snapshot, &tables, &options_held(manual, second)),
            None => unpriced("no_frame", NO_FRAME),
        },
        OptionPricing::Candles(day) => Market::of_candles(day, second, &tables),
        OptionPricing::NoChain => unpriced("no_chain", NO_CHAIN),
    }
}

pub fn book_delta(manual: &Manual<'_>, chain: Option<Snapshot<'_>>, second: u64) -> Option<f64> {
    let market = market_at(manual, chain, second);
    let held = manual.held_legs(second, second);
    let greeks = held
        .iter()
        .map(|held| priced(held, second, &market).greeks.ok());
    Figures::total(greeks).map(|total| total.delta)
}
