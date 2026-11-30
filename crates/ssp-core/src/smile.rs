use crate::archive::chain::columns::Side;
use crate::archive::chain::day::DayColumns;
use crate::clock::{opening_frames, session_frames};
use crate::exchange::{UnderlyingKind, exchange_of};
use crate::greeks::{FramePricing, Unknown, frame_pricing};
use crate::registry::table::Registry;
use crate::tables::{RiskFreeRateRow, Segment, SessionRow, session_in_force};
use crate::view::{Holds, Snapshot, View};
use std::ops::Range;
use time::Date;

pub mod part;
pub mod table;

const WING_DELTA: f64 = 0.25;
const MS_PER_SECOND: i64 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moment {
    Open,
    Entry,
    Close,
}

impl Moment {
    pub const ALL: [Self; 3] = [Self::Open, Self::Entry, Self::Close];

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|moment| moment.name() == name)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Entry => "entry",
            Self::Close => "close",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    NoFrame,
    AxisUntrusted,
    NoRate,
    Unclassified,
    NoSession,
    Expired,
    NoForward,
    NoAtm,
    CallGap,
    PutGap,
    CallUnreached,
    PutUnreached,
    NoMarketData,
}

impl Reason {
    pub const ALL: [Self; 13] = [
        Self::NoFrame,
        Self::AxisUntrusted,
        Self::NoRate,
        Self::Unclassified,
        Self::NoSession,
        Self::Expired,
        Self::NoForward,
        Self::NoAtm,
        Self::CallGap,
        Self::PutGap,
        Self::CallUnreached,
        Self::PutUnreached,
        Self::NoMarketData,
    ];

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|reason| reason.name() == name)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::NoFrame => "no_frame",
            Self::AxisUntrusted => "axis_untrusted",
            Self::NoRate => "no_rate",
            Self::Unclassified => "unclassified",
            Self::NoSession => "no_session",
            Self::Expired => "expired",
            Self::NoForward => "no_forward",
            Self::NoAtm => "no_atm",
            Self::CallGap => "call_gap",
            Self::PutGap => "put_gap",
            Self::CallUnreached => "call_unreached",
            Self::PutUnreached => "put_unreached",
            Self::NoMarketData => "no_market_data",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Row {
    pub date: Date,
    pub moment: Moment,
    pub ts: Option<i64>,
    pub forward_paise: Option<f64>,
    pub years: Option<f64>,
    pub risk_free_rate_id: Option<i64>,
    pub iv_atm: Option<f64>,
    pub iv_call_25: Option<f64>,
    pub iv_put_25: Option<f64>,
    pub risk_reversal: Option<f64>,
    pub butterfly: Option<f64>,
    pub slope: Option<f64>,
    pub slope_strikes: Option<u32>,
    pub unknown: Option<Reason>,
}

#[derive(Debug, Clone, Copy)]
struct Quote {
    position: usize,
    iv: f64,
    delta: f64,
}

#[derive(Debug, Clone, Copy)]
struct Wing {
    iv: f64,
    outer: usize,
}

impl From<Unknown> for Reason {
    fn from(unknown: Unknown) -> Self {
        match unknown {
            Unknown::NoRiskFreeRate => Self::NoRate,
            Unknown::Unclassified => Self::Unclassified,
            Unknown::NoSession => Self::NoSession,
            Unknown::Expired => Self::Expired,
            Unknown::NoForward
            | Unknown::NoQuote
            | Unknown::NoBid
            | Unknown::NoAsk
            | Unknown::AskUnderBid
            | Unknown::UnderIntrinsic
            | Unknown::OverUpperBound
            | Unknown::Solver => Self::NoForward,
        }
    }
}

impl Row {
    fn unread(date: Date, moment: Moment, ts: Option<i64>, unknown: Option<Reason>) -> Self {
        Self {
            date,
            moment,
            ts,
            forward_paise: None,
            years: None,
            risk_free_rate_id: None,
            iv_atm: None,
            iv_call_25: None,
            iv_put_25: None,
            risk_reversal: None,
            butterfly: None,
            slope: None,
            slope_strikes: None,
            unknown,
        }
    }
}

pub fn unread_day(date: Date, entry_ts: Option<i64>, reason: Reason) -> Vec<Row> {
    let entry = entry_ts.map(|_| Moment::Entry);
    [Some(Moment::Open), entry, Some(Moment::Close)]
        .into_iter()
        .flatten()
        .map(|moment| Row::unread(date, moment, None, Some(reason)))
        .collect()
}

