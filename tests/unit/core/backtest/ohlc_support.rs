use crate::archive::layout::Underlying;
use crate::backtest::candle::CandleRun;
use crate::backtest::candle_run::{candle_timeframe, run_on_candles};
use crate::backtest::input::{
    AdminRows, Extras, FillModel, RunError, RunFields, RunInput, RunSummary,
};
use crate::backtest::support::{lot_sizes, read_only, sessions, strategy};
use crate::candles::delta::DeltaForm;
use crate::candles::iv::IvForm;
use crate::candles::names::Timeframe;
use crate::candles::path::PathOrder;
use crate::candles::support::candle_fixtures;
use crate::catalogue::build::Query;
use crate::catalogue::candles::{CandleInputs, ReadExpiry, candle_catalogue};
use crate::catalogue::object::Catalogue;
use crate::costs::support::seeded_charges;
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::settings::SpecialSessions;
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::spec::series::{BarTimeframe, DataMode};
use crate::tables::{ChargeRow, HolidayRow, LotSizeRow, RiskFreeRateRow, SessionRow};
use serde_json::{Value, json};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use tempfile::TempDir;
use time::Date;
use time::macros::date;

pub const MONDAY: Date = date!(2026 - 07 - 27);
pub const WEDNESDAY: Date = date!(2026 - 07 - 29);
pub const THURSDAY: Date = date!(2026 - 07 - 30);
pub const FRIDAY: Date = date!(2026 - 07 - 31);
pub const SLIPPAGE: u32 = 50;
pub const LOT: i64 = 65;
pub const LOWEST_STRIKE: i64 = 2_475_000;

pub fn moved_lowest_strike(root: &Path, day: Date) {
    let chain = Path::new("1MIN/CHAIN/NSE/NIFTY").join(day.year().to_string());
    let file = root.join(chain).join(format!("{day}.bin.zst"));
    let mut raw = zstd::decode_all(std::fs::File::open(&file).unwrap()).unwrap();
    let next = (LOWEST_STRIKE + 5_000).to_le_bytes();
    let axis = |lowest: i64| [lowest.to_le_bytes(), next].concat();
    let (from, to) = (axis(LOWEST_STRIKE), axis(LOWEST_STRIKE + 1));
    let places: Vec<usize> = (0..raw.len().saturating_sub(from.len()))
        .filter(|place| raw[*place..].starts_with(&from))
        .collect();
    assert_eq!(places.len(), 375, "one axis a minute");
    for place in places {
        raw[place..place + to.len()].copy_from_slice(&to);
    }
    std::fs::write(file, zstd::encode_all(&raw[..], 3).unwrap()).unwrap();
}

const CANDLE_COLUMNS: usize = 11;
const WORD: usize = 8;

pub fn without_candles(file: &Path, (axis, strike): (&[i64], i64), minutes: Range<usize>) {
    let width = axis.len();
    let mut raw = zstd::decode_all(std::fs::File::open(file).unwrap()).unwrap();
    let mut listed = (width as u64).to_le_bytes().to_vec();
    listed.extend(axis.iter().flat_map(|strike| strike.to_le_bytes()));
    let places: Vec<usize> = (0..raw.len().saturating_sub(listed.len()))
        .filter(|place| raw[*place..].starts_with(&listed))
        .collect();
    let at = axis.iter().position(|listed| *listed == strike).unwrap();
    let side = WORD + width + CANDLE_COLUMNS * (WORD + WORD * width);
    for place in &places[minutes] {
        for side in [place - side, place + listed.len()] {
            raw[side + WORD + at] = 0;
            let columns = side + WORD + width;
            for column in 0..CANDLE_COLUMNS {
                let cell = columns + column * (WORD + WORD * width) + WORD + WORD * at;
                raw[cell..cell + WORD].fill(0);
            }
        }
    }
    std::fs::write(file, zstd::encode_all(&raw[..], 3).unwrap()).unwrap();
}

pub fn nifty_without_lowest_strike(root: &Path, day: Date, minutes: Range<usize>) {
    let axis: Vec<i64> = (0..11).map(|step| LOWEST_STRIKE + 5_000 * step).collect();
    let chain = root.join("1MIN/CHAIN/NSE/NIFTY");
    let file = chain
        .join(day.year().to_string())
        .join(format!("{day}.bin.zst"));
    without_candles(&file, (&axis, LOWEST_STRIKE), minutes);
}

