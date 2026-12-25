use super::{ChargeStandIn, LotStandIn, NoLot, StandIns};
use crate::tables::{ChargeRow, LotSizeRow};
use time::Date;

fn joined<T>(held: &mut Vec<T>, others: Vec<T>, meets: impl Fn(&mut T, &T) -> bool) {
    for other in others {
        if !held.iter_mut().any(|one| meets(one, &other)) {
            held.push(other);
        }
    }
}

fn spread((from, to): (&mut Date, &mut Date), other: (Date, Date)) -> bool {
    (*from, *to) = ((*from).min(other.0), (*to).max(other.1));
    true
}

fn same_lot(one: &mut LotStandIn, other: &LotStandIn) -> bool {
    let events = |lot: &LotStandIn| (lot.before.clone(), lot.proposed.clone());
    let named = |lot: &LotStandIn| (lot.row, lot.instrument_kind, events(lot));
    named(one) == named(other) && spread((&mut one.from, &mut one.to), (other.from, other.to))
}

fn same_gap(one: &mut NoLot, other: &NoLot) -> bool {
    let named = |gap: &NoLot| (gap.instrument_kind, gap.before.clone());
    named(one) == named(other) && spread((&mut one.from, &mut one.to), (other.from, other.to))
}

fn same_charge(one: &mut ChargeStandIn, other: &ChargeStandIn) -> bool {
    one.row == other.row && spread((&mut one.from, &mut one.to), (other.from, other.to))
}

impl StandIns {
    pub fn join(&mut self, other: Self) {
        joined(&mut self.lot_sizes, other.lot_sizes, same_lot);
        joined(&mut self.charges, other.charges, same_charge);
        joined(&mut self.no_lot, other.no_lot, same_gap);
    }

    pub fn lot_rows(&self, rows: &[LotSizeRow]) -> Vec<LotSizeRow> {
        let copies = self.lot_sizes.iter().filter_map(|lot| {
            let row = rows.iter().find(|row| row.id == lot.row)?;
            Some(LotSizeRow {
                lot_size: lot.lot_size,
                first_expiry: lot.from,
                ..row.clone()
            })
        });
        rows.iter().cloned().chain(copies).collect()
    }

    pub fn charge_rows(&self, rows: &[ChargeRow]) -> Vec<ChargeRow> {
        let copies = self.charges.iter().filter_map(|charge| {
            let row = rows.iter().find(|row| row.id == charge.row)?;
            Some(ChargeRow {
                effective_from: charge.from,
                ..row.clone()
            })
        });
        rows.iter().cloned().chain(copies).collect()
    }
}