pub fn day_rows<D: Holds + Clone>(
    days: &D,
    entry_ts: Option<i64>,
    rates: &[RiskFreeRateRow],
    sessions: &[SessionRow],
) -> Vec<Row> {
    let Some(day) = days.chain() else {
        return unread_day(days.date(), entry_ts, Reason::NoMarketData);
    };
    let ids = Registry::default();
    let inside = session_inside(day, sessions);
    let entry = entry_ts.map(|ts| (Moment::Entry, entry_frame(day, ts)));
    let last = (Moment::Close, inside.clone().map(|inside| inside.end - 1));
    let mut view = View::new(days.clone(), &ids);
    let later = [entry, Some(last)]
        .into_iter()
        .flatten()
        .map(|(moment, frame)| moment_row(day, &mut view, moment, frame, rates, sessions));
    let mut opening = View::new(days.clone(), &ids);
    std::iter::once(open_row(day, &mut opening, inside, rates, sessions))
        .chain(later)
        .collect()
}

fn open_row<D: Holds>(
    day: &DayColumns,
    view: &mut View<'_, D>,
    inside: Result<Range<usize>, Reason>,
    rates: &[RiskFreeRateRow],
    sessions: &[SessionRow],
) -> Row {
    let inside = match inside {
        Ok(inside) => inside,
        Err(reason) => return moment_row(day, view, Moment::Open, Err(reason), rates, sessions),
    };
    let mut read = |frame| moment_row(day, view, Moment::Open, Ok(frame), rates, sessions);
    let first = read(inside.start);
    let waits = |row: &Row| matches!(row.unknown, Some(Reason::NoForward | Reason::NoAtm));
    if !waits(&first) {
        return first;
    }
    opening_frames(day, inside)
        .skip(1)
        .map(read)
        .find(|row| !waits(row))
        .unwrap_or(first)
}

fn session_inside(day: &DayColumns, sessions: &[SessionRow]) -> Result<Range<usize>, Reason> {
    let exchange =
        exchange_of(UnderlyingKind::Index, day.underlying().name()).ok_or(Reason::Unclassified)?;
    let session =
        session_in_force(sessions, exchange, Segment::Fo, day.date()).ok_or(Reason::NoSession)?;
    let inside = session_frames(day, session.open, session.close);
    match inside.is_empty() {
        true => Err(Reason::NoFrame),
        false => Ok(inside),
    }
}

fn entry_frame(day: &DayColumns, entry_ts: i64) -> Result<usize, Reason> {
    u64::try_from(entry_ts / MS_PER_SECOND)
        .ok()
        .and_then(|second| day.at_second(second))
        .ok_or(Reason::NoFrame)
}

fn moment_row<D: Holds>(
    day: &DayColumns,
    view: &mut View<'_, D>,
    moment: Moment,
    frame: Result<usize, Reason>,
    rates: &[RiskFreeRateRow],
    sessions: &[SessionRow],
) -> Row {
    let ts = frame.ok().map(|at| day.timestamp_ms(at) as i64);
    let unread = |reason| Row::unread(day.date(), moment, ts, Some(reason));
    if day.axis_untrusted() {
        return unread(Reason::AxisUntrusted);
    }
    let frame = match frame {
        Ok(frame) => frame,
        Err(reason) => return unread(reason),
    };
    view.advance(day.second(frame));
    let chain = view
        .latest()
        .expect("a day's frame is seen at its own second");
    match frame_pricing(&chain, rates, sessions) {
        Ok(pricing) => read_smile(Row::unread(day.date(), moment, ts, None), &chain, &pricing),
        Err(unknown) => unread(unknown.into()),
    }
}