pub fn nifty_ending_after(root: &Path, day: Date, minutes: usize) {
    let file = root.join(format!("1MIN/CHAIN/NSE/NIFTY/{}/{day}.bin.zst", day.year()));
    let raw = zstd::decode_all(std::fs::File::open(&file).unwrap()).unwrap();
    let mut end = 0;
    for _ in 0..=minutes {
        let length = raw[end..end + 4].try_into().unwrap();
        end += 4 + u32::from_le_bytes(length) as usize;
    }
    std::fs::write(&file, zstd::encode_all(&raw[..end], 3).unwrap()).unwrap();
}

pub fn run_week() -> PathBuf {
    candle_fixtures().join("RUN")
}

pub fn hybrid_seam() -> PathBuf {
    candle_fixtures().join("HYBRID")
}

pub fn run_week_b() -> PathBuf {
    candle_fixtures().join("RUN_B")
}

pub fn candles(root: &Path, path: PathOrder) -> CandleRun<'_> {
    CandleRun {
        root,
        path,
        slippage_paise: SLIPPAGE,
        iv: None,
        entry_iv: None,
        delta: DeltaForm::Fyers,
        dhan: None,
    }
}

pub fn ohlc_fields(from: Date, to: Date) -> RunFields {
    RunFields {
        date_from: from,
        date_to: to,
        data_mode: DataMode::Ohlc,
        bar_timeframe: Some(BarTimeframe::M1),
        fill_model: FillModel::NextBarOpen,
        fill_delay_seconds: None,
        capital_paise: Some(50_000_000),
        benchmark_sharpe: None,
        include_untrusted_days: false,
        special_sessions: SpecialSessions::Include,
    }
}

pub struct OhlcBench {
    pub archive: PathBuf,
    pub sessions: Vec<SessionRow>,
    pub lot_sizes: Vec<LotSizeRow>,
    pub charges: Vec<ChargeRow>,
    pub holidays: Vec<HolidayRow>,
    pub rates: Vec<RiskFreeRateRow>,
    _archive: TempDir,
}

impl OhlcBench {
    pub fn new() -> Self {
        let archive = tempfile::tempdir().unwrap();
        Self {
            archive: archive.path().to_path_buf(),
            _archive: archive,
            sessions: sessions(),
            lot_sizes: lot_sizes(),
            charges: seeded_charges().to_vec(),
            holidays: Vec::new(),
            rates: Vec::new(),
        }
    }

    pub fn catalogue(&self, root: &Path, fields: &RunFields) -> Catalogue {
        let inputs = CandleInputs {
            root,
            timeframe: candle_timeframe(fields.bar_timeframe).unwrap_or(Timeframe::MINUTE),
            lot_sizes: &self.lot_sizes,
            charges: &self.charges,
            sessions: &self.sessions,
            expiries: &ReadExpiry,
        };
        let query = Query {
            from: Some(fields.date_from),
            to: Some(fields.date_to),
            include_untrusted_days: false,
        };
        candle_catalogue(&inputs, Underlying::from_name("NIFTY").unwrap(), &query, 0)
    }

    pub fn run(
        &self,
        document: &Document,
        fields: RunFields,
        candles: &CandleRun<'_>,
    ) -> (TempDir, Result<RunSummary, RunError>) {
        let catalogue = self.catalogue(candles.root, &fields);
        self.run_with_catalogue(document, fields, candles, &catalogue)
    }

    pub fn run_with_catalogue(
        &self,
        document: &Document,
        fields: RunFields,
        candles: &CandleRun<'_>,
        catalogue: &Catalogue,
    ) -> (TempDir, Result<RunSummary, RunError>) {
        let folder = tempfile::tempdir().unwrap();
        let input = RunInput {
            document,
            strategy: strategy(),
            fields,
            brokerage: None,
            archive: &self.archive,
            tables: AdminRows {
                sessions: &self.sessions,
                lot_sizes: &self.lot_sizes,
                charges: &self.charges,
                holidays: &self.holidays,
                ticks: &[],
            },
            catalogue,
            folder: folder.path(),
            store: None,
        };
        let extras = Extras {
            risk_free_rates: &self.rates,
            ..Extras::default()
        };
        let quiet = AtomicBool::new(false);
        let result = run_on_candles(&input, candles, &extras, &mut |_| {}, &quiet);
        (folder, result)
    }

    pub fn fills(
        &self,
        document: &Document,
        fields: RunFields,
        candles: &CandleRun<'_>,
    ) -> Vec<Fill> {
        let (folder, result) = self.run(document, fields, candles);
        result.unwrap();
        read_table::<Fill>(&folder.path().join(FILLS_FILE)).unwrap()
    }
}

