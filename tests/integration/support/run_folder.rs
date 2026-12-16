use ssp_core::adjust::view::{Adjusted, Run, Stored, adjust};
use ssp_core::backtest::record::{ANALYSIS_DIR, BASE_VIEW};
use ssp_core::costs::charges::Tables;
use ssp_core::exchange::Exchange;
use ssp_core::instrument::InstrumentKey;
use ssp_core::metrics::positions::Books;
use ssp_core::metrics::report::METRICS_FILE;
use ssp_core::results::daily::{DAILY_FILE, DailyRow, DataSource, DayStatus};
use ssp_core::results::equity::{EQUITY_FILE, EquityPoint};
use ssp_core::results::events::{EVENTS_FILE, Event};
use ssp_core::results::fills::{
    ChargeComponents, DecisionPrices, FILLS_FILE, Fill, FillReason, Side,
};
use ssp_core::results::json::write_json;
use ssp_core::results::settings::{DayOfWeek, Settings};
use ssp_core::results::table::write_table;
use ssp_core::results::trades::{OptionType, TRADES_FILE, Trade};
use ssp_core::results::view::{StrategyVersion, VIEW_DIR, VIEW_FILE};
use ssp_core::tables::{ChargeRow, InstrumentKind};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use time::macros::{date, datetime};
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

pub const DAY_1: Date = date!(2026 - 09 - 01);
pub const DAY_2: Date = date!(2026 - 10 - 29);
const ENTRY_1: OffsetDateTime = datetime!(2026-09-01 09:20 +05:30);
const ENTRY_2: OffsetDateTime = datetime!(2026-10-29 09:20 +05:30);
const KEY: &str = "OPT:NFO:NIFTY:2026-11-03:2455000:CE";

fn key() -> InstrumentKey {
    InstrumentKey::parse(KEY).unwrap()
}

pub struct Finished {
    pub fills: Vec<Fill>,
    pub trades: Vec<Trade>,
    pub days: Vec<DailyRow>,
    pub equity: Vec<EquityPoint>,
    pub events: Vec<Event>,
    pub base: Adjusted,
}

pub fn view_folder(run: &Path, view: &str) -> PathBuf {
    run.join(ANALYSIS_DIR).join(view).join(VIEW_DIR)
}

fn fill(fill_id: u32, at: OffsetDateTime, side: Side, price: i64, reason: FillReason) -> Fill {
    let ms = at.unix_timestamp() * 1000;
    Fill {
        fill_id,
        ts: ms,
        date: at.date(),
        decision_ts: ms - 1000,
        key: key(),
        leg: 0,
        side,
        opens: reason == FillReason::Entry,
        quantity: 65,
        lots: 1,
        lot_size: 65,
        lot_size_verified: false,
        fill_price: price,
        decision: DecisionPrices {
            ltp: Some(price),
            bid: Some(price - 10),
            ask: Some(price + 10),
        },
        spread_slippage: Some(0),
        charges: ChargeComponents::default(),
        fill_delay_seconds: 0,
        filled_at_decision_touch: false,
        unfilled_at_close: false,
        displayed_qty: Some(1_800),
        exceeded_displayed_qty: false,
        settlement_approximate: false,
        reason,
    }
}

fn trade(trade_id: u32, dte: i16, entry: &Fill, exit: &Fill) -> Trade {
    let gross = (entry.fill_price - exit.fill_price) * entry.quantity;
    Trade {
        trade_id,
        leg: 0,
        key: key(),
        underlying: "NIFTY".to_string(),
        option_type: Some(OptionType::Ce),
        strike: Some(2_455_000),
        expiry: Some(entry.date + Duration::days(i64::from(dte))),
        dte: Some(dte),
        entry_ts: entry.ts,
        exit_ts: Some(exit.ts),
        entry_date: entry.date,
        weekday: DayOfWeek::of(entry.date),
        side: Side::Sell,
        quantity: entry.quantity,
        entry_price: entry.fill_price,
        exit_price: Some(exit.fill_price),
        gross_pnl: Some(gross),
        spread_slippage: Some(0),
        charges: None,
        net_pnl: None,
        mae: gross.min(0),
        mfe: gross.max(0),
        holding_seconds: Some(((exit.ts - entry.ts) / 1000) as i32),
        exit_reason: exit.reason,
        re_entry_count: 0,
        entry_fill_id: entry.fill_id,
        exit_fill_id: Some(exit.fill_id),
        vix_entry: Some(1_235),
    }
}

fn day(trade: &Trade) -> DailyRow {
    DailyRow {
        date: trade.entry_date,
        status: DayStatus::Traded,
        trades: 1,
        gross_pnl: trade.gross_pnl,
        spread_slippage: Some(0),
        charges: None,
        net_pnl: None,
        max_open_profit: trade.mfe,
        max_open_loss: trade.mae,
        max_profit_ts: trade.exit_ts,
        max_loss_ts: trade.exit_ts,
        dte_nearest: trade.dte,
        weekday: trade.weekday,
        first_entry_ts: Some(trade.entry_ts),
        vix_open: Some(1_230),
        vix_entry: trade.vix_entry,
        vix_close: Some(1_240),
        regime_labels: BTreeMap::new(),
        spot_open: Some(2_455_000),
        spot_close: Some(2_456_000),
        gaps: 0,
        data_source: Some(DataSource::Archive),
    }
}

