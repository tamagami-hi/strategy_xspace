use crate::candles::calendar::{Calendar, CandleDate, Unclassified, chain_expiries, index_days};
use crate::candles::names::Segment;
use crate::exchange::UnderlyingKind;
use crate::greeks::expiry_instant_ms;
use crate::tables::{HolidayRow, RiskFreeRateRow, SessionRow, rate_in_force};
use crate::whatif::clock::{LeastDays, NoClock, Past};
use crate::whatif::days::{
    FreeDay, Index, LeftOut as NotListed, Listing, Lock, TradingDays, free_days, judged_days,
};
use crate::whatif::ground::Ground;
use crate::whatif::inputs::{Files, Inputs, opens, sized};
use crate::whatif::judge::{Judged, Known, Missed, NoDay, Timed, add_missed, refused};
use crate::whatif::lock::{
    ChainPermit, OpenedDay, Permit, Question, chain_of, place, place_on, vix_place_on,
};
use crate::whatif::measure::{LeftOut, NO_RULE, Read};
use crate::whatif::memory::YearsMemory;
use crate::whatif::openings::Opened;
use crate::whatif::quotes::{JUDGED_SPREAD, QuoteDay, QuotePermit, Quotes, SpreadDay};
use crate::whatif::rule::ChosenRule;
use crate::whatif::spot::Hours;
use crate::whatif::spots::{Evening, learned};
use crate::whatif::spreads::{SpreadsOfDay, spreads_of};
use crate::whatif::threads::spread;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use time::Date;

