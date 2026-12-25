use super::futures::{NoCandleFutures, read_futures};
use super::{CandleDayError, CandleReplayDay, SIDES, merged, price_of};
use crate::archive::chain::assembly::{ChainIdentity, DayAssembly};
use crate::archive::chain::columns::{Column, PriceField, Side};
use crate::archive::layout::{MatrixKind, Underlying};
use crate::archive::matrix::assembly::{ListedLegs, MatrixAssembly, MatrixIdentity};
use crate::archive::matrix::columns::Leg;
use crate::archive::matrix::day::MatrixDay;
use crate::archive::matrix::header::MAX_FUTURES;
use crate::candles::error::{CandleFileError, CandleRefusal};
use crate::candles::frame::Cell;
use crate::candles::names::{Place, Segment};
use crate::candles::read::{CandleDay, ChainDay, Rows, read_candles, read_chain};
use crate::candles::share_scale::ShareScale;
use crate::clock::sources::SourceDays;
use crate::exchange::{INDIA_VIX, UnderlyingKind, exchange_of};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

const MILLIS: u64 = 1000;
const SPOT_ONLY: ListedLegs = Some([None; MAX_FUTURES]);
const EQUITY_KIND: &str = "equity";

pub(super) fn chain_day(
    root: &Path,
    place: Place,
    underlying: Underlying,
    columns: &[Column],
    fields: &[PriceField],
    futures: Place,
) -> Result<(CandleReplayDay, ChainDay), CandleDayError> {
    let day = read_chain(root, &place).map_err(refused(&place))?;
    let frames = &day.reading.frames;
    let identity = ChainIdentity {
        underlying,
        date: place.date,
        expiry_date: day.header.expiry_date,
        axis_untrusted: false,
        duplicates: 0,
        refused_frames: day.reading.refused_frames(),
    };
    let axis = frames
        .first()
        .map(|f| f.strikes.clone())
        .unwrap_or_default();
    let stamps = frames.iter().map(|f| (close_ms(&place, f.timestamp_ms), 0));
    let mut assembly = DayAssembly::new(identity, columns, stamps, &[&axis]);
    assembly.allocate();
    let mut legs = Vec::with_capacity(frames.len() * SIDES * axis.len());
    for (at, frame) in frames.iter().enumerate() {
        assembly.set_spot(at, frame.spot.close());
        assembly.set_vix(at, frame.vix.close());
        for (side, cells) in [(Side::Call, &frame.calls), (Side::Put, &frame.puts)] {
            legs.extend_from_slice(cells);
            for (position, cell) in cells.iter().enumerate() {
                for field in fields {
                    assembly.set_price(at, side, *field, position, price_of(cell, *field));
                }
            }
        }
    }
    let mut refused_frames = day.reading.refused.clone();
    let futures = read_futures(root, futures, &mut refused_frames);
    let replay = CandleReplayDay {
        timeframe: place.timeframe,
        days: Arc::new(SourceDays::new(
            place.date,
            Some(assembly.finish()),
            Vec::new(),
        )),
        spot: frames.iter().map(|f| f.spot).collect(),
        vix: frames.iter().map(|f| f.vix).collect(),
        legs,
        width: axis.len(),
        expiry: Some(day.header.expiry_date),
        spot_symbol: day.header.spot_symbol.clone(),
        vix_symbol: Some(day.header.vix_symbol.clone()),
        refused: refused_frames,
        futures,
        files: vec![place],
        scale: Ok(None),
    };
    Ok((replay, day))
}

