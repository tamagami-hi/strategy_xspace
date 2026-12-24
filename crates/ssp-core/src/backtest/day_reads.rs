use super::day::{DayRun, DayState, Held, NewSince};
use super::matrix::{name, reads_chain};
use super::prior::NOT_BACKTESTABLE;
use crate::adjust::slippage::{Percentage, pct_cost_paise};
use crate::adjust::view::base_settings;
use crate::candles::stock_traded::StockTraded;
use crate::catalogue::object::Reason;
use crate::expr::{ExtraColumn, Program, Source};
use crate::results::events::Event;
use crate::results::trades::Trade;
use crate::spec::expr_texts::programs;
use crate::spec::strategy::Strategy;
use crate::view::{Holds, View};
use serde_json::json;
use time::Date;

const VOLUME_UNKNOWN: &str = "volume_unknown";
const CHAIN_UNREAD: &str = "chain_unread";

pub(super) fn note_unread_chain(strategy: &mut Strategy<'_>, day: &impl Holds, open: u64) {
    let document = strategy.rules_document();
    let Some(why) = day.chain_unread().filter(|_| reads_chain(document)) else {
        return;
    };
    let why = format!(
        "{}'s option chain is not read on {}, so its option and straddle prices are unknown: {why}",
        name(document),
        day.date()
    );
    strategy.note(open, CHAIN_UNREAD, json!({ "why": why }));
}

pub(super) fn note_unread_volume(strategy: &mut Strategy<'_>, day: &impl Holds, open: u64) {
    let Some(why) = day.stock_traded().and_then(StockTraded::unread) else {
        return;
    };
    let document = strategy.rules_document();
    if programs(document).iter().any(reads_spot_volume) {
        let detail = json!({ "series": "spot", "why": why });
        strategy.note(open, VOLUME_UNKNOWN, detail);
    }
}

fn reads_spot_volume(program: &Program) -> bool {
    let volume = program.weighs_volume() || program.extra_columns().contains(&ExtraColumn::Volume);
    volume
        && program
            .bar_feeds()
            .iter()
            .any(|feed| feed.source == Source::Spot)
}

impl<'a, D: Holds + Clone> DayRun<'a, D> {
    pub fn warm_view(&mut self) -> (&mut View<D>, &mut Strategy<'a>) {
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
                    key: position.instrument.key,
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
            brokerage_floor: self.sim.brokerage_floor(),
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
        pct_cost_paise(self.sim.fills(), percentage, self.sim.ticks())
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
