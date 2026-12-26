use crate::whatif::errors::Dialled;
use crate::whatif::form::{Dial, Key, Shape};
use crate::whatif::rule::InYear;
use crate::whatif::rules::Alone;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Number {
    Time,
    Drift,
    First,
    Second,
}

impl Number {
    pub const ALL: [Self; 4] = [Self::Time, Self::Drift, Self::First, Self::Second];
}

#[derive(Debug, Clone, Copy)]
pub struct AtAnEnd<'a> {
    pub in_year: InYear<'a>,
    pub number: Number,
    pub end: usize,
}

impl Dialled for AtAnEnd<'_> {
    fn shape(&self) -> Shape {
        self.in_year.shape()
    }

    fn alone(&self, key: Key) -> Option<Alone> {
        let held = self.in_year.held(key)?;
        let own = self.in_year.alone(key)?;
        Some(match self.number {
            Number::Time => Alone {
                time: held.time_range?[self.end],
                ..own
            },
            Number::Drift => Alone {
                drift: held.drift_range?[self.end],
                ..own
            },
            Number::First | Number::Second => own,
        })
    }

    fn dial(&self, key: Key) -> Option<Dial> {
        let held = self.in_year.held(key)?;
        let range = |place: usize| Some(held.ranges.get(place)?[self.end]);
        let mut dial = held.dial;
        let (first, second) = match &mut dial {
            Dial::One { dial } => (dial, None),
            Dial::CalmAndNervous { calm, nervous, .. } => (calm, Some(nervous)),
            Dial::GrowsWithTheMove { level, growth } => (level, Some(growth)),
        };
        match (self.number, second) {
            (Number::First, _) => *first = range(0)?,
            (Number::Second, Some(second)) => *second = range(1)?,
            _ => {}
        }
        Some(dial)
    }
}
