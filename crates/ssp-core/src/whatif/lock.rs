use crate::candles::calendar::{Calendar, chain_dates};
use crate::candles::equity::equity_place;
use crate::candles::error::CandleFileError;
use crate::candles::names::{Place, Segment, Timeframe};
use crate::candles::read::{CandleDay, ChainDay, Rows, read_candles, read_chain};
use crate::exchange::INDIA_VIX;
use crate::whatif::days::{
    Day, FreeDay, FreeSpot, Index, LeftOut, Listing, Lock, READ_FOR_STUDY, TradingDays, listed,
};
use crate::whatif::looking::IndexLent;
use crate::whatif::openings::Opened;
use aws_lc_rs::digest::{SHA256, digest};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use time::Date;

pub const RULE_FILE: &str = "rule.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Question {
    #[serde(rename = "rule_2024")]
    Rule2024,
    RuleSensex,
    RuleQuotes,
    #[serde(rename = "paths_2024")]
    Paths2024,
    #[serde(rename = "paths_since_sep_2026")]
    PathsSinceSep2026,
}

impl Question {
    pub const ALL: [Self; 5] = [
        Self::Rule2024,
        Self::RuleSensex,
        Self::RuleQuotes,
        Self::Paths2024,
        Self::PathsSinceSep2026,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Rule2024 => "rule_2024",
            Self::RuleSensex => "rule_sensex",
            Self::RuleQuotes => "rule_quotes",
            Self::Paths2024 => "paths_2024",
            Self::PathsSinceSep2026 => "paths_since_sep_2026",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|question| question.name() == name)
    }

    pub fn index(self) -> Index {
        match self {
            Self::RuleSensex => Index::Sensex,
            _ => Index::Nifty,
        }
    }

    fn lock(self) -> Lock {
        match self {
            Self::Rule2024 | Self::Paths2024 => Lock::Year2024,
            Self::RuleSensex => Lock::Sensex,
            Self::RuleQuotes | Self::PathsSinceSep2026 => Lock::SinceSeptember2026,
        }
    }

    pub fn covers(self, date: Date) -> bool {
        Lock::on(self.index(), date) == Some(self.lock())
    }

    pub fn judges(self, date: Date) -> bool {
        self.covers(date) && !READ_FOR_STUDY.contains(&date)
    }

    pub(super) fn studied(self, files: &[Date]) -> Vec<Date> {
        let span = files.first().zip(files.last());
        let within = |date: &Date| span.is_some_and(|(first, last)| (first..=last).contains(&date));
        let read = READ_FOR_STUDY.into_iter().filter(within);
        read.filter(|date| self.covers(*date)).collect()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct OpenedDay<'a> {
    day: Day,
    opened: &'a Opened,
}

mod sealed {
    pub trait Sealed {}
}

pub trait Permit: sealed::Sealed + Sync {
    fn index(&self) -> Index;

    fn date(&self) -> Date;
}

pub trait ChainPermit: Permit {
    fn day(&self) -> &Day;
}

impl sealed::Sealed for FreeDay {}
impl sealed::Sealed for FreeSpot {}
impl sealed::Sealed for OpenedDay<'_> {}
impl sealed::Sealed for IndexLent {}

impl Permit for FreeDay {
    fn index(&self) -> Index {
        FreeDay::index(self)
    }

    fn date(&self) -> Date {
        self.day().date
    }
}

impl Permit for FreeSpot {
    fn index(&self) -> Index {
        FreeSpot::index(*self)
    }

    fn date(&self) -> Date {
        FreeSpot::date(*self)
    }
}

impl Permit for OpenedDay<'_> {
    fn index(&self) -> Index {
        self.opened.question().index()
    }

    fn date(&self) -> Date {
        self.day.date
    }
}

impl Permit for IndexLent {
    fn index(&self) -> Index {
        IndexLent::index(*self)
    }

    fn date(&self) -> Date {
        IndexLent::date(*self)
    }
}

impl ChainPermit for FreeDay {
    fn day(&self) -> &Day {
        FreeDay::day(self)
    }
}

impl ChainPermit for OpenedDay<'_> {
    fn day(&self) -> &Day {
        &self.day
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    digest(&SHA256, bytes)
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

impl Opened {
    pub fn days(
        &self,
        calendar: &Calendar,
        trading: &TradingDays,
        expiries: impl FnOnce(&[Date]) -> BTreeMap<Date, Date>,
    ) -> Listing<OpenedDay<'_>> {
        let question = self.question();
        let judged = |date| question.judges(date);
        let mut listed = listed(calendar, trading, judged, expiries);
        let studied = question.studied(&chain_dates(&calendar.days)).into_iter();
        let studied = studied.map(|date| (date, LeftOut::ReadForStudy));
        listed.left_out.extend(studied);
        listed.left_out.sort();
        let opened = |day| OpenedDay { day, opened: self };
        Listing {
            days: listed.days.into_iter().map(opened).collect(),
            left_out: listed.left_out,
        }
    }
}

pub fn chain_of(root: &Path, permit: &impl ChainPermit) -> Result<ChainDay, CandleFileError> {
    read_chain(root, &place(permit, Segment::Chain, permit.index()))
}

pub fn spot_of(root: &Path, permit: &impl Permit) -> Result<CandleDay, CandleFileError> {
    read_candles(
        root,
        &place(permit, Segment::Index, permit.index()),
        Rows::All,
    )
}

pub fn vix_of(root: &Path, permit: &impl Permit) -> Result<CandleDay, CandleFileError> {
    read_candles(root, &vix_place(permit), Rows::All)
}

pub fn shares_of(
    root: &Path,
    permit: &impl Permit,
    symbols: &[String],
) -> Result<CandleDay, CandleFileError> {
    let place = equity_place(permit.index().exchange(), permit.date());
    read_candles(root, &place, Rows::Symbols(symbols))
}

pub(super) fn vix_place(permit: &impl Permit) -> Place {
    vix_place_on(permit.date())
}

pub(super) fn vix_place_on(date: Date) -> Place {
    Place {
        folder: Some(INDIA_VIX.to_string()),
        ..place_on(date, Segment::Index, Index::Nifty)
    }
}

pub(super) fn place(permit: &impl Permit, segment: Segment, index: Index) -> Place {
    place_on(permit.date(), segment, index)
}

pub(super) fn place_on(date: Date, segment: Segment, index: Index) -> Place {
    Place {
        timeframe: Timeframe::MINUTE,
        segment,
        exchange: index.exchange(),
        folder: Some(index.name().to_string()),
        date,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/lock.rs"]
mod tests;
