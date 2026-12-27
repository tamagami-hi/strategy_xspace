use super::{Session, no_pnl};
use crate::replay::book_view::{closed_view, pnl_view, positions_view};
use crate::replay::manual::BookAsked;
use crate::replay::payoff::PayoffBook;
use crate::replay::refusal::Refusal;
use crate::replay::step_day::StepDay;
use serde_json::{Value, json};
use ssp_core::view::View;

pub(super) struct Figures {
    pub(super) positions: Value,
    pub(super) closed: Value,
    pub(super) pnl: Value,
    pub(super) book: Value,
}

impl<D: StepDay> Session<'_, D> {
    pub(in crate::replay) fn book(&mut self, asked: BookAsked) -> Result<Value, Refusal> {
        let asked = match asked {
            BookAsked::Rules { leg, rules, quotes } => {
                if let (None, Some(quotes)) = (&self.quotes, quotes) {
                    self.quotes = Some(View::new(quotes));
                }
                BookAsked::Rules {
                    leg,
                    rules,
                    quotes: None,
                }
            }
            other => other,
        };
        let orders = matches!(asked, BookAsked::Place(_) | BookAsked::Import(_));
        if orders && self.what_if.is_drawing() {
            return Err(Refusal::WhatIfAttached);
        }
        let second = self.replay.second();
        self.quotes_at(second);
        let manual = self.manual.as_mut().ok_or(Refusal::StrategyAttached)?;
        let viewed = (self.replay.view(), self.quotes.as_ref());
        manual.serve(viewed, &self.seconds, second, asked)
    }

    pub(super) fn advance_book(&mut self) {
        let second = self.replay.second();
        self.quotes_at(second);
        if let Some(manual) = self.manual.as_mut() {
            let viewed = (self.replay.view(), self.quotes.as_ref());
            manual.advance_rules(viewed, &self.seconds, second);
        }
    }

    pub(in crate::replay) fn payoff_book(&self, second: u64) -> Result<PayoffBook, Refusal> {
        let manual = self.manual.as_ref().ok_or(Refusal::StrategyAttached)?;
        let rows = manual.rows();
        Ok(PayoffBook {
            second,
            legs: manual.held_legs(self.replay.second(), second),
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
        let book = manual.book_at(second);
        let mut pnl = pnl_view(&book, priced);
        if let Some(charges) = manual.charges_at(second) {
            pnl["charges_paise"] = json!(charges.paise);
        }
        Figures {
            positions: positions_view(&book, priced),
            closed: closed_view(&book),
            pnl,
            book: manual.view(view, second),
        }
    }
}
