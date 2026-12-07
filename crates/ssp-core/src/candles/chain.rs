use crate::archive::chain::header::check_axis;
use crate::archive::error::FrameRefusal;
use crate::archive::wire::Wire;
use crate::candles::error::CandleRefusal;
use crate::candles::frame::{Cell, Columns, EVERY_FLAG, PRESENT, VOLUME, data_tag, short};

pub const SPOT_FLAGS: u8 = PRESENT | VOLUME;

#[derive(Debug, Clone, PartialEq)]
pub struct ChainFrame {
    pub timestamp_ms: u64,
    pub sequence: u64,
    pub spot: Cell,
    pub vix: Cell,
    pub strikes: Vec<i64>,
    pub calls: Vec<Cell>,
    pub puts: Vec<Cell>,
}

impl ChainFrame {
    pub fn width(&self) -> usize {
        self.strikes.len()
    }
}

pub(super) fn decode_chain(payload: &[u8]) -> Result<ChainFrame, CandleRefusal> {
    let mut wire = Wire::new(payload);
    data_tag(&mut wire)?;
    let timestamp_ms = wire.u64().map_err(short)?;
    let sequence = wire.u64().map_err(short)?;
    let spot = candle(&mut wire)?;
    let vix = candle(&mut wire)?;
    let calls = Columns::read(&mut wire, true).map_err(short)?;
    let axis = wire.vector().map_err(short)?;
    let puts = Columns::read(&mut wire, true).map_err(short)?;
    if wire.remaining() > 0 {
        return Err(CandleRefusal::TrailingBytes);
    }
    let width = axis.len();
    check_axis(width, |at| axis.i64(at)).map_err(axis_refusal)?;
    if !calls.width_is(width) || !puts.width_is(width) {
        return Err(CandleRefusal::VectorLength);
    }
    spot.check(SPOT_FLAGS)?;
    vix.check(SPOT_FLAGS)?;
    let side = |columns: &Columns<'_>| -> Result<Vec<Cell>, CandleRefusal> {
        (0..width)
            .map(|at| {
                let cell = columns.cell(at);
                cell.check(EVERY_FLAG).map(|()| cell)
            })
            .collect()
    };
    Ok(ChainFrame {
        timestamp_ms,
        sequence,
        spot,
        vix,
        strikes: (0..width).map(|at| axis.i64(at)).collect(),
        calls: side(&calls)?,
        puts: side(&puts)?,
    })
}

fn candle(wire: &mut Wire<'_>) -> Result<Cell, CandleRefusal> {
    Ok(Cell {
        flags: wire.u8().map_err(short)?,
        open: wire.i64().map_err(short)?,
        high: wire.i64().map_err(short)?,
        low: wire.i64().map_err(short)?,
        close: wire.i64().map_err(short)?,
        volume: wire.u64().map_err(short)?,
        ..Cell::default()
    })
}

fn axis_refusal(refusal: FrameRefusal) -> CandleRefusal {
    match refusal {
        FrameRefusal::AxisEmpty => CandleRefusal::AxisEmpty,
        FrameRefusal::AxisTooWide => CandleRefusal::AxisTooWide,
        FrameRefusal::AxisNotPositive => CandleRefusal::AxisNotPositive,
        _ => CandleRefusal::AxisNotAscending,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/chain.rs"]
mod tests;
