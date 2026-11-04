use super::FeedError;
use super::field::Field;
use super::series::{Asked, Facts, Level, Row, Sink, Value, Walk, gaps_of};
use crate::archive::chain::columns::{Column, PriceField};
use crate::archive::matrix::columns::DEPTH_LEVELS;
use crate::store::block::Block;
use crate::store::column::ColumnFile;
use crate::store::read::StoredSource;
use std::fs::File;

fn refused(error: impl std::fmt::Display) -> FeedError {
    FeedError::Internal(error.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    BidPrice,
    BidQty,
    BidOrders,
    AskPrice,
    AskQty,
    AskOrders,
}

const PARTS: [Part; 6] = [
    Part::BidPrice,
    Part::BidQty,
    Part::BidOrders,
    Part::AskPrice,
    Part::AskQty,
    Part::AskOrders,
];

fn part_column(part: Part, level: usize) -> String {
    match (part, level) {
        (Part::BidPrice, 0) => "bid".to_string(),
        (Part::BidQty, 0) => "bid_qty".to_string(),
        (Part::AskPrice, 0) => "ask".to_string(),
        (Part::AskQty, 0) => "ask_qty".to_string(),
        (Part::BidPrice, _) => format!("bid_price_{level}"),
        (Part::BidQty, _) => format!("bid_qty_{level}"),
        (Part::BidOrders, _) => format!("bid_orders_{level}"),
        (Part::AskPrice, _) => format!("ask_price_{level}"),
        (Part::AskQty, _) => format!("ask_qty_{level}"),
        (Part::AskOrders, _) => format!("ask_orders_{level}"),
    }
}

fn set_part(level: &mut Level, part: Part, block: &Block, security: u32, row: u32) -> Option<()> {
    match part {
        Part::BidPrice => level.bid_price = block.price(security, row).ok()?,
        Part::BidQty => level.bid_qty = block.quantity(security, row).ok()?,
        Part::BidOrders => level.bid_orders = block.quantity(security, row).ok()?,
        Part::AskPrice => level.ask_price = block.price(security, row).ok()?,
        Part::AskQty => level.ask_qty = block.quantity(security, row).ok()?,
        Part::AskOrders => level.ask_orders = block.quantity(security, row).ok()?,
    }
    Some(())
}

const CAPTURES_PER_PASS: usize = 1_024;

struct Target {
    capture: usize,
    row: usize,
    security: u32,
}

pub(super) struct Member {
    sid: u32,
    security: u32,
}

pub(super) fn members_of(walk: &Walk<'_>, stored: &StoredSource) -> Option<Vec<Member>> {
    let ids = stored.grid().ids();
    walk.group
        .iter()
        .map(|one| {
            let sid = walk.feed.registry.id(&one.instrument.key)?;
            let security = ids.binary_search(&sid).ok()? as u32;
            Some(Member { sid, security })
        })
        .collect()
}

pub(super) fn read_store(
    walk: &Walk<'_>,
    stored: &StoredSource,
    members: &[Member],
    sink: &mut Sink<'_>,
) -> Result<Facts, FeedError> {
    let grid = stored.grid();
    let all = grid.captured();
    let first = all.partition_point(|(_, timestamp_ms)| *timestamp_ms < walk.range.from_ms);
    let last = all.partition_point(|(_, timestamp_ms)| *timestamp_ms <= walk.range.to_ms);
    let captures = &all[first..last];
    let facts = Facts {
        gaps: gaps_of(captures.iter().map(|(_, timestamp_ms)| timestamp_ms / 1000)),
        stored: true,
        axis_untrusted: grid.axis_untrusted(),
    };
    let resumed = captures.partition_point(|(_, timestamp_ms)| *timestamp_ms < walk.resume_ms);
    for pass in captures[resumed..].chunks(CAPTURES_PER_PASS) {
        for row in rows_of(stored, walk.group, members, pass)? {
            if sink(row).is_break() {
                return Ok(facts);
            }
        }
    }
    Ok(facts)
}

fn rows_of(
    stored: &StoredSource,
    group: &[&Asked],
    members: &[Member],
    captures: &[(u32, u64)],
) -> Result<Vec<Row>, FeedError> {
    let grid = stored.grid();
    let mut rows = Vec::new();
    let mut targets: Vec<Vec<Target>> = group.iter().map(|_| Vec::new()).collect();
    for (capture, (second, timestamp_ms)) in captures.iter().enumerate() {
        for (at, (one, member)) in group.iter().zip(members).enumerate() {
            if grid.present(member.sid, *second) {
                targets[at].push(Target {
                    capture,
                    row: rows.len(),
                    security: member.security,
                });
                rows.push(Row {
                    timestamp_ms: *timestamp_ms,
                    instrument: at,
                    values: vec![None; one.fields.len()],
                });
            }
        }
    }
    for (one, targets) in group.iter().zip(&targets) {
        for (slot, field) in one.fields.iter().enumerate() {
            fill(stored, *field, slot, targets, captures, &mut rows)?;
        }
    }
    Ok(rows)
}

fn fill(
    stored: &StoredSource,
    field: Field,
    slot: usize,
    targets: &[Target],
    captures: &[(u32, u64)],
    rows: &mut [Row],
) -> Result<(), FeedError> {
    match field {
        Field::Column(Column::Price(_)) | Field::SpotPrice | Field::Vix => {
            let name = match field {
                Field::Column(column) => column.name(),
                _ => Column::Price(PriceField::Ltp).name(),
            };
            each_cell(
                stored,
                name,
                targets,
                captures,
                |at, block, security, row| {
                    let price = block.price(security, row).map_err(refused)?;
                    rows[at].values[slot] = price.map(Value::Price);
                    Ok(())
                },
            )
        }
        Field::Column(column @ Column::Quantity(_)) => each_cell(
            stored,
            column.name(),
            targets,
            captures,
            |at, block, security, row| {
                let quantity = block.quantity(security, row).map_err(refused)?;
                rows[at].values[slot] = quantity.map(Value::Quantity);
                Ok(())
            },
        ),
        Field::Depth => {
            for target in targets {
                rows[target.row].values[slot] =
                    Some(Value::Depth(vec![Level::default(); DEPTH_LEVELS]));
            }
            for level in 0..DEPTH_LEVELS {
                for part in PARTS {
                    let name = part_column(part, level);
                    each_cell(
                        stored,
                        &name,
                        targets,
                        captures,
                        |at, block, security, row| {
                            if let Some(Value::Depth(levels)) = &mut rows[at].values[slot] {
                                set_part(&mut levels[level], part, block, security, row)
                                    .ok_or_else(|| refused("a depth cell of the wrong kind"))?;
                            }
                            Ok(())
                        },
                    )?;
                }
            }
            Ok(())
        }
    }
}

fn each_cell(
    stored: &StoredSource,
    name: &str,
    targets: &[Target],
    captures: &[(u32, u64)],
    mut visit: impl FnMut(usize, &Block, u32, u32) -> Result<(), FeedError>,
) -> Result<(), FeedError> {
    let column: ColumnFile<File> = stored.column(name).map_err(refused)?;
    let mut current: Option<(u32, Block)> = None;
    for target in targets {
        let (second, _) = captures[target.capture];
        let (index, row) = column
            .place(second)
            .ok_or_else(|| refused("a capture outside its column"))?;
        if current.as_ref().is_none_or(|(held, _)| *held != index) {
            let block = column.block(index, stored.limit()).map_err(refused)?;
            current = Some((index, block));
        }
        let (_, block) = current.as_ref().ok_or_else(|| refused("no block"))?;
        visit(target.row, block, target.security, row)?;
    }
    Ok(())
}
