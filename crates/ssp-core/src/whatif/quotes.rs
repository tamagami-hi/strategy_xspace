use crate::archive::chain::columns::{Column, PriceField, Side};
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::{ChainDayFiles, Ignored, Underlying, list_chain_days};
use crate::calendar::days::IndexDay;
use crate::candles::calendar::{Calendar, CandleDate};
use crate::whatif::cut::Prices;
use crate::whatif::days::{Day, Index, Listing, TradingDays, listed};
use crate::whatif::judge::Missed;
use crate::whatif::lock::OpenedDay;
use crate::whatif::spot::{Hours, MINUTE, Minutes};
use std::collections::BTreeMap;
use std::path::PathBuf;
use time::Date;
use time::macros::date;

pub const JUDGED_SPREAD: f64 = 0.10;
const ROUNDING: f64 = 1e-9;
const PAISE: f64 = 100.0;
const SPREADS_FROM: Date = date!(2026 - 09 - 01);
const CHECKED_FROM: Date = date!(2026 - 11 - 01);
const SPREADS_TO: Date = date!(2026 - 12 - 31);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Made,
    Checked,
}

impl Part {
    pub const ALL: [Self; 2] = [Self::Made, Self::Checked];

    pub fn of(date: Date) -> Option<Self> {
        let part = match date < CHECKED_FROM {
            true => Self::Made,
            false => Self::Checked,
        };
        (SPREADS_FROM..=SPREADS_TO).contains(&date).then_some(part)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Made => "made",
            Self::Checked => "checked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpreadDay(Day);

mod sealed {
    pub trait Sealed {}
}

pub trait QuotePermit: sealed::Sealed + Sync {
    fn day(&self) -> &Day;
}

impl sealed::Sealed for SpreadDay {}
impl sealed::Sealed for OpenedDay<'_> {}

impl QuotePermit for SpreadDay {
    fn day(&self) -> &Day {
        &self.0
    }
}

impl QuotePermit for OpenedDay<'_> {
    fn day(&self) -> &Day {
        crate::whatif::lock::ChainPermit::day(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Quoted {
    Both { bid: f64, ask: f64 },
    OneSided,
    Crossed,
    BidIsAsk,
    Empty,
}

impl Quoted {
    pub fn of(bid: Option<i64>, ask: Option<i64>) -> Self {
        let quoted = |paise: Option<i64>| paise.filter(|paise| *paise > 0);
        match (quoted(bid), quoted(ask)) {
            (Some(bid), Some(ask)) if bid < ask => Self::Both {
                bid: bid as f64 / PAISE,
                ask: ask as f64 / PAISE,
            },
            (Some(bid), Some(ask)) if bid == ask => Self::BidIsAsk,
            (Some(_), Some(_)) => Self::Crossed,
            (None, None) => Self::Empty,
            _ => Self::OneSided,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Both { .. } => "both",
            Self::OneSided => "one_sided",
            Self::Crossed => "crossed",
            Self::BidIsAsk => "bid_is_ask",
            Self::Empty => "empty",
        }
    }

    pub fn mid(self) -> Option<f64> {
        match self {
            Self::Both { bid, ask } => Some((bid + ask) / 2.0),
            _ => None,
        }
    }

    pub fn spread(self) -> Option<f64> {
        match self {
            Self::Both { bid, ask } => Some(ask - bid),
            _ => None,
        }
    }

    pub fn share(self) -> Option<f64> {
        Some(self.spread()? / self.mid()?)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct QuoteFrame {
    pub strikes: Vec<f64>,
    pub calls: Vec<Quoted>,
    pub puts: Vec<Quoted>,
}

impl QuoteFrame {
    pub fn unread(&self, most: f64, missed: &mut Missed) {
        for quoted in self.calls.iter().chain(&self.puts) {
            let what = match quoted.share() {
                Some(share) if share <= most + ROUNDING => continue,
                Some(_) => "wide",
                None => quoted.name(),
            };
            *missed.entry(format!("quote_{what}")).or_default() += 1;
        }
    }

    pub fn prices(&self, most: Option<f64>) -> Prices {
        let price = |quoted: &Quoted| {
            let share = quoted.share()?;
            let narrow = most.is_none_or(|most| share <= most + ROUNDING);
            quoted.mid().filter(|_| narrow)
        };
        Prices {
            strikes: self.strikes.clone(),
            calls: self.calls.iter().map(price).collect(),
            puts: self.puts.iter().map(price).collect(),
        }
    }

    pub fn of(&self, side: Side) -> &[Quoted] {
        match side {
            Side::Call => &self.calls,
            Side::Put => &self.puts,
        }
    }

    fn at(day: &DayColumns, frame: usize) -> Self {
        let strikes = day.strikes(frame);
        let side = |side: Side| {
            let price = |field, at| day.price(frame, side, field, at);
            let quoted = |at| Quoted::of(price(PriceField::Bid, at), price(PriceField::Ask, at));
            (0..strikes.len()).map(quoted).collect()
        };
        Self {
            strikes: strikes.iter().map(|paise| *paise as f64 / PAISE).collect(),
            calls: side(Side::Call),
            puts: side(Side::Put),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct QuoteDay {
    pub minutes: Minutes,
    pub frames: BTreeMap<u64, QuoteFrame>,
    pub missed: Missed,
}

#[derive(Debug, Clone)]
pub struct Quotes {
    root: PathBuf,
    index: Index,
    files: Vec<ChainDayFiles>,
    ignored: Vec<Ignored>,
}

impl Quotes {
    pub fn listed(root: PathBuf, index: Index) -> Result<Self, String> {
        let underlying = Underlying::from_name(index.name());
        let listing = list_chain_days(&root, underlying)
            .map_err(|error| format!("{} cannot be listed: {error}", root.display()))?;
        Ok(Self {
            root,
            index,
            files: listing.days,
            ignored: listing.ignored,
        })
    }

    pub fn ignored(&self) -> impl Iterator<Item = &'static str> {
        self.ignored.iter().map(|ignored| ignored.reason.name())
    }

    pub fn dates(&self) -> Vec<Date> {
        self.files.iter().map(|files| files.date).collect()
    }

    pub fn calendar(&self) -> Calendar {
        let day = |date| CandleDate {
            date,
            spot: true,
            chain: true,
            vix: false,
            futures: false,
        };
        Calendar {
            days: self.dates().into_iter().map(day).collect(),
            ..Calendar::default()
        }
    }

    pub fn expiries(&self, dates: &[Date]) -> BTreeMap<Date, Date> {
        let expiry = |files: &ChainDayFiles| {
            let day = IndexDay::read(files.clone());
            let trusted = !day.axis_untrusted();
            Some((files.date, day.expiry_date().filter(|_| trusted)?))
        };
        self.of(dates).filter_map(expiry).collect()
    }

    fn of(&self, dates: &[Date]) -> impl Iterator<Item = &ChainDayFiles> {
        let asked = self.files.iter();
        asked.filter(|files| dates.contains(&files.date))
    }

    pub fn sizes(&self, dates: &[Date]) -> Vec<(PathBuf, u64)> {
        let segments = self.of(dates).flat_map(|files| &files.segments);
        let sized = |relative: &String| {
            let bytes = std::fs::metadata(self.root.join(relative)).ok()?.len();
            Some((PathBuf::from(relative), bytes))
        };
        segments
            .filter_map(|segment| sized(&segment.relative))
            .collect()
    }

    pub fn spread_days(&self, trading: &TradingDays) -> Listing<SpreadDay> {
        let wanted = |date| Part::of(date).is_some();
        let listed = listed(&self.calendar(), trading, wanted, |dates| {
            self.expiries(dates)
        });
        Listing {
            days: listed.days.into_iter().map(SpreadDay).collect(),
            left_out: listed.left_out,
        }
    }

    pub fn read(&self, day: &impl QuotePermit, hours: Hours) -> Result<QuoteDay, String> {
        let underlying = Underlying::from_name(self.index.name()).ok_or("no_such_index")?;
        let columns = [PriceField::Bid, PriceField::Ask].map(Column::Price);
        let read = DayColumns::open(&self.root, underlying, day.day().date, &columns)
            .map_err(|error| error.kind().to_string())?;
        let mut closes = Vec::new();
        let mut frames = BTreeMap::new();
        for end in (hours.open + MINUTE..=hours.close).step_by(MINUTE as usize) {
            let last = read.at_or_before(end - 1);
            let Some(frame) = last.filter(|frame| read.second(*frame) >= end - MINUTE) else {
                continue;
            };
            let index = read.spot(frame).filter(|paise| *paise > 0);
            closes.extend(index.map(|paise| (end, paise as f64 / PAISE)));
            frames.insert(end, QuoteFrame::at(&read, frame));
        }
        let missed = [
            ("frame_refused", read.refused_frames()),
            ("frame_repeated", read.duplicates()),
        ];
        let missed = missed.into_iter().filter(|(_, frames)| *frames > 0);
        Ok(QuoteDay {
            minutes: Minutes::of_closes(closes),
            frames,
            missed: missed
                .map(|(reason, frames)| (reason.to_string(), frames))
                .collect(),
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/quotes.rs"]
pub(crate) mod tests;
