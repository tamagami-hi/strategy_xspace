use super::book::Sim;
use super::day::DayTotals;
use crate::costs::day::DayCharges;
use crate::results::fills::Fill;
use std::collections::BTreeSet;
use time::Date;

const MILLIS: u64 = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnownMark {
    pub ts: i64,
    pub paise: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cycle {
    pub first_fill: u32,
    pub until_fill: Option<u32>,
    pub entered: Option<Date>,
    pub from_ts: i64,
    pub until_ts: i64,
    pub legs: BTreeSet<u16>,
    pub last_mark: Option<KnownMark>,
    pub spoiled: bool,
    pub told: bool,
    pub split: Option<String>,
    from: Option<i64>,
}

impl Cycle {
    pub(super) fn starting(first_fill: u32, from: Option<i64>) -> Self {
        Self {
            first_fill,
            from,
            ..Self::default()
        }
    }

    pub(super) fn opened(&mut self, fill: &Fill) {
        if self.entered.is_none() {
            self.entered = Some(fill.date);
            self.from_ts = fill.decision_ts;
        }
        self.legs.insert(fill.leg);
    }

    pub(super) fn marked(&mut self, second: Option<u64>, book: Option<i64>) {
        let known = book.zip(self.from);
        let paise = known.and_then(|(book, from)| book.checked_sub(from));
        if let Some((second, paise)) = second.zip(paise) {
            let ts = (second * MILLIS) as i64;
            self.last_mark = Some(KnownMark { ts, paise });
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct CycleToday {
    pub(super) carried: bool,
    pub(super) unfilled: Vec<u16>,
    before: Option<DayTotals>,
    left_out: Option<Cycle>,
    left_out_held: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DayRow {
    Whole { exposed: bool },
    Before,
    Lost,
}

impl Default for DayRow {
    fn default() -> Self {
        Self::Whole { exposed: false }
    }
}

#[derive(Debug, Clone, Default)]
pub struct CycleEnd {
    pub row: DayRow,
    pub cycle: Cycle,
    pub held: bool,
    pub before: Option<DayTotals>,
    pub left_out: Option<Cycle>,
    pub unfilled: Vec<u16>,
}

fn slippage_of<'f>(fills: impl Iterator<Item = &'f Fill>) -> Option<i64> {
    fills
        .map(|fill| fill.spread_slippage)
        .try_fold(0i64, |sum, part| sum.checked_add(part?))
}

impl Sim<'_> {
    pub fn begin_cycle(&mut self) {
        self.today.left_out_held = self.cycle.spoiled && self.cycle_held();
        let next = Cycle::starting(self.next_fill, self.realised);
        let ended = std::mem::replace(&mut self.cycle, next);
        if ended.spoiled {
            self.leave_out(ended);
        } else if !self.fills.is_empty() || !self.trades.is_empty() {
            self.today.before = Some(self.totals_so_far());
        }
        self.today.carried = false;
    }

    fn leave_out(&mut self, ended: Cycle) {
        (self.realised, self.day_base) = (ended.from, ended.from);
        self.cycle.from = ended.from;
        self.charges = DayCharges::default();
        self.totals = DayTotals {
            unknown_charges: std::mem::take(&mut self.totals.unknown_charges),
            unverified_rates: self.totals.unverified_rates,
            charge_rows: std::mem::take(&mut self.totals.charge_rows),
            brokerage_rows: std::mem::take(&mut self.totals.brokerage_rows),
            brokerage_orders: std::mem::take(&mut self.totals.brokerage_orders),
            ..DayTotals::start()
        };
        self.today.left_out = Some(Cycle {
            until_fill: Some(self.next_fill),
            until_ts: self.fills.last().map_or(ended.until_ts, |fill| fill.ts),
            ..ended
        });
    }

    fn totals_so_far(&self) -> DayTotals {
        let gross_pnl = self.realised.zip(self.day_base);
        let gross_pnl = gross_pnl.and_then(|(realised, base)| realised.checked_sub(base));
        let charges = self.charges.total_paise();
        let net_pnl = gross_pnl.zip(charges);
        DayTotals {
            gross_pnl,
            charges,
            booked: self.charges.clone(),
            net_pnl: net_pnl.and_then(|(gross, charges)| gross.checked_sub(charges)),
            ..self.totals.clone()
        }
    }

    fn cycle_held(&self) -> bool {
        let first = self.cycle.first_fill;
        let filled = self.fills.iter().any(|fill| fill.fill_id >= first);
        self.today.carried || filled || !self.open.is_empty()
    }

    pub(super) fn cycle_end(&mut self, second: u64) -> CycleEnd {
        let held = self.cycle_held();
        let first = self.cycle.first_fill;
        if held {
            self.cycle.until_ts = (second * MILLIS) as i64;
        }
        let earlier = self.fills.iter().filter(|fill| fill.fill_id < first);
        let before = self.today.before.take().map(|before| DayTotals {
            spread_slippage: slippage_of(earlier),
            ..before
        });
        if self.today.left_out.is_some() {
            let own = self.fills.iter().filter(|fill| fill.fill_id >= first);
            self.totals.spread_slippage = slippage_of(own);
        }
        let exposed = held || before.is_some();
        let spoiled = self.cycle.spoiled && held;
        let row = match (spoiled, before.is_some()) {
            (true, true) => DayRow::Before,
            (true, false) => DayRow::Lost,
            (false, _) if self.today.left_out_held && !held => DayRow::Lost,
            (false, _) => DayRow::Whole { exposed },
        };
        CycleEnd {
            row,
            cycle: self.cycle.clone(),
            held,
            before,
            left_out: self.today.left_out.take(),
            unfilled: std::mem::take(&mut self.today.unfilled),
        }
    }
}
