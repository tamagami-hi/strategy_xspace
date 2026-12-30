use crate::archive::chain::columns::Side;
use crate::whatif::form::Way;
use crate::whatif::price::Contract;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

pub const MARKS_FILE: &str = "levels.json";
pub const JUDGED_AT: [u64; 2] = [60, 120];
const MOST_DAYS_LEFT: usize = 5;
const TWO_AND_MORE: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Asked {
    Put,
    Call,
    Straddle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mark {
    pub asked: Asked,
    pub way: Way,
    pub days_left: usize,
    pub minutes: u64,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Marks {
    pub rule_sha256: String,
    pub marks: Vec<Mark>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Says {
    NotJudged,
    Passed,
    NotPassed,
}

impl Says {
    pub fn name(self) -> Option<&'static str> {
        match self {
            Self::NotJudged => Some("level_not_judged_yet"),
            Self::Passed => None,
            Self::NotPassed => Some("level_not_good_enough"),
        }
    }
}

impl Asked {
    pub fn of(legs: &[Contract]) -> Option<Self> {
        match legs {
            [leg] if leg.side == Side::Put => Some(Self::Put),
            [_] => Some(Self::Call),
            [_, _] => Some(Self::Straddle),
            _ => None,
        }
    }
}

impl Mark {
    fn is_a_question(&self) -> bool {
        let its_way = match self.asked {
            Asked::Put => self.way == Way::Fall,
            Asked::Call => self.way == Way::Rise,
            Asked::Straddle => true,
        };
        its_way && self.days_left <= TWO_AND_MORE && JUDGED_AT.contains(&self.minutes)
    }
}

impl Marks {
    pub fn read(folder: &Path, rule_sha256: &str) -> Result<Self, String> {
        let path = folder.join(MARKS_FILE);
        let named = |error: String| format!("{}: {error}", path.display());
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(named(error.to_string())),
        };
        let read: Self = serde_json::from_slice(&bytes).map_err(|why| named(why.to_string()))?;
        if let Some(unknown) = read.marks.iter().find(|mark| !mark.is_a_question()) {
            return Err(named(format!("no such question: {unknown:?}")));
        }
        match read.rule_sha256 == rule_sha256 {
            true => Ok(read),
            false => Err(named("it judges another file of the rule".to_string())),
        }
    }

    pub fn says(&self, (asked, way): (Asked, Way), days_left: usize, ahead: u64) -> Says {
        let Some(minutes) = JUDGED_AT.into_iter().find(|judged| ahead <= *judged) else {
            return Says::NotJudged;
        };
        if days_left > MOST_DAYS_LEFT {
            return Says::NotJudged;
        }
        let is_it = |mark: &&Mark| {
            (mark.asked, mark.way, mark.minutes) == (asked, way, minutes)
                && mark.days_left == days_left.min(TWO_AND_MORE)
        };
        let mut found = self.marks.iter().filter(is_it).peekable();
        match (found.peek().is_some(), found.all(|mark| mark.passed)) {
            (false, _) => Says::NotJudged,
            (true, true) => Says::Passed,
            (true, false) => Says::NotPassed,
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/level_marks.rs"]
mod tests;
