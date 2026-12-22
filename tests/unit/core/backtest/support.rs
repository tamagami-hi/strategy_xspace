#[path = "golden.rs"]
pub(crate) mod golden;

use crate::archive::support::{ARCHIVE_FILES, archive_copy, fixtures};
use crate::backtest::days::{Simulated, simulate};
use crate::backtest::input::{
    AdminRows, Extras, FillModel, Progress, RunError, RunFields, RunInput, RunSummary,
};
use crate::backtest::run::run_with;
use crate::calendar::days::index_days;
use crate::catalogue::build::{Inputs, Query, build_catalogue};
use crate::catalogue::object::Catalogue;
use crate::costs::brokerage::Plan;
use crate::costs::support::{plans, seeded_charges};
use crate::exchange::Exchange;
use crate::results::settings::{Settings, SpecialSessions};
use crate::results::view::StrategyVersion;
use crate::scan::support::scanned;
use crate::spec::document::Document;
use crate::spec::json::parse;
use crate::spec::read::Reader;
use crate::spec::read_document::document;
use crate::spec::series::DataMode;
use crate::spec::support::{EXAMPLE_A, example_a};
use crate::store::day_source::StoreAccess;
use crate::tables::{ChargeRow, HolidayRow, InstrumentKind, LotSizeRow, Segment, SessionRow};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use tempfile::TempDir;
use time::Date;
use time::macros::{date, time};

pub const SENSEX_DAY: &str = "sensex/INDICES/SENSEX/2026-10-29.bin.zst";

pub struct Bench {
    pub archive: PathBuf,
    _archive: Option<TempDir>,
    pub sessions: Vec<SessionRow>,
    pub lot_sizes: Vec<LotSizeRow>,
    pub charges: Vec<ChargeRow>,
    pub holidays: Vec<HolidayRow>,
    pub plan: bool,
    pub store: Option<StoreAccess>,
}

pub fn session(id: i64, exchange: Exchange, close: time::Time, from: Date) -> SessionRow {
    SessionRow {
        id,
        exchange,
        segment: Segment::Fo,
        open: time!(09:15),
        close,
        expiring_index_close: None,
        effective_from: from,
        verified: false,
        on_date: None,
    }
}

pub fn sessions() -> Vec<SessionRow> {
    vec![
        session(11, Exchange::Nse, time!(15:30), date!(2024 - 10 - 01)),
        session(12, Exchange::Bse, time!(15:30), date!(2024 - 10 - 01)),
        session(21, Exchange::Nse, time!(15:40), date!(2026 - 08 - 03)),
        session(22, Exchange::Bse, time!(15:40), date!(2026 - 08 - 03)),
    ]
}

pub fn lot_sizes() -> Vec<LotSizeRow> {
    [
        ("NIFTY", 75, date!(2025 - 01 - 02)),
        ("NIFTY", 65, date!(2026 - 01 - 06)),
        ("BANKNIFTY", 30, date!(2026 - 01 - 27)),
        ("SENSEX", 20, date!(2025 - 01 - 07)),
        ("SENSEX", 25, date!(2027 - 01 - 01)),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (underlying, lot_size, first_expiry))| LotSizeRow {
        id: index as i64 + 1,
        underlying: underlying.to_string(),
        instrument_kind: InstrumentKind::IndexOption,
        lot_size,
        first_expiry,
        verified: false,
    })
    .collect()
}

impl Bench {
    pub fn archive() -> Self {
        let mut files = ARCHIVE_FILES.to_vec();
        files.push(SENSEX_DAY);
        let archive = archive_copy(&files);
        Self {
            archive: archive.path().to_path_buf(),
            _archive: Some(archive),
            sessions: sessions(),
            lot_sizes: lot_sizes(),
            charges: seeded_charges().to_vec(),
            holidays: Vec::new(),
            plan: false,
            store: None,
        }
    }

    pub fn examples() -> Self {
        Self::fixture(fixtures().join("examples"))
    }

