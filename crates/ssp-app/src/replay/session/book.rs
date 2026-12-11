use super::{Session, no_pnl};
use crate::replay::book::Contract;
use crate::replay::book_view::{closed_view, pnl_view, positions_view};
use crate::replay::manual::BookAsked;
use crate::replay::payoff::{HeldLeg, PayoffBook};
use crate::replay::refusal::Refusal;
use crate::replay::step_day::StepDay;
use serde_json::{Value, json};

pub(super) struct Figures {
    pub(super) positions: Value,
    pub(super) closed: Value,
    pub(super) pnl: Value,
    pub(super) book: Value,
}

impl<D: StepDay> Session<'_, D> {
    pub(in crate::replay) fn book(&mut self, asked: BookAsked) -> Result<Value, Refusal> {
        let second = self.replay.second();
        let manual = self.manual.as_mut().ok_or(Refusal::StrategyAttached)?;
        manual.serve(self.replay.view(), second, asked)
    }

    pub(in crate::replay) fn payoff_book(&self, second: u64) -> Result<PayoffBook, Refusal> {
        let manual = self.manual.as_ref().ok_or(Refusal::StrategyAttached)?;
        let held = manual.book().legs().iter().map(|leg| HeldLeg {
            future: matches!(leg.instrument.contract, Contract::Future)
                .then(|| manual.future_price(&leg.instrument, second)),
            leg: leg.clone(),
        });
        let rows = manual.rows();
        Ok(PayoffBook {
            second,
            legs: held.collect(),
            underlying: rows.underlying.clone(),
            date: rows.date,
            exchange: rows.exchange,
            sessions: rows.sessions.clone(),
        })
    }

    pub(super) fn figures(&self) -> Figures {
        if let Some(stepper) = &self.stepper {
            return Figures {
                positions: stepper.positions(),
                closed: stepper.closed(),
                pnl: stepper.pnl(),
                book: Value::Null,
            };
        }
        let Some(manual) = &self.manual else {
            return Figures {
                positions: json!([]),
                closed: json!([]),
                pnl: no_pnl(),
                book: Value::Null,
            };
        };
        let (view, second) = (self.replay.view(), self.replay.second());
        let priced = |instrument: &_| manual.price(view, second, instrument);
        let book = manual.book();
        Figures {
            positions: positions_view(book, priced),
            closed: closed_view(book),
            pnl: pnl_view(book, priced),
            book: manual.view(view, second),
        }
    }
}
