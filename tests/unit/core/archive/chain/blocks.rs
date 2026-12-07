use super::*;

fn value(column: usize, cell: usize) -> u32 {
    (column * 1_000_003 + cell + 1) as u32
}

fn column_major(columns: usize, cells: usize) -> Vec<u32> {
    (0..columns)
        .flat_map(|column| (0..cells).map(move |cell| value(column, cell)))
        .collect()
}

fn filled(columns: usize, cells: usize, room: usize) -> Blocks<u32> {
    let mut blocks = Blocks::with_room(columns, room).unwrap();
    for cell in 0..cells {
        blocks.grow_to(cell + 1);
        for column in 0..columns {
            blocks.put(column, cell, value(column, cell));
        }
    }
    blocks
}

#[test]
fn cells_put_in_any_shape_come_out_column_after_column() {
    for columns in [0, 1, 2, 3, 7, 14] {
        for cells in [0, 1, BLOCK - 1, BLOCK, BLOCK + 1, 3 * BLOCK + 17, 9 * BLOCK] {
            let columns_out = filled(columns, cells, cells).into_columns(cells);
            assert_eq!(
                columns_out,
                column_major(columns, cells),
                "{columns} x {cells}"
            );
        }
    }
}

#[test]
fn the_columns_hold_exactly_their_cells_whatever_room_was_reserved() {
    let cells = 2 * BLOCK + 5;
    let columns = filled(3, cells, 10 * BLOCK).into_columns(cells);
    assert_eq!(columns, column_major(3, cells));
    assert_eq!(columns.capacity(), 3 * cells);
}

#[test]
fn the_room_is_reserved_at_once_and_growing_within_it_never_reallocates() {
    let mut blocks = Blocks::<u32>::with_room(5, 4 * BLOCK).unwrap();
    let reserved = blocks.values.capacity();
    assert!(reserved >= 5 * 4 * BLOCK, "{reserved}");
    blocks.grow_to(1);
    blocks.grow_to(4 * BLOCK);
    assert_eq!(blocks.values.capacity(), reserved);
    assert_eq!(blocks.values.len(), 5 * 4 * BLOCK);
}

#[test]
fn a_room_too_large_to_reserve_is_refused() {
    assert!(Blocks::<u32>::with_room(3, usize::MAX).is_none());
    assert!(Blocks::<u32>::with_room(3, usize::MAX / 64).is_none());
    assert!(Blocks::<u32>::with_room(0, usize::MAX).is_some());
}