fn put(id: &str, action: &str, selection: &str) -> Value {
    let strike = json!({ "type": "strike_type", "selection": selection });
    leg(
        id,
        json!({ "type": "option", "side": "PE" }),
        action,
        strike,
    )
}

pub fn leg(id: &str, instrument: Value, action: &str, strike: Value) -> Value {
    json!({
        "id": id,
        "instrument": instrument,
        "action": action,
        "lots": 1,
        "strike": strike,
        "risk": {
            "stop_loss": null, "target": null, "trailing": null, "timed_trailing": null,
            "lock_and_trail": null, "check_on": { "type": "ltp" }
        },
        "reentry": null,
        "momentum": null,
        "on_stop_loss": { "open_lazy": [] },
        "on_target": { "open_lazy": [] }
    })
}

pub fn put_credit() -> Value {
    json!({
        "schema_version": 1,
        "name": "NIFTY put credit on candles",
        "description": "Sell the ATM put and buy the fourth strike below at 09:20; stop at 50% of the premium; exit at 15:10.",
        "kind": "builder",
        "underlying": { "type": "index", "name": "NIFTY" },
        "session": { "start": "09:15:00", "end": "15:30:00" },
        "strategy_type": { "type": "intraday" },
        "capital": { "source": "run" },
        "selection_price": "ltp",
        "on_unresolved_leg": "skip_day",
        "parameters": {},
        "timing": {
            "entry": { "at": "09:20:00" },
            "exit_time": "15:10:00",
            "no_reentry_after": "15:00:00"
        },
        "filters": {
            "dte": null, "weekdays": null, "vix": null, "regimes": null, "excluded_dates": null
        },
        "legs": [put("pe_short", "sell", "ATM"), put("pe_hedge", "buy", "OTM4")],
        "lazy_legs": [],
        "leg_settings": { "square_off": "partial", "trail_to_breakeven": null },
        "overall_risk": {
            "stop_loss": { "type": "premium_pct", "value": 50 },
            "target": null, "trailing": null, "lock_and_trail": null,
            "daily_limits": null, "hybrid_stop_loss": null,
            "check_on": { "type": "ltp" }
        },
        "overall_reentry": null,
        "entry": { "type": "at_time" },
        "exit_conditions": [],
        "slippage": { "pct_of_premium": null }
    })
}

pub fn on_a_stock(symbol: &str, legs: Value) -> Value {
    let mut json = put_credit();
    json["name"] = json!(format!("{symbol} on candles"));
    json["underlying"] = json!({ "type": "stock", "symbol": symbol });
    json["legs"] = legs;
    json["overall_risk"] = Value::Null;
    json["timing"] = json!({
        "entry": { "at": "09:16:00" },
        "exit_time": "09:17:00",
        "no_reentry_after": "09:17:00"
    });
    json
}

pub const TRAIL: &str = "highest(spot + 0 * leg(\"pe_short\").premium, 375m) >= last_when(leg(\"pe_short\").premium > 0 and first_known(leg(\"pe_short\").premium[1], 0) == 0, spot, 375m) + 50 and spot + 75 <= highest(spot + 0 * leg(\"pe_short\").premium, 375m)";

pub fn trailed() -> Document {
    exiting_on(TRAIL)
}

pub fn exiting_on(condition: &str) -> Document {
    let mut json = put_credit();
    json["legs"] = json!([put("pe_short", "sell", "ATM")]);
    json["overall_risk"] = Value::Null;
    json["exit_conditions"] = json!([{ "exit": "all", "expr": condition }]);
    read_only(&json)
}

pub fn spiked(threshold: u32) -> Document {
    spiked_on("spot", threshold)
}

pub fn spiked_on(series: &str, threshold: u32) -> Document {
    let mut json = entering_on(&format!(
        "spike(\"{series}\", 5m, 2, 5m).up >= param(\"k\")"
    ));
    json["parameters"] = json!({ "k": { "value": threshold } });
    read_only(&json)
}

pub fn entering_on(condition: &str) -> Value {
    let mut json = put_credit();
    json["legs"] = json!([put("pe_short", "sell", "ATM")]);
    json["overall_risk"] = Value::Null;
    json["timing"]["entry"] = json!({ "between": ["09:20:00", "15:00:00"] });
    json["entry"] = json!({ "type": "condition", "expr": condition, "max_entries": 1 });
    json
}

pub fn with_fyers_iv(candles: CandleRun<'_>) -> CandleRun<'_> {
    CandleRun {
        iv: Some(IvForm::Fyers),
        ..candles
    }
}
