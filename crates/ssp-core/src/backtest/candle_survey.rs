use super::candle::Survey;
use super::candle_bars::DayBars;
use super::candle_stock::Walker;
use crate::candles::path_source::{PathDayError, PathSource};
use crate::candles::read::ChainDay;
use crate::candles::stock_source::{StockRead, StockSource};
use crate::clock::sources::SourceDays;
use crate::clock::{ClockError, Opens};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};
use time::Date;

#[derive(Debug, Clone)]
struct DayFacts {
    expiry: Option<Date>,
    bars: Option<DayBars>,
}

#[derive(Debug, Default)]
pub(super) struct SurveyBook {
    facts: Mutex<BTreeMap<Date, DayFacts>>,
    refused: Mutex<BTreeSet<Date>>,
}

impl SurveyBook {
    fn noted<T>(&self, date: Date, read: Result<T, PathDayError>) -> Result<T, ClockError> {
        if let Err(PathDayError::Refused { .. }) = &read {
            let mut refused = self.refused.lock().unwrap_or_else(PoisonError::into_inner);
            refused.insert(date);
        }
        Ok(read?)
    }

    fn keep(&self, date: Date, facts: DayFacts) {
        let mut held = self.facts.lock().unwrap_or_else(PoisonError::into_inner);
        held.insert(date, facts);
    }

    pub(super) fn refused(&self) -> BTreeSet<Date> {
        let refused = self.refused.lock().unwrap_or_else(PoisonError::into_inner);
        refused.clone()
    }

    pub(super) fn survey(&self) -> Survey {
        let held = self.facts.lock().unwrap_or_else(PoisonError::into_inner);
        let mut survey = Survey::default();
        for (date, facts) in held.iter() {
            if let Some(expiry) = facts.expiry {
                survey.expiries.insert(*date, expiry);
            }
            if let Some(bars) = &facts.bars {
                survey.bars.insert(*date, bars.clone());
            }
        }
        survey
    }
}

#[derive(Debug, Clone)]
pub(super) struct Surveying {
    pub(super) walker: Walker,
    pub(super) book: Arc<SurveyBook>,
}

fn chain_facts(source: &PathSource, day: &ChainDay) -> DayFacts {
    DayFacts {
        expiry: Some(day.header.expiry_date),
        bars: DayBars::of(source, day),
    }
}

fn stock_facts(source: &StockSource, date: Date, read: &StockRead) -> DayFacts {
    let expiry = read.chain.as_ref().map(|day| day.header.expiry_date);
    let bars = match (source.chain(), &read.chain) {
        (Some(path), Some(day)) => DayBars::of(path, day),
        _ => {
            let (minutes, built) = match &read.bars {
                Some((bars, built)) => (Some(bars), Some(built.clone())),
                None => (read.minutes.as_ref(), None),
            };
            let starts: Vec<u64> = minutes
                .map(|minutes| minutes.starts().into_iter().collect())
                .unwrap_or_default();
            DayBars::of_starts(source.grid_on(date), &starts, built)
        }
    };
    DayFacts { expiry, bars }
}

impl Opens for Surveying {
    type Day = SourceDays;

    fn open(&self, date: Date) -> Result<SourceDays, ClockError> {
        match &self.walker {
            Walker::Index(source) => {
                let day = self.book.noted(date, source.read(date))?;
                self.book.keep(date, chain_facts(source, &day));
                source.opened(date, day)
            }
            Walker::Stock(source) => {
                let read = self.book.noted(date, source.read_day(date))?;
                self.book.keep(date, stock_facts(source, date, &read));
                source.opened(date, read)
            }
        }
    }
}
