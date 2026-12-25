use super::{StandIns, bare_lots, stood_in_charges};
use crate::exchange::Exchange;
use crate::splits::StockSplit;
use crate::tables::{ChargeRow, InstrumentKind, LotSizeRow};
use std::collections::BTreeSet;
use time::Date;

#[derive(Debug, Clone, Copy)]
pub struct OnADay<'a> {
    pub underlying: &'a str,
    pub exchange: Exchange,
    pub date: Date,
    pub lot_sizes: &'a [LotSizeRow],
    pub charges: &'a [ChargeRow],
    pub splits: &'a [StockSplit],
}

impl OnADay<'_> {
    pub fn stand_ins(
        &self,
        contracts: &[(InstrumentKind, Date)],
        charged: &[InstrumentKind],
    ) -> StandIns {
        let own = self.splits.iter();
        let own = own.filter(|split| split.symbol == self.underlying);
        let splits: Vec<StockSplit> = own.cloned().collect();
        let mut found = StandIns::default();
        let kinds: BTreeSet<InstrumentKind> = contracts.iter().map(|(kind, _)| *kind).collect();
        for kind in kinds {
            let expiries = contracts.iter().filter(|(own, _)| *own == kind);
            let expiries = expiries.map(|(_, expiry)| *expiry);
            let bare = bare_lots(self.lot_sizes, self.underlying, kind, expiries);
            if let Ok(Some(bare)) = bare {
                let (lot_sizes, no_lot) = bare.stood_in(&splits);
                found.lot_sizes.extend(lot_sizes);
                found.no_lot.extend(no_lot);
            }
        }
        for kind in charged {
            let traded = (self.exchange, *kind);
            let day = std::iter::once(self.date);
            let (stood, _) = stood_in_charges(self.charges, traded, self.date, day);
            found.charges.extend(stood);
        }
        found
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/stand_ins/day.rs"]
mod tests;
