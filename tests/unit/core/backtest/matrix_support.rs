use crate::archive::support::fixtures;
use crate::backtest::input::{
    Accepted, AdminRows, Extras, RunError, RunFields, RunInput, RunSummary,
};
use crate::backtest::run::run_with;
use crate::backtest::support::{fields, read_only, strategy};
use crate::catalogue::build::{Inputs, Query, build_catalogue};
use crate::catalogue::matrix::MatrixDays;
use crate::catalogue::object::Catalogue;
use crate::exchange::Exchange;
use crate::registry::support::three_roots;
use crate::results::daily::DailyRow;
use crate::results::fills::Fill;
use crate::results::table::read_table;
use crate::results::trades::Trade;
use crate::scan::ScanIndex;
use crate::scan::support::scanned;
use crate::spec::document::Document;
use crate::spec::support::example_a;
use crate::store::day_source::StoreAccess;
use crate::tables::{
    ChargeBasis, ChargeComponent, ChargeRow, ChargeSide, InstrumentKind, LotSizeRow, Segment,
    SessionRow,
};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::AtomicBool;
use tempfile::TempDir;
use time::macros::{date, time};

pub const FIRST: time::Date = date!(2026 - 10 - 29);
pub const NEXT: time::Date = date!(2026 - 10 - 30);

fn matrix_scanned() -> (&'static ScanIndex, &'static MatrixDays) {
    static SCANNED: OnceLock<(ScanIndex, MatrixDays)> = OnceLock::new();
    let (scans, matrix) = SCANNED.get_or_init(|| scanned(three_roots().path()));
    (scans, matrix)
}

pub struct Bench {
    pub archive: PathBuf,
    pub sessions: Vec<SessionRow>,
    pub lots: Vec<LotSizeRow>,
    pub charges: Vec<ChargeRow>,
    pub store: Option<StoreAccess>,
}

impl Bench {
    pub fn new(case: &str) -> Self {
        let sessions = [(601, FIRST, time!(09:15)), (602, NEXT, time!(09:15:02))]
            .into_iter()
            .map(|(id, effective_from, open)| SessionRow {
                id,
                exchange: Exchange::Nse,
                segment: Segment::Fo,
                open,
                close: time!(09:15:08),
                expiring_index_close: None,
                effective_from,
                verified: true,
                on_date: None,
            })
            .collect();
        let lots = [
            (
                101,
                "NIFTY",
                InstrumentKind::IndexFuture,
                65,
                date!(2026 - 11 - 01),
            ),
            (
                102,
                "NIFTY",
                InstrumentKind::IndexFuture,
                65,
                date!(2026 - 12 - 01),
            ),
            (
                103,
                "NIFTY",
                InstrumentKind::IndexFuture,
                65,
                date!(2027 - 01 - 01),
            ),
            (
                201,
                "M&M",
                InstrumentKind::StockFuture,
                200,
                date!(2026 - 11 - 01),
            ),
        ]
        .into_iter()
        .map(
            |(id, name, instrument_kind, lot_size, first_expiry)| LotSizeRow {
                id,
                underlying: name.into(),
                instrument_kind,
                lot_size,
                first_expiry,
                verified: id != 102,
            },
        )
        .collect();
        let charges = [
            (411, InstrumentKind::IndexFuture, FIRST, 1_000_000),
            (412, InstrumentKind::IndexFuture, NEXT, 2_000_000),
            (421, InstrumentKind::StockFuture, FIRST, 3_000_000),
        ]
        .into_iter()
        .map(
            |(id, instrument_kind, effective_from, rate_ppb)| ChargeRow {
                id,
                exchange: Exchange::Nse,
                instrument_kind,
                component: ChargeComponent::ExchangeTxn,
                side: ChargeSide::Both,
                basis: ChargeBasis::Turnover,
                rate_ppb,
                applies_to: None,
                effective_from,
                verified: true,
            },
        )
        .collect();
        Self {
            archive: fixtures().join("examples/matrix-runs").join(case),
            sessions,
            lots,
            charges,
            store: None,
        }
    }

