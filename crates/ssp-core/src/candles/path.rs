use crate::archive::chain::columns::{PriceField, Side};
use crate::candles::frame::Cell;
use crate::results::fills::Side as Held;

pub const POINTS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Point {
    Open,
    Low,
    High,
    Close,
}

impl Point {
    pub fn price(self, cell: &Cell) -> Option<i64> {
        match self {
            Self::Open => cell.open(),
            Self::Low => cell.low(),
            Self::High => cell.high(),
            Self::Close => cell.close(),
        }
    }

    pub fn for_side(self, side: Side) -> Self {
        match (side, self) {
            (Side::Put, Self::Low) => Self::High,
            (Side::Put, Self::High) => Self::Low,
            _ => self,
        }
    }

    pub fn held_field(self) -> PriceField {
        match self {
            Self::High => PriceField::OhlcHigh,
            Self::Low => PriceField::OhlcLow,
            Self::Open | Self::Close => PriceField::Ltp,
        }
    }

    pub fn other(self) -> Self {
        match self {
            Self::High => Self::Low,
            Self::Low => Self::High,
            point => point,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Low => "low",
            Self::High => "high",
            Self::Close => "close",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        [Self::Open, Self::Low, Self::High, Self::Close]
            .into_iter()
            .find(|point| point.name() == name)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Together {
    pub minute: Option<(u64, Point)>,
    pub joined: bool,
}

impl Together {
    pub fn spot_at(self, start: u64, point: usize) -> Option<Point> {
        let (chosen, first) = self.minute.filter(|_| self.joined)?;
        (chosen == start).then(|| spot_of(first, point)).flatten()
    }
}

pub fn spot_of(first: Point, point: usize) -> Option<Point> {
    match point {
        1 => Some(first),
        2 => Some(first.other()),
        _ => None,
    }
}

pub type Walk = [Option<Point>; POINTS];

const LOW_FIRST: Walk = [
    Some(Point::Open),
    Some(Point::Low),
    Some(Point::High),
    Some(Point::Close),
];
const HIGH_FIRST: Walk = [
    Some(Point::Open),
    Some(Point::High),
    Some(Point::Low),
    Some(Point::Close),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathOrder {
    Adverse,
    LowFirst,
    HighFirst,
}

impl PathOrder {
    pub fn name(self) -> &'static str {
        match self {
            Self::Adverse => "adverse",
            Self::LowFirst => "low_first",
            Self::HighFirst => "high_first",
        }
    }

    pub fn walk(self) -> Walk {
        match self {
            Self::Adverse | Self::LowFirst => LOW_FIRST,
            Self::HighFirst => HIGH_FIRST,
        }
    }

    pub fn is_adverse(self) -> bool {
        self == Self::Adverse
    }

    pub fn read_point(self, point: usize, held: Held, side: Side) -> Option<Point> {
        match (self, point) {
            (Self::Adverse, 1 | 2) => held_point(point, held),
            _ => self
                .walk()
                .get(point)
                .copied()
                .flatten()
                .map(|p| p.for_side(side)),
        }
    }
}

pub fn held_by(order: Held) -> Held {
    order.opposite()
}

pub fn held_point(point: usize, held: Held) -> Option<Point> {
    match (point, held) {
        (0, _) => Some(Point::Open),
        (1, Held::Sell) | (2, Held::Buy) => Some(Point::High),
        (1, Held::Buy) | (2, Held::Sell) => Some(Point::Low),
        (3, _) => Some(Point::Close),
        _ => None,
    }
}

pub fn price_at(cell: &Cell, point: Option<Point>, side: Side) -> Option<i64> {
    point?.for_side(side).price(cell)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/path.rs"]
mod tests;
