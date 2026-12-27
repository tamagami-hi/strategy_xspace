pub mod board;
pub mod boards;
pub mod keep;
pub mod record;
pub mod session;

use crate::clock::Clock;
use crate::replay::day::{HeldDay, Watched};
use crate::replay::drive::Forget;
use crate::replay::live::board::Board;
use crate::replay::live::boards::Boards;
use crate::replay::live::session::{Thread, run};
use crate::replay::whatif::side::WhatIfSide;
use crate::replay::{Full, Handle, Replays, Wires};
use ssp_core::archive::layout::Underlying;
use ssp_core::whatif::spot::MINUTE;
use std::sync::Arc;
use time::Date;
use uuid::Uuid;

impl Handle {
    pub fn board(&self) -> Option<&Arc<Board>> {
        match &self.day {
            HeldDay::Live(board) => Some(board),
            HeldDay::Chain(_) | HeldDay::Stock(_) | HeldDay::Candles(_) => None,
        }
    }
}

impl Replays {
    pub fn live_of(
        &self,
        owner: Uuid,
        (underlying, date): (Underlying, Date),
    ) -> Option<Arc<Handle>> {
        let held = self.held();
        let mut its = held.values().filter(|handle| {
            let board = handle.board().filter(|_| handle.owner == owner);
            board.is_some_and(|board| (board.underlying, board.date) == (underlying, date))
        });
        its.find(|handle| !handle.is_closed()).cloned()
    }

    pub fn open_live(
        self: &Arc<Self>,
        (owner, most): (Uuid, usize),
        (board, stands_at): (Arc<Board>, Option<u64>),
        (boards, clock): (Arc<Boards>, Arc<dyn Clock>),
    ) -> Result<(Arc<Handle>, Vec<Uuid>), Full> {
        let first = board.hours.open + MINUTE;
        let day = HeldDay::Live(Arc::clone(&board));
        let (handle, wires) = Handle::wired(owner, Watched::Index(board.underlying), first, day);
        let closed = self.begun(&handle, most)?;
        let Wires {
            commands,
            state,
            events,
            what_if,
            ..
        } = wires;
        let thread = Thread {
            board,
            boards,
            stands_at,
            clock,
            commands,
            state,
            events,
            forget: Forget::new(handle.id, &what_if, self),
            what_if: WhatIfSide::new(handle.id, None, what_if),
        };
        std::thread::spawn(move || run(thread));
        Ok((handle, closed))
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/live.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/live_timing.rs"]
mod timing;
