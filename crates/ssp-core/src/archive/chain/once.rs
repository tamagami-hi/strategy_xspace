use crate::archive::chain::axes::{DayAxes, scan_segment_axes_with};
use crate::archive::chain::blocks::Blocks;
use crate::archive::chain::columns::Column;
use crate::archive::chain::day::{
    DayColumns, Layout, WIDE_PRICE, WIDE_QUANTITY, narrow_price, narrow_quantity,
};
use crate::archive::chain::frame::ChainFrame;
use crate::archive::chain::header::ChainHeader;
use crate::archive::chain::plan::{DayPlan, Raw, each_cell, plan_day, plan_of};
use crate::archive::chain::scan::assemble_day;
use crate::archive::error::DayError;
use crate::archive::layout::ChainDayFiles;
use crate::archive::segment::FrameEntry;
use std::mem::size_of;

#[derive(Debug)]
pub enum ReadDay {
    Built {
        day: Box<DayColumns>,
        planned: usize,
    },
    Planned(Box<DayPlan>),
}

impl ReadDay {
    pub fn heap_bytes(&self) -> usize {
        match self {
            Self::Built { planned, .. } => *planned,
            Self::Planned(plan) => plan.heap_bytes(),
        }
    }

    pub fn build(self) -> Result<DayColumns, DayError> {
        match self {
            Self::Built { day, .. } => Ok(*day),
            Self::Planned(plan) => plan.build(),
        }
    }
}

pub fn open_day(
    files: ChainDayFiles,
    columns: &[Column],
    budget: usize,
) -> Result<ReadDay, DayError> {
    let [file] = files.segments.as_slice() else {
        return Ok(ReadDay::Planned(Box::new(plan_day(files, columns)?)));
    };
    let (underlying, date) = (files.underlying, files.date);
    let mut projection = Projection::new(Layout::of(columns), budget);
    let (scan, axes) =
        scan_segment_axes_with(file, underlying, date, &mut |entry, payload, header| {
            projection.record(entry, payload, header)
        });
    let axes = DayAxes::of(assemble_day(underlying, date, vec![scan]), vec![axes]);
    let plan = plan_of(files, axes, columns)?;
    let planned = plan.heap_bytes();
    Ok(match projection.kept {
        Some(cells) if planned <= budget => ReadDay::Built {
            day: Box::new(cells.into_day(plan.day)),
            planned,
        },
        _ => ReadDay::Planned(Box::new(plan)),
    })
}

#[derive(Debug)]
struct Projection {
    layout: Layout,
    room: usize,
    kept: Option<Cells>,
}

#[derive(Debug)]
struct Cells {
    count: usize,
    last_second: Option<u64>,
    marks: Vec<(i64, i64)>,
    prices: Blocks<i32>,
    quantities: Blocks<u32>,
    wide_prices: Vec<(usize, usize, i64)>,
    wide_quantities: Vec<(usize, usize, u64)>,
}

impl Projection {
    fn new(layout: Layout, budget: usize) -> Self {
        let per_cell =
            layout.price_columns * size_of::<i32>() + layout.quantity_columns * size_of::<u32>();
        let room = budget.checked_div(per_cell).unwrap_or(usize::MAX);
        let blocks = Blocks::with_room(layout.price_columns, room)
            .zip(Blocks::with_room(layout.quantity_columns, room));
        let kept = blocks.map(|(prices, quantities)| Cells {
            count: 0,
            last_second: None,
            marks: Vec::new(),
            prices,
            quantities,
            wide_prices: Vec::new(),
            wide_quantities: Vec::new(),
        });
        Self { layout, room, kept }
    }

    fn record(&mut self, entry: &FrameEntry, payload: &[u8], header: &ChainHeader) {
        let Some(cells) = &mut self.kept else {
            return;
        };
        let second = entry.timestamp_ms / 1000;
        let end = cells.count + entry.width;
        if cells.last_second.is_some_and(|last| second <= last) || end > self.room {
            self.kept = None;
            return;
        }
        let frame = ChainFrame::validated(payload, header, entry.width);
        cells.project(&self.layout, &frame, end);
        cells.last_second = Some(second);
    }
}

impl Cells {
    fn project(&mut self, layout: &Layout, frame: &ChainFrame<'_>, end: usize) {
        let first = self.count;
        self.marks
            .push((frame.spot().unwrap_or(0), frame.vix().unwrap_or(0)));
        self.prices.grow_to(end);
        self.quantities.grow_to(end);
        each_cell(layout, frame, |column, strike, raw| {
            let cell = first + strike;
            match raw {
                Raw::Price(raw) => {
                    let narrow = narrow_price(raw).unwrap_or_else(|| {
                        self.wide_prices.push((column, cell, raw));
                        WIDE_PRICE
                    });
                    self.prices.put(column, cell, narrow);
                }
                Raw::Quantity(raw) => {
                    let narrow = narrow_quantity(raw).unwrap_or_else(|| {
                        self.wide_quantities.push((column, cell, raw));
                        WIDE_QUANTITY
                    });
                    self.quantities.put(column, cell, narrow);
                }
            }
        });
        self.count = end;
    }

    fn into_day(self, mut day: DayColumns) -> DayColumns {
        let cells = self.count;
        for (row, (spot, vix)) in day.frames.iter_mut().zip(self.marks) {
            row.spot = spot;
            row.vix = vix;
        }
        day.prices = self.prices.into_columns(cells);
        day.quantities = self.quantities.into_columns(cells);
        for (column, cell, raw) in self.wide_prices {
            day.put_price(column * cells + cell, raw);
        }
        for (column, cell, raw) in self.wide_quantities {
            day.put_quantity(column * cells + cell, raw);
        }
        day.settle_wide();
        day
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/archive/chain/once.rs"]
mod tests;
