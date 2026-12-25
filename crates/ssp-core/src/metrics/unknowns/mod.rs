pub mod basis;
mod charged;
mod engine;
pub mod parts;

use crate::adjust::counted::CountedOn;
use crate::costs::brokerage::Plan;
use crate::results::events::Event;
use crate::results::fills::Fill;
use crate::results::settings::iso_date;
use crate::results::trades::Trade;
use crate::results::view::{ViewDay, ViewTrade};
use crate::tables::InstrumentKind;
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use time::Date;

pub const EXIT_PRICE: &str = "exit_price";
pub const GROSS_PNL: &str = "gross_pnl";
pub const MEASURED_SLIPPAGE: &str = "measured_slippage";

#[derive(Debug, Clone, Copy)]
pub struct Sources<'a> {
    pub days: &'a [ViewDay],
    pub trades: &'a [ViewTrade],
    pub fills: &'a [Fill],
    pub events: &'a [Event],
    pub counted_on: &'a CountedOn,
}

#[derive(Debug, Clone, Copy)]
pub struct PlanSeen<'a> {
    pub plan: Plan<'a>,
    pub run_kind: InstrumentKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlanGap {
    pub plan: String,
    pub instrument_kind: &'static str,
    #[serde(with = "iso_date::option")]
    pub from: Option<Date>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Cause {
    pub part: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fills: Option<usize>,
    pub trades: usize,
    pub days: usize,
    #[serde(with = "iso_date")]
    pub first_day: Date,
    #[serde(with = "iso_date")]
    pub last_day: Date,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub follows: Option<&'static str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub no_plan_row: Vec<PlanGap>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub engine: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Unknowns {
    pub causes: Vec<Cause>,
    pub metrics: BTreeMap<String, Vec<usize>>,
}

impl Cause {
    fn over(
        part: &'static str,
        dates: impl IntoIterator<Item = Date>,
        fills: Option<usize>,
        trades: usize,
    ) -> Option<Self> {
        let dates: BTreeSet<Date> = dates.into_iter().collect();
        Some(Self {
            part,
            fills,
            trades,
            days: dates.len(),
            first_day: *dates.first()?,
            last_day: *dates.last()?,
            follows: None,
            no_plan_row: Vec::new(),
            engine: Vec::new(),
        })
    }
}

struct Scope<'a> {
    fills: Vec<&'a Fill>,
    trades: &'a [ViewTrade],
    by_id: BTreeMap<u32, &'a Fill>,
    traded: BTreeMap<u32, &'a Trade>,
}

impl<'a> Scope<'a> {
    fn of(sources: &Sources<'a>) -> Self {
        let kept: BTreeSet<Date> = sources
            .days
            .iter()
            .filter(|viewed| viewed.kept && !viewed.day.status.is_gap())
            .map(|viewed| viewed.day.date)
            .collect();
        let kept = sources.counted_on.dates_of(&kept);
        let traded = sources
            .trades
            .iter()
            .flat_map(|viewed| {
                let trade = &viewed.trade;
                [Some(trade.entry_fill_id), trade.exit_fill_id]
                    .into_iter()
                    .flatten()
                    .map(move |fill| (fill, trade))
            })
            .collect();
        Self {
            fills: sources
                .fills
                .iter()
                .filter(|fill| kept.contains(&fill.date))
                .collect(),
            trades: sources.trades,
            by_id: sources
                .fills
                .iter()
                .map(|fill| (fill.fill_id, fill))
                .collect(),
            traded,
        }
    }

    fn trades_of(&self, fills: &[&Fill]) -> usize {
        fills
            .iter()
            .filter_map(|fill| self.traded.get(&fill.fill_id))
            .map(|trade| trade.trade_id)
            .collect::<BTreeSet<u32>>()
            .len()
    }

    fn missing(&self, unknown: impl Fn(&Fill) -> bool) -> Vec<&'a Fill> {
        self.fills
            .iter()
            .copied()
            .filter(|fill| unknown(fill))
            .collect()
    }
}

fn slippage_cause(scope: &Scope<'_>) -> Option<Cause> {
    let unseen = scope.missing(|fill| fill.spread_slippage.is_none());
    let dates = unseen.iter().map(|fill| fill.date);
    Cause::over(
        MEASURED_SLIPPAGE,
        dates,
        Some(unseen.len()),
        scope.trades_of(&unseen),
    )
}

pub fn causes(sources: &Sources<'_>, plan: Option<PlanSeen<'_>>) -> Vec<Cause> {
    let scope = Scope::of(sources);
    let mut found = charged::component_causes(&scope, plan);
    found.extend(engine::exit_cause(&scope, sources.events));
    found.extend(engine::gross_cause(sources.days, &scope, sources.events));
    found.extend(slippage_cause(&scope));
    found
}

pub fn unknowns(sources: &Sources<'_>, plan: Option<PlanSeen<'_>>, metrics: &Value) -> Unknowns {
    let causes = causes(sources, plan);
    let metrics = basis::attributed(metrics, &causes);
    Unknowns { causes, metrics }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/metrics/unknowns/support.rs"]
pub(crate) mod support;

#[cfg(test)]
#[path = "../../../../../tests/unit/core/metrics/unknowns/causes.rs"]
mod tests;
