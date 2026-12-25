use crate::candles::calendar::{Calendar, CandleDate, Unclassified, chain_expiries, index_days};
use crate::candles::names::{Place, Segment};
use crate::exchange::UnderlyingKind;
use crate::greeks::expiry_instant_ms;
use crate::tables::{HolidayRow, RiskFreeRateRow, SessionRow, rate_in_force};
use crate::whatif::clock::{LeastDays, NoClock, Past, PastDay};
use crate::whatif::days::{
    FreeDay, FreeSpot, Index, LeftOut as NotListed, Listing, TradingDays, free_days, free_spots,
};
use crate::whatif::judge::{Judged, Known, Missed, NoDay, Timed};
use crate::whatif::lock::{
    ChainPermit, Opened, OpenedDay, Permit, Question, chain_of, place, sha256_hex, spot_of, vix_of,
    vix_place,
};
use crate::whatif::measure::{LeftOut, NO_RULE, Read};
use crate::whatif::quotes::{JUDGED_SPREAD, QuoteDay, QuotePermit, Quotes, SpreadDay};
use crate::whatif::rule::ChosenRule;
use crate::whatif::spot::{Hours, Minutes};
use crate::whatif::spreads::{SpreadsOfDay, spreads_of};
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
    quotes: Option<Quotes>,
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
            quotes: None,
            clock_left_out,
            calendar,
            trading,
            root,
        })
    }

    pub fn with_quotes(mut self, archive: PathBuf) -> Result<Self, String> {
        self.quotes = Some(Quotes::listed(archive, self.index)?);
        Ok(self)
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
        match &self.quotes {
            None => opened.days(&self.calendar, &self.trading, |dates| self.expiries(dates)),
            Some(quotes) => opened.days(&quotes.calendar(), &self.trading, |dates| {
                quotes.expiries(dates)
            }),
        }
    }

    pub fn spread_days(&self) -> Listing<SpreadDay> {
        let none = Listing {
            days: Vec::new(),
            left_out: Vec::new(),
        };
        let quotes = self.quotes.as_ref();
        quotes.map_or(none, |quotes| quotes.spread_days(&self.trading))
    }

    fn asked(&self) -> Vec<Date> {
        let traded = self.calendar.days.iter().filter(|day| day.chain);
        match &self.quotes {
            None => traded.map(|day| day.date).collect(),
            Some(quotes) => quotes.dates(),
        }
    }

    pub fn ready(&self, question: Question, rule: &ChosenRule) -> Ready {
        let mut asked = self.asked();
        asked.retain(|date| question.covers(*date));
        let mut not_ready = LeftOut::new();
        for date in &asked {
            if let Err(reason) = self.is_ready(*date, &asked, rule) {
                not_ready.push((*date, reason.to_string()));
            }
        }
        Ready {
            days: asked.len(),
            ready: asked.len() - not_ready.len(),
            not_ready,
        }
    }

    fn is_ready(&self, date: Date, asked: &[Date], rule: &ChosenRule) -> Result<(), &'static str> {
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
        let opens_too =
            |day: &CandleDate| day.date == evening && day.vix && asked.contains(&evening);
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

    pub fn trading(&self) -> &TradingDays {
        &self.trading
    }

    pub fn judged(&self, day: &impl ChainPermit) -> Read {
        let read = chain_of(&self.root, day).map_err(|error| error.kind().to_string())?;
        Judged::read(*day.day(), &read.reading.frames, &self.known())
            .map_err(|reason| reason.name().to_string())
    }

    pub fn quoted(&self, day: &OpenedDay<'_>) -> Read {
        let (_, read) = self.quotes_of(day)?;
        let mut unread = Missed::new();
        let mut chain = BTreeMap::new();
        for (end, frame) in &read.frames {
            frame.unread(JUDGED_SPREAD, &mut unread);
            chain.insert(*end, frame.prices(Some(JUDGED_SPREAD)));
        }
        let judged = Judged::of(*QuotePermit::day(day), read.minutes, chain, &self.known());
        let mut judged = judged.map_err(|reason| reason.name().to_string())?;
        judged.unread = unread;
        Ok(judged)
    }

    pub fn spreads(&self, day: &SpreadDay) -> Result<SpreadsOfDay, String> {
        let (timed, read) = self.quotes_of(day)?;
        Ok(spreads_of(*day.day(), &read, &timed))
    }

    fn quotes_of(&self, day: &impl QuotePermit) -> Result<(Timed, QuoteDay), String> {
        let quotes = self.quotes.as_ref().ok_or("no_archive")?;
        let timed = Timed::of(*day.day(), &self.known());
        let timed = timed.map_err(|reason| reason.name().to_string())?;
        let read = quotes.read(day, timed.hours)?;
        Ok((timed, read))
    }

    pub fn inputs<P: ChainPermit>(&self, days: &[P]) -> Inputs {
        let chains = days
            .iter()
            .map(|day| place(day, Segment::Chain, self.index));
        let sized = chains.filter_map(|place| sized(&self.root, &place));
        self.inputs_with(sized.collect())
    }

    pub fn quoted_inputs<P: QuotePermit>(&self, days: &[P]) -> Inputs {
        let dates: Vec<Date> = days.iter().map(|day| day.day().date).collect();
        let quotes = self.quotes.as_ref();
        self.inputs_with(quotes.map_or_else(Vec::new, |quotes| quotes.sizes(&dates)))
    }

    fn inputs_with(&self, chains: Vec<(PathBuf, u64)>) -> Inputs {
        let mut files = self.files.clone();
        files.extend(chains);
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
        if !hours.are_mostly_held(minutes) {
            return Err(NoDay::ShortSession.name().to_string());
        }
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
