use crate::whatif::behind::Behind;
use crate::whatif::errors::Dialled;
use crate::whatif::follow::Follows;
use crate::whatif::known::{Known, NotKnown};
use crate::whatif::paths::Paths;
use crate::whatif::price::{Contract, Pricer};
use crate::whatif::rule::InYear;
use crate::whatif::rule_ends::{AtAnEnd, Number};

const ENDS: [usize; 2] = [0, 1];

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NoEnds {
    #[error("a number of the rule has no range")]
    NoRange,
    #[error("the line has ended or has no level at that minute")]
    Halted,
    #[error(transparent)]
    NotKnown(NotKnown),
}

impl NoEnds {
    pub fn name(self) -> &'static str {
        match self {
            Self::NoRange => "no_range",
            Self::Halted => "halted",
            Self::NotKnown(why) => why.name(),
        }
    }
}

fn no_range(why: NotKnown) -> NoEnds {
    match why {
        NotKnown::NoRule => NoEnds::NoRange,
        why => NoEnds::NotKnown(why),
    }
}

#[derive(Debug)]
pub struct Ends<'a> {
    known: &'a Known,
    behind: &'a Behind,
    in_year: InYear<'a>,
    line: &'a Paths,
    others: Vec<(AtAnEnd<'a>, Paths)>,
}

impl<'a> Ends<'a> {
    pub fn follow(
        (known, behind): (&'a Known, &'a Behind),
        in_year: InYear<'a>,
        line: &'a Paths,
    ) -> Result<Self, NoEnds> {
        let start = known.moment().index;
        let levels = line.spots().path(0).into_iter();
        let moved = levels.map(|level| (f64::from(level) / start).ln());
        let moved: Vec<f64> = moved.collect();
        let each = Number::ALL.into_iter().flat_map(|number| {
            ENDS.map(|end| AtAnEnd {
                in_year,
                number,
                end,
            })
        });
        let others = each.map(|rule| {
            let follows = Follows {
                known,
                behind,
                dialled: &rule,
            };
            let line = follows.along(&moved, Some(line)).map_err(no_range)?;
            Ok((rule, line))
        });
        Ok(Self {
            known,
            behind,
            in_year,
            line,
            others: others.collect::<Result<Vec<_>, NoEnds>>()?,
        })
    }

    pub fn at(&self, legs: &[Contract], minute: usize) -> Result<[f64; 2], NoEnds> {
        let price = |rule: &dyn Dialled, line: &Paths| {
            let pricer = Pricer::new(self.known, self.behind, line, rule).map_err(no_range)?;
            let at = [pricer.path_at(0, minute)];
            let prices = legs.iter().map(|leg| pricer.each(*leg, minute, &at)[0]);
            let price: f64 = prices.sum();
            match price.is_nan() {
                true => Err(NoEnds::Halted),
                false => Ok(price),
            }
        };
        let own = price(&self.in_year, self.line)?;
        self.others.iter().try_fold([own; 2], |[low, high], held| {
            let (rule, line) = held;
            let price = price(rule, line)?;
            Ok([low.min(price), high.max(price)])
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/ends.rs"]
mod tests;
