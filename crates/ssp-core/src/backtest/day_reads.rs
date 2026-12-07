use super::day::{DayRun, DayState, Held, NewSince};
use super::prior::NOT_BACKTESTABLE;
use crate::adjust::slippage::{Percentage, pct_cost_paise};
use crate::adjust::view::base_settings;
use crate::catalogue::object::Reason;
use crate::results::events::Event;
use crate::results::trades::Trade;
use crate::spec::strategy::Strategy;
use crate::view::{Holds, View};
use serde_json::json;
use time::Date;

impl<'a, D: Holds + Clone> DayRun<'a, D> {
    pub fn warm_view(&mut self) -> (&mut View<'a, D>, &mut Strategy<'a>) {
        (&mut self.view, &mut self.strategy)
    }

    pub fn state(&self) -> DayState {
        let mut positions: Vec<Held> = self
            .sim
            .positions()
            .iter()
            .map(|position| {
                let ltp = position.last_ltp.map(|(_, ltp)| ltp);
                Held {
                    leg: position.leg,
                    security_id: position.instrument.security_id,
                    side: position.side,
                    quantity: position.quantity,
                    entry_paise: position.entry.fill_price,
                    ltp_paise: ltp,
                    pnl_paise: ltp.and_then(|ltp| position.pnl_at(ltp)),
                }
            })
            .collect();
        positions.sort_by_key(|held| held.leg);
        let unrealised = positions
            .iter()
            .try_fold(0i64, |sum, held| sum.checked_add(held.pnl_paise?));
        DayState {
            second: self.view.now(),
            positions,
            realised: self.sim.realised(),
            unrealised,
            charges: self.sim.charges_paise(),
            slippage: self.sim.spread_slippage(),
            pct_slippage: self.pct_slippage(),
        }
    }

    pub fn closed(&self) -> &[Trade] {
        self.sim.closed()
    }

    pub fn trades_so_far(&self) -> Vec<Trade> {
        self.sim.trades_so_far()
    }

    fn pct_slippage(&self) -> Option<i64> {
        let settings = base_settings(self.strategy.rules_document());
        let percentage = Percentage {
            ppb: settings.slippage_pct_ppb?,
            scope: settings.slippage_scope,
        };
        pct_cost_paise(self.sim.fills(), percentage)
    }

    pub fn note_refused(&mut self, refused: &[(Date, Vec<Reason>)]) {
        for (date, reasons) in refused {
            let detail = json!({ "date": date.to_string(), "reasons": reasons });
            self.strategy
                .note(self.window.open, NOT_BACKTESTABLE, detail);
        }
    }

    pub fn take_new(&mut self) -> NewSince {
        let (fills, orders, decisions) = self.taken;
        let mut events: Vec<Event> = self.sim.events()[orders..]
            .iter()
            .chain(&self.strategy.events()[decisions..])
            .cloned()
            .collect();
        events.sort_by_key(|event| event.ts);
        let new = NewSince {
            fills: self.sim.fills()[fills..].to_vec(),
            events,
        };
        self.taken = (
            self.sim.fills().len(),
            self.sim.events().len(),
            self.strategy.events().len(),
        );
        new
    }
}
