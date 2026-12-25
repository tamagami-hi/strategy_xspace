use super::{ChargeStandIn, LotStandIn, NoLot, StandIns};
use crate::tables::{ChargeRow, InstrumentKind, LotSizeRow};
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

    pub fn used(&self, lots: &[LotSizeRow], charges: &[ChargeRow]) -> Self {
        let lot_dates = || lots.iter().map(|row| (row.id, row.first_expiry));
        let charge_dates = || charges.iter().map(|row| (row.id, row.effective_from));
        let mut used = self.clone();
        used.lot_sizes
            .retain(|lot| is_copied(lot_dates(), (lot.row, lot.from)));
        used.charges
            .retain(|charge| is_copied(charge_dates(), (charge.row, charge.from)));
        used.no_lot.retain(|gap| {
            let own = (gap.underlying.as_str(), gap.instrument_kind);
            !has_lot(lots, own, gap.from)
        });
        used
    }

    pub fn lot_rows(&self, rows: &[LotSizeRow]) -> Vec<LotSizeRow> {
        let copies = self.lot_sizes.iter().filter_map(|lot| {
            let own = (lot.underlying.as_str(), lot.instrument_kind);
            let row = rows.iter().find(|row| row.id == lot.row)?;
            (!has_lot(rows, own, lot.from)).then(|| LotSizeRow {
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
            (!has_charge(rows, charge)).then(|| ChargeRow {
                effective_from: charge.from,
                ..row.clone()
            })
        });
        rows.iter().cloned().chain(copies).collect()
    }
}

fn is_copied(rows: impl Iterator<Item = (i64, Date)>, (id, from): (i64, Date)) -> bool {
    let own: Vec<Date> = rows
        .filter(|(row, _)| *row == id)
        .map(|(_, date)| date)
        .collect();
    own.len() > 1 && own.contains(&from)
}

fn has_lot(rows: &[LotSizeRow], (name, kind): (&str, InstrumentKind), expiry: Date) -> bool {
    rows.iter().any(|row| {
        let own = row.underlying == name && row.instrument_kind == kind;
        own && row.first_expiry <= expiry
    })
}

fn has_charge(rows: &[ChargeRow], charge: &ChargeStandIn) -> bool {
    rows.iter()
        .any(|row| charge.is_of(row) && row.effective_from <= charge.from)
}
