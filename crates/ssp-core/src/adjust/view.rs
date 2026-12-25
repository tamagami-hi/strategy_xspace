use super::counted::{CountedOn, OWN_DAYS};
use super::filters::{SPECIAL_SESSIONS, dte_of, kept, removed_on};
use super::last_trades::last_trades;
use super::lost::lost_dates;
use super::slippage::{Booked, Percentage, book, fill_kinds, kept_ticks};
use crate::backtest::left_out::{
    LeftOutCycle, cycle_labels, left_out_fills, left_out_trades, unpriced_label,
};
use crate::backtest::record::RunRecord;
use crate::backtest::scaled_days::scale_labels;
use crate::backtest::splits::split_labels;
use crate::costs::charges::Tables;
use crate::costs::day::DayCharges;
use crate::costs::units::{NANO, ceil_div};
use crate::exchange::Exchange;
use crate::metrics::benchmark::trades_the_index;
use crate::metrics::cost_figures::component_totals;
use crate::metrics::intraday::{FillCost, intraday_max_drawdown};
use crate::metrics::joint::RunFiles;
use crate::metrics::positions::{Books, positions};
use crate::metrics::report::{
    BROKERAGE_FLOOR, Metrics, NO_SPECIAL_SESSION, ViewBasis, ViewFacts, compute,
};
use crate::metrics::stats::annual::sessions_per_year;
use crate::results::daily::{DailyRow, DayStatus};
use crate::results::fills::Fill;
use crate::results::floors::SaleFloors;
use crate::results::path::Stretch;
use crate::results::positions::Position;
use crate::results::settings::{Settings, SpecialSessions};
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
    pub path: &'a [Stretch],
}

#[derive(Debug, Clone)]
pub struct Run<'a> {
    pub exchange: Exchange,
    pub kind: InstrumentKind,
    pub tables: Tables<'a>,
    pub unverified_rates: bool,
    pub capital_paise: Option<i64>,
    pub benchmark_sharpe: Option<f64>,
    pub risk_free_rates: Vec<RateUsed>,
    pub strategy: StrategyVersion,
    pub intraday: bool,
    pub books: Books,
    pub special_days: BTreeSet<Date>,
    pub floors: SaleFloors,
    pub session_dte: Option<BTreeMap<Date, Option<i16>>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Adjusted {
    pub days: Vec<ViewDay>,
    pub trades: Vec<ViewTrade>,
    pub record: ViewRecord,
    pub metrics: Metrics,
    pub positions: Vec<Position>,
    pub fill_ticks: BTreeMap<u32, i64>,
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
        regimes: filters.regimes.clone(),
        ..Settings::default()
    }
}

pub fn run_settings(document: &Document, special_sessions: SpecialSessions) -> Settings {
    Settings {
        special_sessions,
        ..base_settings(document)
    }
}

fn sum<I: IntoIterator<Item = Option<i128>>>(parts: I) -> Option<i128> {
    parts
        .into_iter()
        .try_fold(0i128, |total, part| total.checked_add(part?))
}

pub fn adjust(stored: &Stored<'_>, settings: &Settings, run: &Run<'_>) -> Adjusted {
    adjust_without(stored, settings, run, &BTreeSet::new())
}

pub fn adjust_without(
    stored: &Stored<'_>,
    settings: &Settings,
    run: &Run<'_>,
    left_out: &BTreeSet<u32>,
) -> Adjusted {
    let unpriced = unpriced_label(stored.trades, left_out, &run.books);
    adjusted(stored, settings, run, &OWN_DAYS, (left_out, unpriced))
}

pub fn adjust_cycles(
    stored: &Stored<'_>,
    settings: &Settings,
    run: &Run<'_>,
    cycles: &[LeftOutCycle],
) -> Adjusted {
    adjust_counted(stored, settings, run, &OWN_DAYS, cycles)
}

pub fn adjust_counted(
    stored: &Stored<'_>,
    settings: &Settings,
    run: &Run<'_>,
    counted_on: &CountedOn,
    cycles: &[LeftOutCycle],
) -> Adjusted {
    let labels = cycle_labels(stored.trades, cycles, &run.books);
    let left_out = left_out_trades(cycles);
    adjusted(stored, settings, run, counted_on, (&left_out, labels))
}

pub fn adjust_run(
    stored: &Stored<'_>,
    settings: &Settings,
    run: &Run<'_>,
    record: &RunRecord,
) -> Adjusted {
    let cycles = record.left_out_cycles.as_deref().unwrap_or_default();
    let counted_on = CountedOn::of(&record.left_out);
    let mut adjusted = adjust_counted(stored, settings, run, &counted_on, cycles);
    let splits = record.splits.as_deref().unwrap_or_default();
    let labels = split_labels(splits, &record.left_out, record.date_from);
    adjusted.metrics.labels.extend(labels);
    let scales = record.share_scales.as_deref().unwrap_or_default();
    adjusted.metrics.labels.extend(scale_labels(splits, scales));
    adjusted
}

