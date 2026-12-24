use super::day::{Market, Window, read_day, window_of};
use super::holding::Holding;
use super::leg::{Carried, Closed, Parts};
use super::minutes::{
    MinuteBasis, NO_CANDLE_FOLDER, NO_IV_FORM, NO_MINUTE_FILE, NOT_IN_CHAIN_FILE, listed,
    minute_dates, not_opened_reason,
};
use super::read::ReadBasis;
use super::rows::{AttributionRecord, AttributionRow, BookRow, CONVENTION, RateRead, TIME_BASIS};
use super::step::ViewPart;
use super::stored::write_attribution;
use super::walk::DayPart;
use crate::archive::chain::day::DayColumns;
use crate::clock::ClockError;
use crate::clock::sources::SourceDays;
use crate::exchange::UnderlyingKind;
use crate::results::ResultsError;
use crate::results::lost::LostDays;
use crate::results::trades::Trade;
use crate::results::view::ViewDay;
use crate::tables::rate_in_force;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;
use time::Date;

pub const STEP_SECONDS: u64 = 300;
pub const NO_RISK_FREE_RATE: &str = "no_risk_free_rate";
pub const NO_MARKET_DATA: &str = "no_market_data";
pub const NO_COMPLETE_READ: &str = "no_complete_read";
pub const NO_CARRIED_VALUE: &str = "no_carried_value";
pub const GROSS_UNKNOWN: &str = "gross_unknown";
pub const NO_SESSION: &str = "no_session";
pub const AXIS_UNTRUSTED: &str = "axis_untrusted";
pub const GROSS_NOT_WALKED: &str = "gross_not_walked";

#[derive(Debug, Clone, PartialEq)]
pub struct Attributed {
    pub rows: Vec<AttributionRow>,
    pub book: Vec<BookRow>,
    pub record: AttributionRecord,
}

pub struct Given<'a> {
    pub view: &'a str,
    pub kind: UnderlyingKind,
    pub trades: &'a [Trade],
    pub days: &'a [ViewDay],
    pub market: Market<'a>,
    pub minutes: MinuteBasis,
}

pub struct Attribution<'a> {
    given: Given<'a>,
    holdings: Vec<Holding>,
    carried: BTreeMap<u32, Carried>,
    carried_from: Option<Date>,
    rows: BTreeMap<Date, AttributionRow>,
    book: Vec<BookRow>,
    opening: Vec<Date>,
    minute_dates: BTreeSet<Date>,
    lost: LostDays,
}

fn rounded(paise: f64) -> Option<i64> {
    paise.is_finite().then(|| paise.round() as i64)
}

fn unknown_row(day: &ViewDay, why: &str) -> AttributionRow {
    AttributionRow {
        date: day.day.date,
        gross_pnl: day.day.gross_pnl,
        delta: None,
        gamma: None,
        theta: None,
        vega: None,
        execution: None,
        residual: None,
        unread: None,
        pct_slippage: day.pct_slippage,
        charges: day.day.charges,
        net_pnl: day.day.net_pnl,
        reads: 0,
        reads_unknown: 0,
        longest_step_seconds: 0,
        risk_free_rate_id: None,
        unknown: Some(why.to_string()),
    }
}

fn residual_of(gross: i64, parts: [Option<i64>; 5]) -> Option<i64> {
    parts
        .into_iter()
        .try_fold(gross, |left, part| left.checked_sub(part?))
}

fn known_row(day: &ViewDay, gross: i64, parts: &Parts) -> AttributionRow {
    let [delta, gamma, theta, vega, execution, unread] = [
        parts.delta,
        parts.gamma,
        parts.theta,
        parts.vega,
        parts.execution,
        parts.unread,
    ]
    .map(rounded);
    AttributionRow {
        delta,
        gamma,
        theta,
        vega,
        execution,
        unread,
        residual: residual_of(gross, [delta, gamma, theta, vega, execution]),
        unknown: None,
        ..unknown_row(day, "")
    }
}

