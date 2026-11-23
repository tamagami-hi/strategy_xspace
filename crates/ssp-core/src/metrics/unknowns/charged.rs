use super::{Cause, PlanGap, PlanSeen, Scope};
use crate::adjust::slippage::trade_kind;
use crate::results::fills::{COMPONENTS, Fill};
use crate::tables::{InstrumentKind, brokerage_in_force};
use std::collections::BTreeSet;

const BROKERAGE: &str = "brokerage";
const GST: &str = "gst";

fn unknown_at(fill: &Fill, place: usize) -> bool {
    fill.charges.each()[place].is_none()
}

pub(super) fn component_causes(scope: &Scope<'_>, plan: Option<PlanSeen<'_>>) -> Vec<Cause> {
    COMPONENTS
        .iter()
        .enumerate()
        .filter_map(|(place, name)| {
            let fills = scope.missing(|fill| unknown_at(fill, place));
            let dates = fills.iter().map(|fill| fill.date);
            let mut cause = Cause::over(name, dates, Some(fills.len()), scope.trades_of(&fills))?;
            if *name == GST {
                cause.follows = followed(&fills);
            }
            if let (BROKERAGE, Some(seen)) = (*name, plan) {
                cause.no_plan_row = gaps(scope, &fills, seen);
            }
            Some(cause)
        })
        .collect()
}

fn followed(fills: &[&Fill]) -> Option<&'static str> {
    COMPONENTS
        .iter()
        .enumerate()
        .filter(|(_, name)| **name != GST)
        .find(|(place, _)| fills.iter().all(|fill| unknown_at(fill, *place)))
        .map(|(_, name)| *name)
}

fn kind_of(scope: &Scope<'_>, fill: &Fill, run_kind: InstrumentKind) -> InstrumentKind {
    let Some(trade) = scope.traded.get(&fill.fill_id) else {
        return run_kind;
    };
    let exit = trade
        .exit_fill_id
        .and_then(|id| scope.by_id.get(&id).copied());
    trade_kind(trade, exit, run_kind)
}

fn gaps(scope: &Scope<'_>, fills: &[&Fill], seen: PlanSeen<'_>) -> Vec<PlanGap> {
    let plan = seen.plan;
    let kinds: BTreeSet<InstrumentKind> = fills
        .iter()
        .map(|fill| (kind_of(scope, fill, seen.run_kind), fill.date))
        .filter(|(kind, date)| brokerage_in_force(plan.rows, plan.name, *kind, *date).is_none())
        .map(|(kind, _)| kind)
        .collect();
    kinds
        .into_iter()
        .map(|kind| PlanGap {
            plan: plan.name.to_string(),
            instrument_kind: kind.name(),
            from: plan
                .rows
                .iter()
                .filter(|row| row.name == plan.name && row.instrument_kind == kind)
                .map(|row| row.effective_from)
                .min(),
        })
        .collect()
}
