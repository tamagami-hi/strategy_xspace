use super::book::Sim;
use super::day::Mark;
use super::order::Pending;
use super::quote::Quotes;
use super::record::{Filled, Position, fill_row, trade_row};
use super::seen::Unseen;
use crate::costs::charges::Charged;
use crate::costs::ticks::TickSource;
use crate::exchange::Exchange;
use crate::results::floors::FillFloor;
use crate::results::trades::Trade;
use crate::tables::InstrumentKind;
use serde_json::json;

impl Sim<'_> {
    pub fn mark(&mut self, quotes: &impl Quotes, now: u64) -> Mark {
        let mut unrealised = Some(0i64);
        let mut seen = (!self.open.is_empty()).then_some(u64::MAX);
        for position in &mut self.open {
            let mut second = None;
            if let Some(ltp) = quotes
                .held_latest(&position.instrument, position.side)
                .filter(|quote| !quote.untraded())
                .and_then(|quote| Some((quote.second, quote.ltp?)))
            {
                position.last_ltp = Some(ltp);
                second = Some(ltp.0);
            }
            seen = seen.zip(second).map(|(first, second)| first.min(second));
            let pnl = position.last_ltp.and_then(|(_, ltp)| position.pnl_at(ltp));
            if let Some(pnl) = pnl {
                position.mae = position.mae.min(pnl);
                position.mfe = position.mfe.max(pnl);
            }
            unrealised = unrealised
                .zip(pnl)
                .and_then(|(sum, pnl)| sum.checked_add(pnl));
        }
        let book = self.realised.zip(unrealised);
        let book = book.and_then(|(realised, unrealised)| realised.checked_add(unrealised));
        self.cycle.marked(seen, book);
        if let Some(open) = self.realised.zip(unrealised).zip(self.day_base).and_then(
            |((realised, unrealised), base)| realised.checked_add(unrealised)?.checked_sub(base),
        ) {
            let ts = Some((now * 1000) as i64);
            if open > self.totals.max_open_profit {
                (self.totals.max_open_profit, self.totals.max_profit_ts) = (open, ts);
            }
            if open < self.totals.max_open_loss {
                (self.totals.max_open_loss, self.totals.max_loss_ts) = (open, ts);
            }
        }
        Mark {
            realised: self.realised,
            unrealised,
            open_positions: self.open.len() as i16,
        }
    }

    fn tick_note(&self, source: TickSource, note: &str, decided: u64) -> String {
        let ticks = self.ticks.filter(|_| source == TickSource::Unknown);
        match ticks.and_then(|ticks| ticks.unpriced(self.context.date, decided)) {
            Some(why) => format!("{note}; {why}"),
            None => note.to_string(),
        }
    }

    pub(super) fn filled(&mut self, mut waiting: Pending, filled: Filled) {
        if self.closes_on_entry_day(&waiting, filled) {
            waiting.order.instrument = waiting.order.instrument.intraday();
        }
        let kind = waiting.order.instrument.kind();
        let exchange = waiting.order.instrument.charged_on(self.context.exchange);
        let (fill, charged) = fill_row(&self.context, &waiting, filled, self.next_fill);
        self.next_fill += 1;
        let slicing = charged
            .as_ref()
            .and_then(|charged| charged.brokerage_slicing);
        self.totals
            .brokerage_orders
            .extend(slicing.map(|slicing| (fill.fill_id, slicing)));
        if let Some(floor) = waiting.tick {
            let recorded = FillFloor {
                tick_paise: floor.tick_paise,
                source: floor.source,
            };
            self.floors.insert(fill.fill_id, recorded);
        }
        if let (Some(moved), Some(floor)) = (filled.floored_from, waiting.sale_tick()) {
            let mut detail = json!({
                "fill_id": fill.fill_id,
                "unfloored_paise": moved,
                "tick_paise": floor.tick_paise,
                "tick_source": floor.source.name(),
            });
            if let Some(note) = floor.source.note() {
                detail["tick_note"] = json!(self.tick_note(floor.source, note, waiting.decided));
            }
            self.event(filled.second, "sale_floored", Some(&waiting.order), detail);
        }
        if !waiting.opens || kind != InstrumentKind::EquityDelivery {
            self.book_charge((exchange, kind), charged.as_ref(), "unfilled_at_close");
        }
        if waiting.seen_waits {
            self.unseen.push(Unseen {
                fill_id: fill.fill_id,
                leg: waiting.order.leg,
                instrument: waiting.order.instrument.clone(),
                entry_part: self
                    .position(waiting.order.leg)
                    .filter(|_| !waiting.opens)
                    .and_then(|position| position.entry.spread_slippage),
            });
        } else {
            self.add_slippage(fill.spread_slippage);
        }
        if waiting.opens {
            self.cycle.opened(&fill);
            self.open.push(Position {
                leg: waiting.order.leg,
                instrument: waiting.order.instrument.clone(),
                side: waiting.order.side,
                lots: waiting.order.lots,
                lot: waiting.order.lot,
                quantity: waiting.order.quantity(),
                entry: fill.clone(),
                re_entry_count: waiting.order.re_entry_count,
                vix_entry: waiting.order.vix,
                last_ltp: None,
                mae: 0,
                mfe: 0,
            });
        } else if let Some(index) = self
            .open
            .iter()
            .position(|position| position.leg == waiting.order.leg)
        {
            self.book_entry(index, kind);
            let position = self.open.remove(index);
            let trade = trade_row(
                &self.underlying,
                &position,
                Some(&fill),
                waiting.order.reason,
                self.next_trade,
            );
            self.next_trade += 1;
            self.book_trade(trade);
        }
        self.fills.push(fill);
    }

    pub(super) fn book_charge(
        &mut self,
        (exchange, kind): (Exchange, InstrumentKind),
        charged: Option<&Charged>,
        unknown: &'static str,
    ) {
        if let Some(charged) = charged {
            self.charges.add(exchange, kind, charged);
            self.totals
                .unknown_charges
                .extend(charged.unknown.iter().copied());
            self.totals.unverified_rates |= charged.unverified;
            self.totals.charge_rows.extend(charged.rows.iter().copied());
            self.totals.brokerage_rows.extend(charged.brokerage_row);
        } else {
            self.charges.add_unknown(exchange, kind);
            self.totals.unknown_charges.insert(unknown);
        }
    }

    pub(super) fn book_trade(&mut self, trade: Trade) {
        self.totals.trades += 1;
        self.totals.gross_pnl = self
            .totals
            .gross_pnl
            .zip(trade.gross_pnl)
            .and_then(|(sum, part)| sum.checked_add(part));
        self.realised = self
            .realised
            .zip(trade.gross_pnl)
            .and_then(|(sum, part)| sum.checked_add(part));
        self.trades.push(trade);
    }
}
