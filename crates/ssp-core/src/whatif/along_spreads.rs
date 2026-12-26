use crate::archive::chain::columns::Side;
use crate::whatif::behind::Behind;
use crate::whatif::days::Index;
use crate::whatif::form::{Group, Way};
use crate::whatif::judge::FIRST_START;
use crate::whatif::known::Known;
use crate::whatif::price::{Contract, Pricer};
use crate::whatif::quotes::Part;
use crate::whatif::spot::MINUTE;
use crate::whatif::spreads::{Place, Reach, Speed, reach, speed};
use serde::Deserialize;
use std::collections::BTreeMap;

const A_TICK: f64 = 0.05;
const BOTH_SIDES: &str = "both";
const ANY_MINUTE: &str = "any";

#[derive(Debug, Deserialize)]
struct Written {
    underlying: String,
    days: BTreeMap<String, Counted>,
    cells: Vec<Row>,
}

#[derive(Debug, Deserialize)]
struct Counted {
    fast_falls: usize,
    fast_rises: usize,
}

#[derive(Debug, Deserialize)]
struct Row {
    part: String,
    in_the_money: bool,
    option: String,
    minute: String,
    group: String,
    speed: String,
    reach: String,
    days: usize,
    share_middle: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Cell {
    share: f64,
    days: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpreadTable {
    pub fast_days: [usize; Way::ALL.len()],
    cells: BTreeMap<Place, Cell>,
}

fn named<T: Copy>(all: &[T], name: fn(T) -> &'static str, wanted: &str) -> Result<T, String> {
    let found = all.iter().copied().find(|one| name(*one) == wanted);
    found.ok_or_else(|| format!("the table of spreads names {wanted:?}, which is no kind of cell"))
}

impl Row {
    fn is_read(&self) -> bool {
        let whole = (BOTH_SIDES, ANY_MINUTE);
        self.part == Part::Made.name() && (&self.option[..], &self.minute[..]) == whole
    }

    fn cell(&self) -> Result<(Place, Cell), String> {
        let place = Place {
            in_the_money: self.in_the_money,
            group: named(&Group::ALL, Group::name, &self.group)?,
            speed: named(&Speed::ALL, Speed::name, &self.speed)?,
            reach: named(&Reach::ALL, Reach::name, &self.reach)?,
        };
        let cell = Cell {
            share: self.share_middle,
            days: self.days,
        };
        let holds = cell.share > 0.0 && cell.share.is_finite() && cell.days > 0;
        let refused = || format!("a cell of the table of spreads holds nothing: {place:?}");
        holds.then_some((place, cell)).ok_or_else(refused)
    }
}

impl SpreadTable {
    pub fn read(bytes: &[u8], index: Index) -> Result<Self, String> {
        let written: Written = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
        if written.underlying != index.name() {
            let (of, wanted) = (written.underlying, index.name());
            return Err(format!("the table of spreads is {of}'s and not {wanted}'s"));
        }
        let made = written.days.get(Part::Made.name());
        let made = made.ok_or("the table of spreads has no days it was made on")?;
        let mut cells = BTreeMap::new();
        for row in written.cells.iter().filter(|row| row.is_read()) {
            let (place, cell) = row.cell()?;
            if cells.insert(place, cell).is_some() {
                return Err(format!("the table of spreads has {place:?} twice"));
            }
        }
        Ok(Self {
            fast_days: [made.fast_falls, made.fast_rises],
            cells,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NoSpread {
    #[error("no quote was measured for an option there at such a minute")]
    NotMeasured,
    #[error("the index of the minute before is not known")]
    NoIndex,
    #[error("the option has no price at that minute")]
    NoPrice,
}

impl NoSpread {
    pub fn name(self) -> &'static str {
        match self {
            Self::NotMeasured => "spread_not_measured",
            Self::NoIndex => "no_index",
            Self::NoPrice => "no_price",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spread {
    pub rupees: f64,
    pub days: usize,
}

pub struct Spreads<'a> {
    pub table: &'a SpreadTable,
    pub known: &'a Known,
    pub behind: &'a Behind,
    pub pricer: &'a Pricer<'a>,
}

impl Spreads<'_> {
    pub fn along(
        &self,
        of: Contract,
        (path, until): (usize, usize),
    ) -> Vec<Result<Spread, NoSpread>> {
        let at = |minute| self.at(of, (path, minute));
        (0..=until).map(at).collect()
    }

    pub fn at(&self, of: Contract, (path, minute): (usize, usize)) -> Result<Spread, NoSpread> {
        let place = self.place(of, (path, minute))?;
        let cell = self.table.cells.get(&place);
        let cell = cell.ok_or(NoSpread::NotMeasured)?;
        let price = self
            .pricer
            .each(of, minute, &[self.pricer.path_at(path, minute)])[0];
        match price.is_nan() {
            true => Err(NoSpread::NoPrice),
            false => Ok(Spread {
                rupees: (cell.share * price).max(A_TICK),
                days: cell.days,
            }),
        }
    }

    fn place(&self, of: Contract, (path, minute): (usize, usize)) -> Result<Place, NoSpread> {
        let second = self.known.second() + minute as u64 * MINUTE;
        let moment = self.pricer.moment(path, minute);
        let moment = moment.ok_or(NoSpread::NoPrice)?;
        if second < self.known.hours().open + FIRST_START || moment.tau <= 0.0 {
            return Err(NoSpread::NotMeasured);
        }
        let before = match minute {
            0 => self.known.index().at(second - MINUTE),
            _ => self.pricer.moment(path, minute - 1).map(|then| then.index),
        };
        let before = before.ok_or(NoSpread::NoIndex)?;
        let height = self.pricer.path_at(path, minute).height;
        let at = ((second - self.known.hours().open) / MINUTE) as usize;
        let usual = height * self.behind.between(at - 1, at).sqrt();
        let stands = (moment.index * self.pricer.carried(path, minute), height);
        let (out_of_the_money, reach): (Side, Reach) = reach(&moment, stands, of.strike);
        Ok(Place {
            in_the_money: of.side != out_of_the_money,
            group: self.behind.group(at),
            speed: speed((before, moment.index), usual),
            reach,
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/along_spreads.rs"]
mod tests;
