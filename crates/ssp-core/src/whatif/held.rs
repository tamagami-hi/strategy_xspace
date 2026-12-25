use crate::candles::calendar::{Calendar, CandleDate, Unclassified, chain_expiries, index_days};
use crate::candles::chain::ChainFrame;
use crate::candles::names::{Place, Segment};
use crate::exchange::UnderlyingKind;
use crate::greeks::expiry_instant_ms;
use crate::tables::{HolidayRow, RiskFreeRateRow, SessionRow, rate_in_force};
use crate::whatif::clock::{LeastDays, NoClock, Past, PastDay};
use crate::whatif::days::{
    FreeDay, FreeSpot, Index, LeftOut as NotListed, Listing, TradingDays, free_days, free_spots,
};
use crate::whatif::judge::{Known, NoDay};
use crate::whatif::lock::{
    ChainPermit, Opened, OpenedDay, Permit, Question, chain_of, place, sha256_hex, spot_of, vix_of,
    vix_place,
};
use crate::whatif::measure::{LeftOut, NO_RULE};
use crate::whatif::rule::ChosenRule;
use crate::whatif::spot::{Hours, Minutes};
use crate::whatif::threads::spread;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use time::Date;

const CLOCK_OF: Index = Index::Nifty;

#[derive(Debug, Clone, Copy)]
pub struct Tables<'a> {
    pub sessions: &'a [SessionRow],
    pub rates: &'a [RiskFreeRateRow],
    pub holidays: &'a [HolidayRow],
}

#[derive(Debug)]
pub struct Held<'a> {
    root: PathBuf,
    index: Index,
    tables: Tables<'a>,
    calendar: Calendar,
    trading: TradingDays,
    past: Past,
    evenings: BTreeMap<Date, f64>,
    files: BTreeMap<PathBuf, u64>,
    pub clock_left_out: LeftOut,
}

impl<'a> Held<'a> {
    pub fn read(
        root: PathBuf,
        index: Index,
        tables: Tables<'a>,
        least_days: LeastDays,
        threads: usize,
    ) -> Result<Self, Unclassified> {
        let listed = |index: Index| {
            let calendar = index_days(&root, index.name())?;
            let trading = TradingDays::held(&calendar, index.exchange(), tables.holidays);
            Ok((calendar, trading))
        };
        let (calendar, trading) = listed(index)?;
        let clock_s = match index == CLOCK_OF {
            true => None,
            false => Some(listed(CLOCK_OF)?),
        };
        let (learned, sessions) = match &clock_s {
            None => (&calendar, &trading),
            Some((learned, sessions)) => (learned, sessions),
        };
        let spots = free_spots(CLOCK_OF, learned, sessions);
        let read = spread(threads, &spots, |spot| Spot::read(&root, spot));
        let read: BTreeMap<Date, Spot> = spots.iter().map(|spot| spot.date()).zip(read).collect();
        let mut clock_left_out = LeftOut::new();
        let mut past = Vec::new();
        for (date, spot) in &read {
            let evening = sessions.before(*date);
            match spot.past_day(
                *date,
                evening.and_then(|date| Some((date, read.get(&date)?))),
                tables,
            ) {
                Ok(day) => past.push(day),
                Err(reason) => clock_left_out.push((*date, reason)),
            }
        }
        Ok(Self {
            index,
            tables,
            past: Past::new(past, least_days),
            evenings: read
                .iter()
                .filter_map(|(date, spot)| Some((*date, spot.vix?)))
                .collect(),
            files: read.into_values().flat_map(|spot| spot.files).collect(),
            clock_left_out,
            calendar,
            trading,
            root,
        })
    }

