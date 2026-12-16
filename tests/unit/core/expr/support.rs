use crate::expr::{
    Bar, DataMode, DayRange, Env, Evaluator, ExprError, Greek, IvRange, LegField, Market,
    MinuteSeries, OptionRef, Param, ParamValue, PriceField, Program, QuantityField, Side, Since,
    Source, StraddleRef, Strike, Underlying, Value, compile,
};
use crate::market_table::minutes::{MinuteRow, earlier_days};
use crate::view::vwap::{Stamp, stamp_by};
use std::cell::RefCell;
use time::Date;

pub const DAY_ONE: u64 = 1_000_000;
pub const OPEN: u32 = 33_300;
const MINUTE: u32 = 60;

#[derive(Debug, Clone, Default)]
pub struct Tape {
    pub second: u64,
    pub time: u32,
    pub dte: Option<i64>,
    pub weekday: &'static str,
    pub prices: Vec<(Source, PriceField, i64)>,
    pub quantities: Vec<(Source, QuantityField, u64)>,
    pub greeks: Vec<(OptionRef, Greek, f64)>,
    pub straddles: Vec<(StraddleRef, i64)>,
    pub straddle_vwaps: Vec<(Strike, f64)>,
    pub vix: Vec<(Option<String>, f64)>,
    pub legs: Vec<(String, LegField, i64)>,
    pub combined_premium: Option<i64>,
    pub mtm: Option<i64>,
    pub feeds: Vec<Vec<Bar>>,
    pub stamps: Vec<Vec<Stamp>>,
    pub previous_days: Vec<(Source, DayRange)>,
    pub oi_points: Vec<(Source, Since, u64)>,
    pub chain: Vec<(Option<u64>, Option<u64>)>,
    pub atm: Option<usize>,
    pub iv_closes: Vec<f64>,
    pub seconds_per_year: Option<f64>,
    pub today: Option<Date>,
    pub minute_rows: Vec<MinuteRow>,
    pub today_minutes: Vec<(MinuteSeries, Vec<Option<f64>>)>,
    pub minutes: Option<u32>,
    pub open: Option<u32>,
    pub asked: RefCell<Vec<(u32, u32)>>,
}

impl Tape {
    pub fn at(second: u64) -> Self {
        Self {
            second,
            ..Self::default()
        }
    }

    pub fn with_spot(mut self, paise: i64) -> Self {
        self.prices.push((Source::Spot, PriceField::Ltp, paise));
        self
    }

    pub fn with_feed(mut self, bars: Vec<Bar>) -> Self {
        self.feeds.push(bars);
        self
    }

    pub fn with_stamps(mut self, stamps: Vec<Stamp>) -> Self {
        self.stamps.push(stamps);
        self
    }
}

impl Market for Tape {
    fn price(&self, source: &Source, field: PriceField) -> Option<i64> {
        self.prices
            .iter()
            .find(|(from, of, _)| from == source && *of == field)
            .map(|row| row.2)
    }

    fn quantity(&self, source: &Source, field: QuantityField) -> Option<u64> {
        self.quantities
            .iter()
            .find(|(from, of, _)| from == source && *of == field)
            .map(|row| row.2)
    }

    fn greek(&self, option: &OptionRef, greek: Greek) -> Option<f64> {
        self.greeks
            .iter()
            .find(|(of, which, _)| of == option && *which == greek)
            .map(|row| row.2)
    }

    fn straddle(&self, reference: StraddleRef) -> Option<i64> {
        self.straddles
            .iter()
            .find(|(of, _)| *of == reference)
            .map(|row| row.1)
    }

    fn straddle_vwap(&self, strike: Strike) -> Option<f64> {
        self.straddle_vwaps
            .iter()
            .find(|(of, _)| *of == strike)
            .map(|row| row.1)
    }

    fn vix(&self, origin: Option<&str>) -> Option<f64> {
        self.vix
            .iter()
            .find(|(named, _)| named.as_deref() == origin)
            .map(|row| row.1)
    }

    fn leg(&self, id: &str, field: LegField) -> Option<i64> {
        self.legs
            .iter()
            .find(|(leg, of, _)| leg == id && *of == field)
            .map(|row| row.2)
    }

    fn combined_premium(&self) -> Option<i64> {
        self.combined_premium
    }

