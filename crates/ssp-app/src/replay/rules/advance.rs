use super::chain::{Chain, Phase};
use super::events::RuleEvent;
use super::market::RuleMarket;
use super::{Act, Pending, Rules};
use crate::replay::book::{ExitReason, MadeBy, ManualBook, Order};
use ssp_core::results::fills::Side;

impl Rules {
    pub fn advance(
        &mut self,
        book: &mut ManualBook,
        market: &dyn RuleMarket,
        frames: &[u64],
        to: u64,
    ) {
        let through = self.through;
        let first =
            frames.partition_point(|second| through.is_some_and(|through| *second <= through));
        let last = frames.partition_point(|second| *second <= to);
        if self.has_rules() {
            for second in frames[first..last.max(first)].iter().copied() {
                self.run_pending(book, market, second, true);
                self.judge_frame(book, market, second);
            }
            self.run_pending(book, market, to, false);
        }
        self.through = Some(through.map_or(to, |through| through.max(to)));
    }

    fn judge_frame(&mut self, book: &ManualBook, market: &dyn RuleMarket, second: u64) {
        let roots: Vec<u16> = self.versions.keys().copied().collect();
        for root in roots {
            let Some((index, set)) = self.judging(root, second) else {
                continue;
            };
            let set = set.clone();
            let placed = book.leg(root).is_some_and(|leg| leg.entry_second < second);
            if !placed {
                continue;
            }
            let chain = self.chains.entry(root).or_insert_with(|| Chain::new(root));
            if let Some(pending) = chain.judge(book, (index, &set), market, second) {
                self.pending.push(pending);
            }
        }
    }

    fn run_pending(
        &mut self,
        book: &mut ManualBook,
        market: &dyn RuleMarket,
        upto: u64,
        is_frame: bool,
    ) {
        loop {
            self.pending
                .sort_by_key(|pending| (pending.at, pending.root));
            let due = self.pending.iter().position(|pending| {
                pending.at <= upto && (is_frame || pending.awaits_under.is_none())
            });
            let Some(at) = due else {
                return;
            };
            let pending = self.pending.remove(at);
            let at = match pending.awaits_under {
                Some(_) => upto,
                None => pending.at,
            };
            self.execute(book, market, Pending { at, ..pending });
        }
    }

    fn execute(&mut self, book: &mut ManualBook, market: &dyn RuleMarket, pending: Pending) {
        match pending.act {
            Act::Exit { leg, reason } => self.exit(book, market, pending, leg, reason),
            Act::Enter { side } => self.enter(book, market, pending, side),
        }
    }

    fn exit(
        &mut self,
        book: &mut ManualBook,
        market: &dyn RuleMarket,
        pending: Pending,
        leg: u16,
        reason: ExitReason,
    ) {
        let reentry = self
            .in_force(pending.root, pending.at)
            .and_then(|set| set.rules.reentry.clone());
        let under = self
            .judging(pending.root, pending.at)
            .map(|(index, _)| index);
        let Some(chain) = self.chains.get_mut(&pending.root) else {
            return;
        };
        if pending
            .awaits_under
            .is_some_and(|decided| under != Some(decided))
        {
            chain.phase = Phase::Holding(leg);
            return;
        }
        let Some(instrument) = book.leg(leg).map(|held| held.instrument) else {
            chain.phase = Phase::Done;
            return;
        };
        let price = match market.fill(&instrument, pending.at) {
            Ok(price) => price,
            Err(_) if pending.awaits_under.is_some() => {
                let at = pending.at + 1;
                self.pending.push(Pending { at, ..pending });
                return;
            }
            Err(refusal) => {
                let event = RuleEvent::Refused {
                    second: pending.at,
                    code: refusal.code(),
                    words: refusal.words(),
                };
                chain.refused(event, Phase::Holding(leg));
                return;
            }
        };
        if book.rule_exit(leg, pending.at, price, reason).is_none() {
            chain.phase = Phase::Done;
            return;
        }
        let event = RuleEvent::Exit {
            second: pending.at,
            leg,
            reason,
            price_paise: price,
        };
        let Some(root) = book.leg(pending.root).cloned() else {
            chain.phase = Phase::Done;
            return;
        };
        if let Some(next) = chain.exited(&root, event, reentry.as_ref()) {
            self.pending.push(next);
        }
    }

    fn enter(
        &mut self,
        book: &mut ManualBook,
        market: &dyn RuleMarket,
        pending: Pending,
        side: Side,
    ) {
        let Some(root) = book.leg(pending.root).cloned() else {
            return;
        };
        let Some(chain) = self.chains.get_mut(&pending.root) else {
            return;
        };
        let made_by = MadeBy {
            root: pending.root,
            reentry: chain.reentries + 1,
        };
        let order = Order {
            instrument: root.instrument,
            key: root.key,
            side,
            lots: root.lots,
            lot: root.lot,
        };
        let reuse = self.ids.get(&(made_by.root, made_by.reentry)).copied();
        let placed = market.fill(&root.instrument, pending.at).and_then(|price| {
            let id = book.rule_entry(&order, pending.at, price, made_by, reuse);
            id.map(|id| (id, price))
                .map_err(|_| crate::replay::refusal::Refusal::BookFull)
        });
        match placed {
            Ok((leg, price_paise)) => {
                self.ids.insert((made_by.root, made_by.reentry), leg);
                chain.entered(RuleEvent::Reentry {
                    second: pending.at,
                    leg,
                    price_paise,
                    side,
                });
            }
            Err(refusal) => {
                let event = RuleEvent::Refused {
                    second: pending.at,
                    code: refusal.code(),
                    words: format!("the re-entry was refused: {}", refusal.words()),
                };
                chain.refused(event, Phase::Done);
            }
        }
    }
}
