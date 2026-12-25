use crate::archive::support::write_day_file;
use crate::backtest::record::{ANALYSIS_DIR, BASE_VIEW};
use crate::backtest::support::sessions;
use crate::clock::unix_second;
use crate::exchange::Exchange;
use crate::exposure::attribution::{Attributed, Attribution, Given, STEP_SECONDS};
use crate::exposure::day::Market;
use crate::exposure::minutes::{MinuteBasis, Mixed};
use crate::exposure::rows::AttributionRow;
use crate::exposure::step::ViewPart;
use crate::exposure::stored::StoredView;
use crate::exposure::walk::walk;
use crate::results::daily::DailyRow;
use crate::results::fills::Side;
use crate::results::support::{day, trade};
use crate::results::trades::{OptionType, Trade};
use crate::results::view::{VIEW_DIR, ViewDay};
use crate::tables::{RiskFreeRateRow, SessionRow};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use time::macros::date;
use time::{Date, Time};

pub const RATE_ID: i64 = 7;
pub const STRIKE: i64 = 2_500_000;
pub const LOT: i64 = 65;

pub fn rates() -> Vec<RiskFreeRateRow> {
    vec![RiskFreeRateRow {
        id: RATE_ID,
        effective_from: date!(2026 - 01 - 01),
        rate_ppb: 52_500_000,
    }]
}

pub fn base_of(folder: &Path) -> StoredView {
    let view = folder.join(ANALYSIS_DIR).join(BASE_VIEW).join(VIEW_DIR);
    StoredView::read(folder, &view).unwrap()
}

pub struct Read {
    pub attributed: Attributed,
    pub opened: Vec<Date>,
}

pub fn attribute(archive: &Path, stored: &StoredView, rates: &[RiskFreeRateRow]) -> Read {
    attribute_in(archive, stored, rates, &sessions())
}

pub fn attribute_minutes(root: &Path, stored: &StoredView, sessions: &[SessionRow]) -> Attributed {
    let (empty, rates) = (tempfile::tempdir().unwrap(), rates());
    let minutes = MinuteBasis {
        folder: true,
        iv: stored.iv,
    };
    let mut part = Attribution::new(Given {
        view: "base",
        kind: stored.kind,
        trades: &stored.trades,
        days: &stored.days,
        market: Market {
            exchange: stored.exchange,
            rates: &rates,
            sessions,
            step_seconds: STEP_SECONDS,
        },
        minutes,
    });
    let opened = part.dates();
    let source = Mixed {
        seconds: stored.sources(empty.path()),
        minutes: Some(stored.minute_days(root, stored.iv)),
    };
    let stop = AtomicBool::new(false);
    walk(source, opened, &mut part, &mut |_, _| {}, &stop).unwrap();
    part.finish()
}

pub fn attribute_in(
    archive: &Path,
    stored: &StoredView,
    rates: &[RiskFreeRateRow],
    sessions: &[SessionRow],
) -> Read {
    let mut part = Attribution::new(Given {
        view: "base",
        kind: stored.kind,
        trades: &stored.trades,
        days: &stored.days,
        market: Market {
            exchange: stored.exchange,
            rates,
            sessions,
            step_seconds: STEP_SECONDS,
        },
        minutes: MinuteBasis::default(),
    });
    let opened = part.dates();
    let source = stored.sources(archive);
    walk(
        source,
        opened.clone(),
        &mut part,
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .unwrap();
    Read {
        attributed: part.finish(),
        opened,
    }
}

pub fn row_on(attributed: &Attributed, date: Date) -> &AttributionRow {
    attributed
        .rows
        .iter()
        .find(|row| row.date == date)
        .unwrap_or_else(|| panic!("no row on {date}"))
}

pub fn parts_sum(row: &AttributionRow) -> i64 {
    [row.delta, row.gamma, row.theta, row.vega, row.execution]
        .into_iter()
        .map(Option::unwrap)
        .sum()
}

#[derive(Debug, Clone, Copy)]
pub struct Quote {
    pub strike: i64,
    pub call: [i64; 3],
    pub put: [i64; 3],
}

pub fn ms(date: Date, at: Time) -> i64 {
    unix_second(date, at) as i64 * 1000
}

fn side_vectors(frame: &mut Vec<u8>, quotes: &[Quote], pick: fn(&Quote) -> [i64; 3]) {
    for vector in 0..15 {
        frame.extend((quotes.len() as u64).to_le_bytes());
        for quote in quotes {
            let [ltp, bid, ask] = pick(quote);
            let value = match vector {
                0 => ltp,
                5 => bid,
                7 => ask,
                _ => 1,
            };
            frame.extend(value.to_le_bytes());
        }
    }
}

pub fn frame(ts: i64, quotes: &[Quote]) -> Vec<u8> {
    let mut frame = 1u32.to_le_bytes().to_vec();
    frame.extend((ts as u64).to_le_bytes());
    frame.extend(0u64.to_le_bytes());
    frame.extend(STRIKE.to_le_bytes());
    frame.extend(1_500i64.to_le_bytes());
    side_vectors(&mut frame, quotes, |quote| quote.call);
    frame.extend((quotes.len() as u64).to_le_bytes());
    for quote in quotes {
        frame.extend(quote.strike.to_le_bytes());
    }
    side_vectors(&mut frame, quotes, |quote| quote.put);
    frame
}

pub fn write_day(root: &Path, date: Date, expiry: Date, frames: &[Vec<u8>]) {
    let frames: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
    write_day_file(
        root,
        "NIFTY",
        &date.to_string(),
        &expiry.to_string(),
        &frames,
    );
}

pub struct Leg {
    pub id: u32,
    pub option_type: OptionType,
    pub side: Side,
    pub expiry: Date,
    pub entry: (i64, i64),
    pub exit: Option<(i64, i64)>,
}

pub fn hand_trade(leg: &Leg, entry_date: Date) -> Trade {
    let base = trade(leg.id);
    Trade {
        option_type: Some(leg.option_type),
        strike: Some(STRIKE),
        expiry: Some(leg.expiry),
        entry_ts: leg.entry.0,
        entry_price: leg.entry.1,
        entry_date,
        exit_ts: leg.exit.map(|exit| exit.0),
        exit_price: leg.exit.map(|exit| exit.1),
        side: leg.side,
        quantity: LOT,
        entry_fill_id: leg.id * 2,
        exit_fill_id: leg.exit.map(|_| leg.id * 2 + 1),
        ..base
    }
}

pub fn view_day(date: Date, gross: Option<i64>) -> ViewDay {
    ViewDay {
        day: DailyRow {
            date,
            gross_pnl: gross,
            charges: Some(1_000),
            net_pnl: gross.map(|gross| gross - 1_000),
            ..day()
        },
        kept: true,
        removed_by: None,
        pct_slippage: None,
    }
}

pub fn hand_view(trades: Vec<Trade>, days: Vec<ViewDay>) -> StoredView {
    StoredView {
        trades,
        days,
        underlying: "NIFTY".to_string(),
        kind: crate::exchange::UnderlyingKind::Index,
        exchange: Exchange::Nse,
        iv: None,
        share_scales: Vec::new(),
    }
}
