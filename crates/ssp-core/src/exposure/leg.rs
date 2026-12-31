use super::holding::Holding;
use super::market_time::LegClocks;
use super::read::Read;
use crate::whatif::clock::Clock;
use time::Date;

const PAISE_PER_RUPEE: f64 = 100.0;
const POINTS: f64 = 100.0;
const DAYS_PER_YEAR: f64 = 365.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gap {
    Execution,
    Unread,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Parts {
    pub delta: f64,
    pub gamma: f64,
    pub theta: f64,
    pub vega: f64,
    pub execution: f64,
    pub unread: f64,
}

impl Parts {
    pub fn add(&mut self, other: &Self) {
        self.delta += other.delta;
        self.gamma += other.gamma;
        self.theta += other.theta;
        self.vega += other.vega;
        self.execution += other.execution;
        self.unread += other.unread;
    }

    fn add_gap(&mut self, gap: Gap, paise: f64) {
        match gap {
            Gap::Execution => self.execution += paise,
            Gap::Unread => self.unread += paise,
        }
    }
}

pub fn step(from: &Read, to: &Read, signed_quantity: f64) -> Parts {
    let moved = to.forward - from.forward;
    Parts {
        delta: signed_quantity * from.delta * moved,
        gamma: signed_quantity * 0.5 * from.gamma * moved * moved / PAISE_PER_RUPEE,
        theta: signed_quantity
            * PAISE_PER_RUPEE
            * from.theta
            * DAYS_PER_YEAR
            * (from.years - to.years),
        vega: signed_quantity * PAISE_PER_RUPEE * from.vega * POINTS * (to.sigma - from.sigma),
        execution: 0.0,
        unread: 0.0,
    }
}

pub fn step_by_the_clock(from: &Read, to: &Read, signed_quantity: f64, clock: &Clock) -> Parts {
    let a_volatility = signed_quantity * PAISE_PER_RUPEE * from.vega * POINTS;
    let kept = clock.move_kept(from.second, to.second);
    let years = (to.years / from.years).sqrt();
    Parts {
        theta: a_volatility * from.sigma * (kept - 1.0),
        vega: a_volatility * (to.sigma * years - from.sigma * kept),
        ..step(from, to, signed_quantity)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Carried {
    pub value: Option<i64>,
    pub read: Option<Read>,
    pub gap: Gap,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Closed {
    pub parts: Parts,
    pub walked: Option<f64>,
    pub reads: i32,
    pub reads_unknown: i32,
    pub longest_step: u64,
    pub carried: Carried,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LegDay<'h> {
    pub holding: &'h Holding,
    pub now: Option<Read>,
    clocks: Option<LegClocks>,
    entered_today: bool,
    start: Option<f64>,
    from: Option<Read>,
    parts: Parts,
    reads: i32,
    reads_unknown: i32,
    longest_step: u64,
}

impl<'h> LegDay<'h> {
    pub fn open(
        holding: &'h Holding,
        date: Date,
        carried: Option<Carried>,
        clocks: Option<LegClocks>,
    ) -> Self {
        let entered_today = holding.entry_date == date;
        let (start, from, gap) = match (entered_today, carried) {
            (true, _) => (Some(holding.entry_price as f64), None, Gap::Unread),
            (false, Some(carried)) => (
                carried.value.map(|value| value as f64),
                carried.read,
                carried.gap,
            ),
            (false, None) => (None, None, Gap::Unread),
        };
        let mut parts = Parts::default();
        if let (Some(start), Some(read)) = (start, from) {
            parts.add_gap(gap, holding.signed_quantity * (read.mid - start));
        }
        Self {
            holding,
            now: None,
            clocks,
            entered_today,
            start,
            from,
            parts,
            reads: 0,
            reads_unknown: 0,
            longest_step: 0,
        }
    }

    fn moved(&self, from: &Read, to: &Read) -> Parts {
        let quantity = self.holding.signed_quantity;
        let clocks = self.clocks.as_ref();
        match clocks.and_then(|clocks| clocks.from(from.second)) {
            Some(clock) => step_by_the_clock(from, to, quantity, clock),
            None => step(from, to, quantity),
        }
    }

    pub fn take(&mut self, read: Option<Read>) {
        let entry = self.holding.entry_second;
        self.now = read.filter(|read| read.second >= entry);
        let Some(read) = self.now else {
            self.reads_unknown += 1;
            return;
        };
        self.reads += 1;
        match self.from {
            Some(from) => {
                let moved = self.moved(&from, &read);
                self.parts.add(&moved);
                self.longest_step = self.longest_step.max(read.second - from.second);
            }
            None => self.first_read(&read),
        }
        self.from = Some(read);
    }

    fn first_read(&mut self, read: &Read) {
        let Some(start) = self.start else {
            return;
        };
        let gap = match self.entered_today && read.second == self.holding.entry_second {
            true => Gap::Execution,
            false => Gap::Unread,
        };
        let moved = self.holding.signed_quantity * (read.mid - start);
        self.parts.add_gap(gap, moved);
    }

    pub fn close(mut self, value: Option<i64>, frame: Option<u64>) -> Closed {
        let gap = match self.from {
            Some(read) if Some(read.second) == frame => Gap::Execution,
            _ => Gap::Unread,
        };
        let quantity = self.holding.signed_quantity;
        let ends = self.start.zip(value.map(|value| value as f64));
        if let Some((start, end)) = ends {
            let reached = self.from.map_or(start, |read| read.mid);
            self.parts.add_gap(gap, quantity * (end - reached));
        }
        Closed {
            parts: self.parts,
            walked: ends.map(|(start, end)| quantity * (end - start)),
            reads: self.reads,
            reads_unknown: self.reads_unknown,
            longest_step: self.longest_step,
            carried: Carried {
                value,
                read: self.from,
                gap,
            },
        }
    }
}
