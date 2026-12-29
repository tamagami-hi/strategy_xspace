use super::candle_delta::close_priced;
use super::run_market::RunMarket;
use super::strategy::{Moment, Strategy};
use crate::candles::iv::{EntryIvForm, IvForm, atm_iv_priced};
use crate::expr::atm_iv;
use crate::market_table::minutes::Pricing;
use crate::sim::book::Sim;
use crate::view::{Holds, View};
use std::collections::BTreeMap;

impl Strategy<'_> {
    pub fn atm_iv_at<D: Holds>(&self, view: &View<D>, sim: &Sim<'_>, now: Moment) -> Option<f64> {
        match self.entry_iv {
            Some(form) => self.chosen_iv_at(view, now.second, form),
            None => self.read_iv_at(view, sim, now),
        }
    }

    fn chosen_iv_at<D: Holds>(
        &self,
        view: &View<D>,
        second: u64,
        form: EntryIvForm,
    ) -> Option<f64> {
        let (at, form) = match form {
            EntryIvForm::Own => (second, IvForm::Black76Frames),
            EntryIvForm::Fyers => (self.candle_frames?.bar_start(second), IvForm::Fyers),
        };
        let snapshot = view.at(at)?;
        let inputs = Pricing {
            rates: self.rules.risk_free_rates,
            sessions: self.rules.sessions,
        };
        let memo = (&self.close_pricing, view.shared_pricing(&snapshot));
        let priced = || close_priced(&snapshot, memo, inputs);
        atm_iv_priced(&snapshot, (form, view.candle_iv()), &priced)
    }

    fn read_iv_at<D: Holds>(&self, view: &View<D>, sim: &Sim<'_>, now: Moment) -> Option<f64> {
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
        let kept = self.risk_free_rate.get();
        let found = atm_iv(&market);
        self.risk_free_rate.set(kept);
        found
    }
}