#[derive(Debug, Clone, Copy)]
pub struct Tables<'a> {
    pub sessions: &'a [SessionRow],
    pub rates: &'a [RiskFreeRateRow],
    pub holidays: &'a [HolidayRow],
    pub admin_sha256: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotRead {
    #[error(transparent)]
    Unclassified(#[from] Unclassified),
    #[error("--candles names no folder: {0}")]
    NoFolder(String),
    #[error("a folder of day files cannot be listed, and its days would be missed: {0}")]
    Unlisted(String),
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
    files: Files,
    quotes: Option<Quotes>,
    pub clock_left_out: LeftOut,
    pub clock_nights_left_out: LeftOut,
    pub clock_missed: Missed,
    pub files_skipped: BTreeMap<&'static str, u64>,
}

pub(super) fn days_of(
    root: &Path,
    index: Index,
    holidays: &[HolidayRow],
) -> Result<(Calendar, TradingDays), NotRead> {
    if !root.is_dir() {
        return Err(NotRead::NoFolder(root.display().to_string()));
    }
    let calendar = index_days(root, index.name())?;
    if let Some(folder) = calendar.unreadable.first() {
        let folder = root.join(folder).display().to_string();
        return Err(NotRead::Unlisted(folder));
    }
    let trading = TradingDays::held(&calendar, index.exchange(), holidays);
    Ok((calendar, trading))
}

impl<'a> Held<'a> {
    pub fn read(
        root: PathBuf,
        index: Index,
        tables: Tables<'a>,
        least_days: LeastDays,
        threads: usize,
    ) -> Result<Self, NotRead> {
        let mut files_skipped = BTreeMap::new();
        let mut listed = |index: Index| {
            let (calendar, trading) = days_of(&root, index, tables.holidays)?;
            for (skip, count) in &calendar.skipped {
                *files_skipped.entry(skip.name()).or_default() += count;
            }
            Ok::<_, NotRead>((calendar, trading))
        };
        let (calendar, trading) = listed(index)?;
        let clock_index = index.clock_index();
        let other = match index == clock_index {
            true => None,
            false => Some(listed(clock_index)?),
        };
        let (days, traded) = other
            .as_ref()
            .map_or((&calendar, &trading), |(days, traded)| (days, traded));
        let of_the_clock = (clock_index, days, traded);
        let learned = learned(&root, of_the_clock, tables, least_days, threads);
        Ok(Self {
            index,
            tables,
            past: learned.past,
            evenings: learned.evenings,
            files: learned.files,
            quotes: None,
            clock_left_out: learned.left_out,
            clock_nights_left_out: learned.nights_left_out,
            clock_missed: learned.missed,
            files_skipped,
            calendar,
            trading,
            root,
        })
    }

    pub fn with_quotes(mut self, archive: PathBuf) -> Result<Self, String> {
        let quotes = Quotes::listed(archive, self.index)?;
        for reason in quotes.ignored() {
            *self.files_skipped.entry(reason).or_default() += 1;
        }
        self.quotes = Some(quotes);
        Ok(self)
    }

    pub fn on_every_day_alike(self) -> Self {
        Self {
            past: self.past.every_day_alike(),
            ..self
        }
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

    pub(super) fn into_ground(self) -> Ground {
        Ground {
            index: self.index,
            chain_days: self.asked(),
            trading: self.trading,
            sessions: self.tables.sessions.to_vec(),
            rates: self.tables.rates.to_vec(),
            past: Arc::new(self.past),
            evenings: Arc::new(self.evenings),
        }
    }

    pub fn days_of_the_clock(&self) -> usize {
        self.past.days_before(Date::MAX)
    }

    pub fn memories_of_the_clock(&self) -> Vec<YearsMemory> {
        self.past.memories()
    }

    pub fn free_days(&self) -> Listing<FreeDay> {
        let free = free_days(self.index, &self.calendar, &self.trading, |dates| {
            self.expiries(dates)
        });
        judged_days(free)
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
        let files = self.asked();
        let read_for_study = question.studied(&files);
        let mut missing = self.trading.missing(&files);
        missing.retain(|date| question.judges(*date));
        let mut asked = files;
        asked.retain(|date| question.judges(*date));
        let named = |date: &Date| (*date, NotListed::DayNotHeld.name().to_string());
        let mut not_ready: LeftOut = missing.iter().map(named).collect();
        for date in &asked {
            if let Err(reason) = self.is_ready(*date, &asked, rule) {
                not_ready.push((*date, reason.to_string()));
            }
        }
        let days = asked.len() + missing.len();
        Ready {
            days,
            ready: days - not_ready.len(),
            not_ready,
            read_for_study,
        }
    }

    fn is_ready(&self, date: Date, asked: &[Date], rule: &ChosenRule) -> Result<(), &'static str> {
        let (sessions, exchange) = (self.tables.sessions, self.index.exchange());
        if !self.trading.holds(date) {
            return Err(self.trading.unlisted(date).name());
        }
        rule.for_year(date.year()).ok_or(NO_RULE)?;
        Hours::of(sessions, self.index, date)
            .and(expiry_instant_ms(date, exchange, sessions))
            .ok_or(NoDay::NoSession.name())?;
        rate_in_force(self.tables.rates, date).ok_or(NoDay::NoRate.name())?;
        self.past.knows(date).map_err(NoClock::name)?;
        let evening = self.trading.before(date);
        let evening = evening.ok_or(NoDay::EveningNotHeld.name())?;
        let opens_too =
            |day: &CandleDate| day.date == evening && day.vix && asked.contains(&evening);
        let held = self.evenings.contains_key(&evening) || self.calendar.days.iter().any(opens_too);
        held.then_some(()).ok_or(NoDay::NoVix.name())
    }

    pub fn expiries_of(&self, other: Index, days: &[FreeDay]) -> BTreeMap<Date, Date> {
        let dates = days.iter().map(|day| day.day().date);
        let open = dates.filter(|date| Lock::on(other, *date).is_none());
        let open: Vec<Date> = open.collect();
        chain_expiries(&self.root, UnderlyingKind::Index, other.name(), &open)
    }

    fn expiries(&self, dates: &[Date]) -> BTreeMap<Date, Date> {
        chain_expiries(&self.root, UnderlyingKind::Index, self.index.name(), dates)
    }

    pub fn read_evenings<P: Permit>(&mut self, days: &[P], threads: usize) {
        let read = spread(threads, days, |day| {
            (day.date(), Evening::read(&self.root, day, self.tables))
        });
        for (date, evening) in read {
            self.files.extend(evening.file);
            add_missed(&mut self.clock_missed, &evening.missed);
            if let Some(vix) = evening.vix {
                self.evenings.insert(date, vix);
            }
        }
    }

    pub fn trading(&self) -> &TradingDays {
        &self.trading
    }

    pub fn stands(&self, day: &FreeDay) -> Result<(), String> {
        let known = self.known();
        let timed = Timed::of(*day.day(), &known);
        let vix = timed.and_then(|_| known.vix_before(day.day().date));
        vix.map(|_| ()).map_err(|reason| reason.name().to_string())
    }

    pub fn judged(&self, day: &impl ChainPermit) -> Read {
        let read = chain_of(&self.root, day).map_err(|error| error.kind().to_string())?;
        let judged = Judged::read(*day.day(), &read.reading.frames, &self.known());
        let mut judged = judged.map_err(|reason| reason.name().to_string())?;
        judged.unread = refused("frame", &read.reading);
        Ok(judged)
    }

    pub fn quoted(&self, day: &OpenedDay<'_>) -> Read {
        let (_, read) = self.quotes_of(day)?;
        let mut unread = read.missed.clone();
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

    pub fn quoted_inputs<P: QuotePermit>(&self, days: &[P]) -> Result<Inputs, String> {
        let dates: Vec<Date> = days.iter().map(|day| day.day().date).collect();
        let quotes = self.quotes.as_ref();
        let files = quotes.map_or(Ok(Vec::new()), |quotes| quotes.opens(&dates))?;
        Ok(self.inputs_with(files))
    }

    pub fn asked_inputs(&self, question: Question) -> Result<Inputs, String> {
        let mut asked = self.asked();
        asked.retain(|date| question.judges(*date));
        let vix = self.calendar.days.iter().filter(|day| day.vix);
        let vix = vix.filter(|day| asked.contains(&day.date));
        let vix = vix.map(|day| vix_place_on(day.date));
        let chain = |date: &Date| place_on(*date, Segment::Chain, self.index);
        let (mut files, places) = match &self.quotes {
            Some(quotes) => (quotes.opens(&asked)?, vix.collect::<Vec<_>>()),
            None => (Vec::new(), asked.iter().map(chain).chain(vix).collect()),
        };
        for place in places {
            files.push(opens(&self.root, place.relative())?);
        }
        Ok(self.inputs_with(files))
    }

    fn inputs_with(&self, chains: Vec<(PathBuf, u64)>) -> Inputs {
        let mut files = self.files.clone();
        files.extend(chains);
        Inputs::of(&files, self.tables.admin_sha256)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ready {
    pub days: usize,
    pub ready: usize,
    pub not_ready: LeftOut,
    pub read_for_study: Vec<Date>,
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/held.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/held_files.rs"]
mod file_tests;