fn adjusted(
    stored: &Stored<'_>,
    settings: &Settings,
    run: &Run<'_>,
    counted_on: &CountedOn,
    (left_out, labels): (&BTreeSet<u32>, impl IntoIterator<Item = String>),
) -> Adjusted {
    let gone_fills = left_out_fills(stored.trades, left_out);
    let removed: BTreeMap<Date, Option<&'static str>> = stored
        .days
        .iter()
        .map(|day| {
            let special = run.special_days.contains(&day.date);
            let dte = dte_of(run.session_dte.as_ref(), day);
            let entered = counted_on.entered(day, stored.days);
            (day.date, removed_on(settings, &entered, special, dte))
        })
        .collect();
    let lost = lost_dates(stored.trades, run.intraday);
    let (gone, kept_dates): (BTreeSet<Date>, BTreeSet<Date>) = stored
        .days
        .iter()
        .filter(|day| kept(day.status, removed[&day.date]))
        .map(|day| day.date)
        .partition(|date| lost.contains(date));
    let counted_dates = counted_on.dates_of(&kept_dates);
    let percentage = settings.slippage_pct_ppb.map(|ppb| Percentage {
        ppb,
        scope: settings.slippage_scope,
    });
    let fills: Vec<&Fill> = stored
        .fills
        .iter()
        .filter(|fill| counted_dates.contains(&fill.date) && !gone_fills.contains(&fill.fill_id))
        .collect();
    let by_id: BTreeMap<u32, &Fill> = stored
        .fills
        .iter()
        .map(|fill| (fill.fill_id, fill))
        .collect();
    let kinds = fill_kinds(stored.trades, &by_id, run.kind);
    let fill_ticks = kept_ticks(&fills, &kinds, run.kind, &run.floors);
    let booked: BTreeMap<u32, Booked> = fills
        .iter()
        .map(|fill| {
            let kind = kinds.get(&fill.fill_id).copied().unwrap_or(run.kind);
            let tick = fill_ticks.get(&fill.fill_id).copied();
            let exchange = run.charged_on(fill);
            let booked = book(fill, percentage, &run.tables, exchange, kind, tick);
            (fill.fill_id, booked)
        })
        .collect();
    let days: Vec<ViewDay> = stored
        .days
        .iter()
        .map(|day| {
            let own = |fill: &&&Fill| counted_on.date_of(fill.date) == day.date;
            view_day(
                day,
                removed[&day.date],
                (&gone, &kept_dates),
                fills.iter().filter(own).copied(),
                &booked,
                run,
                percentage.is_some(),
            )
        })
        .collect();
    let trades: Vec<ViewTrade> = stored
        .trades
        .iter()
        .filter(|trade| counted_dates.contains(&trade.entry_date))
        .filter(|trade| !left_out.contains(&trade.trade_id))
        .map(|trade| view_trade(trade, &booked))
        .collect();
    let unverified = !fills.is_empty()
        && (run.unverified_rates
            || booked.values().any(|booked| {
                booked
                    .charged
                    .as_ref()
                    .is_some_and(|charged| charged.unverified)
            }));
    let last_trades = last_trades(fills.iter().copied(), &days, |date| {
        counted_on.date_of(date)
    });
    let record = view_record(&days, settings, run);
    let costs = fill_costs(&fills, &booked, counted_on);
    let charged: Vec<_> = booked
        .values()
        .map(|booked| booked.charged.as_ref().map(|charged| &charged.components))
        .collect();
    let files = RunFiles {
        fills: stored.fills,
        trades: stored.trades,
        path: stored.path,
        intraday: run.intraday,
    };
    let counted = positions(&trades, &run.books, &files);
    let mut metrics = compute(
        &days,
        &counted,
        ViewFacts {
            fills: fills.len(),
            brokerage_plan: run.tables.plan.is_some(),
            unverified_rates: unverified,
            slippage_pct_set: percentage.is_some(),
        },
        ViewBasis {
            capital_paise: record.capital_paise,
            risk_free_rates: &record.risk_free_rates,
            sessions_per_year: record.sessions_per_year,
            benchmark_sharpe: run.benchmark_sharpe,
            trades_index: trades_the_index(&trades),
            charges_by_component: component_totals(&charged),
            intraday_max_drawdown: intraday_max_drawdown(stored.path, &days, &costs),
        },
    );
    if booked.values().any(Booked::brokerage_floor) {
        metrics.labels.push(BROKERAGE_FLOOR.to_string());
    }
    let leaves_special = settings.special_sessions == SpecialSessions::LeaveOut;
    if leaves_special && !record.removed_days.contains_key(SPECIAL_SESSIONS) {
        metrics.labels.push(NO_SPECIAL_SESSION.to_string());
    }
    metrics.labels.extend(labels);
    metrics
        .labels
        .extend(last_trades.map(|found| found.label()));
    Adjusted {
        days,
        trades,
        record,
        metrics,
        positions: counted.rows,
        fill_ticks,
    }
}

fn fill_costs(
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

fn view_day<'f>(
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
    let sessions_per_year = series
        .first()
        .zip(series.last())
        .and_then(|(first, last)| sessions_per_year(series.len(), *first, *last));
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

#[cfg(test)]
#[path = "../../../../tests/unit/core/adjust/view_path.rs"]
mod path_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/adjust/books.rs"]
mod books_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/adjust/view_floor.rs"]
mod floor_tests;
