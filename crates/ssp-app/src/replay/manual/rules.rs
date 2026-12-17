use super::market::DayMarket;
use super::{Manual, Viewed};
use crate::replay::book::Contract;
use crate::replay::refusal::Refusal;
use crate::replay::rules::RuleSet;
use serde_json::Value;
use ssp_core::spec::leg_rules::{RuledLeg, read_leg_rules};
use ssp_core::view::{Holds, View};

impl Manual {
    pub fn advance_rules<D: Holds>(&mut self, viewed: Viewed<'_, D>, frames: &[u64], second: u64) {
        let (view, quotes) = viewed;
        let market = DayMarket {
            rows: &self.rows,
            view,
            quotes,
        };
        self.rules.advance(&mut self.book, &market, frames, second);
    }

    pub(super) fn rebuild_rules<D: Holds>(
        &mut self,
        viewed: Viewed<'_, D>,
        frames: &[u64],
        second: u64,
    ) {
        if self.rules.ahead_of(second) || self.book.rule_made_after(second) {
            self.book.drop_rule_made();
            self.rules.reset();
        }
        self.advance_rules(viewed, frames, second);
    }

    pub(super) fn set_rules<D: Holds>(
        &mut self,
        view: &View<D>,
        second: u64,
        leg: u16,
        asked: Option<Value>,
    ) -> Result<Value, Refusal> {
        let held = self
            .book
            .leg(leg)
            .filter(|held| held.entry_second <= second);
        let held = held.ok_or(Refusal::NoLeg { leg, second })?;
        if let Some(made_by) = held.made_by {
            return Err(Refusal::MadeByRules {
                leg,
                root: made_by.root,
            });
        }
        let option = matches!(held.instrument.contract, Contract::Option { .. });
        let set = match asked {
            None => None,
            Some(text) => {
                let ruled = RuledLeg { option };
                let rules = read_leg_rules(&text.to_string(), ruled).map_err(Refusal::Rules)?;
                Some(RuleSet { rules, text })
            }
        };
        self.rules.set(leg, second, set);
        Ok(self.view(view, second))
    }

    pub(super) fn rules_on<D: Holds>(&self, book: &mut Value, view: &View<D>, second: u64) {
        let market = DayMarket {
            rows: &self.rows,
            view,
            quotes: None,
        };
        let Some(legs) = book["legs"].as_array_mut() else {
            return;
        };
        for shown in legs {
            let Some(id) = shown["id"].as_u64().and_then(|id| u16::try_from(id).ok()) else {
                continue;
            };
            let Some(leg) = self.book.leg(id) else {
                continue;
            };
            let root = leg.made_by.is_none();
            shown["risk"] = match root {
                true => self.rules.risk_view(id, second),
                false => Value::Null,
            };
            shown["rules"] = match root {
                true => self.rules.state_view(leg, second, &market),
                false => Value::Null,
            };
            shown["readings"] = self.rules.readings_view(leg, second);
        }
    }
}
