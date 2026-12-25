use crate::admin::rates::date_of;
use crate::auth::login::detail;
use crate::db::page::{DEFAULT_LIMIT, MAX_LIMIT};
use crate::http::error::Detail;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Deserialize;
use ssp_core::results::fills::{FillReason, Side};
use ssp_core::results::settings::DayOfWeek;
use ssp_core::results::view::ViewTrade;
use time::{Date, Month};

#[derive(Debug, Default, Deserialize)]
pub struct ViewQuery {
    pub adjustment: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct DailyQuery {
    pub adjustment: Option<String>,
    pub format: Option<String>,
    pub dte: Option<String>,
    pub weekday: Option<String>,
    pub month: Option<String>,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct TradesQuery {
    pub adjustment: Option<String>,
    pub dte: Option<String>,
    pub weekday: Option<String>,
    pub month: Option<String>,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub side: Option<String>,
    pub leg: Option<String>,
    pub exit_reason: Option<String>,
    pub result: Option<String>,
    pub sort: Option<String>,
    pub order: Option<String>,
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

impl TradesQuery {
    pub fn asked(&self) -> TradeAsked<'_> {
        TradeAsked {
            days: DayAsked {
                dte: self.dte.as_deref(),
                weekday: self.weekday.as_deref(),
                month: self.month.as_deref(),
                date_from: self.date_from.as_deref(),
                date_to: self.date_to.as_deref(),
            },
            side: self.side.as_deref(),
            leg: self.leg.as_deref(),
            exit_reason: self.exit_reason.as_deref(),
            result: self.result.as_deref(),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct FillsQuery {
    pub adjustment: Option<String>,
    pub trade_id: Option<String>,
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct EquityQuery {
    pub adjustment: Option<String>,
    pub format: Option<String>,
    pub date: Option<String>,
    pub most_points: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct EventsQuery {
    pub date: Option<String>,
    pub kind: Option<String>,
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DayFilter {
    pub dte: Option<Vec<i16>>,
    pub weekdays: Option<Vec<DayOfWeek>>,
    pub month: Option<(i32, Month)>,
    pub from: Option<Date>,
    pub to: Option<Date>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct DayAsked<'a> {
    pub dte: Option<&'a str>,
    pub weekday: Option<&'a str>,
    pub month: Option<&'a str>,
    pub date_from: Option<&'a str>,
    pub date_to: Option<&'a str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TradeResult {
    Win,
    Loss,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortBy {
    EntryTs,
    NetPnl,
    Mae,
    Mfe,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TradeFilter {
    pub days: DayFilter,
    pub side: Option<Side>,
    pub leg: Option<u16>,
    pub exit_reason: Option<FillReason>,
    pub result: Option<TradeResult>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paged {
    pub offset: usize,
    pub limit: usize,
}

fn list<T>(text: &str, read: impl Fn(&str) -> Option<T>) -> Option<Vec<T>> {
    text.split(',').map(|part| read(part.trim())).collect()
}

fn month_of(text: &str) -> Option<(i32, Month)> {
    let (year, month) = text.split_once('-')?;
    let month: u8 = month.parse().ok()?;
    Some((year.parse().ok()?, Month::try_from(month).ok()?))
}

fn checked<T>(
    text: Option<&str>,
    path: &str,
    problem: &str,
    read: impl Fn(&str) -> Option<T>,
    problems: &mut Vec<Detail>,
) -> Option<T> {
    let text = text?;
    let read = read(text);
    if read.is_none() {
        problems.push(detail(path, problem));
    }
    read
}

pub fn day_filter(asked: &DayAsked<'_>, problems: &mut Vec<Detail>) -> DayFilter {
    let whole = |text: &str| list(text, |part| part.parse::<i16>().ok());
    let days = |text: &str| list(text, DayOfWeek::from_name);
    DayFilter {
        dte: checked(asked.dte, "dte", "whole days, e.g. 0,1,2", whole, problems),
        weekdays: checked(
            asked.weekday,
            "weekday",
            "mon to sun, e.g. mon,thu",
            days,
            problems,
        ),
        month: checked(asked.month, "month", "a month, YYYY-MM", month_of, problems),
        from: asked
            .date_from
            .and_then(|text| date_of("date_from", text, problems)),
        to: asked
            .date_to
            .and_then(|text| date_of("date_to", text, problems)),
    }
}

impl DayFilter {
    pub fn holds(&self, date: Date, dte: Option<i16>, weekday: DayOfWeek) -> bool {
        let dte_kept = self
            .dte
            .as_ref()
            .is_none_or(|kept| dte.is_some_and(|dte| kept.contains(&dte)));
        let weekday_kept = self
            .weekdays
            .as_ref()
            .is_none_or(|kept| kept.contains(&weekday));
        let month_kept = self
            .month
            .is_none_or(|(year, month)| date.year() == year && date.month() == month);
        dte_kept
            && weekday_kept
            && month_kept
            && self.from.is_none_or(|from| date >= from)
            && self.to.is_none_or(|to| date <= to)
    }
}

pub struct TradeAsked<'a> {
    pub days: DayAsked<'a>,
    pub side: Option<&'a str>,
    pub leg: Option<&'a str>,
    pub exit_reason: Option<&'a str>,
    pub result: Option<&'a str>,
}

pub fn trade_filter(asked: &TradeAsked<'_>, problems: &mut Vec<Detail>) -> TradeFilter {
    let side = |text: &str| match text {
        "buy" => Some(Side::Buy),
        "sell" => Some(Side::Sell),
        _ => None,
    };
    let result = |text: &str| match text {
        "win" => Some(TradeResult::Win),
        "loss" => Some(TradeResult::Loss),
        _ => None,
    };
    let leg = |text: &str| text.parse::<u16>().ok();
    TradeFilter {
        days: day_filter(&asked.days, problems),
        side: checked(asked.side, "side", "buy or sell", side, problems),
        leg: checked(asked.leg, "leg", "a leg's number", leg, problems),
        exit_reason: checked(
            asked.exit_reason,
            "exit_reason",
            "a fill reason, e.g. stop_loss",
            FillReason::from_name,
            problems,
        ),
        result: checked(asked.result, "result", "win or loss", result, problems),
    }
}

impl TradeFilter {
    pub fn holds(&self, viewed: &ViewTrade) -> bool {
        let trade = &viewed.trade;
        let result_kept = self.result.is_none_or(|result| {
            trade.net_pnl.is_some_and(|net| match result {
                TradeResult::Win => net > 0,
                TradeResult::Loss => net < 0,
            })
        });
        self.days.holds(trade.entry_date, trade.dte, trade.weekday)
            && self.side.is_none_or(|side| trade.side == side)
            && self.leg.is_none_or(|leg| trade.leg == leg)
            && self
                .exit_reason
                .is_none_or(|reason| trade.exit_reason == reason)
            && result_kept
    }
}

pub fn sort_of(
    sort: Option<&str>,
    order: Option<&str>,
    problems: &mut Vec<Detail>,
) -> (SortBy, bool) {
    let by = |text: &str| match text {
        "entry_ts" => Some(SortBy::EntryTs),
        "net_pnl" => Some(SortBy::NetPnl),
        "mae" => Some(SortBy::Mae),
        "mfe" => Some(SortBy::Mfe),
        _ => None,
    };
    let descending = |text: &str| match text {
        "asc" => Some(false),
        "desc" => Some(true),
        _ => None,
    };
    let problem = "entry_ts, net_pnl, mae or mfe";
    let sort = checked(sort, "sort", problem, by, problems);
    let order = checked(order, "order", "asc or desc", descending, problems);
    (sort.unwrap_or(SortBy::EntryTs), order.unwrap_or(false))
}

pub fn whole_sort_of(
    sort: Option<&str>,
    order: Option<&str>,
    problems: &mut Vec<Detail>,
) -> (SortBy, bool) {
    if sort.is_some_and(|sort| !["entry_ts", "net_pnl"].contains(&sort)) {
        problems.push(detail("sort", "entry_ts or net_pnl"));
        return (SortBy::EntryTs, false);
    }
    sort_of(sort, order, problems)
}

pub fn sorted(trades: &mut [ViewTrade], by: SortBy, descending: bool) {
    trades.sort_by(|a, b| {
        let key = |viewed: &ViewTrade| {
            let trade = &viewed.trade;
            match by {
                SortBy::EntryTs => Some(i128::from(trade.entry_ts)),
                SortBy::NetPnl => trade.net_pnl,
                SortBy::Mae => Some(i128::from(trade.mae)),
                SortBy::Mfe => Some(i128::from(trade.mfe)),
            }
        };
        let order = key(a).cmp(&key(b));
        let order = if descending { order.reverse() } else { order };
        order.then(a.trade.trade_id.cmp(&b.trade.trade_id))
    });
}

pub fn cursor_at(offset: usize) -> String {
    URL_SAFE_NO_PAD.encode(format!("offset.{offset}"))
}

pub fn paged(limit: Option<i64>, cursor: Option<&str>, problems: &mut Vec<Detail>) -> Paged {
    let limit = limit.unwrap_or(DEFAULT_LIMIT);
    if !(1..=MAX_LIMIT).contains(&limit) {
        problems.push(detail("limit", "1 to 500"));
    }
    let read = |text: &str| {
        let bytes = URL_SAFE_NO_PAD.decode(text).ok()?;
        let text = String::from_utf8(bytes).ok()?;
        text.strip_prefix("offset.")?.parse().ok()
    };
    let offset = checked(cursor, "cursor", "a cursor this list gave", read, problems);
    Paged {
        offset: offset.unwrap_or(0),
        limit: limit.clamp(1, MAX_LIMIT) as usize,
    }
}

impl Paged {
    pub fn take<T>(&self, rows: Vec<T>) -> (Vec<T>, Option<String>) {
        let end = self.offset.saturating_add(self.limit);
        let more = rows.len() > end;
        let items = rows
            .into_iter()
            .skip(self.offset)
            .take(self.limit)
            .collect();
        (items, more.then(|| cursor_at(end)))
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/http/filters.rs"]
mod tests;