pub(super) fn spot_day(
    root: &Path,
    place: Place,
    name: &str,
    columns: &[Column],
    fields: &[PriceField],
    futures: Place,
) -> Result<CandleReplayDay, CandleDayError> {
    let spot = read_candles(root, &place, Rows::All).map_err(refused(&place))?;
    let spot_symbol = spot.header.instruments.first().map(|i| i.symbol.clone());
    let spot_symbol = spot_symbol.ok_or_else(|| CandleDayError::NotListed {
        symbol: name.to_string(),
    })?;
    let vix_exchange = exchange_of(UnderlyingKind::Index, INDIA_VIX).ok_or_else(|| {
        CandleDayError::Unclassified {
            name: INDIA_VIX.to_string(),
        }
    })?;
    let vix_place = Place {
        segment: Segment::Index,
        exchange: vix_exchange,
        folder: Some(INDIA_VIX.to_string()),
        ..place.clone()
    };
    let vix = match root.join(vix_place.relative()).is_file() {
        true => Some(read_candles(root, &vix_place, Rows::All).map_err(refused(&vix_place))?),
        false => None,
    };
    let read: Vec<&CandleDay> = std::iter::once(&spot).chain(vix.as_ref()).collect();
    let stamps: Vec<u64> = read
        .iter()
        .flat_map(|day| day.reading.frames.iter().map(|f| f.timestamp_ms))
        .collect::<BTreeSet<u64>>()
        .into_iter()
        .collect();
    let spot_cells = cells_at(&spot, &stamps);
    let vix_cells = vix.as_ref().map(|day| cells_at(day, &stamps));
    let mut refused_frames = BTreeMap::new();
    let mut rows: Vec<(&str, &[Cell])> = vec![(name, &spot_cells)];
    if let Some(cells) = &vix_cells {
        rows.push((INDIA_VIX, cells));
    }
    for day in &read {
        merged(&mut refused_frames, &day.reading.refused);
    }
    let kind = MatrixKind::IndexFno;
    let closes = closes_of(&place, &stamps);
    let matrix = spot_matrix(
        kind,
        &place,
        &rows,
        &closes,
        columns,
        fields,
        &refused_frames,
    );
    let futures = read_futures(root, futures, &mut refused_frames);
    Ok(CandleReplayDay {
        timeframe: place.timeframe,
        days: Arc::new(SourceDays::new(place.date, None, vec![matrix])),
        vix_symbol: vix
            .as_ref()
            .and_then(|d| d.header.instruments.first())
            .map(|i| i.symbol.clone()),
        files: read.iter().map(|day| day.place.clone()).collect(),
        spot: spot_cells,
        vix: vix_cells.unwrap_or_default(),
        legs: Vec::new(),
        width: 0,
        expiry: None,
        spot_symbol,
        refused: refused_frames,
        futures,
        scale: Ok(None),
    })
}

pub(super) fn stock_day(
    root: &Path,
    place: Place,
    (name, symbol): (&str, &str),
    columns: &[Column],
    fields: &[PriceField],
    (futures, share): (Place, Option<&ShareScale>),
) -> Result<CandleReplayDay, CandleDayError> {
    let asked = [symbol.to_string()];
    let day = read_candles(root, &place, Rows::Symbols(&asked)).map_err(refused(&place))?;
    let row = day
        .cell_of(symbol)
        .filter(|row| day.header.instruments[day.rows[*row]].kind == EQUITY_KIND)
        .ok_or_else(|| CandleDayError::NotListed {
            symbol: symbol.to_string(),
        })?;
    let traded: Vec<(u64, Cell)> = day
        .reading
        .frames
        .iter()
        .map(|frame| (frame.timestamp_ms, frame.cells[row]))
        .filter(|(_, cell)| cell.flags != 0)
        .collect();
    let opens = traded
        .iter()
        .filter_map(|(start, cell)| Some((*start, cell.open()?)));
    let scale = match share {
        Some(share) => share.on(place.date, opens).map_err(|why| why.to_string()),
        None => Ok(None),
    };
    let put_back = |cell: &Cell| match &scale {
        Ok(Some(scale)) => scale.traded.cell(cell),
        _ => *cell,
    };
    let spot: Vec<Cell> = traded.iter().map(|(_, cell)| put_back(cell)).collect();
    let stamps: Vec<u64> = traded.iter().map(|(stamp, _)| *stamp).collect();
    let rows = [(name, spot.as_slice())];
    let kind = MatrixKind::Stocks;
    let closes = closes_of(&place, &stamps);
    let matrix = spot_matrix(
        kind,
        &place,
        &rows,
        &closes,
        columns,
        fields,
        &day.reading.refused,
    );
    let mut refused_frames = day.reading.refused.clone();
    let futures = read_futures(root, futures, &mut refused_frames);
    Ok(CandleReplayDay {
        timeframe: place.timeframe,
        days: Arc::new(SourceDays::new(place.date, None, vec![matrix])),
        spot,
        vix: Vec::new(),
        legs: Vec::new(),
        width: 0,
        expiry: None,
        spot_symbol: symbol.to_string(),
        vix_symbol: None,
        refused: refused_frames,
        futures,
        files: vec![place],
        scale,
    })
}

