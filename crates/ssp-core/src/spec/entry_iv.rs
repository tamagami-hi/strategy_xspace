use super::run_market::RunMarket;
use super::strategy::{Moment, Strategy};
use crate::expr::atm_iv;
use crate::sim::book::Sim;
use crate::view::{Holds, View};
use std::collections::BTreeMap;

impl Strategy<'_> {
    pub fn atm_iv_at<D: Holds>(
        &self,
        view: &View<'_, D>,
        sim: &Sim<'_>,
        now: Moment,
    ) -> Option<f64> {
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
