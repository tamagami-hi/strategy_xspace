use super::document::Instrument;
use super::expressions::matrix_of;
use super::strategy::Strategy;
use crate::archive::chain::columns::PriceField;
use crate::archive::matrix::columns::Leg;
use crate::backtest::matrix::trades_options;
use crate::exchange::UnderlyingKind;
use crate::sim::record::Position;
use crate::view::matrix::MatrixSnapshot;
use crate::view::{Holds, View};
use serde_json::json;

pub const SPOT_UNKNOWN: &str = "spot_unknown";
const AT_ENTRY: &str =
    "at the leg's entry fill, so the leg's levels on the underlying cannot be judged";
const AT_THE_STRIKE: &str = "at the entry, so the leg's strike cannot be chosen";
const NOW: &str = "here, so the leg's levels on the underlying wait for one";

pub(super) fn cash_price(snapshot: &MatrixSnapshot<'_>, symbol: &str) -> Option<i64> {
    let row = snapshot.row_of(symbol)?;
    snapshot.traded_price(row, Leg::Spot, PriceField::Ltp)
}

impl Strategy<'_> {
    pub(super) fn trades_a_stock(&self) -> bool {
        self.rules.document.underlying.kind() == UnderlyingKind::Stock
    }

    fn reads_beyond_an_index_chain(&self) -> bool {
        self.trades_a_stock() || !trades_options(self.rules.document)
    }

    pub(super) fn underlying_at<D: Holds>(&self, view: &View<D>, second: u64) -> Option<i64> {
        if view.has_chain() {
            return view.at(second)?.spot();
        }
        let (kind, symbol) = matrix_of(self.rules.document);
        cash_price(&view.matrix_at(kind, second)?, symbol)
    }

    pub(super) fn underlying_now<D: Holds>(&self, view: &View<D>) -> Option<i64> {
        if view.has_chain() {
            return view.latest()?.spot();
        }
        let (kind, symbol) = matrix_of(self.rules.document);
        cash_price(&view.matrix_latest(kind)?, symbol)
    }

    pub(super) fn ranges_on_the_chain<D: Holds>(&self, view: &View<D>) -> bool {
        let mut legs = self.rules.document.every_leg();
        let cash = legs.any(|leg| leg.instrument == Instrument::Equity);
        view.has_chain() && !cash
    }

    pub(super) fn report_unread_spot<D: Holds>(&mut self, view: &View<D>, second: u64) {
        let Some(why) = view.spot_unread().filter(|_| !self.spot_reported) else {
            return;
        };
        if self.expressions().is_some_and(|held| held.reads_spot) {
            self.spot_unknown(second, None, why.to_string());
        }
    }

    pub(super) fn report_unjudged<D: Holds>(
        &mut self,
        view: &View<D>,
        second: u64,
        (index, now): (usize, Option<i64>),
    ) {
        let entered = self.legs[index].guard.knows_underlying();
        let judged = entered && now.is_some();
        if judged || self.spot_reported || !self.reads_beyond_an_index_chain() {
            return;
        }
        let when = if entered { NOW } else { AT_ENTRY };
        self.spot_unknown(second, Some(index), self.no_spot(view, when));
    }

    pub(super) fn note_entry_spot<D: Holds>(&mut self, view: &View<D>, missing: bool) {
        self.entry_spot =
            (missing && self.trades_a_stock()).then(|| self.no_spot(view, AT_THE_STRIKE));
    }

    pub(super) fn no_spot<D: Holds>(&self, view: &View<D>, when: &str) -> String {
        if let Some(why) = view.spot_unread() {
            return why.to_string();
        }
        let missing = match (view.has_chain(), self.trades_a_stock()) {
            (true, _) => "the option chain has no spot",
            (false, true) => "the stock has no cash price",
            (false, false) => "the index has no spot",
        };
        format!("{missing} {when}")
    }

    pub fn keep_references<D: Holds>(&mut self, view: &View<D>, carried: &[Position]) {
        for position in carried {
            let index = usize::from(position.leg);
            let resolved = self.legs[index].resolved.clone();
            let leg = resolved.as_deref().or(self.rules.document.leg_at(index));
            let Some(leg) = leg.filter(|leg| leg.risk.reads_underlying()) else {
                continue;
            };
            let entered = self.entered_of(view, leg, position);
            self.legs[index].guard.follow(entered, &leg.risk);
        }
    }

    pub fn note_spot_unknown(&mut self, second: u64, why: &str) {
        self.spot_unknown(second, None, why.to_string());
    }

    pub(super) fn spot_unknown(&mut self, second: u64, leg: Option<usize>, why: String) {
        if std::mem::replace(&mut self.spot_reported, true) {
            return;
        }
        self.event(second, SPOT_UNKNOWN, leg, json!({ "why": why }));
    }
}
