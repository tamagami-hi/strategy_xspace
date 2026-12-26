use crate::whatif::clock::{SLOT, averaged_window};
use crate::whatif::memory::DaySquares;
use crate::whatif::spot::{Hours, MINUTE, Minutes};
use time::{Date, Weekday};

const PERCENT: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NightKind {
    Ordinary,
    Weekend,
    Holiday,
}

impl NightKind {
    pub const ALL: [Self; 3] = [Self::Ordinary, Self::Weekend, Self::Holiday];

    pub fn name(self) -> &'static str {
        match self {
            Self::Ordinary => "ordinary",
            Self::Weekend => "weekend",
            Self::Holiday => "holiday",
        }
    }

    pub fn between(date: Date, next: Date) -> Self {
        let mut skipped = std::iter::successors(date.next_day(), |day| day.next_day())
            .take_while(|day| *day < next)
            .peekable();
        if skipped.peek().is_none() {
            return Self::Ordinary;
        }
        let weekend = |day: Date| matches!(day.weekday(), Weekday::Saturday | Weekday::Sunday);
        match skipped.all(weekend) {
            true => Self::Weekend,
            false => Self::Holiday,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PastDay {
    pub date: Date,
    pub vix: f64,
    pub night: Option<(NightKind, f64)>,
    pub slots: Vec<Option<f64>>,
    pub averaging_opens: Vec<Option<f64>>,
    pub auction: Option<f64>,
}

impl PastDay {
    pub fn of(
        date: Date,
        hours: Hours,
        minutes: &Minutes,
        vix: f64,
        evening: Option<(Date, f64)>,
    ) -> Self {
        let move_to = |from: Option<f64>, to: Option<f64>| Some((to? / from?).ln());
        let opened = minutes.opened(hours.open);
        let slots = (hours.open..hours.close)
            .step_by(SLOT as usize)
            .map(|from| {
                let start = match from == hours.open {
                    true => opened,
                    false => minutes.at(from),
                };
                move_to(start, minutes.at(from + SLOT))
            })
            .collect();
        let night = evening.and_then(|(before, close)| {
            let gap = move_to(Some(close), opened)?;
            Some((NightKind::between(before, date), gap))
        });
        let opens = averaged_window(date).map(|(opens, _)| opens..opens + SLOT);
        let averaging_opens = opens.into_iter().flat_map(|slot| {
            let each = slot.step_by(MINUTE as usize);
            each.map(|from| move_to(minutes.at(from), minutes.at(from + MINUTE)))
        });
        let ends = hours.auction_ends(date);
        Self {
            date,
            vix,
            night,
            slots,
            averaging_opens: averaging_opens.collect(),
            auction: ends.and_then(|ends| move_to(minutes.at(hours.close), minutes.at(ends))),
        }
    }

    pub(super) fn squares(&self) -> DaySquares {
        let of = |moves: &[Option<f64>]| {
            let moves = moves.iter();
            moves
                .map(|moved| Some(squared((*moved)?, self.vix)))
                .collect()
        };
        DaySquares {
            date: self.date,
            slots: of(&self.slots),
            averaging_opens: of(&self.averaging_opens),
        }
    }
}

pub(super) fn squared(movement: f64, vix: f64) -> f64 {
    (movement / (vix / PERCENT)).powi(2)
}
