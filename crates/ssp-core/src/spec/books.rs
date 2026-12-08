use super::document::{Books, Document, Entry, OverallLevel, OverallRisk};
use super::strategy::{Moment, Strategy};
use crate::results::fills::FillReason;
use crate::sim::book::Sim;
use crate::sim::record::Position;
use crate::view::{Holds, View};
use serde_json::json;

#[derive(Debug, Clone)]
pub(super) struct SideBook {
    pub(super) ended: bool,
    first_fill: u32,
    next_trade: u32,
    pub(super) realised: Option<i64>,
}

impl Default for SideBook {
    fn default() -> Self {
        Self {
            ended: false,
            first_fill: 0,
            next_trade: 0,
            realised: Some(0),
        }
    }
}

pub(super) fn side_risks(document: &Document) -> Vec<Option<OverallRisk>> {
    let (Entry::ConditionSides { books, sides, .. }, Some(risk)) =
        (&document.entry, &document.overall_risk)
    else {
        return Vec::new();
    };
    let own = |stop: &OverallLevel| OverallRisk {
        stop_loss: Some(stop.clone()),
        ..risk.clone()
    };
    match books {
        Books::Shared => Vec::new(),
        Books::PerSide => sides
            .iter()
            .map(|side| side.stop_loss.as_ref().map(own))
            .collect(),
    }
}

pub(super) fn book_risk<'r>(
    side_risks: &'r [Option<OverallRisk>],
    side: Option<usize>,
    overall: &'r OverallRisk,
) -> &'r OverallRisk {
    let own = side.and_then(|side| side_risks.get(side)?.as_ref());
    own.unwrap_or(overall)
}

