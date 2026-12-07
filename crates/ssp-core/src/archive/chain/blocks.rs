const SHIFT: u32 = 12;
pub(super) const BLOCK: usize = 1 << SHIFT;

#[derive(Debug)]
pub(super) struct Blocks<T> {
    values: Vec<T>,
    columns: usize,
}

impl<T: Copy + Default> Blocks<T> {
    pub(super) fn with_room(columns: usize, cells: usize) -> Option<Self> {
        let room = rows(cells).checked_mul(columns)?.checked_mul(BLOCK)?;
        let mut values = Vec::new();
        values.try_reserve_exact(room).ok()?;
        Some(Self { values, columns })
    }

    pub(super) fn grow_to(&mut self, cells: usize) {
        let length = rows(cells) * self.columns * BLOCK;
        if length > self.values.len() {
            self.values.resize(length, T::default());
        }
    }

    pub(super) fn put(&mut self, column: usize, cell: usize, value: T) {
        let block = (cell >> SHIFT) * self.columns + column;
        self.values[block * BLOCK + (cell & (BLOCK - 1))] = value;
    }

    pub(super) fn into_columns(self, cells: usize) -> Vec<T> {
        let Self {
            mut values,
            columns,
        } = self;
        let rows = rows(cells);
        transpose(&mut values, rows, columns);
        for column in 1..columns {
            let from = column * rows * BLOCK;
            values.copy_within(from..from + cells, column * cells);
        }
        values.truncate(columns * cells);
        values.shrink_to_fit();
        values
    }
}

fn rows(cells: usize) -> usize {
    cells.div_ceil(BLOCK)
}

fn transpose<T: Copy + Default>(values: &mut [T], rows: usize, columns: usize) {
    if rows < 2 || columns < 2 {
        return;
    }
    let blocks = rows * columns;
    let source = |at: usize| (at % rows) * columns + at / rows;
    let mut moved = vec![false; blocks];
    let mut held = vec![T::default(); BLOCK];
    for start in 0..blocks {
        if moved[start] {
            continue;
        }
        held.copy_from_slice(&values[start * BLOCK..(start + 1) * BLOCK]);
        let mut at = start;
        loop {
            moved[at] = true;
            let from = source(at);
            if from == start {
                break;
            }
            values.copy_within(from * BLOCK..(from + 1) * BLOCK, at * BLOCK);
            at = from;
        }
        values[at * BLOCK..(at + 1) * BLOCK].copy_from_slice(&held);
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/archive/chain/blocks.rs"]
mod tests;
