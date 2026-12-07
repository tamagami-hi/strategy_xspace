use crate::archive::chain::columns::Side;
use crate::candles::frame::Cell;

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
const ENDS_ONLY: Walk = [Some(Point::Open), None, None, Some(Point::Close)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathOrder {
    Colour,
    LowFirst,
    HighFirst,
}

impl PathOrder {
    pub fn name(self) -> &'static str {
        match self {
            Self::Colour => "colour",
            Self::LowFirst => "low_first",
            Self::HighFirst => "high_first",
        }
    }

    pub fn walk(self, guide: &Cell) -> Walk {
        match self {
            Self::LowFirst => LOW_FIRST,
            Self::HighFirst => HIGH_FIRST,
            Self::Colour => match (guide.open(), guide.close()) {
                (Some(open), Some(close)) if close >= open => LOW_FIRST,
                (Some(_), Some(_)) => HIGH_FIRST,
                _ => ENDS_ONLY,
            },
        }
    }
}

pub fn price_at(cell: &Cell, point: Option<Point>, side: Side) -> Option<i64> {
    point?.for_side(side).price(cell)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/path.rs"]
mod tests;