    pub fn written(archive: TempDir) -> Self {
        let mut bench = Self::fixture(archive.path().to_path_buf());
        bench._archive = Some(archive);
        bench
    }

    pub fn sides() -> Self {
        Self::fixture(fixtures().join("examples/sides"))
    }

    pub fn jump() -> Self {
        Self::fixture(fixtures().join("examples/jump"))
    }

    pub fn holds(case: &str) -> Self {
        let mut bench = Self::fixture(fixtures().join("examples/holds").join(case));
        for charge in &mut bench.charges {
            charge.rate_ppb = 0;
        }
        bench
    }

    pub fn mixed() -> Self {
        let mut bench = Self::fixture(fixtures().join("examples/matrix-runs/mixed"));
        bench.plan = false;
        bench.lot_sizes.push(LotSizeRow {
            id: 90,
            underlying: "NIFTY".to_string(),
            instrument_kind: InstrumentKind::IndexFuture,
            lot_size: 65,
            first_expiry: date!(2026 - 01 - 06),
            verified: false,
        });
        bench
    }

    pub fn with_nifty_futures(mut self) -> Self {
        self.lot_sizes.push(LotSizeRow {
            id: 90,
            underlying: "NIFTY".to_string(),
            instrument_kind: InstrumentKind::IndexFuture,
            lot_size: 65,
            first_expiry: date!(2026 - 01 - 06),
            verified: false,
        });
        self
    }

    fn fixture(archive: PathBuf) -> Self {
        Self {
            archive,
            _archive: None,
            sessions: sessions(),
            lot_sizes: lot_sizes(),
            charges: seeded_charges().to_vec(),
            holidays: Vec::new(),
            plan: true,
            store: None,
        }
    }

    pub fn catalogue(&self, fields: &RunFields) -> Catalogue {
        let days = index_days(&self.archive).unwrap();
        let (scans, matrix) = scanned(&self.archive);
        let inputs = Inputs {
            days: &days,
            scans: &scans,
            matrix: &matrix,
            lot_sizes: &self.lot_sizes,
            charges: &self.charges,
            sessions: &self.sessions,
        };
        let query = Query {
            from: Some(fields.date_from),
            to: Some(fields.date_to),
            include_untrusted_days: fields.include_untrusted_days,
        };
        build_catalogue(&inputs, &query, 0)
    }

    pub fn input<'a>(
        &'a self,
        document: &'a Document,
        fields: RunFields,
        catalogue: &'a Catalogue,
        folder: &'a Path,
    ) -> RunInput<'a> {
        RunInput {
            document,
            strategy: strategy(),
            fields,
            brokerage: self.plan.then(|| Plan {
                name: "flat 20",
                rows: plans(),
                freezes: crate::costs::freeze::Freezes::NONE,
            }),
            archive: &self.archive,
            tables: AdminRows {
                sessions: &self.sessions,
                lot_sizes: &self.lot_sizes,
                charges: &self.charges,
                holidays: &self.holidays,
                ticks: &[],
            },
            catalogue,
            folder,
            store: self.store.as_ref(),
        }
    }

    pub fn run(
        &self,
        document: &Document,
        fields: RunFields,
    ) -> (TempDir, Result<RunSummary, RunError>) {
        self.run_with(document, fields, &Extras::default())
    }

    pub fn run_with(
        &self,
        document: &Document,
        fields: RunFields,
        extras: &Extras<'_>,
    ) -> (TempDir, Result<RunSummary, RunError>) {
        let catalogue = self.catalogue(&fields);
        let folder = tempfile::tempdir().unwrap();
        let input = self.input(document, fields, &catalogue, folder.path());
        let result = run_with(&input, extras, &mut |_| {}, &AtomicBool::new(false));
        (folder, result)
    }

    pub fn simulate(
        &self,
        document: &Document,
        fields: RunFields,
        in_run: Option<&Settings>,
    ) -> Simulated {
        self.simulate_with(document, fields, in_run, &Extras::default())
    }

    pub fn simulate_with(
        &self,
        document: &Document,
        fields: RunFields,
        in_run: Option<&Settings>,
        extras: &Extras<'_>,
    ) -> Simulated {
        let catalogue = self.catalogue(&fields);
        let folder = tempfile::tempdir().unwrap();
        let input = self.input(document, fields, &catalogue, folder.path());
        let mut quiet = |_: &Progress| {};
        simulate(
            &input,
            document,
            in_run,
            extras,
            &mut quiet,
            &AtomicBool::new(false),
        )
        .unwrap()
    }
}

