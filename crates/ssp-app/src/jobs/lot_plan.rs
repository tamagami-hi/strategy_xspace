use crate::jobs::lot_master::Master;
use ssp_core::tables::{InstrumentKind, LotSizeRow, lot_size_in_force};
use std::collections::HashMap;
use time::Date;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Add {
        underlying: String,
        kind: InstrumentKind,
        lot_size: i32,
        first_expiry: Date,
    },
    Correct {
        id: i64,
        lot_size: i32,
        was: i32,
    },
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub changes: Vec<Change>,
    pub unchanged: usize,
}

type Held = HashMap<(InstrumentKind, String), Vec<LotSizeRow>>;

impl Plan {
    fn step(
        &mut self,
        held: &mut Held,
        kind: InstrumentKind,
        underlying: &str,
        lot_size: i32,
        on: Date,
    ) {
        let rows = held.entry((kind, underlying.to_string())).or_default();
        let found = lot_size_in_force(rows, underlying, kind, on);
        match found.map(|row| (row.id, row.lot_size, row.first_expiry)) {
            Some((_, lot, _)) if lot == lot_size => self.unchanged += 1,
            Some((id, was, first_expiry)) if first_expiry == on => {
                self.changes.push(Change::Correct { id, lot_size, was });
                rows.iter_mut()
                    .filter(|row| row.first_expiry == on)
                    .for_each(|row| row.lot_size = lot_size);
            }
            _ => {
                self.changes.push(Change::Add {
                    underlying: underlying.to_string(),
                    kind,
                    lot_size,
                    first_expiry: on,
                });
                rows.push(LotSizeRow {
                    id: 0,
                    underlying: underlying.to_string(),
                    instrument_kind: kind,
                    lot_size,
                    first_expiry: on,
                    verified: true,
                });
            }
        }
    }
}

pub fn planned(rows: &[LotSizeRow], master: &Master, file_date: Date) -> Plan {
    let mut held = Held::new();
    for row in rows {
        let key = (row.instrument_kind, row.underlying.clone());
        held.entry(key).or_default().push(row.clone());
    }
    let mut plan = Plan::default();
    for (contract, lot) in &master.contracts {
        let (kind, underlying) = (contract.kind, &contract.underlying);
        plan.step(&mut held, kind, underlying, *lot, contract.expiry);
    }
    for (stock, lot) in &master.equities {
        plan.step(&mut held, InstrumentKind::Equity, stock, *lot, file_date);
    }
    plan
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/jobs/lot_plan.rs"]
mod tests;