    pub fn known(&self) -> Known<'_> {
        Known {
            index: self.index,
            trading: &self.trading,
            sessions: self.tables.sessions,
            rates: self.tables.rates,
            past: &self.past,
            evenings: &self.evenings,
        }
    }

    pub fn days_of_the_clock(&self) -> usize {
        self.past.days_before(Date::MAX)
    }

    pub fn free_days(&self) -> Listing<FreeDay> {
        free_days(self.index, &self.calendar, &self.trading, |dates| {
            self.expiries(dates)
        })
    }

    pub fn opened_days<'o>(&self, opened: &'o Opened) -> Listing<OpenedDay<'o>> {
        opened.days(&self.calendar, &self.trading, |dates| self.expiries(dates))
    }

    pub fn ready(&self, question: Question, rule: &ChosenRule) -> Ready {
        let asked = self.calendar.days.iter().filter(|day| day.chain);
        let asked = asked.filter(|day| question.covers(day.date));
        let (mut days, mut not_ready) = (0, LeftOut::new());
        for day in asked {
            days += 1;
            if let Err(reason) = self.is_ready(day.date, question, rule) {
                not_ready.push((day.date, reason.to_string()));
            }
        }
        Ready {
            days,
            ready: days - not_ready.len(),
            not_ready,
        }
    }

    fn is_ready(
        &self,
        date: Date,
        question: Question,
        rule: &ChosenRule,
    ) -> Result<(), &'static str> {
        let (sessions, exchange) = (self.tables.sessions, self.index.exchange());
        if !self.trading.holds(date) {
            return Err(NotListed::NoTradingDay.name());
        }
        rule.for_year(date.year()).ok_or(NO_RULE)?;
        Hours::of(sessions, self.index, date)
            .and(expiry_instant_ms(date, exchange, sessions))
            .ok_or(NoDay::NoSession.name())?;
        rate_in_force(self.tables.rates, date).ok_or(NoDay::NoRate.name())?;
        self.past.knows(date).map_err(NoClock::name)?;
        let evening = self.trading.before(date).ok_or(NoDay::NoVix.name())?;
        let opens_too = |day: &CandleDate| {
            day.date == evening && day.chain && day.vix && question.covers(evening)
        };
        let held = self.evenings.contains_key(&evening) || self.calendar.days.iter().any(opens_too);
        held.then_some(()).ok_or(NoDay::NoVix.name())
    }

    fn expiries(&self, dates: &[Date]) -> BTreeMap<Date, Date> {
        chain_expiries(&self.root, UnderlyingKind::Index, self.index.name(), dates)
    }

    pub fn read_evenings<P: Permit>(&mut self, days: &[P], threads: usize) {
        let read = spread(threads, days, |day| {
            (day.date(), vix_at_the_close(&self.root, day))
        });
        for (date, (vix, file)) in read {
            self.files.extend(file);
            if let Some(vix) = vix {
                self.evenings.insert(date, vix);
            }
        }
    }

    pub fn chain(&self, day: &impl ChainPermit) -> Result<Vec<ChainFrame>, String> {
        let read = chain_of(&self.root, day).map_err(|error| error.kind().to_string())?;
        Ok(read.reading.frames)
    }

    pub fn inputs<P: ChainPermit>(&self, days: &[P]) -> Inputs {
        let mut files = self.files.clone();
        let chains = days
            .iter()
            .map(|day| place(day, Segment::Chain, self.index));
        files.extend(chains.filter_map(|place| sized(&self.root, &place)));
        let mut listing = String::new();
        for (path, bytes) in &files {
            listing.push_str(&format!("{} {bytes}\n", path.display()));
        }
        Inputs {
            files: files.len() as u64,
            bytes: files.values().sum(),
            sha256: sha256_hex(listing.as_bytes()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ready {
    pub days: usize,
    pub ready: usize,
    pub not_ready: LeftOut,
}

struct Spot {
    minutes: Result<Minutes, String>,
    vix: Option<f64>,
    files: Vec<(PathBuf, u64)>,
}

impl Spot {
    fn read(root: &Path, spot: &FreeSpot) -> Self {
        let minutes = spot_of(root, spot)
            .map(|day| Minutes::of_candles(&day))
            .map_err(|error| error.kind().to_string());
        let (vix, file) = vix_at_the_close(root, spot);
        let index = sized(root, &place(spot, Segment::Index, CLOCK_OF));
        Self {
            minutes,
            vix,
            files: index.into_iter().chain(file).collect(),
        }
    }

    fn past_day(
        &self,
        date: Date,
        evening: Option<(Date, &Spot)>,
        tables: Tables<'_>,
    ) -> Result<PastDay, String> {
        let minutes = self.minutes.as_ref().map_err(String::clone)?;
        let hours = Hours::of(tables.sessions, CLOCK_OF, date).ok_or(NoDay::NoSession.name())?;
        let (before, evening) = evening.ok_or(NoDay::NoVix.name())?;
        let vix = evening.vix.ok_or(NoDay::NoVix.name())?;
        let last = evening.minutes.as_ref().ok().and_then(Minutes::last);
        let close = last.map(|(_, close)| (before, close));
        Ok(PastDay::of(date, hours, minutes, vix, close))
    }
}

fn vix_at_the_close(root: &Path, permit: &impl Permit) -> (Option<f64>, Option<(PathBuf, u64)>) {
    let day = vix_of(root, permit).ok();
    let last = day.and_then(|day| Minutes::of_candles(&day).last());
    let vix = last.map(|(_, vix)| vix);
    (vix, sized(root, &vix_place(permit)))
}

fn sized(root: &Path, place: &Place) -> Option<(PathBuf, u64)> {
    let relative = place.relative();
    let bytes = std::fs::metadata(root.join(&relative)).ok()?.len();
    Some((relative, bytes))
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Inputs {
    pub files: u64,
    pub bytes: u64,
    pub sha256: String,
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/held.rs"]
mod tests;