pub fn strategy() -> &'static StrategyVersion {
    static VERSION: std::sync::OnceLock<StrategyVersion> = std::sync::OnceLock::new();
    VERSION.get_or_init(|| StrategyVersion {
        strategy_id: "6f1c0c1e-5b0a-4c1e-9a43-000000000a05".to_string(),
        version: 3,
    })
}

pub fn fields(from: Date, to: Date) -> RunFields {
    RunFields {
        date_from: from,
        date_to: to,
        data_mode: DataMode::PerSecond,
        bar_timeframe: None,
        fill_model: FillModel::NextTouch,
        fill_delay_seconds: None,
        capital_paise: Some(50_000_000),
        benchmark_sharpe: None,
        include_untrusted_days: false,
        special_sessions: SpecialSessions::Include,
    }
}

pub fn future_reading(expr: &str) -> Document {
    let mut json = example_a();
    json["underlying"] = serde_json::json!({"type": "index", "name": "NIFTY"});
    json["legs"].as_array_mut().unwrap().truncate(1);
    json["legs"][0]["instrument"] = serde_json::json!({"type": "future", "slot": "current"});
    json["legs"][0]["strike"] = Value::Null;
    json["legs"][0]["risk"]["stop_loss"] = Value::Null;
    json["legs"][0]["risk"]["target"] = Value::Null;
    json["legs"][0]["reentry"] = Value::Null;
    json["overall_risk"] = Value::Null;
    json["timing"]["entry"] = serde_json::json!({"between": ["09:15:00", "09:15:04"]});
    json["timing"]["exit_time"] = serde_json::json!("09:15:06");
    json["entry"] = serde_json::json!({"type": "condition", "expr": expr, "max_entries": 1});
    json["filters"]["dte"] = Value::Null;
    json["filters"]["vix"] = serde_json::json!({"op": "above", "value_x100": 1, "at": "day_open"});
    read_only(&json)
}

pub fn read_only(json: &Value) -> Document {
    let mut reader = Reader::default();
    let read = document(&mut reader, &parse(&json.to_string()).unwrap());
    assert!(reader.issues.is_empty(), "{:?}", reader.issues);
    read.unwrap()
}

pub fn edited(edit: impl FnOnce(&mut Value)) -> Document {
    let mut json = example_a();
    edit(&mut json);
    read_only(&json)
}

pub fn example() -> Document {
    read_only(&serde_json::from_str(EXAMPLE_A).unwrap())
}

pub fn opening_second(underlying: &str) -> Document {
    edited(|json| {
        json["underlying"]["name"] = Value::from(underlying);
        json["timing"]["entry"]["at"] = Value::from("09:15:00");
        json["timing"]["exit_time"] = Value::from("09:15:01");
    })
}

pub fn opening_at_strike(underlying: &str, strike_paise: i64) -> Document {
    edited(|json| {
        json["underlying"]["name"] = Value::from(underlying);
        json["timing"]["entry"]["at"] = Value::from("09:15:00");
        json["timing"]["exit_time"] = Value::from("09:15:01");
        for leg in json["legs"].as_array_mut().unwrap() {
            leg["strike"] =
                serde_json::json!({ "type": "exact_strike", "strike_paise": strike_paise });
        }
    })
}

pub fn files_in(folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in fs::read_dir(&next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let relative = path.strip_prefix(folder).unwrap();
                found.push(relative.to_string_lossy().into_owned());
            }
        }
    }
    found.sort();
    found
}
