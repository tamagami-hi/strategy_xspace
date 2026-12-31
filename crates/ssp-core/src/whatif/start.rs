use crate::candles::chain::ChainFrame;
use crate::tables::SessionRow;
use crate::whatif::behind::{Behind, Form};
use crate::whatif::cut::{Prices, implied_forward};
use crate::whatif::days::{Day, Index, TradingDays};
use crate::whatif::events::{Earlier, Entered};
use crate::whatif::ground::Ground;
use crate::whatif::judge::{Judged, NoDay, Timed};
use crate::whatif::known::{Before, Evening, Known, NotKnown};
use crate::whatif::lock::spot_of;
use crate::whatif::looking::{Folders, IndexLent, days_before};
use crate::whatif::past_table::PastTable;
use crate::whatif::pivots::Pivots;
use crate::whatif::played::PlayedDay;
use crate::whatif::price::{in_paise, nearest_listed};
use crate::whatif::spot::{Hours, MINUTE};
use time::Date;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum NoStart {
    #[error("{0} is kept unseen until the tool has been tested on it")]
    Locked(Date),
    #[error("the rule begins later than {0}")]
    BeforeTheRule(Date),
    #[error("the day cannot be read whole: {0}")]
    Unread(String),
    #[error(transparent)]
    NotKnown(#[from] NotKnown),
}

impl NoStart {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Locked(_) => "locked",
            Self::BeforeTheRule(_) => "before_the_rule",
            Self::Unread(_) => "unread",
            Self::NotKnown(why) => why.name(),
        }
    }
}

#[derive(Debug)]
pub struct Start {
    pub day: Day,
    pub behind: Behind,
    pub trading: TradingDays,
    pub pivots: Option<Pivots>,
    pub recorded_evening: Option<Date>,
    pub next_opening: Option<u64>,
    entered: Vec<Entered>,
    index: Index,
    sessions: Vec<SessionRow>,
    evening: Evening,
    timed: Timed,
}

impl Start {
    pub fn of(
        (ground, table): (&Ground, &PastTable),
        folders: Folders<'_>,
        (date, expiry): (Date, Date),
        form: Form,
    ) -> Result<Self, NoStart> {
        let index = ground.index();
        let trading = ground.trading().going_on(expiry);
        let evening = trading.before(date);
        if !folders.asks.may_start(index, date) {
            return Err(NoStart::Locked(date));
        }
        let lent = |evening: Date| {
            let lent = IndexLent::of(index, evening, folders.asks);
            lent.ok_or(NoStart::Locked(evening))
        };
        let lent = evening.map(lent).transpose()?;
        let unread = |why: &str| NoStart::Unread(why.to_string());
        let days = trading.through(date, expiry);
        let days = days.ok_or_else(|| unread("the trading days to its expiry are not known"))?;
        let day = Day {
            date,
            expiry,
            days_left: days.len() - 1,
        };
        let known = ground.known(&trading);
        let timed = Timed::of(day, &known).map_err(|why| unread(why.name()))?;
        let before = days_before(folders, (index, date), &trading, ground.sessions());
        let before = before.map_err(NoStart::Unread)?;
        let behind = Behind::of((day, &timed), table, &known, &before.week, form)?;
        let pivots = match &before.recorded {
            Some(recorded) => recorded.pivots.clone(),
            None => lent.and_then(|lent| {
                let spot = spot_of(folders.candles, &lent).ok()?;
                Pivots::of_day(lent.date(), &spot)
            }),
        };
        let next = trading.after(date);
        let next = next.and_then(|next| Hours::of(ground.sessions(), index, next));
        Ok(Self {
            pivots,
            recorded_evening: before.recorded.map(|recorded| recorded.date),
            next_opening: next.map(|hours| hours.open),
            entered: Vec::new(),
            index,
            sessions: ground.sessions().to_vec(),
            day,
            behind,
            evening: before.evening,
            timed,
            trading,
        })
    }

    pub fn with_events(self, entered: Vec<Entered>) -> Self {
        Self { entered, ..self }
    }

    pub fn known(&self, day: &impl PlayedDay, second: u64) -> Result<Known, NotKnown> {
        let before = Before {
            day: self.day,
            timed: &self.timed,
            evening: self.evening,
        };
        Known::at(day, second, before)?.held_well_enough()
    }

    fn forward(&self, day: &impl PlayedDay, prices: &Prices, second: u64) -> Option<f64> {
        let averaged = self.timed.clock.window();
        if averaged.is_some_and(|(from, _)| second > from) {
            return day.closes(second).index;
        }
        let grown = (self.timed.rate() * self.timed.years(second)).exp();
        implied_forward(prices, grown).map(|implied| implied.forward)
    }

    pub fn money(&self, day: &impl PlayedDay, second: u64) -> Option<i64> {
        let open = self.timed.hours.open.min(second.checked_sub(MINUTE)?);
        let prices = day.traded(open, second)?;
        let forward = self.forward(day, &prices, second)?;
        let listed = in_paise(&prices.strikes);
        let strike = nearest_listed(&listed, forward)?;
        in_paise(&[strike]).first().copied()
    }

    pub fn judged(&self, frames: &[ChainFrame]) -> Result<Judged, NoDay> {
        Judged::standing(self.day, frames, (self.timed.clone(), self.evening.vix))
    }

    pub fn earlier<'a>(&'a self, table: &'a PastTable) -> Earlier<'a> {
        Earlier {
            index: self.index,
            table,
            trading: &self.trading,
            sessions: &self.sessions,
            entered: &self.entered,
        }
    }

    pub fn hours(&self) -> Hours {
        self.timed.hours
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/start.rs"]
pub(crate) mod tests;
