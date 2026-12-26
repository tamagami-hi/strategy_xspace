use serde::{Deserialize, Serialize};

const TENTHS: [u8; 5] = [1, 3, 5, 7, 9];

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
    pub fn problem(
        &self,
        is_a_date: impl Fn(&str) -> bool,
    ) -> Option<(&'static str, &'static str)> {
        match self {
            Self::Ordinary { which } if !TENTHS.contains(which) => {
                Some(("line.which", "1, 3, 5, 7 or 9"))
            }
            Self::Target { level_paise, .. } if *level_paise <= 0 => {
                Some(("line.level_paise", "a level above 0"))
            }
            Self::Move { percent } if !percent.is_finite() => {
                Some(("line.percent", "a move in percent"))
            }
            Self::Day { date, .. } if !is_a_date(date) => Some(("line.date", "not a date")),
            _ => None,
        }
    }
}
