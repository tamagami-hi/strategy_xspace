use super::fill_quality::{crossed_label, crossed_touches, past_displayed};
use super::report::SLIPPAGE_UNSET;
use super::slippage_rows::{Distribution, distribution};
use super::slippage_split::{
    Split, decision_touch, fill_parts, mean, split, summed, touchless_label,
};
use super::value::{Metric, Unit};
use crate::adjust::slippage::{Percentage, floored_cost_nano, in_scope, sale_floor};
use crate::archive::chain::header::IST;
use crate::costs::units::{NANO, ceil_div};
use crate::exchange::UnderlyingKind;
use crate::results::events::Event;
use crate::results::fills::{Fill, Side};
use crate::results::floors::SaleFloors;
use crate::results::settings::iso_date;
use crate::results::trades::{OptionType, Trade};
use crate::results::view::ViewTrade;
use crate::tables::InstrumentKind;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use time::{Date, OffsetDateTime};

const WORST: usize = 10;
const NANOS_PER_MILLI: i128 = 1_000_000;
const MILLIS: i64 = 1_000;

#[derive(Debug, Clone, Copy)]
pub struct SlippageInput<'a> {
    pub kind: UnderlyingKind,
    pub fills: &'a [Fill],
    pub trades: &'a [ViewTrade],
    pub kept: &'a BTreeSet<Date>,
    pub percentage: Option<Percentage>,
    pub floors: &'a SaleFloors,
    pub events: &'a [Event],
}