fn points(trade: &Trade) -> Vec<EquityPoint> {
    let exit = trade.exit_ts.unwrap();
    vec![
        EquityPoint {
            ts: trade.entry_ts,
            date: trade.entry_date,
            realised: 0,
            unrealised: 0,
            equity: 0,
            open_positions: 1,
        },
        EquityPoint {
            ts: exit,
            date: trade.entry_date,
            realised: trade.gross_pnl.unwrap(),
            unrealised: 0,
            equity: trade.gross_pnl.unwrap(),
            open_positions: 0,
        },
    ]
}

fn event(at: i64, date: Date, kind: &str, detail: &str) -> Event {
    Event {
        ts: at,
        date,
        kind: kind.to_string(),
        leg: Some(0),
        key: Some(key()),
        detail: detail.to_string(),
    }
}

fn adjusted(
    fills: &[Fill],
    trades: &[Trade],
    days: &[DailyRow],
    charges: &[ChargeRow],
    settings: &Settings,
) -> Adjusted {
    let run = Run {
        exchange: Exchange::Nse,
        kind: InstrumentKind::IndexOption,
        tables: Tables {
            charges,
            plan: None,
        },
        unverified_rates: false,
        capital_paise: Some(50_000_000),
        benchmark_sharpe: None,
        risk_free_rates: Vec::new(),
        strategy: StrategyVersion {
            strategy_id: Uuid::nil().to_string(),
            version: 1,
        },
        intraday: true,
        books: Books::one(),
        special_days: Default::default(),
        floors: ssp_core::results::floors::SaleFloors::default(),
        session_dte: None,
    };
    adjust(
        &Stored {
            fills,
            trades,
            days,
            path: &[],
        },
        settings,
        &run,
    )
}

impl Finished {
    pub fn view(&self, charges: &[ChargeRow], settings: &Settings) -> Adjusted {
        adjusted(&self.fills, &self.trades, &self.days, charges, settings)
    }
}

pub fn write_view(run: &Path, name: &str, view: &Adjusted) {
    let folder = view_folder(run, name);
    fs::create_dir_all(&folder).unwrap();
    write_json(&folder.join(VIEW_FILE), &view.record).unwrap();
    write_table(&folder.join(DAILY_FILE), &view.days).unwrap();
    write_table(&folder.join(TRADES_FILE), &view.trades).unwrap();
}

pub fn base_settings() -> Settings {
    Settings {
        slippage_pct_ppb: Some(5_000_000),
        dte: Some((0..=6).collect()),
        ..Settings::default()
    }
}

pub fn finished_run(folder: &Path, charges: &[ChargeRow]) -> Finished {
    let fills = vec![
        fill(1, ENTRY_1, Side::Sell, 10_000, FillReason::Entry),
        fill(
            2,
            ENTRY_1 + Duration::minutes(30),
            Side::Buy,
            9_000,
            FillReason::Target,
        ),
        fill(3, ENTRY_2, Side::Sell, 10_000, FillReason::Entry),
        fill(
            4,
            ENTRY_2 + Duration::minutes(10),
            Side::Buy,
            12_000,
            FillReason::StopLoss,
        ),
    ];
    let trades = vec![
        trade(1, 1, &fills[0], &fills[1]),
        trade(2, 5, &fills[2], &fills[3]),
    ];
    let days: Vec<DailyRow> = trades.iter().map(day).collect();
    let equity: Vec<EquityPoint> = trades.iter().flat_map(points).collect();
    let events = vec![
        event(fills[0].decision_ts, DAY_1, "order", r#"{"side":"sell"}"#),
        event(fills[2].decision_ts, DAY_2, "order", r#"{"side":"sell"}"#),
        event(
            fills[3].decision_ts,
            DAY_2,
            "warning",
            r#"{"note":"stop hit"}"#,
        ),
    ];
    let base = adjusted(&fills, &trades, &days, charges, &base_settings());
    let finished = Finished {
        fills,
        trades,
        days,
        equity,
        events,
        base,
    };
    fs::create_dir_all(folder).unwrap();
    write_table(&folder.join(FILLS_FILE), &finished.fills).unwrap();
    write_table(&folder.join(TRADES_FILE), &finished.trades).unwrap();
    write_table(&folder.join(DAILY_FILE), &finished.days).unwrap();
    write_table(&folder.join(EQUITY_FILE), &finished.equity).unwrap();
    write_table(&folder.join(EVENTS_FILE), &finished.events).unwrap();
    write_json(&folder.join(METRICS_FILE), &finished.base.metrics).unwrap();
    write_view(folder, BASE_VIEW, &finished.base);
    finished
}
