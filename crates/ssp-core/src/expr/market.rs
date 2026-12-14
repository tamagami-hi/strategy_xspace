#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bar {
    pub end: u64,
    pub open: i64,
    pub high: i64,
    pub low: i64,
    pub close: i64,
    pub volume: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FutureSlot {
    Current,
    Mid,
    Far,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    Call,
    Put,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Strike {
    Atm(i32),
    Exact(i64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct OptionRef {
    pub strike: Strike,
    pub side: Side,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StraddleRef {
    At(Strike),
    Cheapest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MinuteSeries {
    Spot,
    AtmStraddle,
    MinStraddle,
    AtmIv,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    Spot,
    Future(FutureSlot),
    Option(OptionRef),
    Straddle(StraddleRef),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriceField {
    Ltp,
    Bid,
    Ask,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantityField {
    Oi,
    Volume,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Greek {
    Iv,
    Delta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegField {
    Premium,
    Pnl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Since {
    DayOpen,
    Ago(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayRange {
    pub high: i64,
    pub low: i64,
    pub close: i64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IvRange {
    pub min: f64,
    pub max: f64,
}

pub trait Market {
    fn price(&self, source: &Source, field: PriceField) -> Option<i64>;
    fn quantity(&self, source: &Source, field: QuantityField) -> Option<u64>;
    fn greek(&self, option: &OptionRef, greek: Greek) -> Option<f64>;
    fn straddle(&self, reference: StraddleRef) -> Option<i64>;
    fn straddle_vwap(&self, strike: Strike) -> Option<f64>;
    fn vix(&self, origin: Option<&str>) -> Option<f64>;
    fn leg(&self, id: &str, field: LegField) -> Option<i64>;
    fn combined_premium(&self) -> Option<i64>;
    fn mtm(&self) -> Option<i64>;
    fn time(&self) -> u32;
    fn dte(&self) -> Option<i64>;
    fn weekday(&self) -> &'static str;
    fn closed_bar(&self, feed: usize, index: usize) -> Option<Bar>;
    fn vwap(&self, feed: usize, second: u64) -> Option<f64>;
    fn previous_day(&self, source: &Source) -> Option<DayRange>;
    fn oi_at(&self, source: &Source, since: Since) -> Option<u64>;
    fn chain_width(&self) -> usize;
    fn atm_position(&self) -> Option<usize>;
    fn chain_quantity(&self, position: usize, side: Side, field: QuantityField) -> Option<u64>;
    fn atm_iv_closes(&self, days: usize) -> Option<IvRange>;
    fn session_seconds_per_year(&self) -> Option<f64>;
    fn minute(&self, series: MinuteSeries, minute: u32) -> Option<f64>;
    fn earlier_minutes(&self, series: MinuteSeries, days: usize) -> Option<Vec<Vec<Option<f64>>>>;
    fn session_minutes(&self) -> Option<u32>;
    fn session_open(&self) -> Option<u32>;
}
