use super::candle_delta::close_priced;
use super::expressions::chain_side;
use super::legs_resolved::NO_RISK_FREE_RATE;
use super::run_market::{RunMarket, position};
use super::strategy::Strategy;
use crate::candles::iv::{IvForm, close_value_priced, side_iv_priced};
use crate::expr::{Greek, MinuteSeries, OptionRef};
use crate::tables::rate_in_force;
use crate::view::Holds;
use crate::view::vwap::MINUTE;
use serde_json::json;

impl<D: Holds> RunMarket<'_, '_, '_, D> {
    pub(super) fn candle_greek(&self, option: &OptionRef, greek: Greek) -> Option<f64> {
        match greek {
            Greek::Iv => self.candle_option_iv(option),
            Greek::Delta => self.candle_delta(option),
        }
    }

    fn candle_option_iv(&self, option: &OptionRef) -> Option<f64> {
        let second = self.now.second;
        let form = self.strategy.candle_iv?;
        if !form.at_every_frame() && !self.strategy.at_close(second) {
            return None;
        }
        let snapshot = self.view.at(second)?;
        let at = position(&snapshot, option)?;
        self.rate_for(form)?;
        let side = (chain_side(option.side), at);
        let memo = (
            &self.strategy.close_pricing,
            self.view.shared_pricing(&snapshot),
        );
        let priced = || close_priced(&snapshot, memo, self.inputs());
        side_iv_priced(&snapshot, side, (form, self.view.candle_iv()), &priced)
    }

    pub(super) fn candle_minute(&self, series: MinuteSeries, start: u64) -> Option<f64> {
        let snapshot = self.view.at(start + MINUTE)?;
        let form = self.strategy.candle_iv;
        if series == MinuteSeries::AtmIv {
            self.rate_for(form?)?;
        }
        let memo = (
            &self.strategy.close_pricing,
            self.view.shared_pricing(&snapshot),
        );
        let priced = || close_priced(&snapshot, memo, self.inputs());
        let seen = (form, self.view.candle_iv());
        close_value_priced(&snapshot, series, seen, (self.inputs(), &priced))
    }

    fn rate_for(&self, form: IvForm) -> Option<()> {
        if form == IvForm::Fyers {
            return Some(());
        }
        let rules = &self.strategy.rules;
        let Some(row) = rate_in_force(rules.risk_free_rates, rules.date) else {
            self.strategy.rate_unknown.set(true);
            return None;
        };
        self.strategy.risk_free_rate.set(Some(row.id));
        Some(())
    }
}

impl Strategy<'_> {
    pub(super) fn report_unknown_rate(&mut self, second: u64) {
        let reported = self
            .events
            .iter()
            .any(|event| event.kind == NO_RISK_FREE_RATE);
        if self.rate_unknown.get() && !reported {
            let detail = json!({ "date": self.rules.date.to_string() });
            self.event(second, NO_RISK_FREE_RATE, None, detail);
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/cross_gap.rs"]
mod cross_gap_tests;
#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/run_iv_frames.rs"]
mod frames_tests;
#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/iv_bench.rs"]
mod iv_bench;
#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/run_iv.rs"]
mod tests;
