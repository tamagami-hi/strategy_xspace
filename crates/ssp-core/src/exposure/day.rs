use super::holding::Holding;
use super::leg::{Carried, Closed, LegDay};
use super::market_time::{LegClocks, MarketTime};
use super::read::{ReadBasis, closing_value, frame_second, pricing_at, read_contract};
use super::rows::{BookRow, DAY_END, FILL};
use crate::clock::sources::SourceDays;
use crate::clock::unix_second;
use crate::exchange::Exchange;
use crate::tables::{InstrumentKind, RiskFreeRateRow, SessionRow, session_for};
use crate::view::View;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use time::{Date, Time};

const MS_PER_SECOND: i64 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub open: u64,
    pub close: u64,
}

pub struct Market<'a> {
    pub exchange: Exchange,
    pub rates: &'a [RiskFreeRateRow],
    pub sessions: &'a [SessionRow],
    pub step_seconds: u64,
    pub time: Option<&'a MarketTime>,
}

pub struct DayRead {
    pub closed: Vec<(u32, Closed)>,
    pub book: Vec<BookRow>,
    pub by_the_clock: bool,
}

pub fn window_of(market: &Market<'_>, held: &[&Holding], date: Date) -> Option<Window> {
    let kind = InstrumentKind::of_day(held.iter().map(|holding| holding.instrument()))
        .unwrap_or(InstrumentKind::Equity);
    let row = session_for(market.sessions, market.exchange, kind, date)?;
    let nearest = held.iter().filter_map(|holding| holding.expiry()).min();
    Some(Window {
        open: unix_second(date, row.open),
        close: unix_second(date, row.close_for(kind, nearest, date)),
    })
}

fn first_second(holding: &Holding, date: Date, window: Window) -> u64 {
    match holding.entry_date == date {
        true => holding.entry_second,
        false => window.open,
    }
}

fn last_second(holding: &Holding, date: Date, window: Window) -> u64 {
    holding
        .exit
        .filter(|exit| exit.date == date)
        .map_or(window.close, |exit| exit.second)
}

fn read_seconds(held: &[&Holding], date: Date, window: Window, step: u64) -> BTreeSet<u64> {
    let span = |holding: &&&Holding| {
        (
            first_second(holding, date, window),
            last_second(holding, date, window),
        )
    };
    let first = held.iter().map(|h| span(&h).0).min().unwrap_or(window.open);
    let last = held.iter().map(|h| span(&h).1).max().unwrap_or(window.open);
    let mut seconds: BTreeSet<u64> = (window.open..=last)
        .step_by(step.max(1) as usize)
        .filter(|second| *second >= first)
        .collect();
    for holding in held {
        if holding.entry_date == date {
            seconds.insert(holding.entry_second);
        }
        match holding.exit.filter(|exit| exit.date == date) {
            Some(exit) => seconds.insert(exit.second),
            None => seconds.insert(window.close),
        };
    }
    seconds
}

fn fills_at(legs: &[LegDay<'_>], second: u64, date: Date) -> BTreeSet<u32> {
    let mut fills = BTreeSet::new();
    for leg in legs {
        let holding = leg.holding;
        if holding.entry_date == date && holding.entry_second == second {
            fills.insert(holding.entry_fill);
        }
        if let Some(exit) = holding.exit.filter(|exit| exit.second == second) {
            fills.extend(exit.fill);
        }
    }
    fills
}

fn book_row<'l, 'h: 'l>(
    legs: impl Iterator<Item = &'l LegDay<'h>>,
    second: u64,
    date: Date,
    kind: &str,
    fill_id: Option<u32>,
) -> BookRow {
    let (mut open_legs, mut unknown_legs) = (0, 0);
    let [mut delta, mut gamma, mut theta, mut vega] = [0.0; 4];
    let (mut forward, mut quoted) = (None, None);
    for leg in legs {
        open_legs += 1;
        let Some(read) = leg.now else {
            unknown_legs += 1;
            continue;
        };
        let quantity = leg.holding.signed_quantity;
        delta += quantity * read.delta;
        gamma += quantity * read.gamma;
        theta += quantity * read.theta;
        vega += quantity * read.vega;
        match leg.holding.is_option() {
            true => forward = forward.or(Some(read.forward)),
            false => quoted = quoted.or(Some(read.forward)),
        }
    }
    let known = |value: f64| (unknown_legs == 0).then_some(value);
    BookRow {
        ts: second as i64 * MS_PER_SECOND,
        date,
        kind: kind.to_string(),
        fill_id,
        open_legs,
        unknown_legs,
        delta: known(delta),
        gamma: known(gamma),
        theta: known(theta),
        vega: known(vega),
        forward_paise: forward.or(quoted).filter(|_| unknown_legs == 0),
    }
}

fn close_leg(
    view: &mut View<Arc<SourceDays>>,
    leg: LegDay<'_>,
    date: Date,
    window: Window,
) -> Closed {
    let holding = leg.holding;
    if let Some(exit) = holding.exit.filter(|exit| exit.date == date) {
        return leg.close(Some(exit.price), Some(exit.second));
    }
    view.advance(window.close);
    let frame = frame_second(view, &holding.contract);
    let midnight = unix_second(date, Time::MIDNIGHT);
    let from = holding.entry_second.max(midnight);
    let value = closing_value(view, &holding.contract, window.close, from);
    leg.close(value, frame)
}

pub fn read_day(
    market: &Market<'_>,
    day: &Arc<SourceDays>,
    held: &[&Holding],
    carried: &mut BTreeMap<u32, Carried>,
    (window, basis): (Window, ReadBasis),
) -> DayRead {
    let date = day.date();
    let mut view = View::new(Arc::clone(day));
    let time = market.time;
    let clocks = time.and_then(|time| time.of_the_legs(date, held, carried));
    let mut clocks = clocks.unwrap_or_default();
    let by_the_clock = clocks.values().any(LegClocks::tells);
    let mut legs: Vec<LegDay<'_>> = held
        .iter()
        .map(|holding| {
            let (before, clocks) = (
                carried.remove(&holding.trade),
                clocks.remove(&holding.trade),
            );
            LegDay::open(holding, date, before, clocks)
        })
        .collect();
    let mut book = Vec::new();
    for second in read_seconds(held, date, window, market.step_seconds) {
        view.advance(second);
        let pricing = pricing_at(&view, market.rates, market.sessions, basis);
        for leg in &mut legs {
            let holding = leg.holding;
            if (first_second(holding, date, window)..=last_second(holding, date, window))
                .contains(&second)
            {
                leg.take(read_contract(
                    &view,
                    pricing.as_ref(),
                    &holding.contract,
                    basis,
                ));
            }
        }
        for fill in fills_at(&legs, second, date) {
            let open = legs.iter().filter(|leg| leg.holding.open_after(fill));
            book.push(book_row(open, second, date, FILL, Some(fill)));
        }
    }
    let staying = legs.iter().filter(|leg| leg.holding.carried_past(date));
    if staying.clone().next().is_some() {
        book.push(book_row(staying, window.close, date, DAY_END, None));
    }
    let closed = legs
        .into_iter()
        .map(|leg| (leg.holding.trade, close_leg(&mut view, leg, date, window)))
        .collect();
    DayRead {
        closed,
        book,
        by_the_clock,
    }
}
