use super::counted::CountedOn;
use super::slippage::Booked;
use super::view::Run;
use crate::costs::day::DayCharges;
use crate::costs::units::{NANO, ceil_div};
use crate::metrics::intraday::FillCost;
use crate::results::daily::{DailyRow, DayStatus};
use crate::results::fills::Fill;
use crate::results::trades::Trade;
use crate::results::view::{ViewDay, ViewTrade};
use std::collections::{BTreeMap, BTreeSet};
use time::Date;

fn sum<I: IntoIterator<Item = Option<i128>>>(parts: I) -> Option<i128> {
    parts
        .into_iter()
        .try_fold(0i128, |total, part| total.checked_add(part?))
}

pub(super) fn fill_costs(
    fills: &[&Fill],
    booked: &BTreeMap<u32, Booked>,
    counted_on: &CountedOn,
) -> Vec<FillCost> {
    fills
        .iter()
        .filter_map(|fill| {
            let booked = &booked[&fill.fill_id];
            let charges = booked.charged.as_ref()?.components.total()?;
            Some(FillCost {
                date: counted_on.date_of(fill.date),
                ts: fill.ts,
                nano: charges + booked.pct_nano.unwrap_or(0),
            })
        })
        .collect()
}

pub(super) fn view_day<'f>(
    day: &DailyRow,
    removed: Option<&'static str>,
    (gone, kept_dates): (&BTreeSet<Date>, &BTreeSet<Date>),
    fills: impl Iterator<Item = &'f Fill>,
    booked: &BTreeMap<u32, Booked>,
    run: &Run<'_>,
    pct_set: bool,
) -> ViewDay {
    if day.status.is_gap() || gone.contains(&day.date) {
        return ViewDay {
            day: match day.status.is_gap() {
                true => day.clone(),
                false => day.clone().lost(),
            },
            kept: false,
            removed_by: None,
            pct_slippage: None,
        };
    }
    let mut view = day.clone();
    if !kept_dates.contains(&day.date) {
        view.status = DayStatus::Filtered;
        view.trades = 0;
        (
            view.gross_pnl,
            view.spread_slippage,
            view.charges,
            view.net_pnl,
        ) = (Some(0), Some(0), Some(0), Some(0));
        return ViewDay {
            day: view,
            kept: false,
            removed_by: removed.map(str::to_string),
            pct_slippage: pct_set.then_some(0),
        };
    }
    let mut charges = DayCharges::default();
    let mut pct = Some(0i128);
    for fill in fills {
        let booked = &booked[&fill.fill_id];
        match &booked.charged {
            Some(charged) => charges.add(run.charged_on(fill), booked.kind, charged),
            None => charges.add_unknown(run.charged_on(fill), booked.kind),
        }
        pct = sum([pct, booked.pct_nano]);
    }
    let pct_paise = pct
        .filter(|_| pct_set)
        .and_then(|nano| i64::try_from(ceil_div(nano, NANO)).ok());
    view.charges = charges.total_paise().filter(|_| day.charges.is_some());
    let line = if pct_set { pct_paise } else { Some(0) };
    view.net_pnl = view
        .gross_pnl
        .zip(line)
        .zip(view.charges)
        .and_then(|((gross, pct), charges)| gross.checked_sub(pct)?.checked_sub(charges));
    ViewDay {
        day: view,
        kept: true,
        removed_by: None,
        pct_slippage: pct_paise,
    }
}

pub(super) fn view_trade(trade: &Trade, booked: &BTreeMap<u32, Booked>) -> ViewTrade {
    let ends: Vec<&Booked> = [Some(trade.entry_fill_id), trade.exit_fill_id]
        .into_iter()
        .flatten()
        .filter_map(|id| booked.get(&id))
        .collect();
    let complete = ends.len() == 2;
    let pct = sum(ends.iter().map(|booked| booked.pct_nano)).filter(|_| complete);
    let charges = sum(ends.iter().map(|booked| {
        booked
            .charged
            .as_ref()
            .and_then(|charged| charged.components.total())
    }))
    .filter(|_| complete);
    let pct_set = ends.iter().any(|booked| booked.pct_nano.is_some());
    let line = if pct_set { pct } else { Some(0) };
    let net = trade
        .gross_pnl
        .map(|gross| i128::from(gross) * NANO)
        .zip(line)
        .zip(charges)
        .and_then(|((gross, pct), charges)| gross.checked_sub(pct)?.checked_sub(charges));
    let mut view = trade.clone();
    view.charges = charges;
    view.net_pnl = net;
    ViewTrade {
        trade: view,
        pct_slippage: if pct_set { pct } else { None },
    }
}