#[derive(Debug, Clone, Copy)]
struct Applied<'a> {
    percentage: Percentage,
    floors: &'a BTreeMap<u32, i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Figures {
    pub fills: u64,
    pub slippage_paise: Option<i64>,
    pub spread_paise: Option<i64>,
    pub delay_paise: Option<i64>,
    pub premium_paise: i64,
    pub share_of_premium: Option<f64>,
    pub percentage_paise: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LegRow {
    pub leg: u16,
    pub side: &'static str,
    #[serde(flatten)]
    pub figures: Figures,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HourRow {
    pub hour: u8,
    #[serde(flatten)]
    pub figures: Figures,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WorstFill {
    pub fill_id: u32,
    pub trade_id: Option<u32>,
    #[serde(with = "iso_date")]
    pub date: Date,
    pub ts: i64,
    pub leg: u16,
    pub side: &'static str,
    pub opens: bool,
    pub security_id: u32,
    pub quantity: i64,
    pub fill_price_paise: i64,
    pub decision_ltp_paise: Option<i64>,
    pub decision_touch_paise: Option<i64>,
    pub slippage_paise: i64,
    pub spread_paise: Option<i64>,
    pub delay_paise: Option<i64>,
    pub share_of_premium: Option<f64>,
    pub instrument: Option<Named>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Named {
    pub kind: &'static str,
    pub underlying: String,
    #[serde(with = "iso_date::option")]
    pub expiry: Option<Date>,
    pub strike_paise: Option<i64>,
    pub option_type: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Delay {
    pub seconds: i64,
    pub fills: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SlippageAnalysis {
    pub total: Metric,
    pub per_trade: Metric,
    pub per_fill: Metric,
    pub entries: Metric,
    pub exits: Metric,
    pub share_of_premium: Metric,
    pub percentage: Metric,
    pub percentage_entries: Metric,
    pub percentage_exits: Metric,
    pub split: Split,
    pub unknown_fills: u64,
    pub unknown_trades: u64,
    pub by_leg: Vec<LegRow>,
    pub by_hour: Vec<HourRow>,
    pub distribution: Distribution,
    pub worst: Vec<WorstFill>,
    pub fill_delays: Vec<Delay>,
    pub past_displayed: Metric,
    pub crossed_touches: u64,
    pub labels: Vec<String>,
}

fn side_name(side: Side) -> &'static str {
    match side {
        Side::Buy => "buy",
        Side::Sell => "sell",
    }
}

fn premium(fill: &Fill) -> i128 {
    i128::from(fill.fill_price) * i128::from(fill.quantity)
}

fn hour_of(ts: i64) -> Option<u8> {
    let at = OffsetDateTime::from_unix_timestamp_nanos(i128::from(ts) * NANOS_PER_MILLI).ok()?;
    Some(at.to_offset(IST).hour())
}

fn share(part: i64, whole: i128) -> Option<f64> {
    (whole != 0).then(|| part as f64 / whole as f64)
}

fn total_of(fills: &[&Fill]) -> Option<i64> {
    fills
        .iter()
        .try_fold(0i64, |total, fill| total.checked_add(fill.spread_slippage?))
}

fn pct_paise(fills: &[&Fill], applied: Option<Applied<'_>>) -> Option<i64> {
    let Applied { percentage, floors } = applied?;
    let nano: i128 = fills
        .iter()
        .map(|fill| floored_cost_nano(fill, percentage, floors.get(&fill.fill_id).copied()))
        .sum();
    i64::try_from(ceil_div(nano, NANO)).ok()
}

fn pct_metric(fills: &[&Fill], applied: Option<Applied<'_>>) -> Metric {
    let scoped = applied.map_or(0, |applied| {
        fills
            .iter()
            .filter(|fill| in_scope(applied.percentage.scope, fill))
            .count()
    });
    Metric::paise(pct_paise(fills, applied), scoped)
}

fn figures(fills: &[&Fill], applied: Option<Applied<'_>>) -> Figures {
    let slippage = total_of(fills);
    let parts = summed(fills);
    let premium: i128 = fills.iter().map(|fill| premium(fill)).sum();
    Figures {
        fills: fills.len() as u64,
        slippage_paise: slippage,
        spread_paise: parts.spread,
        delay_paise: parts.delay,
        premium_paise: i64::try_from(premium).unwrap_or(i64::MAX),
        share_of_premium: slippage.and_then(|slippage| share(slippage, premium)),
        percentage_paise: pct_paise(fills, applied),
    }
}

fn known_share(fills: &[&Fill]) -> Metric {
    let known: Vec<&&Fill> = fills
        .iter()
        .filter(|fill| fill.spread_slippage.is_some())
        .collect();
    let slippage: i64 = known.iter().filter_map(|fill| fill.spread_slippage).sum();
    let premium: i128 = known.iter().map(|fill| premium(fill)).sum();
    Metric::real(share(slippage, premium), known.len(), Unit::Ratio)
}

fn grouped<'a, K: Ord, F: Fn(&Fill) -> K>(
    fills: &[&'a Fill],
    key: F,
) -> BTreeMap<K, Vec<&'a Fill>> {
    let mut groups: BTreeMap<K, Vec<&'a Fill>> = BTreeMap::new();
    for fill in fills {
        groups.entry(key(fill)).or_default().push(fill);
    }
    groups
}

fn named(trade: &Trade) -> Named {
    let kind = match (trade.option_type, trade.expiry) {
        (Some(_), _) => "OPT",
        (None, Some(_)) => "FUT",
        (None, None) => "EQ",
    };
    Named {
        kind,
        underlying: trade.underlying.clone(),
        expiry: trade.expiry,
        strike_paise: trade.strike,
        option_type: trade.option_type.map(OptionType::name),
    }
}

fn worst(fills: &[&Fill], trades: &[ViewTrade]) -> Vec<WorstFill> {
    let trade_of: BTreeMap<u32, &Trade> = trades
        .iter()
        .flat_map(|viewed| {
            let trade = &viewed.trade;
            [Some(trade.entry_fill_id), trade.exit_fill_id]
                .into_iter()
                .flatten()
                .map(move |fill| (fill, trade))
        })
        .collect();
    let mut known: Vec<(&Fill, i64)> = fills
        .iter()
        .filter_map(|fill| Some((*fill, fill.spread_slippage?)))
        .collect();
    known.sort_by_key(|(fill, slippage)| (std::cmp::Reverse(*slippage), fill.fill_id));
    known
        .into_iter()
        .take(WORST)
        .map(|(fill, slippage)| (fill, slippage, fill_parts(fill)))
        .map(|(fill, slippage, parts)| WorstFill {
            fill_id: fill.fill_id,
            trade_id: trade_of.get(&fill.fill_id).map(|trade| trade.trade_id),
            date: fill.date,
            ts: fill.ts,
            leg: fill.leg,
            side: side_name(fill.side),
            opens: fill.opens,
            security_id: fill.security_id,
            quantity: fill.quantity,
            fill_price_paise: fill.fill_price,
            decision_ltp_paise: fill.decision.ltp,
            decision_touch_paise: decision_touch(fill),
            slippage_paise: slippage,
            spread_paise: parts.spread,
            delay_paise: parts.delay,
            share_of_premium: share(slippage, premium(fill)),
            instrument: trade_of.get(&fill.fill_id).map(|trade| named(trade)),
        })
        .collect()
}

fn labels(
    fills: &[&Fill],
    unknown: usize,
    unknown_trades: usize,
    applied: Option<Applied<'_>>,
) -> Vec<String> {
    let mut labels = Vec::new();
    if applied.is_none() {
        labels.push(SLIPPAGE_UNSET.to_string());
    }
    match unknown {
        0 => {}
        1 => labels.push("1 fill with no seen price".to_string()),
        many => labels.push(format!("{many} fills with no seen price")),
    }
    labels.extend(touchless_label(fills));
    let left_out = "with no seen price, left out of the per-trade average";
    match unknown_trades {
        0 => {}
        1 => labels.push(format!("1 trade {left_out}")),
        many => labels.push(format!("{many} trades {left_out}")),
    }
    labels
}

fn option_floors(input: &SlippageInput<'_>) -> BTreeMap<u32, i64> {
    let options: BTreeSet<u32> = input
        .trades
        .iter()
        .map(|viewed| &viewed.trade)
        .filter(|trade| trade.option_type.is_some())
        .flat_map(|trade| [Some(trade.entry_fill_id), trade.exit_fill_id])
        .flatten()
        .collect();
    input
        .fills
        .iter()
        .filter(|fill| options.contains(&fill.fill_id))
        .filter_map(|fill| {
            let floor = sale_floor(fill, InstrumentKind::option_on(input.kind), input.floors)?;
            Some((fill.fill_id, floor))
        })
        .collect()
}

pub fn slippage_analysis(input: &SlippageInput<'_>) -> SlippageAnalysis {
    let fills: Vec<&Fill> = input
        .fills
        .iter()
        .filter(|fill| input.kept.contains(&fill.date) && !fill.is_settlement())
        .collect();
    let floors = option_floors(input);
    let percentage = input.percentage.map(|percentage| Applied {
        percentage,
        floors: &floors,
    });
    let (entries, exits): (Vec<&Fill>, Vec<&Fill>) = fills.iter().partition(|fill| fill.opens);
    let known: Vec<i64> = fills
        .iter()
        .filter_map(|fill| fill.spread_slippage)
        .collect();
    let per_trade: Vec<i64> = input
        .trades
        .iter()
        .filter_map(|viewed| viewed.trade.spread_slippage)
        .collect();
    let unknown_trades = input.trades.len() - per_trade.len();
    let by_leg = grouped(&fills, |fill| (fill.leg, fill.side))
        .into_iter()
        .map(|((leg, side), group)| LegRow {
            leg,
            side: side_name(side),
            figures: figures(&group, percentage),
        })
        .collect();
    let by_hour = grouped(&fills, |fill| hour_of(fill.ts))
        .into_iter()
        .filter_map(|(hour, group)| {
            Some(HourRow {
                hour: hour?,
                figures: figures(&group, percentage),
            })
        })
        .collect();
    let fill_delays = grouped(&fills, |fill| {
        (fill.ts - fill.decision_ts).div_euclid(MILLIS)
    })
    .into_iter()
    .map(|(seconds, group)| Delay {
        seconds,
        fills: group.len() as u64,
    })
    .collect();
    let unknown = fills.len() - known.len();
    let crossed = crossed_touches(input.events, input.kept);
    let mut labels = labels(&fills, unknown, unknown_trades, percentage);
    labels.extend(crossed_label(crossed));
    SlippageAnalysis {
        total: Metric::paise(total_of(&fills), fills.len()),
        per_trade: mean(&per_trade),
        per_fill: mean(&known),
        entries: Metric::paise(total_of(&entries), entries.len()),
        exits: Metric::paise(total_of(&exits), exits.len()),
        share_of_premium: known_share(&fills),
        percentage: pct_metric(&fills, percentage),
        percentage_entries: pct_metric(&entries, percentage),
        percentage_exits: pct_metric(&exits, percentage),
        split: split(input, &fills, &entries, &exits),
        unknown_fills: unknown as u64,
        unknown_trades: unknown_trades as u64,
        by_leg,
        by_hour,
        distribution: distribution(&known),
        worst: worst(&fills, input.trades),
        fill_delays,
        past_displayed: past_displayed(&fills),
        crossed_touches: crossed,
        labels,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/metrics/slippage.rs"]
mod tests;
