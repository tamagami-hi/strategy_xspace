use crate::results::fills::Fill;
use crate::results::view::ViewDay;
use std::collections::BTreeMap;
use time::Date;

const FROM: &str = "of the net P&L is from";
const PRICED: &str = "with an exit priced at its contract's last price in the data";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LastTradeDay {
    pub exits: u32,
    pub net_paise: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastTrades {
    pub days: BTreeMap<Date, LastTradeDay>,
}

pub fn last_trades<'f>(
    fills: impl IntoIterator<Item = &'f Fill>,
    days: &[ViewDay],
    counted_on: impl Fn(Date) -> Date,
) -> Option<LastTrades> {
    let kept = days.iter().filter(|viewed| viewed.kept);
    let nets: BTreeMap<Date, Option<i64>> = kept
        .map(|viewed| (viewed.day.date, viewed.day.net_pnl))
        .collect();
    let mut found: BTreeMap<Date, LastTradeDay> = BTreeMap::new();
    let priced = fills.into_iter().filter(|fill| fill.at_last_trade());
    for date in priced.map(|fill| counted_on(fill.date)) {
        let Some(net_paise) = nets.get(&date).copied() else {
            continue;
        };
        let day = LastTradeDay {
            exits: 0,
            net_paise,
        };
        found.entry(date).or_insert(day).exits += 1;
    }
    (!found.is_empty()).then_some(LastTrades { days: found })
}

fn grouped(whole: u64) -> String {
    let digits = whole.to_string();
    let (rest, last) = digits.split_at(digits.len().saturating_sub(3));
    let pairs = rest.as_bytes().rchunks(2).rev();
    let pairs: Vec<&str> = pairs
        .filter_map(|pair| std::str::from_utf8(pair).ok())
        .collect();
    match pairs.is_empty() {
        true => last.to_string(),
        false => format!("{},{last}", pairs.join(",")),
    }
}

fn rupees(paise: i64) -> String {
    let sign = if paise < 0 { "-" } else { "" };
    let paise = paise.unsigned_abs();
    format!("{sign}₹{}.{:02}", grouped(paise / 100), paise % 100)
}

impl LastTrades {
    pub fn net_paise(&self) -> Option<i64> {
        let mut nets = self.days.values().map(|day| day.net_paise);
        nets.try_fold(0i64, |sum, net| sum.checked_add(net?))
    }

    pub fn label(&self) -> String {
        let part = self.net_paise().map(rupees);
        let part = part.unwrap_or_else(|| "an unknown part".to_string());
        let days = match self.days.len() {
            1 => "1 day".to_string(),
            many => format!("{many} days"),
        };
        format!("{part} {FROM} {days} {PRICED}")
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/adjust/last_trades.rs"]
mod tests;
