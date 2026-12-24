use super::document::Leg;
use super::guard::{Beside, Entered};
use super::levels::{action_of, bullish};
use super::run_market::RunMarket;
use super::strategy::{Moment, Strategy};
use crate::expr::{Greek, Market, OptionRef, Side as OptionSide, Strike};
use crate::results::trades::OptionType;
use crate::sim::book::Sim;
use crate::sim::quote::{Contract, Instrument};
use crate::sim::record::Position;
use crate::tables::rate_in_force;
use crate::view::{Holds, View};
use std::collections::BTreeMap;

fn option_of(instrument: &Instrument) -> Option<(OptionType, i64, time::Date)> {
    match &instrument.contract {
        Contract::IndexOption {
            option_type,
            strike_paise,
            expiry,
        }
        | Contract::StockOption {
            option_type,
            strike_paise,
            expiry,
        } => Some((*option_type, *strike_paise, *expiry)),
        _ => None,
    }
}

fn is_put(instrument: &Instrument) -> bool {
    option_of(instrument).is_some_and(|(option_type, _, _)| option_type == OptionType::Pe)
}

impl Strategy<'_> {
    pub(super) fn entered_of<D: Holds>(
        &self,
        view: &View<D>,
        leg: &Leg,
        position: &Position,
    ) -> Entered {
        let action = action_of(position.side);
        let filled = super::watch::fill_second(position);
        let spot = leg
            .risk
            .reads_underlying()
            .then(|| self.underlying_at(view, filled))
            .flatten();
        Entered {
            fill: position.entry.fill_id,
            action,
            premium: position.entry.fill_price,
            spot,
            bullish: bullish(is_put(&position.instrument), action),
        }
    }

    pub(super) fn reading_at<D: Holds>(
        &self,
        view: &View<D>,
        sim: &Sim<'_>,
        now: Moment,
        leg: &Leg,
        position: &Position,
    ) -> Beside {
        let spot = leg
            .risk
            .reads_underlying()
            .then(|| self.underlying_now(view))
            .flatten();
        let delta = leg
            .risk
            .reads_delta()
            .then(|| self.leg_delta(view, sim, now, &position.instrument))
            .flatten();
        Beside { spot, delta }
    }

    fn leg_delta<D: Holds>(
        &self,
        view: &View<D>,
        sim: &Sim<'_>,
        now: Moment,
        instrument: &Instrument,
    ) -> Option<f64> {
        let (option_type, strike_paise, expiry) = option_of(instrument)?;
        if view.latest()?.expiry_date() != expiry {
            return None;
        }
        let rated = rate_in_force(self.rules.risk_free_rates, self.rules.date).is_some();
        if self.candle_frames.is_none() && !rated {
            self.rate_unknown.set(true);
            return None;
        }
        let side = match option_type {
            OptionType::Ce => OptionSide::Call,
            OptionType::Pe => OptionSide::Put,
        };
        let previous = BTreeMap::new();
        let market = RunMarket {
            strategy: self,
            view,
            sim,
            now,
            tracks: &[],
            previous: &previous,
            named_vix: &[],
        };
        let option = OptionRef {
            strike: Strike::Exact(strike_paise),
            side,
        };
        market.greek(&option, Greek::Delta)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/underlying_exits.rs"]
mod underlying_tests;
