use crate::archive::chain::columns::Side;
use crate::clock::unix_second;
use crate::spec::decimal::{date_of, time_of_day};
use crate::whatif::behind::Behind;
use crate::whatif::errors::Dialled;
use crate::whatif::form::Way;
use crate::whatif::here::{Here, Volatility, When};
use crate::whatif::known::Known;
use crate::whatif::level_marks::Asked;
use crate::whatif::needed::ways_of;
use crate::whatif::peak::{Untold, paise};
use crate::whatif::price::Contract;
use crate::whatif::spot::MINUTE;
use crate::whatif::steps::Steps;
use crate::whatif::typed::{A_QUARTER, Trade};
use std::str::FromStr;
use time::Date;

pub const AHEAD: [u64; 4] = [0, 30, 60, 120];
pub const CAME: usize = AHEAD.len() - 1;
pub const HEAD: &str = "date,minute,contract,strike,wanted,seen,came_30,came_60,came_120";
const FIELDS: usize = 9;

#[derive(Debug, Clone, PartialEq)]
pub struct Case {
    pub date: Date,
    pub second: u64,
    pub asked: Asked,
    pub strike: f64,
    pub wanted: f64,
    pub seen: Option<u64>,
    pub came: [Option<f64>; CAME],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    pub index: f64,
    pub days_left: usize,
    pub traded: Option<f64>,
    pub worth_now: Result<f64, Untold>,
    pub levels: [[Option<Result<f64, Untold>>; Way::ALL.len()]; AHEAD.len()],
    pub came: [Option<Result<f64, Untold>>; CAME],
}

fn number(field: &str) -> Option<f64> {
    let number = f64::from_str(field).ok()?;
    (number.is_finite() && number > 0.0).then_some(number)
}

fn optional<T>(field: &str, read: impl Fn(&str) -> Option<T>) -> Option<Option<T>> {
    match field {
        "" => Some(None),
        field => read(field).map(Some),
    }
}

impl Case {
    fn read(line: &str) -> Option<Self> {
        let fields: Vec<&str> = line.split(',').map(str::trim).collect();
        let [day, minute, asked, strike, wanted, seen, rest @ ..] = fields.as_slice() else {
            return None;
        };
        let day = date_of(day)?;
        let at = |field: &str| Some(unix_second(day, time_of_day(&format!("{field}:00"))?));
        let mut came = [None; CAME];
        for (held, field) in came.iter_mut().zip(rest) {
            *held = optional(field, number)?;
        }
        let second = at(minute)?;
        let case = Self {
            date: day,
            second,
            asked: match *asked {
                "put" => Asked::Put,
                "call" => Asked::Call,
                "straddle" => Asked::Straddle,
                _ => return None,
            },
            strike: number(strike)?,
            wanted: number(wanted)?,
            seen: optional(seen, at)?,
            came,
        };
        let is_seen_before = case.seen.is_none_or(|seen| seen <= second);
        (fields.len() == FIELDS && is_seen_before).then_some(case)
    }

    pub fn all(text: &str) -> Result<Vec<Self>, String> {
        let mut lines = text.lines();
        if lines.next().map(str::trim) != Some(HEAD) {
            return Err(format!("the first line is not {HEAD}"));
        }
        let read = |(at, line): (usize, &str)| {
            Self::read(line).ok_or_else(|| format!("line {} is no case: {line}", at + 2))
        };
        let lines = lines.enumerate();
        let lines = lines.filter(|(_, line)| !line.trim().is_empty());
        lines.map(read).collect()
    }

    pub fn legs(&self) -> Vec<Contract> {
        let strike = self.strike;
        let of = |side| Contract { side, strike };
        match self.asked {
            Asked::Put => vec![of(Side::Put)],
            Asked::Call => vec![of(Side::Call)],
            Asked::Straddle => vec![of(Side::Call), of(Side::Put)],
        }
    }

    pub fn told(&self, (known, behind): (&Known, &Behind), dialled: &dyn Dialled) -> Told {
        let here = Here::now(Steps {
            known,
            behind,
            dialled,
        });
        let legs = self.legs();
        let price = |leg: &Contract| known.prices().price(leg.side, leg.strike);
        let trade = Trade::of(legs.iter().map(|leg| price(leg).map(paise)));
        let here = here.at_the_market(&legs, (trade, None)).here;
        let since = self.seen.map(|seen| ((self.second - seen) / MINUTE) as f64);
        let since = since.unwrap_or(A_QUARTER);
        let is_there = |ahead: u64| here.is_there(ahead);
        let levels = |ahead: u64| {
            Way::ALL.map(|way| {
                let has = ways_of(&legs).any(|its| its == way);
                has.then(|| match is_there(ahead) {
                    false => Err(Untold::TooLate),
                    true => {
                        let how = (here.at(ahead, since), Volatility::AS_IT_GOES);
                        here.needs(&legs, self.wanted, how, way)
                    }
                })
            })
        };
        let mut came = [None; CAME];
        for ((told, level), ahead) in came.iter_mut().zip(self.came).zip(&AHEAD[1..]) {
            let worth =
                |level: f64, when: When| here.worth(&legs, (level, when), Volatility::AS_IT_GOES);
            *told = level.map(|level| match is_there(*ahead) {
                false => Err(Untold::TooLate),
                true => worth(level, here.at(*ahead, since)),
            });
        }
        Told {
            index: here.index(),
            days_left: known.day().days_left,
            traded: legs.iter().map(price).sum(),
            worth_now: here.worth_now(&legs),
            levels: AHEAD.map(levels),
            came,
        }
    }
}

fn told(found: Option<Result<f64, Untold>>) -> String {
    match found {
        None => String::new(),
        Some(Ok(rupees)) => format!("{rupees:.2}"),
        Some(Err(why)) => why.name().to_string(),
    }
}

pub fn answers_csv(answers: &[(Case, Result<Told, String>)]) -> String {
    let levels = AHEAD.iter().flat_map(|ahead| {
        ["below", "above"].map(|way| match ahead {
            0 => format!("at_once_{way}"),
            _ => format!("in_{ahead}_{way}"),
        })
    });
    let came = AHEAD[1..].iter().map(|ahead| format!("rule_{ahead}"));
    let head = [
        "case",
        "refused",
        "days_left",
        "index",
        "traded",
        "worth_now",
    ];
    let head = head
        .map(str::to_string)
        .into_iter()
        .chain(levels)
        .chain(came);
    let head: Vec<String> = head.collect();
    let line = |(at, (_, answer)): (usize, &(Case, Result<Told, String>))| {
        let mut fields = vec![(at + 1).to_string()];
        match answer {
            Err(why) => fields.push(why.replace(',', ";")),
            Ok(found) => {
                let levels = found.levels.iter().flatten().chain(&found.came);
                fields.extend([String::new(), found.days_left.to_string()]);
                fields.extend([told(Some(Ok(found.index))), told(found.traded.map(Ok))]);
                fields.push(told(Some(found.worth_now)));
                fields.extend(levels.map(|found| told(*found)));
            }
        }
        fields.resize(head.len(), String::new());
        fields.join(",")
    };
    let lines = answers.iter().enumerate().map(line);
    let all = std::iter::once(head.join(",")).chain(lines);
    all.map(|line| line + "\n").collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/cases.rs"]
mod tests;
