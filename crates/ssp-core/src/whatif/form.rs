use crate::whatif::days::Day;
use crate::whatif::rules::{Alone, Dials, Rule};
use serde::{Deserialize, Serialize};

pub const LAST_HOUR: u64 = 3600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    Blend,
    Height,
    Slope,
}

impl Shape {
    pub const ALL: [Self; 3] = [Self::Blend, Self::Height, Self::Slope];

    pub fn rule(self, answer: f64) -> Rule {
        self.timed(Alone::NOTHING, answer)
    }

    pub fn timed(self, alone: Alone, answer: f64) -> Rule {
        let dials = Dials { alone, answer };
        match self {
            Self::Blend => Rule::Blend(dials),
            Self::Height => Rule::Height(dials),
            Self::Slope => Rule::Slope(dials),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    One,
    CalmAndNervous,
    GrowsWithTheMove,
}

impl Kind {
    pub const ALL: [Self; 3] = [Self::One, Self::CalmAndNervous, Self::GrowsWithTheMove];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Form {
    pub shape: Shape,
    pub kind: Kind,
}

impl Form {
    pub const COUNT: usize = Shape::ALL.len() * Kind::ALL.len();

    pub fn all() -> impl Iterator<Item = Self> {
        Shape::ALL
            .into_iter()
            .flat_map(|shape| Kind::ALL.into_iter().map(move |kind| Self { shape, kind }))
    }

    pub fn at(self) -> usize {
        self.shape as usize * Kind::ALL.len() + self.kind as usize
    }

    pub fn name(self) -> &'static str {
        match (self.shape, self.kind) {
            (Shape::Blend, Kind::One) => "a_one",
            (Shape::Blend, Kind::CalmAndNervous) => "a_calm_nervous",
            (Shape::Blend, Kind::GrowsWithTheMove) => "a_grows",
            (Shape::Height, Kind::One) => "b_one",
            (Shape::Height, Kind::CalmAndNervous) => "b_calm_nervous",
            (Shape::Height, Kind::GrowsWithTheMove) => "b_grows",
            (Shape::Slope, Kind::One) => "c_one",
            (Shape::Slope, Kind::CalmAndNervous) => "c_calm_nervous",
            (Shape::Slope, Kind::GrowsWithTheMove) => "c_grows",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Group {
    #[serde(rename = "last_hour")]
    LastHour,
    #[serde(rename = "0")]
    ExpiryDay,
    #[serde(rename = "1")]
    OneLeft,
    #[serde(rename = "2_or_more")]
    More,
}

impl Group {
    pub const ALL: [Self; 4] = [Self::LastHour, Self::ExpiryDay, Self::OneLeft, Self::More];

    pub fn of(day: &Day, settles: u64, start: u64) -> Self {
        match day.days_left {
            0 if start + LAST_HOUR >= settles => Self::LastHour,
            0 => Self::ExpiryDay,
            1 => Self::OneLeft,
            _ => Self::More,
        }
    }

    pub fn is_marked(self) -> bool {
        self != Self::More
    }

    pub fn days_left(self) -> Option<usize> {
        match self {
            Self::LastHour | Self::ExpiryDay => Some(0),
            Self::OneLeft => Some(1),
            Self::More => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::LastHour => "last_hour",
            Self::ExpiryDay => "0",
            Self::OneLeft => "1",
            Self::More => "2_or_more",
        }
    }

    pub fn neighbours(self) -> impl Iterator<Item = Self> {
        let at = self as usize;
        let further = Self::ALL.into_iter().skip(at);
        let nearer = Self::ALL.into_iter().take(at).rev();
        further.chain(nearer)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Way {
    Fall,
    Rise,
}

impl Way {
    pub const ALL: [Self; 2] = [Self::Fall, Self::Rise];

    pub fn of(from: f64, to: f64) -> Self {
        match to < from {
            true => Self::Fall,
            false => Self::Rise,
        }
    }

    pub fn gone(self, from: f64, to: f64) -> f64 {
        match self {
            Self::Fall => 1.0 - to / from,
            Self::Rise => to / from - 1.0,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Fall => "fall",
            Self::Rise => "rise",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum After {
    #[serde(rename = "1")]
    One,
    #[serde(rename = "5")]
    Five,
    #[serde(rename = "15")]
    Fifteen,
    #[serde(rename = "60")]
    Sixty,
    #[serde(rename = "135")]
    Long,
    #[serde(rename = "close")]
    Close,
}

impl After {
    pub const ALL: [Self; 6] = [
        Self::One,
        Self::Five,
        Self::Fifteen,
        Self::Sixty,
        Self::Long,
        Self::Close,
    ];
    pub const MARKED: [Self; 2] = [Self::Sixty, Self::Close];

    pub fn name(self) -> &'static str {
        match self {
            Self::One => "1",
            Self::Five => "5",
            Self::Fifteen => "15",
            Self::Sixty => "60",
            Self::Long => "135",
            Self::Close => "close",
        }
    }

    pub fn end(self, start: u64, close: u64) -> Option<u64> {
        let minutes = match self {
            Self::One => 1,
            Self::Five => 5,
            Self::Fifteen => 15,
            Self::Sixty => 60,
            Self::Long => 135,
            Self::Close => return (start < close).then_some(close),
        };
        Some(start + minutes * 60).filter(|end| *end <= close)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Key {
    pub after: After,
    pub group: Group,
    pub way: Way,
}

impl Key {
    pub const COUNT: usize = After::ALL.len() * Group::ALL.len() * Way::ALL.len();

    pub fn all() -> impl Iterator<Item = Self> {
        After::ALL.into_iter().flat_map(|after| {
            Group::ALL.into_iter().flat_map(move |group| {
                Way::ALL
                    .into_iter()
                    .map(move |way| Self { after, group, way })
            })
        })
    }

    pub fn at(self) -> usize {
        (self.after as usize * Group::ALL.len() + self.group as usize) * Way::ALL.len()
            + self.way as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Dial {
    One {
        dial: f64,
    },
    CalmAndNervous {
        vix_limit: f64,
        calm: f64,
        nervous: f64,
    },
    GrowsWithTheMove {
        level: f64,
        growth: f64,
    },
}

impl Dial {
    pub fn at(&self, vix: f64, usual_days: f64) -> f64 {
        match *self {
            Self::One { dial } => dial,
            Self::CalmAndNervous {
                vix_limit,
                calm,
                nervous,
            } => match vix <= vix_limit {
                true => calm,
                false => nervous,
            },
            Self::GrowsWithTheMove { level, growth } => level + growth * usual_days,
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/form.rs"]
mod tests;
