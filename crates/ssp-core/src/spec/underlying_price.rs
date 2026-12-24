use super::document::Underlying;
use super::strategy::Strategy;
use crate::archive::chain::columns::PriceField;
use crate::archive::layout::MatrixKind;
use crate::archive::matrix::columns::Leg;
use crate::view::matrix::MatrixSnapshot;
use crate::view::{Holds, View};
use serde_json::json;

pub const SPOT_UNKNOWN: &str = "spot_unknown";
const AT_ENTRY: &str = "the stock has no cash price at the leg's entry fill, so the leg's levels on the underlying cannot be judged";
const NOW: &str =
    "the stock has no cash price here, so the leg's levels on the underlying wait for one";

pub(super) fn cash_price(snapshot: &MatrixSnapshot<'_>, symbol: &str) -> Option<i64> {
    let row = snapshot.row_of(symbol)?;
    snapshot.traded_price(row, Leg::Spot, PriceField::Ltp)
}

impl Strategy<'_> {
    pub(super) fn traded_stock(&self) -> Option<&str> {
        match &self.rules.document.underlying {
            Underlying::Stock { symbol } => Some(symbol),
            Underlying::Index { .. } => None,
        }
    }

    pub(super) fn underlying_at<D: Holds>(&self, view: &View<D>, second: u64) -> Option<i64> {
        match self.traded_stock().filter(|_| !view.has_chain()) {
            Some(symbol) => cash_price(&view.matrix_at(MatrixKind::Stocks, second)?, symbol),
            None => view.at(second)?.spot(),
        }
    }

    pub(super) fn underlying_now<D: Holds>(&self, view: &View<D>) -> Option<i64> {
        match self.traded_stock().filter(|_| !view.has_chain()) {
            Some(symbol) => cash_price(&view.matrix_latest(MatrixKind::Stocks)?, symbol),
            None => view.latest()?.spot(),
        }
    }

    pub(super) fn report_unread_spot<D: Holds>(&mut self, view: &View<D>, second: u64) {
        if let Some(why) = view.spot_unread() {
            self.spot_unknown(second, None, why);
        }
    }

    pub(super) fn report_unjudged(&mut self, second: u64, index: usize, now: Option<i64>) {
        if self.traded_stock().is_none() {
            return;
        }
        if !self.legs[index].guard.knows_underlying() {
            self.spot_unknown(second, Some(index), AT_ENTRY);
        } else if now.is_none() {
            self.spot_unknown(second, Some(index), NOW);
        }
    }

    fn spot_unknown(&mut self, second: u64, leg: Option<usize>, why: &str) {
        let reported = self.events.iter().any(|event| event.kind == SPOT_UNKNOWN);
        if !reported {
            self.event(second, SPOT_UNKNOWN, leg, json!({ "why": why }));
        }
    }
}
