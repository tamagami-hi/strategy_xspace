use super::filters::{kept, removed_by};
use super::slippage::{Booked, Percentage, book, trade_kind};
use crate::costs::charges::Tables;
use crate::costs::day::DayCharges;
use crate::costs::units::{NANO, ceil_div};
use crate::exchange::Exchange;
use crate::metrics::report::{Metrics, ViewFacts, compute};
use crate::results::daily::{DailyRow, DayStatus};
use crate::results::fills::Fill;
use crate::results::settings::Settings;
use crate::results::trades::Trade;
use crate::results::view::{RateUsed, StrategyVersion, ViewDay, ViewRecord, ViewTrade};
use crate::spec::document::Document;
use crate::spec::values::ParamOr;
use crate::tables::InstrumentKind;
use std::collections::{BTreeMap, BTreeSet};
use time::Date;

#[derive(Debug, Clone, Copy)]
pub struct Stored<'a> {
    pub fills: &'a [Fill],
    pub trades: &'a [Trade],
    pub days: &'a [DailyRow],
}

#[derive(Debug, Clone)]
pub struct Run<'a> {
    pub exchange: Exchange,
    pub kind: InstrumentKind,
    pub tables: Tables<'a>,
    pub unverified_rates: bool,
    pub capital_paise: Option<i64>,
    pub risk_free_rates: Vec<RateUsed>,
    pub strategy: StrategyVersion,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Adjusted {
    pub days: Vec<ViewDay>,
    pub trades: Vec<ViewTrade>,
    pub record: ViewRecord,
    pub metrics: Metrics,
}

pub fn base_settings(document: &Document) -> Settings {
    let filters = &document.filters;
    Settings {
        slippage_pct_ppb: document
            .slippage
            .pct_of_premium
            .as_ref()
            .and_then(ParamOr::literal)
            .map(|percent| percent.0),
        vix: filters.vix.clone(),
        dte: filters.dte.clone(),
        weekdays: filters.weekdays.clone(),
        excluded_dates: filters.excluded_dates.clone(),
        ..Settings::default()
    }
}

fn sum<I: IntoIterator<Item = Option<i128>>>(parts: I) -> Option<i128> {
    parts
        .into_iter()
        .try_fold(0i128, |total, part| total.checked_add(part?))
}

pub fn adjust(stored: &Stored<'_>, settings: &Settings, run: &Run<'_>) -> Adjusted {
    let removed: BTreeMap<Date, Option<&'static str>> = stored
        .days
        .iter()
        .map(|day| (day.date, removed_by(settings, day)))
        .collect();
    let kept_dates: BTreeSet<Date> = stored
        .days
        .iter()
        .filter(|day| kept(day.status, removed[&day.date]))
        .map(|day| day.date)
        .collect();
    let percentage = settings.slippage_pct_ppb.map(|ppb| Percentage {
        ppb,
        scope: settings.slippage_scope,
    });
    let fills: Vec<&Fill> = stored
        .fills
        .iter()
        .filter(|fill| kept_dates.contains(&fill.date))
        .collect();
    let kinds: BTreeMap<u32, InstrumentKind> = stored
        .trades
        .iter()
        .flat_map(|trade| {
            let kind = trade_kind(trade, run.kind);
            [Some(trade.entry_fill_id), trade.exit_fill_id]
                .into_iter()
                .flatten()
                .map(move |fill| (fill, kind))
        })
        .collect();
    let booked: BTreeMap<u32, Booked> = fills
        .iter()
        .map(|fill| {
            let kind = kinds.get(&fill.fill_id).copied().unwrap_or(run.kind);
            (
                fill.fill_id,
                book(fill, percentage, &run.tables, run.exchange, kind),
            )
        })
        .collect();
    let days: Vec<ViewDay> = stored
        .days
        .iter()
        .map(|day| {
            view_day(
                day,
                removed[&day.date],
                &kept_dates,
                &fills,
                &booked,
                run,
                percentage.is_some(),
            )
        })
        .collect();
    let trades: Vec<ViewTrade> = stored
        .trades
        .iter()
        .filter(|trade| kept_dates.contains(&trade.entry_date))
        .map(|trade| view_trade(trade, &booked))
        .collect();
    let unverified = run.unverified_rates
        || booked.values().any(|booked| {
            booked
                .charged
                .as_ref()
                .is_some_and(|charged| charged.unverified)
        });
    let metrics = compute(
        &days,
        &trades,
        ViewFacts {
            fills: fills.len(),
            brokerage_plan: run.tables.plan.is_some(),
            unverified_rates: unverified,
            slippage_pct_set: percentage.is_some(),
        },
    );
    let record = view_record(&days, settings, run);
    Adjusted {
        days,
        trades,
        record,
        metrics,
    }
}

fn view_day(
    day: &DailyRow,
    removed: Option<&'static str>,
    kept_dates: &BTreeSet<Date>,
    fills: &[&Fill],
    booked: &BTreeMap<u32, Booked>,
    run: &Run<'_>,
    pct_set: bool,
) -> ViewDay {
    let mut view = day.clone();
    if day.status.is_gap() {
        return ViewDay {
            day: view,
            kept: false,
            removed_by: None,
            pct_slippage: None,
        };
    }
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
    for fill in fills.iter().filter(|fill| fill.date == day.date) {
        let booked = &booked[&fill.fill_id];
        match &booked.charged {
            Some(charged) => charges.add(run.exchange, booked.kind, charged),
            None => charges.add_unknown(run.exchange, booked.kind),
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

fn view_trade(trade: &Trade, booked: &BTreeMap<u32, Booked>) -> ViewTrade {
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

fn view_record(days: &[ViewDay], settings: &Settings, run: &Run<'_>) -> ViewRecord {
    let series: Vec<Date> = days
        .iter()
        .filter(|view| !view.day.status.is_gap())
        .map(|view| view.day.date)
        .collect();
    let sessions_per_year = match (series.first(), series.last()) {
        (Some(first), Some(last)) => {
            let calendar = (*last - *first).whole_days() + 1;
            Some(series.len() as f64 * 365.25 / calendar as f64)
        }
        _ => None,
    };
    let mut removed_days = BTreeMap::new();
    for view in days {
        if let Some(name) = &view.removed_by {
            *removed_days.entry(name.clone()).or_insert(0) += 1;
        }
    }
    ViewRecord {
        settings: settings.clone(),
        capital_paise: run.capital_paise,
        risk_free_rates: run.risk_free_rates.clone(),
        sessions_per_year,
        kept_days: days.iter().filter(|view| view.kept).count() as u32,
        removed_days,
        gap_days: days.iter().filter(|view| view.day.status.is_gap()).count() as u32,
        strategy: run.strategy.clone(),
        ssp_core_version: env!("CARGO_PKG_VERSION").to_string(),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/adjust/view.rs"]
mod tests;
