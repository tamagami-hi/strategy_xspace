use crate::archive::chain::columns::Column;
use crate::archive::error::DayError;
use crate::archive::layout::MatrixDayFiles;
use crate::archive::matrix::columns::LEGS;
use crate::archive::matrix::day::MatrixDay;
use crate::archive::matrix::frame::MatrixFrame;
use crate::archive::matrix::header::MatrixHeader;
use crate::archive::matrix::plan::{MatrixPlan, plan_matrix_day, plan_of, split_columns};
use crate::archive::matrix::scan::{day_scan_of, scan_matrix_segment_with};
use crate::archive::segment::FrameEntry;
use std::mem::size_of;

#[derive(Debug)]
pub enum ReadMatrix {
    Built { day: Box<MatrixDay>, planned: usize },
    Planned(Box<MatrixPlan>),
}

impl ReadMatrix {
    pub fn heap_bytes(&self) -> usize {
        match self {
            Self::Built { planned, .. } => *planned,
            Self::Planned(plan) => plan.heap_bytes(),
        }
    }

    pub fn build(self) -> Result<MatrixDay, DayError> {
        match self {
            Self::Built { day, .. } => Ok(*day),
            Self::Planned(plan) => plan.build(),
        }
    }
}

pub fn open_matrix_day(
    files: MatrixDayFiles,
    symbols: &[String],
    columns: &[Column],
    room: usize,
) -> Result<ReadMatrix, DayError> {
    let [file] = files.segments.as_slice() else {
        let plan = plan_matrix_day(files, symbols, columns)?;
        return Ok(ReadMatrix::Planned(Box::new(plan)));
    };
    let mut projection = Projection::new(&files, symbols, columns, room);
    let scan = scan_matrix_segment_with(
        file,
        files.kind,
        files.date,
        &mut |entry, payload, header| projection.record(entry, payload, header),
    );
    let scan = day_scan_of(&files, vec![scan]);
    let plan = plan_of(files, scan, symbols, columns)?;
    let planned = plan.heap_bytes();
    Ok(match projection.kept {
        Some(cells) if planned <= room && plan.holds_frames(&cells.timestamps) => {
            let MatrixDay {
                mut price_cells,
                mut quantity_cells,
                ..
            } = cells.day;
            price_cells.shrink_to_fit();
            quantity_cells.shrink_to_fit();
            ReadMatrix::Built {
                day: Box::new(plan.with_cells(price_cells, quantity_cells)),
                planned,
            }
        }
        _ => ReadMatrix::Planned(Box::new(plan)),
    })
}

#[derive(Debug)]
struct Projection {
    symbols: Vec<String>,
    room: usize,
    kept: Option<Cells>,
}

#[derive(Debug)]
struct Cells {
    day: MatrixDay,
    positions: Option<Vec<Option<usize>>>,
    timestamps: Vec<u64>,
}

impl Projection {
    fn new(files: &MatrixDayFiles, symbols: &[String], columns: &[Column], room: usize) -> Self {
        let (prices, quantities) = split_columns(columns);
        let day = MatrixDay {
            kind: files.kind,
            date: files.date,
            duplicates: 0,
            refused_frames: 0,
            symbols: symbols.to_vec(),
            prices,
            quantities,
            frames: Vec::new(),
            rows: Vec::new(),
            price_cells: Vec::new(),
            quantity_cells: Vec::new(),
            futures_exchange: None,
        };
        Self {
            symbols: symbols.to_vec(),
            room,
            kept: Some(Cells {
                day,
                positions: None,
                timestamps: Vec::new(),
            }),
        }
    }

    fn record(&mut self, entry: &FrameEntry, payload: &[u8], header: &MatrixHeader) {
        let Some(cells) = &mut self.kept else {
            return;
        };
        let second = entry.timestamp_ms / 1000;
        let rising = cells
            .timestamps
            .last()
            .is_none_or(|last| second > last / 1000);
        let frame = cells.timestamps.len();
        let per_cell = cells.day.prices.len() * size_of::<i64>()
            + cells.day.quantities.len() * size_of::<u64>();
        let per_frame = self.symbols.len() * LEGS * per_cell;
        if !rising || (frame + 1).saturating_mul(per_frame) > self.room {
            self.kept = None;
            return;
        }
        let symbols = &self.symbols;
        let positions = cells.positions.get_or_insert_with(|| {
            symbols
                .iter()
                .map(|symbol| header.rows.iter().position(|row| row.symbol == *symbol))
                .collect()
        });
        let frame_cells = symbols.len() * LEGS;
        let day = &mut cells.day;
        day.price_cells
            .resize((frame + 1) * frame_cells * day.prices.len(), 0);
        day.quantity_cells
            .resize((frame + 1) * frame_cells * day.quantities.len(), 0);
        day.project(frame, &MatrixFrame::validated(payload, header), positions);
        cells.timestamps.push(entry.timestamp_ms);
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/archive/matrix/once.rs"]
mod tests;