    pub fn with_equity(case: &str) -> Self {
        let mut bench = Self::new(case);
        bench.sessions.push(SessionRow {
            id: 701,
            exchange: Exchange::Nse,
            segment: Segment::Cm,
            open: time!(09:15),
            close: time!(09:15:08),
            expiring_index_close: None,
            effective_from: FIRST,
            verified: true,
            on_date: None,
        });
        bench.lots.push(LotSizeRow {
            id: 301,
            underlying: "M&M".into(),
            instrument_kind: InstrumentKind::Equity,
            lot_size: 5,
            first_expiry: NEXT,
            verified: true,
        });
        let equity = |id, instrument_kind, rate_ppb| ChargeRow {
            id,
            exchange: Exchange::Nse,
            instrument_kind,
            component: ChargeComponent::ExchangeTxn,
            side: ChargeSide::Both,
            basis: ChargeBasis::Turnover,
            rate_ppb,
            applies_to: None,
            effective_from: FIRST,
            verified: true,
        };
        bench.charges.extend([
            equity(431, InstrumentKind::EquityIntraday, 1_000_000),
            equity(441, InstrumentKind::EquityDelivery, 2_000_000),
        ]);
        bench
    }

    pub fn tables(&self) -> AdminRows<'_> {
        AdminRows {
            sessions: &self.sessions,
            lot_sizes: &self.lots,
            charges: &self.charges,
            holidays: &[],
            ticks: &[],
        }
    }

    pub fn catalogue(&self, document: &Document, fields: RunFields) -> Catalogue {
        let (scans, matrix) = matrix_scanned();
        let inputs = Inputs {
            days: &[],
            scans,
            matrix,
            lot_sizes: &self.lots,
            charges: &self.charges,
            sessions: &self.sessions,
        };
        let query = Query {
            from: Some(fields.date_from),
            to: Some(fields.date_to),
            include_untrusted_days: false,
        };
        let catalogue = build_catalogue(&inputs, &query, 0);
        let name = match &document.underlying {
            crate::spec::document::Underlying::Index { name } => name,
            crate::spec::document::Underlying::Stock { symbol } => symbol,
        };
        assert!(catalogue.underlyings.iter().any(|e| &e.name == name));
        catalogue
    }

    pub fn run(
        &self,
        document: &Document,
        to: time::Date,
    ) -> (TempDir, Result<RunSummary, RunError>) {
        self.run_accepting(document, to, Accepted::default())
    }

    pub fn run_accepting(
        &self,
        document: &Document,
        to: time::Date,
        accepted: Accepted,
    ) -> (TempDir, Result<RunSummary, RunError>) {
        let fields = fields(FIRST, to);
        let catalogue = self.catalogue(document, fields);
        let folder = tempfile::tempdir().unwrap();
        let input = RunInput {
            document,
            strategy: strategy(),
            fields,
            brokerage: None,
            archive: &self.archive,
            tables: self.tables(),
            catalogue: &catalogue,
            folder: folder.path(),
            store: self.store.as_ref(),
        };
        let extras = Extras {
            accepted,
            ..Extras::default()
        };
        let result = run_with(&input, &extras, &mut |_| {}, &AtomicBool::new(false));
        (folder, result)
    }
}

pub fn document(stock: bool, slot: &str) -> Document {
    let mut json = example_a();
    json["underlying"] = if stock {
        json!({"type":"stock","symbol":"M&M"})
    } else {
        json!({"type":"index","name":"NIFTY"})
    };
    json["legs"].as_array_mut().unwrap().truncate(1);
    json["legs"][0]["instrument"] = json!({"type":"future","slot":slot});
    json["legs"][0]["strike"] = Value::Null;
    json["legs"][0]["risk"]["stop_loss"] = Value::Null;
    json["legs"][0]["risk"]["target"] = Value::Null;
    json["legs"][0]["reentry"] = Value::Null;
    json["overall_risk"] = Value::Null;
    json["timing"]["entry"]["at"] = json!("09:15:00");
    json["timing"]["exit_time"] = json!("09:15:04");
    json["slippage"]["pct_of_premium"] = json!(1);
    json["filters"]["dte"] = Value::Null;
    read_only(&json)
}

pub fn rows(folder: &TempDir) -> (Vec<Fill>, Vec<Trade>, Vec<DailyRow>) {
    (
        read_table(&folder.path().join("fills.parquet")).unwrap(),
        read_table(&folder.path().join("trades.parquet")).unwrap(),
        read_table(&folder.path().join("daily.parquet")).unwrap(),
    )
}
