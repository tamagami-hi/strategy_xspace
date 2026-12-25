use super::day::CycleOutcome;
use super::days::Simulated;
use super::input::LeftOut;
use super::runner::Runner;
use crate::costs::day::DayCharges;
use crate::results::daily::{DailyRow, DayStatus};
use crate::sim::carry::Carried;
use crate::sim::day::Day;
use time::Date;

const NO_PRICE: &str = "no price that day for a position held over it";
const HELD_OVER: &str = "a position was held over it";
const ITS_GAIN: &str = "its gain or loss is counted on";
const ITS_FILLS: &str = "its fills, charges and gain or loss are counted on";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unmarked {
    date: Date,
    traded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Earlier {
    trades: i32,
    spread_slippage: Option<i64>,
    charges: DayCharges,
}

impl Default for Earlier {
    fn default() -> Self {
        Self {
            trades: 0,
            spread_slippage: Some(0),
            charges: DayCharges::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayPart {
    pub row: DailyRow,
    pub charges: DayCharges,
}

fn added(sum: Option<i64>, part: Option<i64>) -> Option<i64> {
    sum.zip(part).and_then(|(sum, part)| sum.checked_add(part))
}

impl Earlier {
    fn with(self, day: &Day) -> Self {
        Self {
            trades: self.trades + day.totals.trades,
            spread_slippage: added(self.spread_slippage, day.totals.spread_slippage),
            charges: self.charges.with(&day.totals.booked),
        }
    }

    fn on(&self, day: DayPart) -> DailyRow {
        let DayPart { row, charges } = day;
        let charges = charges.with(&self.charges).total_paise();
        let net = row.gross_pnl.zip(charges);
        DailyRow {
            trades: row.trades + self.trades,
            spread_slippage: added(row.spread_slippage, self.spread_slippage),
            charges,
            net_pnl: net.and_then(|(gross, charges)| gross.checked_sub(charges)),
            ..row
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeldOver {
    days: Vec<Unmarked>,
    earlier: Earlier,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Marks {
    known: Option<i64>,
    over: HeldOver,
}

impl Marks {
    pub(super) fn at(known: Option<i64>) -> Self {
        Self {
            known,
            over: HeldOver::default(),
        }
    }

    pub(super) fn past(mut self, date: Date) -> Self {
        if self.known.is_some() {
            let traded = false;
            self.over.days.push(Unmarked { date, traded });
        }
        self
    }

    pub(super) fn known(&self) -> Option<i64> {
        self.known
    }

    pub(super) fn over(&self) -> &HeldOver {
        &self.over
    }

    pub(super) fn after(
        self,
        (date, day): (Date, &Day),
        marked: Option<i64>,
        (book, began_again): (&Carried, bool),
    ) -> Self {
        let Some(from) = book.counts_from() else {
            return Self::at(marked);
        };
        let held = match began_again {
            true => Self::at(Some(from)),
            false => self,
        };
        let HeldOver { mut days, earlier } = held.over;
        let traded = !day.fills.is_empty() || !day.trades.is_empty();
        days.push(Unmarked { date, traded });
        Self {
            known: Some(from),
            over: HeldOver {
                days,
                earlier: earlier.with(day),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bridged {
    cycle: u32,
    days: Vec<Unmarked>,
    row: DailyRow,
    once_left_out: bool,
}

impl Bridged {
    fn holds(&self, date: Date) -> bool {
        self.days.iter().any(|day| day.date == date)
    }
}

fn unbridged(row: DailyRow) -> DailyRow {
    DailyRow {
        gross_pnl: None,
        net_pnl: None,
        max_open_profit: 0,
        max_open_loss: 0,
        max_profit_ts: None,
        max_loss_ts: None,
        ..row
    }
}

impl CycleOutcome {
    fn left_out_first(&self, cycle: u32) -> bool {
        let gone = self.left_out.as_ref();
        gone.is_some_and(|gone| gone.first_fill == cycle)
    }

    fn spoils(&self, cycle: u32) -> bool {
        self.left_out_first(cycle) || (self.cycle.first_fill == cycle && self.cycle.spoiled)
    }
}

impl Runner<'_> {
    pub(super) fn bridge(&mut self, row: DailyRow, today: Option<&mut CycleOutcome>) -> DailyRow {
        let Some((today, cycle)) = today.zip(self.cycle_from) else {
            return row;
        };
        if today.over.days.is_empty() || today.left_out_first(cycle) {
            return row;
        }
        let HeldOver { days, earlier } = std::mem::take(&mut today.over);
        if let Some(without) = &mut today.without {
            without.row = earlier.on(without.clone());
        }
        let held = self.held.as_ref();
        if held.is_none_or(|held| held.marks.over().days.is_empty()) {
            let whole = DayPart {
                row: row.clone(),
                charges: std::mem::take(&mut today.charges),
            };
            let without = today.without.as_ref().map(|without| without.row.clone());
            let counted = match row.gross_pnl {
                Some(_) => Some((cycle, earlier.on(whole), false)),
                None => without.map(|without| (today.cycle.first_fill, without, true)),
            };
            self.waiting
                .extend(counted.map(|(cycle, row, once_left_out)| Bridged {
                    cycle,
                    days,
                    row,
                    once_left_out,
                }));
        }
        unbridged(row)
    }

    pub(super) fn settle_bridges(&mut self, today: &CycleOutcome) {
        let settled = self
            .held
            .as_ref()
            .is_some_and(|held| held.book.is_settled());
        for bridged in std::mem::take(&mut self.waiting) {
            let left_out = today.spoils(bridged.cycle);
            let ended = settled || today.cycle.first_fill != bridged.cycle;
            match left_out || ended {
                false => self.waiting.push(bridged),
                true if left_out == bridged.once_left_out => self.out.note_bridged(bridged),
                true => {}
            }
        }
    }
}

impl Simulated {
    fn note_bridged(&mut self, bridged: Bridged) {
        let counted = bridged.row.date;
        for Unmarked { date, traded } in bridged.days.iter().copied() {
            let place = self.left_out.partition_point(|out| out.date < date);
            if self.left_out.get(place).is_none_or(|out| out.date != date) {
                let out = LeftOut::new(date, DayStatus::NoData, "");
                self.left_out.insert(place, out);
            }
            let out = &mut self.left_out[place];
            let what = if traded { ITS_FILLS } else { ITS_GAIN };
            out.detail = match out.detail.as_str() {
                "" => format!("{NO_PRICE}, {what} {counted}"),
                why => format!("{why}; {HELD_OVER}, {what} {counted}"),
            };
            out.counted_on = Some(counted);
        }
        self.bridged.push(bridged);
        self.leave_out_cycles();
    }

    pub(super) fn leave_out_unmarked(&mut self) {
        for bridged in &self.bridged {
            for row in &mut self.days {
                if row.date == bridged.row.date {
                    *row = bridged.row.clone();
                } else if bridged.holds(row.date) {
                    *row = row.clone().lost();
                }
            }
            let kept = |date: Date| !bridged.holds(date);
            self.equity.retain(|point| kept(point.date));
            self.path.retain(|stretch| kept(stretch.date));
        }
    }
}
