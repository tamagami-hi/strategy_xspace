use crate::replay::book::Instrument;
use crate::replay::refusal::Refusal;
use ssp_core::results::fills::Side;
use ssp_core::spec::document::CheckOn;
use ssp_core::spec::guard::Beside;

#[derive(Debug, Clone, Copy)]
pub struct Asked<'a> {
    pub instrument: &'a Instrument,
    pub side: Side,
    pub check_on: CheckOn,
    pub spot: bool,
    pub delta: bool,
    pub bullish: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub premium: Option<i64>,
    pub beside: Beside,
}

impl Point {
    pub fn seen(self) -> Option<Self> {
        (self.premium.is_some() || self.beside.spot.is_some()).then_some(self)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Walk {
    pub acting: Vec<Point>,
    pub close: Option<Point>,
}

pub trait RuleMarket {
    fn walk(&self, asked: &Asked<'_>, second: u64) -> Walk;
    fn spot_at(&self, second: u64) -> Option<i64>;
    fn fill(&self, instrument: &Instrument, second: u64) -> Result<i64, Refusal>;
}