fn day_row(day: &ViewDay, closed: &[(u32, Closed)]) -> AttributionRow {
    let mut parts = Parts::default();
    for (_, leg) in closed {
        parts.add(&leg.parts);
    }
    let reads = closed.iter().map(|(_, leg)| leg.reads).sum();
    let walked: Option<f64> = closed.iter().map(|(_, leg)| leg.walked).sum();
    let mut row = match (day.day.gross_pnl, walked.and_then(rounded)) {
        (None, _) => unknown_row(day, GROSS_UNKNOWN),
        (Some(_), None) => unknown_row(day, NO_CARRIED_VALUE),
        (Some(_), Some(_)) if reads == 0 => unknown_row(day, NO_COMPLETE_READ),
        (Some(gross), Some(walked)) if walked != gross => unknown_row(day, GROSS_NOT_WALKED),
        (Some(gross), Some(_)) => known_row(day, gross, &parts),
    };
    row.reads = reads;
    row.reads_unknown = closed.iter().map(|(_, leg)| leg.reads_unknown).sum();
    let longest = closed.iter().map(|(_, leg)| leg.longest_step).max();
    row.longest_step_seconds = longest.map_or(0, |step| i32::try_from(step).unwrap_or(i32::MAX));
    row
}

fn held_on<'h>(
    holdings: &'h [Holding],
    lost: &'h LostDays,
    date: Date,
) -> impl Iterator<Item = &'h Holding> {
    holdings.iter().filter(move |holding| {
        let left = holding.exit.is_none() && lost.unpriced_left_by(holding.entry_date, date);
        holding.held_on(date) && !left
    })
}

impl<'a> Attribution<'a> {
    pub fn new(given: Given<'a>) -> Self {
        let kind = given.kind;
        let holdings = given
            .trades
            .iter()
            .filter_map(|trade| Holding::of(trade, kind))
            .collect();
        let minute_dates = minute_dates(given.days);
        let lost = LostDays::of(given.days.iter().map(|viewed| &viewed.day), given.trades);
        let mut attribution = Self {
            given,
            holdings,
            carried: BTreeMap::new(),
            carried_from: None,
            rows: BTreeMap::new(),
            book: Vec::new(),
            opening: Vec::new(),
            minute_dates,
            lost,
        };
        attribution.plan();
        attribution
    }

    fn held(&self, date: Date) -> impl Iterator<Item = &Holding> {
        held_on(&self.holdings, &self.lost, date)
    }

    fn holds(&self, date: Date) -> bool {
        self.held(date).next().is_some()
    }

    fn has_rate(&self, date: Date) -> bool {
        !self.holds_option(date) || rate_in_force(self.given.market.rates, date).is_some()
    }

    fn holds_option(&self, date: Date) -> bool {
        self.held(date).any(Holding::is_option)
    }

