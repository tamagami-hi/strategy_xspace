use super::contracts::{Found, selected};
use super::document::OneAtATime;
use super::levels::side_of;
use super::strategy::{EntrySeconds, Moment, Strategy};
use super::strike::Unresolved;
use crate::results::fills::FillReason;
use crate::sim::book::Sim;
use crate::sim::quote::Quotes;
use crate::view::{Holds, View};
use serde_json::{Value, json};

const PICK: &str = "one_at_a_time_pick";

type Candidate = (usize, Result<(Found, i64), Unresolved>);

fn flat(sim: &Sim<'_>, legs: usize) -> bool {
    sim.positions().is_empty() && (0..legs).all(|leg| !sim.has_pending(leg as u16))
}

fn richest(candidates: &[Candidate]) -> Option<usize> {
    let priced = candidates
        .iter()
        .filter_map(|(index, priced)| Some((*index, priced.as_ref().ok()?.1)));
    priced
        .fold(
            None,
            |best: Option<(usize, i64)>, (index, price)| match best {
                Some((_, top)) if top >= price => best,
                _ => Some((index, price)),
            },
        )
        .map(|(index, _)| index)
}

impl Strategy<'_> {
    pub(super) fn one_at_a_time<D: Holds>(
        &mut self,
        view: &View<D>,
        sim: &mut Sim<'_>,
        now: Moment,
        rule: &OneAtATime,
    ) {
        let t = now.second;
        let (from, until) = match self.entry {
            EntrySeconds::At(at) => (at, None),
            EntrySeconds::Between(start, end) => (start, Some(end)),
        };
        if t < from {
            return;
        }
        self.started = true;
        let opens = self.opens_today(sim);
        if opens == 0 && until.is_some_and(|end| t > end) {
            self.missed();
            self.close_all();
            return;
        }
        let most = rule.max_entries.literal().map_or(0, |most| most as usize);
        if opens >= most || self.late(now) || !flat(sim, self.legs.len()) {
            return;
        }
        let candidates = self.candidates(view, t);
        let Some(chosen) = richest(&candidates) else {
            return;
        };
        let detail = self.pick_detail(&candidates, chosen);
        let found = candidates
            .into_iter()
            .find_map(|(index, priced)| (index == chosen).then_some(priced).and_then(Result::ok));
        let Some((found, _)) = found else {
            return;
        };
        self.open_pick(view, sim, now, (chosen, found), opens == 0, detail);
    }

    fn open_pick<D: Holds>(
        &mut self,
        view: &View<D>,
        sim: &mut Sim<'_>,
        now: Moment,
        (index, found): (usize, Found),
        first: bool,
        detail: Value,
    ) {
        let reason = if first {
            FillReason::Entry
        } else {
            FillReason::ReEntry
        };
        self.adopt(index, found, now.second);
        if !first {
            self.legs[index].reentries += 1;
        }
        let action = self.rules.document.legs[index].action;
        if self.open(view, sim, now, index, reason, action) {
            self.event(now.second, PICK, Some(index), detail);
        } else if !first {
            self.legs[index].reentries -= 1;
        }
    }

    fn opens_today(&self, sim: &Sim<'_>) -> usize {
        let today = self.rules.date;
        let fills = sim.fills().iter();
        fills
            .filter(|fill| fill.opens && fill.date == today)
            .count()
    }

    fn candidates<D: Holds>(&mut self, view: &View<D>, t: u64) -> Vec<Candidate> {
        let document = self.rules.document;
        let every: Vec<usize> = (0..document.legs.len()).collect();
        let price = document.selection_price;
        let tried = self.try_legs(view, t, &every);
        let priced = |index: usize, found: Found| {
            let leg = &document.legs[index];
            let paid = self.bar_price(leg, &found.0).unwrap_or_else(|| {
                let quote = Quotes::held_at(view, &found.0, t, side_of(leg.action));
                quote.and_then(|quote| selected(&quote, price))
            });
            Ok((found, paid.ok_or(Unresolved::NoPrice)?))
        };
        tried
            .into_iter()
            .map(|(index, found)| (index, found.and_then(|found| priced(index, found))))
            .collect()
    }

    fn pick_detail(&self, candidates: &[Candidate], chosen: usize) -> Value {
        let legs = &self.rules.document.legs;
        let named: Vec<Value> = candidates
            .iter()
            .map(|(index, priced)| match priced {
                Ok(((contract, ..), price)) => {
                    let key = contract.key;
                    let strike = key.kind().is_option().then(|| key.strike_paise());
                    json!({ "leg": legs[*index].id, "strike_paise": strike, "price_paise": price })
                }
                Err(why) => json!({ "leg": legs[*index].id, "reason": why.name() }),
            })
            .collect();
        json!({ "leg": legs[chosen].id, "candidates": named })
    }
}
