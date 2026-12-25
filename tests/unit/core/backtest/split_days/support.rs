use super::files::{Scaled, write_day};
use crate::backtest::ohlc_stock_support::{rated_stock_bench, stock_catalogue_of};
use crate::backtest::ohlc_support::{OhlcBench, candles, ohlc_fields, on_a_stock};
use crate::backtest::record::{RUN_FILE, RunRecord};
use crate::backtest::support::read_only;
use crate::candles::path::PathOrder;
use crate::results::daily::{DAILY_FILE, DailyRow};
use crate::results::equity::{EQUITY_FILE, EquityPoint};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::json::read_json;
use crate::results::table::{Table, read_table};
use crate::results::trades::{TRADES_FILE, Trade};
use crate::splits::{SplitKind, StockSplit};
use crate::tables::{InstrumentKind, LotSizeRow};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use time::Date;
use time::macros::date;

pub const TECHM: [Date; 6] = [
    date!(2026 - 11 - 24),
    date!(2026 - 11 - 25),
    date!(2026 - 11 - 26),
    date!(2026 - 11 - 27),
    date!(2026 - 11 - 30),
    date!(2026 - 12 - 01),
];
pub const BOSCHLTD: [Date; 6] = [
    date!(2026 - 12 - 17),
    date!(2026 - 12 - 18),
    date!(2026 - 12 - 21),
    date!(2026 - 12 - 22),
    date!(2026 - 12 - 23),
    date!(2026 - 12 - 24),
];
pub const DECEMBER: Date = date!(2026 - 12 - 29);

pub fn bonus(confirmed: bool) -> StockSplit {
    StockSplit {
        id: 1,
        symbol: "TECHM".into(),
        first_day: TECHM[4],
        new_shares: 2,
        old_shares: 1,
        kind: Some(SplitKind::Bonus),
        confirmed,
        event: None,
    }
}

pub fn twentyfold(confirmed: bool) -> StockSplit {
    StockSplit {
        id: 2,
        symbol: "BOSCHLTD".into(),
        first_day: BOSCHLTD[4],
        new_shares: 20,
        old_shares: 1,
        kind: Some(SplitKind::Split),
        confirmed,
        event: None,
    }
}

pub struct Stock {
    pub symbol: &'static str,
    pub root: TempDir,
    pub bench: OhlcBench,
}

pub struct Ran {
    pub folder: TempDir,
    pub labels: Vec<String>,
    pub record: RunRecord,
}

impl Ran {
    pub fn of(folder: TempDir, labels: Vec<String>) -> Self {
        let record = read_json(&folder.path().join(RUN_FILE)).unwrap();
        Self {
            folder,
            labels,
            record,
        }
    }

    fn rows<T: Table>(&self, file: &str) -> Vec<T> {
        read_table(&self.folder.path().join(file)).unwrap()
    }

    pub fn fills(&self) -> Vec<Fill> {
        self.rows(FILLS_FILE)
    }

    pub fn trades(&self) -> Vec<Trade> {
        self.rows(TRADES_FILE)
    }

    pub fn days(&self) -> Vec<DailyRow> {
        self.rows(DAILY_FILE)
    }

    pub fn equity(&self) -> Vec<EquityPoint> {
        self.rows(EQUITY_FILE)
    }

    pub fn events(&self, kind: &str) -> Vec<(Date, Value)> {
        let events: Vec<Event> = self.rows(EVENTS_FILE);
        let own = events.into_iter().filter(|event| event.kind == kind);
        own.map(|event| (event.date, serde_json::from_str(&event.detail).unwrap()))
            .collect()
    }

    pub fn left_out(&self) -> Vec<(Date, &str, &str)> {
        let out = self.record.left_out.iter();
        out.map(|out| (out.date, out.status.as_str(), out.detail.as_str()))
            .collect()
    }

    pub fn traded(&self) -> Vec<Date> {
        let mut dates: Vec<Date> = self.fills().iter().map(|fill| fill.date).collect();
        dates.dedup();
        dates
    }
}

pub type Files = BTreeMap<PathBuf, Vec<u8>>;

pub fn files_of(root: &Path) -> Files {
    let entries = std::fs::read_dir(root).unwrap().map(|entry| entry.unwrap());
    let each = entries.flat_map(|entry| match entry.path() {
        path if path.is_dir() => files_of(&path).into_iter().collect::<Vec<_>>(),
        path => vec![(path.clone(), std::fs::read(&path).unwrap())],
    });
    each.collect()
}

pub fn named_from(root: &Path) -> Files {
    let files = files_of(root).into_iter();
    files
        .map(|(path, bytes)| (path.strip_prefix(root).unwrap().to_path_buf(), bytes))
        .collect()
}

impl Stock {
    pub fn new(symbol: &'static str, lot: i32, days: &[Scaled]) -> Self {
        let root = tempfile::tempdir().unwrap();
        for day in days {
            write_day(root.path(), symbol, day);
        }
        let mut bench = rated_stock_bench();
        for (id, instrument_kind, lot_size) in [
            (971, InstrumentKind::Equity, 1),
            (972, InstrumentKind::StockFuture, lot),
            (973, InstrumentKind::StockOption, lot),
        ] {
            bench.lot_sizes.push(LotSizeRow {
                id,
                underlying: symbol.into(),
                instrument_kind,
                lot_size,
                first_expiry: date!(2026 - 09 - 29),
                verified: true,
            });
        }
        Self {
            symbol,
            root,
            bench,
        }
    }

    pub fn ran(&self, document: &Value, (from, to): (Date, Date), rows: &[StockSplit]) -> Ran {
        let fields = ohlc_fields(from, to);
        let root = self.root.path();
        let catalogue = stock_catalogue_of(self.symbol, &self.bench, root, &fields);
        let catalogue = catalogue.with_splits(rows);
        let candles = candles(root, PathOrder::Adverse);
        let document = read_only(document);
        let (folder, summary) = self
            .bench
            .run_with_catalogue(&document, fields, &candles, &catalogue);
        Ran::of(folder, summary.unwrap().metrics.labels)
    }
}

pub fn intraday(symbol: &str, legs: Value) -> Value {
    let mut json = on_a_stock(symbol, legs);
    json["timing"]["exit_time"] = json!("14:59:00");
    json["timing"]["no_reentry_after"] = Value::Null;
    json
}

pub fn overnight(symbol: &str, legs: Value) -> Value {
    let mut json = on_a_stock(symbol, legs);
    json["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:20:00" });
    json["timing"] = json!({
        "entry": { "at": "15:00:00" }, "exit_time": null, "no_reentry_after": null
    });
    json
}