    fn unopenable(&self, date: Date) -> Option<&'static str> {
        let minutes = self.given.minutes;
        match self.minute_dates.contains(&date) {
            false => None,
            true if !minutes.folder => Some(NO_CANDLE_FOLDER),
            true if minutes.iv.is_none() && self.holds_option(date) => Some(NO_IV_FORM),
            true => None,
        }
    }

    fn unread_reason(&self, date: Date) -> &'static str {
        match self.minute_dates.contains(&date) {
            true => self.unopenable(date).unwrap_or(NO_MINUTE_FILE),
            false => NO_MARKET_DATA,
        }
    }

    fn wanted(&self, day: &ViewDay) -> bool {
        let date = day.day.date;
        day.kept
            && day.day.gross_pnl.is_some()
            && self.holds(date)
            && self.has_rate(date)
            && self.unopenable(date).is_none()
    }

    fn feeds(&self, day: &ViewDay, next: Option<&&ViewDay>) -> bool {
        let date = day.day.date;
        next.is_some_and(|next| {
            self.wanted(next)
                && self.has_rate(date)
                && self.unopenable(date).is_none()
                && self
                    .held(next.day.date)
                    .any(|holding| holding.carried_past(date))
        })
    }

    fn plan(&mut self) {
        let days = self.given.days;
        let sessions: Vec<&ViewDay> = days.iter().filter(|d| !d.day.status.is_gap()).collect();
        for (place, day) in sessions.iter().enumerate() {
            let date = day.day.date;
            if self.wanted(day) || self.feeds(day, sessions.get(place + 1)) {
                self.opening.push(date);
            }
            if !day.kept || !self.holds(date) {
                continue;
            }
            let why = match (self.has_rate(date), day.day.gross_pnl) {
                (false, _) => NO_RISK_FREE_RATE,
                (true, None) => GROSS_UNKNOWN,
                (true, Some(_)) => self.unread_reason(date),
            };
            self.rows.insert(date, unknown_row(day, why));
        }
    }

    fn view_day(&self, date: Date) -> Option<&'a ViewDay> {
        self.given.days.iter().find(|day| day.day.date == date)
    }

    fn day_before(&self, date: Date) -> Option<Date> {
        let dates = self.given.days.iter().map(|day| day.day.date);
        dates.filter(|earlier| *earlier < date).max()
    }

    fn basis<'d>(&self, day: &'d SourceDays) -> ReadBasis<'d> {
        let minute = self.minute_dates.contains(&day.date());
        match minute {
            true => ReadBasis::Minutes {
                form: self.given.minutes.iv,
                iv: day.candle_iv(),
            },
            false => ReadBasis::Quotes,
        }
    }

    fn readable(&self, day: &SourceDays, held: &[&Holding]) -> Result<Window, &'static str> {
        let minute = self.minute_dates.contains(&day.date());
        if minute && !listed(day.chain(), held) {
            return Err(NOT_IN_CHAIN_FILE);
        }
        let reads_the_axis = held.iter().any(|holding| holding.is_option());
        if reads_the_axis && day.chain().is_some_and(DayColumns::axis_untrusted) {
            return Err(AXIS_UNTRUSTED);
        }
        window_of(&self.given.market, held, day.date()).ok_or(NO_SESSION)
    }

    fn rate_row(&self, date: Date) -> Option<i64> {
        self.holds_option(date)
            .then(|| rate_in_force(self.given.market.rates, date))
            .flatten()
            .map(|row| row.id)
    }

    fn record(&self) -> AttributionRecord {
        let rows = self.rows.values();
        let used: BTreeSet<i64> = rows.filter_map(|row| row.risk_free_rate_id).collect();
        let rates = self.given.market.rates.iter();
        let read = rates.filter(|row| used.contains(&row.id));
        let unknown = self.rows.values().filter(|row| row.unknown.is_some());
        let unknown = unknown.count() as u32;
        AttributionRecord {
            view: self.given.view.to_string(),
            step_seconds: self.given.market.step_seconds,
            convention: CONVENTION.to_string(),
            time_basis: TIME_BASIS.to_string(),
            days_held: self.rows.len() as u32,
            days_read: self.rows.len() as u32 - unknown,
            days_unknown: unknown,
            risk_free_rates: read.map(RateRead::from).collect(),
            ssp_core_version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }

    pub fn finish(self) -> Attributed {
        let record = self.record();
        Attributed {
            rows: self.rows.into_values().collect(),
            book: self.book,
            record,
        }
    }
}

impl ViewPart for Attribution<'_> {
    fn dates(&self) -> Vec<Date> {
        self.opening.clone()
    }

    fn write(self, view: &Path) -> Result<(), ResultsError> {
        write_attribution(view, &self.finish())
    }
}

impl DayPart for Attribution<'_> {
    fn read_day(&mut self, day: &Arc<SourceDays>) {
        let date = day.date();
        let Some(viewed) = self.view_day(date) else {
            return;
        };
        let held: Vec<&Holding> = held_on(&self.holdings, &self.lost, date).collect();
        let window = match self.readable(day, &held) {
            Ok(window) => window,
            Err(why) => {
                if viewed.kept {
                    self.rows.insert(date, unknown_row(viewed, why));
                }
                return;
            }
        };
        if self.carried_from != self.day_before(date) {
            self.carried.clear();
        }
        self.carried_from = Some(date);
        let basis = self.basis(day);
        let read = read_day(
            &self.given.market,
            day,
            &held,
            &mut self.carried,
            (window, basis),
        );
        for (trade, closed) in &read.closed {
            let carried_on = self.holdings.iter().find(|h| h.trade == *trade);
            if carried_on.is_some_and(|holding| holding.carried_past(date)) {
                self.carried.insert(*trade, closed.carried);
            }
        }
        if !viewed.kept {
            return;
        }
        let mut row = day_row(viewed, &read.closed);
        row.risk_free_rate_id = self.rate_row(date);
        self.rows.insert(date, row);
        self.book.extend(read.book);
    }

    fn not_opened(&mut self, date: Date, error: &ClockError) {
        tracing::warn!(%date, %error, "attribution: the day will not open");
        let minute = self.minute_dates.contains(&date);
        let Some(viewed) = self.view_day(date).filter(|day| day.kept && minute) else {
            return;
        };
        let planned = self.rows.get(&date).and_then(|row| row.unknown.as_deref());
        if planned == Some(NO_MINUTE_FILE) {
            self.rows
                .insert(date, unknown_row(viewed, not_opened_reason(error)));
        }
    }
}