pub(super) fn futures_day(
    root: &Path,
    place: Place,
    name: &str,
    symbol: &str,
    columns: &[Column],
    fields: &[PriceField],
) -> Result<CandleReplayDay, CandleDayError> {
    let mut refused_frames = BTreeMap::new();
    let futures =
        read_futures(root, place.clone(), &mut refused_frames).map_err(
            |missing| match missing {
                NoCandleFutures::Refused { file, error } => CandleDayError::Refused { file, error },
                NoCandleFutures::NoFile { .. } => CandleDayError::Missing {
                    name: name.to_string(),
                    date: place.date,
                },
            },
        )?;
    let closes: Vec<u64> = (0..futures.len())
        .map(|at| futures.second(at) * MILLIS)
        .collect();
    let spot = vec![Cell::default(); closes.len()];
    let rows = [(name, spot.as_slice())];
    let kind = MatrixKind::Stocks;
    let matrix = spot_matrix(
        kind,
        &place,
        &rows,
        &closes,
        columns,
        fields,
        &refused_frames,
    );
    Ok(CandleReplayDay {
        timeframe: place.timeframe,
        days: Arc::new(SourceDays::new(place.date, None, vec![matrix])),
        spot,
        vix: Vec::new(),
        legs: Vec::new(),
        width: 0,
        expiry: None,
        spot_symbol: symbol.to_string(),
        vix_symbol: None,
        refused: refused_frames,
        futures: Ok(futures),
        files: Vec::new(),
        scale: Ok(None),
    })
}

fn refused(place: &Place) -> impl Fn(CandleFileError) -> CandleDayError + '_ {
    move |error| CandleDayError::Refused {
        file: place.relative().display().to_string(),
        error,
    }
}

fn close_ms(place: &Place, start_ms: u64) -> u64 {
    place.timeframe.close_second(start_ms) * MILLIS
}

fn closes_of(place: &Place, stamps: &[u64]) -> Vec<u64> {
    stamps.iter().map(|stamp| close_ms(place, *stamp)).collect()
}

fn cells_at(day: &CandleDay, stamps: &[u64]) -> Vec<Cell> {
    let mut frames = day.reading.frames.iter().peekable();
    stamps
        .iter()
        .map(
            |stamp| match frames.next_if(|frame| frame.timestamp_ms == *stamp) {
                Some(frame) => frame.cells.first().copied().unwrap_or_default(),
                None => Cell::default(),
            },
        )
        .collect()
}

fn spot_matrix(
    kind: MatrixKind,
    place: &Place,
    rows: &[(&str, &[Cell])],
    closes: &[u64],
    columns: &[Column],
    fields: &[PriceField],
    refused: &BTreeMap<CandleRefusal, u64>,
) -> MatrixDay {
    let identity = MatrixIdentity {
        kind,
        date: place.date,
        duplicates: 0,
        refused_frames: refused.values().sum(),
    };
    let symbols: Vec<String> = rows.iter().map(|(name, _)| name.to_string()).collect();
    let frames = closes.iter().map(|close| (*close, 0));
    let listed = vec![SPOT_ONLY; rows.len()];
    let mut assembly = MatrixAssembly::new(identity, &symbols, columns, frames, &listed);
    assembly.allocate();
    for (row, (_, cells)) in rows.iter().enumerate() {
        for (frame, cell) in cells.iter().enumerate() {
            for field in fields {
                assembly.set_price(frame, row, Leg::Spot, *field, price_of(cell, *field));
            }
        }
    }
    assembly.finish()
}