impl Strategy<'_> {
    pub(super) fn per_side(&self) -> bool {
        matches!(
            self.rules.document.entry,
            Entry::ConditionSides {
                books: Books::PerSide,
                ..
            }
        )
    }

    pub(super) fn book_from(&self) -> u32 {
        if self.per_side() {
            self.side_book.first_fill
        } else {
            0
        }
    }

    pub(super) fn in_book(&self, position: &Position) -> bool {
        position.entry.fill_id >= self.book_from()
    }

    pub(super) fn book_open(&self, sim: &Sim<'_>) -> bool {
        sim.positions()
            .iter()
            .any(|position| self.in_book(position))
    }

    pub(super) fn start_book(&mut self, sim: &Sim<'_>) {
        if !self.per_side() {
            return;
        }
        self.side_book = SideBook {
            ended: false,
            first_fill: sim.next_fill_id(),
            next_trade: sim.next_trade_id(),
            realised: Some(0),
        };
        self.overall.restart(0);
        for leg in &mut self.legs {
            leg.first_premium = None;
        }
    }

    pub(super) fn note_book_trades(&mut self, sim: &Sim<'_>) {
        if !self.per_side() {
            return;
        }
        let book = &mut self.side_book;
        let seen = book.next_trade;
        let unseen = sim.closed().iter().filter(|t| t.trade_id >= seen);
        for trade in unseen {
            if trade.entry_fill_id >= book.first_fill {
                book.realised = book
                    .realised
                    .zip(trade.gross_pnl)
                    .and_then(|(sum, part)| sum.checked_add(part));
            }
            book.next_trade = trade.trade_id + 1;
        }
    }

    pub(super) fn cycle_start(&self, realised: Option<i64>) -> Option<(i64, i64)> {
        let day = self.cycle_realised(realised)?;
        if self.per_side() {
            Some((day, self.side_book.realised?))
        } else {
            Some((day, day))
        }
    }

    pub(super) fn day_offset(&self, sim: &Sim<'_>, second: u64) -> Option<i64> {
        if !self.per_side() {
            return Some(0);
        }
        if let Some(marked) = self.overall.judged_at(second) {
            return marked.mtm.checked_sub(marked.cycle);
        }
        let (day, book) = self.cycle_start(sim.realised())?;
        let mut others = sim.positions().iter().filter(|p| !self.in_book(p));
        others.try_fold(day.checked_sub(book)?, |sum, position| {
            sum.checked_add(position.pnl_at(position.last_ltp?.1)?)
        })
    }

    pub(super) fn end_book(&mut self) {
        self.side_book.ended = true;
        for leg in &mut self.legs {
            leg.armed = None;
        }
        if let Some(side) = self.condition_day.side {
            self.condition_day.end_side(side);
        }
    }

    pub(super) fn square_off_book<D: Holds>(
        &self,
        view: &View<'_, D>,
        sim: &mut Sim<'_>,
        t: u64,
        reason: FillReason,
    ) -> usize {
        let legs: Vec<u16> = sim
            .positions()
            .iter()
            .filter(|position| self.in_book(position) && !sim.has_pending(position.leg))
            .map(|position| position.leg)
            .collect();
        legs.into_iter()
            .filter(|leg| sim.exit(view, t, *leg, reason).is_ok())
            .count()
    }

    pub(super) fn opened_by(&self, side: usize) -> Vec<usize> {
        let document = self.rules.document;
        match &document.entry {
            Entry::ConditionSides { sides, .. } => sides.get(side).map_or_else(Vec::new, |side| {
                let at = |id: &String| document.legs.iter().position(|leg| leg.id == *id);
                side.open.iter().filter_map(at).collect()
            }),
            _ => (0..document.legs.len()).collect(),
        }
    }

    pub(super) fn book_legs(&self) -> Vec<usize> {
        match (&self.rules.document.entry, self.condition_day.side) {
            (Entry::ConditionSides { .. }, side) => {
                side.map_or_else(Vec::new, |side| self.opened_by(side))
            }
            _ => (0..self.rules.document.legs.len()).collect(),
        }
    }

    pub(super) fn side_room(&self, side: usize) -> bool {
        let Entry::ConditionSides { sides, .. } = &self.rules.document.entry else {
            return true;
        };
        let most = sides.get(side).and_then(|side| side.max_entries.as_ref());
        let entered = self.condition_day.entries_of(side);
        let capped = most.is_some_and(|most| most.literal().is_none_or(|most| entered >= most));
        !capped && !self.condition_day.has_ended(side)
    }

    pub(super) fn flat(&self, sim: &Sim<'_>, opening: &[usize]) -> bool {
        let document = self.rules.document;
        let sides = matches!(document.entry, Entry::ConditionSides { .. });
        let per_side = self.per_side();
        let legs = if sides {
            document.every_leg().count()
        } else {
            document.legs.len()
        };
        let idle = |leg: usize| {
            let id = leg as u16;
            let empty = sim.position(id).is_none() && !sim.has_pending(id);
            empty || (per_side && !opening.contains(&leg) && sim.is_closing(id))
        };
        let waiting = |leg: usize| !opening.contains(&leg) && self.legs[leg].armed.is_some();
        let held = per_side && self.overall_armed.is_some();
        (0..legs).all(idle) && !(sides && (0..legs).any(waiting)) && !held
    }

    pub(super) fn exit_conditions<D: Holds>(
        &mut self,
        view: &View<'_, D>,
        sim: &mut Sim<'_>,
        now: Moment,
    ) {
        self.condition_day.exit = None;
        let firing = self.condition_day.firing.clone();
        if let Some((index, _)) = firing.iter().find(|(_, owner)| owner.is_none()) {
            if !sim.positions().is_empty() {
                sim.fill_between(self.condition_day.crossing.get(index).copied());
                sim.square_off(view, now.second, FillReason::Signal);
                sim.fill_between(None);
                self.exited(now.second, *index);
            }
            return;
        }
        let side = self.condition_day.side;
        let own = firing
            .iter()
            .find(|(_, owner)| owner.is_some() && *owner == side);
        let Some((index, _)) = own else {
            return;
        };
        if self.book_open(sim) {
            sim.fill_between(self.condition_day.crossing.get(index).copied());
            self.square_off_book(view, sim, now.second, FillReason::Signal);
            sim.fill_between(None);
            self.exited(now.second, *index);
        }
    }

    fn exited(&mut self, second: u64, index: usize) {
        self.condition_day.exit = Some(index);
        self.event(second, "exit_condition", None, json!({ "index": index }));
    }
}
