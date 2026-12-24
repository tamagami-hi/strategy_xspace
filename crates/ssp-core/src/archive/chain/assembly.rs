use crate::archive::chain::columns::{Column, PriceField, QuantityField, Side};
use crate::archive::chain::day::{
    AxisRow, DayColumns, FrameRow, Layout, price_slot, quantity_slot,
};
use crate::archive::layout::Underlying;
use crate::exchange::UnderlyingKind;
use std::mem::size_of;
use std::ops::Range;
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainIdentity {
    pub underlying: Underlying,
    pub date: Date,
    pub expiry_date: Date,
    pub axis_untrusted: bool,
    pub duplicates: u64,
    pub refused_frames: u64,
}

#[derive(Debug)]
pub struct DayAssembly {
    day: DayColumns,
}

impl DayAssembly {
    pub fn new(
        identity: ChainIdentity,
        columns: &[Column],
        frames: impl Iterator<Item = (u64, u32)>,
        axes: &[&[i64]],
    ) -> Self {
        let mut layout = Layout::of(columns);
        let (mut axis_rows, mut strikes) = (Vec::with_capacity(axes.len()), Vec::new());
        for axis in axes {
            axis_rows.push(AxisRow {
                first_strike: strikes.len() as u32,
                width: axis.len() as u32,
            });
            strikes.extend_from_slice(axis);
        }
        let mut rows = Vec::new();
        for (timestamp_ms, axis) in frames {
            rows.push(FrameRow {
                timestamp_ms,
                spot: 0,
                vix: 0,
                axis,
                first_cell: layout.cells as u32,
            });
            layout.cells += axes[axis as usize].len();
        }
        rows.shrink_to_fit();
        strikes.shrink_to_fit();
        Self {
            day: DayColumns {
                underlying: identity.underlying,
                kind: UnderlyingKind::Index,
                date: identity.date,
                expiry_date: identity.expiry_date,
                axis_untrusted: identity.axis_untrusted,
                duplicates: identity.duplicates,
                refused_frames: identity.refused_frames,
                layout,
                frames: rows,
                axes: axis_rows,
                strikes,
                prices: Vec::new(),
                quantities: Vec::new(),
                wide_prices: Vec::new(),
                wide_quantities: Vec::new(),
            },
        }
    }

    pub fn heap_bytes(&self) -> usize {
        let layout = &self.day.layout;
        self.day.heap_bytes()
            + layout.cells
                * (layout.price_columns * size_of::<i32>()
                    + layout.quantity_columns * size_of::<u32>())
    }

    pub fn allocate(&mut self) {
        let layout = self.day.layout;
        self.day.prices = vec![0; layout.price_columns * layout.cells];
        self.day.quantities = vec![0; layout.quantity_columns * layout.cells];
    }

    pub fn set_spot(&mut self, frame: usize, spot: Option<i64>) {
        self.day.frames[frame].spot = spot.unwrap_or(0);
    }

    pub fn set_vix(&mut self, frame: usize, vix: Option<i64>) {
        self.day.frames[frame].vix = vix.unwrap_or(0);
    }

    pub fn set_price(
        &mut self,
        frame: usize,
        side: Side,
        field: PriceField,
        position: usize,
        value: Option<i64>,
    ) {
        self.fill_prices((field, side, position), frame..frame + 1, |_| value);
    }

    pub fn set_quantity(
        &mut self,
        frame: usize,
        side: Side,
        field: QuantityField,
        position: usize,
        value: u64,
    ) {
        self.fill_quantities((field, side, position), frame..frame + 1, |_| value);
    }

    pub fn fill_prices(
        &mut self,
        (field, side, position): (PriceField, Side, usize),
        frames: Range<usize>,
        mut value: impl FnMut(usize) -> Option<i64>,
    ) {
        let column = self.day.layout.price_slots[price_slot(field, side)]
            .expect("the assembly holds the price column it is given");
        for frame in frames {
            let at = self.day.cell(usize::from(column), frame, position);
            self.day.put_price(at, value(frame).unwrap_or(0));
        }
    }

    pub fn fill_quantities(
        &mut self,
        (field, side, position): (QuantityField, Side, usize),
        frames: Range<usize>,
        mut value: impl FnMut(usize) -> u64,
    ) {
        let column = self.day.layout.quantity_slots[quantity_slot(field, side)]
            .expect("the assembly holds the quantity column it is given");
        for frame in frames {
            let at = self.day.cell(usize::from(column), frame, position);
            self.day.put_quantity(at, value(frame));
        }
    }

    pub fn finish(mut self) -> DayColumns {
        self.day.settle_wide();
        self.day
    }
}
