use super::{Exit, ExitReason, Leg, MadeBy, ManualBook, NotPlaced, Order};

impl ManualBook {
    pub fn leg(&self, id: u16) -> Option<&Leg> {
        self.legs.iter().find(|leg| leg.id == id)
    }

    pub fn rule_exit(
        &mut self,
        id: u16,
        second: u64,
        price: i64,
        reason: ExitReason,
    ) -> Option<i64> {
        let leg = self.legs.iter_mut().find(|leg| leg.id == id)?;
        let held = leg.exits.iter().filter(|exit| exit.second <= second);
        let open = leg.lots - held.map(|exit| exit.lots).sum::<i64>();
        let lots = open.min(leg.open_lots());
        if lots <= 0 {
            return None;
        }
        leg.exits.push(Exit {
            second,
            lots,
            price_paise: price,
            reason,
        });
        Some(lots)
    }

    pub fn rule_entry(
        &mut self,
        order: &Order,
        second: u64,
        price: i64,
        made_by: MadeBy,
        reuse: Option<u16>,
    ) -> Result<u16, NotPlaced> {
        let id = match reuse {
            Some(id) => id,
            None => self.next_id().ok_or(NotPlaced::Full)?,
        };
        self.issued = self.issued.max(id);
        self.legs.push(Leg {
            id,
            instrument: order.instrument,
            key: order.key,
            side: order.side,
            lots: order.lots,
            lot: order.lot,
            entry_paise: price,
            entry_second: second,
            exits: Vec::new(),
            made_by: Some(made_by),
        });
        Ok(id)
    }

    pub fn rule_made_after(&self, second: u64) -> bool {
        self.legs.iter().any(|leg| {
            let entered = leg.made_by.is_some() && leg.entry_second > second;
            let exited = leg
                .exits
                .iter()
                .any(|exit| exit.reason != ExitReason::Manual && exit.second > second);
            entered || exited
        })
    }

    pub fn drop_rule_made(&mut self) {
        self.legs.retain(|leg| leg.made_by.is_none());
        for leg in &mut self.legs {
            leg.exits.retain(|exit| exit.reason == ExitReason::Manual);
        }
    }
}
