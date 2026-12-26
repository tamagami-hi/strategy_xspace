use crate::jobs::transcode::parse_date;
use crate::replay::grid::MILLIS;
use serde::{Deserialize, Serialize};
use ssp_core::whatif::added::{Ordinary, Wanted};
use time::Date;

const PAISE: f64 = 100.0;
const ONE_OF_TENTHS: Problem = ("line.which", "1, 3, 5, 7 or 9");
const A_LEVEL: Problem = ("line.level_paise", "a level above 0");
const A_PERCENT: Problem = ("line.percent", "a move in percent, above -100");
const NOT_A_DATE: Problem = ("line.date", "not a date");

pub type Problem = (&'static str, &'static str);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum AddedLine {
    Ordinary {
        which: u8,
    },
    Target {
        level_paise: i64,
        at_ts: u64,
    },
    Move {
        percent: f64,
    },
    Day {
        date: String,
        sized: bool,
        gap: bool,
    },
}

impl AddedLine {
    pub fn wanted(&self) -> Result<Wanted, Problem> {
        match self {
            Self::Ordinary { which } => {
                let ordinary = Ordinary::of(usize::from(*which));
                ordinary.map(Wanted::Ordinary).ok_or(ONE_OF_TENTHS)
            }
            Self::Target { level_paise, at_ts } if *level_paise > 0 => Ok(Wanted::Target {
                level: *level_paise as f64 / PAISE,
                second: at_ts / MILLIS,
            }),
            Self::Target { .. } => Err(A_LEVEL),
            Self::Move { percent } if percent.is_finite() && *percent > -100.0 => {
                Ok(Wanted::Move { percent: *percent })
            }
            Self::Move { .. } => Err(A_PERCENT),
            Self::Day { date, sized, gap } => Ok(Wanted::Day {
                date: parse_date(date).ok_or(NOT_A_DATE)?,
                sized: *sized,
                gap: *gap,
            }),
        }
    }

    pub fn day(&self) -> Option<Date> {
        match self {
            Self::Day { date, .. } => parse_date(date),
            _ => None,
        }
    }
}
