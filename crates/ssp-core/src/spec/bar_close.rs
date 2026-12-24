use crate::archive::chain::assembly::{ChainIdentity, DayAssembly};
use crate::archive::chain::columns::{Column, PriceField, QuantityField, Side};
use crate::archive::chain::day::DayColumns;
use crate::view::{Holds, Snapshot, View};
use std::sync::Arc;

const MILLIS: u64 = 1_000;
const SIDES: [Side; 2] = [Side::Call, Side::Put];
const PRICES: [Column; 3] = [
    Column::Price(PriceField::Ltp),
    Column::Price(PriceField::Bid),
    Column::Price(PriceField::Ask),
];
const OI: Column = Column::Quantity(QuantityField::Oi);

fn volume_of(frame: &Snapshot<'_>, side: Side, strike: i64) -> Option<u64> {
    let position = frame.position_of(strike)?;
    frame.held_quantity(side, QuantityField::Volume, position)
}

fn close_of(
    window: &[Snapshot<'_>],
    start: Option<&Snapshot<'_>>,
    side: Side,
    strike: i64,
) -> Option<i64> {
    let (base, later) = match start {
        Some(start) => (start, window),
        None => window.split_first()?,
    };
    let before = volume_of(base, side, strike)?;
    later.iter().rev().find_map(|frame| {
        let position = frame.position_of(strike)?;
        let volume = frame.held_quantity(side, QuantityField::Volume, position)?;
        (volume > before)
            .then(|| frame.price(side, PriceField::Ltp, position))
            .flatten()
    })
}

pub fn bar_close<D: Holds>(
    view: &View<D>,
    end: u64,
    seconds: u64,
) -> Option<View<Arc<DayColumns>>> {
    let start = end.checked_sub(seconds)?;
    let window: Vec<Snapshot<'_>> = view.captured_in(start + 1, end + 1).collect();
    let last = *window.last()?;
    let opening = view.at(start);
    let holds_oi = last.columns().holds(OI);
    let held_oi = holds_oi.then_some(OI);
    let columns: Vec<Column> = PRICES.into_iter().chain(held_oi).collect();
    let identity = ChainIdentity {
        underlying: last.underlying(),
        date: last.date(),
        expiry_date: last.expiry_date(),
        axis_untrusted: last.columns().axis_untrusted(),
        duplicates: 0,
        refused_frames: 0,
    };
    let axis = last.strikes().to_vec();
    let stamp = std::iter::once((end * MILLIS, 0));
    let mut assembly = DayAssembly::new(identity, &columns, stamp, &[&axis]);
    assembly.allocate();
    assembly.set_spot(0, window.iter().rev().find_map(|frame| frame.spot()));
    for side in SIDES {
        for (position, strike) in axis.iter().enumerate() {
            let close = close_of(&window, opening.as_ref(), side, *strike);
            assembly.set_price(0, side, PriceField::Ltp, position, close);
            if holds_oi {
                let oi = last.quantity(side, QuantityField::Oi, position);
                assembly.set_quantity(0, side, QuantityField::Oi, position, oi);
            }
        }
    }
    let day = assembly.finish().of_underlying_kind(last.underlying_kind());
    let mut closed = View::new(Arc::new(day));
    closed.advance(end);
    Some(closed)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/bar_close.rs"]
mod tests;