fn read_smile(unread: Row, chain: &Snapshot<'_>, pricing: &FramePricing) -> Row {
    let strikes = chain.strikes();
    let split = strikes.partition_point(|strike| (*strike as f64) < pricing.forward_paise);
    let calls = known_quotes(chain, pricing, Side::Call, split..strikes.len());
    let puts = known_quotes(chain, pricing, Side::Put, (0..split).rev());
    let call = wing(&calls, Reason::CallGap, Reason::CallUnreached);
    let put = wing(&puts, Reason::PutGap, Reason::PutUnreached);
    let iv_atm = at_the_forward(&puts, &calls, split, chain, pricing);
    let wings = call.ok().zip(put.ok());
    let fitted = wings.zip(iv_atm).map(|((call, put), atm)| {
        let range = put.outer..=call.outer;
        let kept: Vec<Quote> = puts
            .iter()
            .chain(&calls)
            .filter(|quote| range.contains(&quote.position))
            .copied()
            .collect();
        fit_slope(&kept, atm, chain, pricing)
    });
    Row {
        forward_paise: Some(pricing.forward_paise),
        years: Some(pricing.years),
        risk_free_rate_id: Some(pricing.risk_free_rate_id),
        iv_atm,
        iv_call_25: call.ok().map(|wing| wing.iv),
        iv_put_25: put.ok().map(|wing| wing.iv),
        risk_reversal: wings.map(|(call, put)| call.iv - put.iv),
        butterfly: wings
            .zip(iv_atm)
            .map(|((call, put), atm)| 0.5 * (call.iv + put.iv) - atm),
        slope: fitted.map(|(slope, _)| slope),
        slope_strikes: fitted.map(|(_, strikes)| strikes),
        unknown: iv_atm
            .is_none()
            .then_some(Reason::NoAtm)
            .or(call.err())
            .or(put.err()),
        ..unread
    }
}

fn known_quotes(
    chain: &Snapshot<'_>,
    pricing: &FramePricing,
    side: Side,
    outward: impl Iterator<Item = usize>,
) -> Vec<Quote> {
    outward
        .filter_map(|position| {
            let greeks = pricing.greeks(chain, side, position).ok()?;
            Some(Quote {
                position,
                iv: greeks.iv,
                delta: greeks.delta.abs(),
            })
        })
        .collect()
}

fn wing(outward: &[Quote], gap: Reason, unreached: Reason) -> Result<Wing, Reason> {
    let crossing = |pair: &&[Quote]| pair[0].delta >= WING_DELTA && pair[1].delta < WING_DELTA;
    let pair = outward.windows(2).find(crossing).ok_or(unreached)?;
    let (inner, outer) = (pair[0], pair[1]);
    if inner.position.abs_diff(outer.position) != 1 {
        return Err(gap);
    }
    let share = (inner.delta - WING_DELTA) / (inner.delta - outer.delta);
    Ok(Wing {
        iv: inner.iv + share * (outer.iv - inner.iv),
        outer: outer.position,
    })
}

fn log_moneyness(quote: &Quote, chain: &Snapshot<'_>, pricing: &FramePricing) -> f64 {
    (chain.strikes()[quote.position] as f64 / pricing.forward_paise).ln()
}

fn at_the_forward(
    puts: &[Quote],
    calls: &[Quote],
    split: usize,
    chain: &Snapshot<'_>,
    pricing: &FramePricing,
) -> Option<f64> {
    let put = puts.first().filter(|quote| quote.position + 1 == split)?;
    let call = calls.first().filter(|quote| quote.position == split)?;
    let below = log_moneyness(put, chain, pricing);
    let above = log_moneyness(call, chain, pricing);
    let share = -below / (above - below);
    Some(put.iv + share * (call.iv - put.iv))
}

fn fit_slope(
    quotes: &[Quote],
    iv_atm: f64,
    chain: &Snapshot<'_>,
    pricing: &FramePricing,
) -> (f64, u32) {
    let scale = iv_atm * pricing.years.sqrt();
    let moneyness = |quote: &Quote| log_moneyness(quote, chain, pricing) / scale;
    let count = quotes.len() as f64;
    let mean_x = quotes.iter().map(moneyness).sum::<f64>() / count;
    let mean_y = quotes.iter().map(|quote| quote.iv).sum::<f64>() / count;
    let centred = |quote: &Quote| (moneyness(quote) - mean_x, quote.iv - mean_y);
    let (covariance, variance) = quotes
        .iter()
        .map(centred)
        .fold((0.0, 0.0), |(covariance, variance), (x, y)| {
            (covariance + x * y, variance + x * x)
        });
    (covariance / variance, quotes.len() as u32)
}

#[cfg(test)]
#[path = "../../../tests/unit/core/smile_chain.rs"]
pub(crate) mod chain;
#[cfg(test)]
#[path = "../../../tests/unit/core/smile_part.rs"]
mod part_tests;
#[cfg(test)]
#[path = "../../../tests/unit/core/smile.rs"]
mod tests;
#[cfg(test)]
#[path = "../../../tests/unit/core/smile_unknown.rs"]
mod unknown_tests;