    fn mtm(&self) -> Option<i64> {
        self.mtm
    }

    fn time(&self) -> u32 {
        self.time
    }

    fn dte(&self) -> Option<i64> {
        self.dte
    }

    fn weekday(&self) -> &'static str {
        self.weekday
    }

    fn closed_bar(&self, feed: usize, index: usize) -> Option<Bar> {
        self.feeds
            .get(feed)?
            .get(index)
            .filter(|bar| bar.end <= self.second)
            .copied()
    }

    fn vwap(&self, feed: usize, second: u64) -> Option<f64> {
        let stamps = self.stamps.get(feed).filter(|_| second <= self.second)?;
        stamp_by(stamps, second)
    }

    fn previous_day(&self, source: &Source) -> Option<DayRange> {
        self.previous_days
            .iter()
            .find(|(of, _)| of == source)
            .map(|row| row.1)
    }

    fn oi_at(&self, source: &Source, since: Since) -> Option<u64> {
        self.oi_points
            .iter()
            .find(|(of, when, _)| of == source && *when == since)
            .map(|row| row.2)
    }

    fn chain_width(&self) -> usize {
        self.chain.len()
    }

    fn atm_position(&self) -> Option<usize> {
        self.atm
    }

    fn chain_quantity(&self, position: usize, side: Side, _field: QuantityField) -> Option<u64> {
        let row = self.chain.get(position)?;
        match side {
            Side::Call => row.0,
            Side::Put => row.1,
        }
    }

    fn atm_iv_closes(&self, days: usize) -> Option<IvRange> {
        let closes = self
            .iv_closes
            .get(self.iv_closes.len().checked_sub(days)?..)?;
        Some(IvRange {
            min: closes.iter().copied().fold(f64::INFINITY, f64::min),
            max: closes.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        })
    }

    fn session_seconds_per_year(&self) -> Option<f64> {
        self.seconds_per_year
    }

    fn minute(&self, series: MinuteSeries, minute: u32) -> Option<f64> {
        self.asked.borrow_mut().push((minute, self.time));
        let done = OPEN + MINUTE * (minute + 1) <= self.time;
        let (_, today) = self.today_minutes.iter().find(|(of, _)| *of == series)?;
        today
            .get(minute as usize)
            .copied()
            .flatten()
            .filter(|_| done)
    }

    fn earlier_minutes(&self, series: MinuteSeries, days: usize) -> Option<Vec<Vec<Option<f64>>>> {
        let minutes = u16::try_from(self.minutes?).ok()?;
        earlier_days(&self.minute_rows, self.today?, series, days, minutes)
    }

    fn session_minutes(&self) -> Option<u32> {
        self.minutes
    }

    fn session_open(&self) -> Option<u32> {
        self.open
    }
}

pub fn env() -> Env {
    Env {
        parameters: vec![
            Param {
                name: "level".into(),
                value: ParamValue::Number("24987.35".into()),
            },
            Param {
                name: "fine".into(),
                value: ParamValue::Number("0.125".into()),
            },
            Param {
                name: "fast".into(),
                value: ParamValue::Number("3".into()),
            },
            Param {
                name: "pct".into(),
                value: ParamValue::Percentage("25".into()),
            },
            Param {
                name: "start".into(),
                value: ParamValue::Time(33_300),
            },
            Param {
                name: "wait".into(),
                value: ParamValue::Duration(300),
            },
            Param {
                name: "day".into(),
                value: ParamValue::Text("mon".into()),
            },
        ],
        data_mode: Some(DataMode::PerSecond),
        candle_seconds: 60,
        underlying: Underlying::Stock,
        leg_ids: vec!["l1".into(), "l2".into()],
    }
}

pub fn compiled(text: &str) -> Program {
    compile(text, &env()).unwrap_or_else(|errors| panic!("{text}: {errors:?}"))
}

pub fn refused(text: &str) -> Vec<ExprError> {
    compile(text, &env()).err().unwrap_or_default()
}

pub fn evaluator(text: &str) -> Evaluator {
    compiled(text).evaluator()
}

pub fn once(text: &str, tape: &Tape) -> Value {
    evaluator(text).step(tape, tape.second)
}

pub fn bar(end: u64, close: i64) -> Bar {
    Bar {
        end,
        open: close,
        high: close,
        low: close,
        close,
        volume: None,
    }
}
