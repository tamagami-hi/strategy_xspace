use super::day::CycleOutcome;
use super::days::Simulated;
use super::input::LeftOut;
use super::runner::Runner;
use crate::results::daily::{DailyRow, DayStatus};
use time::Date;

const NO_PRICE: &str = "no price that day for a position held over it";
const HELD_OVER: &str = "a position was held over it";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Marks {
    known: Option<i64>,
    without: Vec<Date>,
}

impl Marks {
    pub(super) fn at(known: Option<i64>) -> Self {
        Self {
            known,
            without: Vec::new(),
        }
    }

    pub(super) fn past(mut self, date: Date) -> Self {
        if self.known.is_some() {
            self.without.push(date);
        }
        self
    }

    pub(super) fn known(&self) -> Option<i64> {
        self.known
    }

    pub(super) fn without(&self) -> &[Date] {
        &self.without
    }

    pub(super) fn after(self, date: Date, marked: Option<i64>, idle: bool) -> Self {
        match (marked, idle) {
            (None, true) => self.past(date),
            _ => Self::at(marked),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bridged {
    cycle: u32,
    days: Vec<Date>,
    row: DailyRow,
    once_left_out: bool,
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
    pub(super) fn bridge(&mut self, row: DailyRow, today: Option<&CycleOutcome>) -> DailyRow {
        let Some((today, cycle)) = today.zip(self.cycle_from) else {
            return row;
        };
        if today.over.is_empty() || today.left_out_first(cycle) {
            return row;
        }
        let held = self.held.as_ref();
        if held.is_none_or(|held| held.marks.without().is_empty()) {
            let counted = match row.gross_pnl {
                Some(_) => Some((cycle, row.clone(), false)),
                None => today
                    .without
                    .clone()
                    .map(|without| (today.cycle.first_fill, without, true)),
            };
            self.waiting
                .extend(counted.map(|(cycle, row, once_left_out)| Bridged {
                    cycle,
                    days: today.over.clone(),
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
        for date in &bridged.days {
            let place = self.left_out.partition_point(|out| out.date < *date);
            match self.left_out.get_mut(place).filter(|out| out.date == *date) {
                Some(out) => {
                    let named = format!("{HELD_OVER}, its gain or loss is counted on {counted}");
                    out.detail = format!("{}; {named}", out.detail);
                }
                None => {
                    let detail = format!("{NO_PRICE}, its gain or loss is counted on {counted}");
                    let out = LeftOut::new(*date, DayStatus::NoData, detail);
                    self.left_out.insert(place, out);
                }
            }
        }
        self.bridged.push(bridged);
        self.leave_out_cycles();
    }

    pub(super) fn leave_out_unmarked(&mut self) {
        for bridged in &self.bridged {
            for row in &mut self.days {
                if row.date == bridged.row.date {
                    *row = bridged.row.clone();
                } else if bridged.days.contains(&row.date) {
                    *row = row.clone().lost();
                }
            }
            let kept = |date: Date| !bridged.days.contains(&date);
            self.equity.retain(|point| kept(point.date));
            self.path.retain(|stretch| kept(stretch.date));
        }
    }
}
