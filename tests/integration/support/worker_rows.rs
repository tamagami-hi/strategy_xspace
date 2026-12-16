use ssp_core::instrument::InstrumentKey;
use ssp_core::market_table::rows::MarketRow;
use ssp_core::results::daily::{DailyRow, DataSource, DayStatus};
use ssp_core::results::entry_iv::EntryIv;
use ssp_core::results::equity::EquityPoint;
use ssp_core::results::events::Event;
use ssp_core::results::fills::{ChargeComponents, DecisionPrices, Fill, FillReason, Side};
use ssp_core::results::settings::{DayOfWeek, Settings, SlippageScope};
use ssp_core::results::trades::{OptionType, Trade};
use ssp_core::results::view::{RateUsed, StrategyVersion, ViewDay, ViewRecord, ViewTrade};
use std::collections::BTreeMap;
use time::macros::date;
use time::{Date, Duration};

const FIRST_DAY: Date = date!(2026 - 10 - 12);
const OPEN_MS: i64 = 1_791_776_700_000;
const DAY_MS: i64 = 86_400_000;
const NANO: i128 = 1_000_000_000;
const BIG_NANO: i128 = 12_345_678_901_234_567_890_123;
const CHARGES_PAISE: i64 = 7_800;
const PCT_PAISE: i64 = 1_250;
const FILLED: &str = "OPT:NFO:NIFTY:2026-10-13:2455000:CE";
const OTHER: &str = "SOPT:NFO:M&M:2026-12-29:350000:CE";
const TRADED: &str = "OPT:NFO:NIFTY:2026-10-13:2455000:PE";

fn key(text: &str) -> InstrumentKey {
    InstrumentKey::parse(text).unwrap()
}

fn labels(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(kind, label)| (kind.to_string(), label.to_string()))
        .collect()
}

fn fill(fill_id: u32, reason: FillReason, side: Side, known: bool) -> Fill {
    let nano = |value: i128| known.then_some(value);
    Fill {
        fill_id,
        ts: OPEN_MS + i64::from(fill_id) * 1_000,
        date: FIRST_DAY,
        decision_ts: OPEN_MS + i64::from(fill_id) * 1_000 - 1_000,
        key: key(if known { FILLED } else { OTHER }),
        leg: if known { u16::MAX } else { 0 },
        side,
        opens: reason == FillReason::Entry,
        quantity: 65,
        lots: 1,
        lot_size: 65,
        lot_size_verified: known,
        fill_price: 10_250,
        decision: DecisionPrices {
            ltp: known.then_some(10_240),
            bid: None,
            ask: known.then_some(10_260),
        },
        spread_slippage: known.then_some(-650),
        charges: ChargeComponents {
            stt: nano(BIG_NANO),
            stt_on_exercise: nano(0),
            exchange_txn: nano(-1),
            sebi_fee: nano(6_662_500),
            stamp_duty: None,
            ipft: nano(0),
            clearing: nano(0),
            brokerage: nano(2_000_000_000),
            gst: nano(360_000_000),
        },
        fill_delay_seconds: i32::from(known) * 3,
        filled_at_decision_touch: known,
        unfilled_at_close: !known,
        displayed_qty: known.then_some(1_800),
        exceeded_displayed_qty: !known,
        settlement_approximate: known,
        reason,
    }
}

pub fn fills() -> Vec<Fill> {
    vec![
        fill(1, FillReason::Entry, Side::Sell, true),
        fill(2, FillReason::StopLoss, Side::Buy, false),
        fill(3, FillReason::Expiry, Side::Buy, true),
    ]
}

pub fn entry_ivs() -> Vec<EntryIv> {
    vec![
        EntryIv {
            fill_id: 1,
            ts: OPEN_MS + 1_000,
            atm_iv: Some(0.1234),
        },
        EntryIv {
            fill_id: 4,
            ts: OPEN_MS + 4_000,
            atm_iv: None,
        },
    ]
}

fn trade(trade_id: u32, closed: bool) -> Trade {
    Trade {
        trade_id,
        leg: 1,
        key: key(TRADED),
        underlying: "NIFTY".to_string(),
        option_type: closed.then_some(OptionType::Pe),
        strike: closed.then_some(2_455_000),
        expiry: closed.then_some(date!(2026 - 10 - 13)),
        dte: closed.then_some(1),
        entry_ts: OPEN_MS,
        exit_ts: closed.then_some(OPEN_MS + 3_600_000),
        entry_date: FIRST_DAY,
        weekday: DayOfWeek::Mon,
        side: Side::Sell,
        quantity: 65,
        entry_price: 10_250,
        exit_price: closed.then_some(9_000),
        gross_pnl: closed.then_some(81_250),
        spread_slippage: closed.then_some(-1_300),
        charges: closed.then_some(BIG_NANO),
        net_pnl: closed.then_some(-BIG_NANO),
        mae: -12_000,
        mfe: 95_000,
        holding_seconds: closed.then_some(3_600),
        exit_reason: if closed {
            FillReason::Target
        } else {
            FillReason::Expiry
        },
        re_entry_count: i16::from(!closed),
        entry_fill_id: trade_id,
        exit_fill_id: closed.then_some(u32::MAX),
        vix_entry: closed.then_some(1_235),
    }
}

pub fn run_trades() -> Vec<Trade> {
    vec![trade(1, true), trade(2, false)]
}

struct Day {
    date: Date,
    status: DayStatus,
    net: i64,
    removed_by: Option<&'static str>,
}

impl Day {
    fn traded(&self) -> bool {
        self.status == DayStatus::Traded
    }

    fn kept(&self) -> bool {
        matches!(self.status, DayStatus::Traded | DayStatus::NoTrade)
    }
}

fn days() -> Vec<Day> {
    let day = |offset: i64, status: DayStatus, net: i64, removed_by: Option<&'static str>| Day {
        date: FIRST_DAY + Duration::days(offset),
        status,
        net,
        removed_by,
    };
    vec![
        day(0, DayStatus::Traded, 412_350, None),
        day(1, DayStatus::Traded, -198_700, None),
        day(2, DayStatus::NoTrade, 0, None),
        day(3, DayStatus::Traded, 251_900, None),
        day(4, DayStatus::Traded, -87_500, None),
        day(7, DayStatus::Filtered, 0, Some("dte")),
        day(8, DayStatus::Traded, 523_000, None),
        day(9, DayStatus::NoData, 0, None),
        day(10, DayStatus::Traded, 166_450, None),
        day(11, DayStatus::AxisUntrusted, 0, None),
    ]
}

fn daily_row(day: &Day) -> DailyRow {
    let (traded, gap) = (day.traded(), day.status.is_gap());
    let known = |value: i64| (!gap).then_some(value);
    let offset = (day.date - FIRST_DAY).whole_days();
    let entry = OPEN_MS + offset * DAY_MS + 300_000;
    let (gross, charges) = if traded {
        (day.net + PCT_PAISE + CHARGES_PAISE, CHARGES_PAISE)
    } else {
        (0, 0)
    };
    DailyRow {
        date: day.date,
        status: day.status,
        trades: i32::from(traded),
        gross_pnl: known(gross),
        spread_slippage: known(if traded { 1_300 } else { 0 }),
        charges: known(charges),
        net_pnl: known(day.net),
        max_open_profit: if traded { day.net.max(0) + 20_000 } else { 0 },
        max_open_loss: if traded { day.net.min(0) - 15_000 } else { 0 },
        max_profit_ts: traded.then_some(entry + 600_000),
        max_loss_ts: traded.then_some(entry + 1_200_000),
        dte_nearest: (!gap).then_some((offset % 7) as i16),
        weekday: DayOfWeek::of(day.date),
        first_entry_ts: traded.then_some(entry),
        vix_open: known(1_230),
        vix_entry: traded.then_some(1_235),
        vix_close: known(1_240),
        regime_labels: if traded {
            labels(&[("trend", "up"), ("vix_bucket", "mid")])
        } else {
            BTreeMap::new()
        },
        spot_open: known(2_455_000),
        spot_close: known(2_456_100),
        gaps: i32::from(gap),
        data_source: (!gap).then_some(DataSource::Archive),
    }
}

pub fn run_days() -> Vec<DailyRow> {
    let mut rows: Vec<DailyRow> = days().iter().take(3).map(daily_row).collect();
    rows[2].data_source = Some(DataSource::Store);
    rows[2].regime_labels = labels(&[("gap", "flat")]);
    rows
}

pub fn view_days() -> Vec<ViewDay> {
    days()
        .iter()
        .map(|day| ViewDay {
            day: daily_row(day),
            kept: day.kept(),
            removed_by: day.removed_by.map(str::to_string),
            pct_slippage: (!day.status.is_gap()).then_some(if day.traded() {
                PCT_PAISE
            } else {
                0
            }),
        })
        .collect()
}

pub fn view_trades() -> Vec<ViewTrade> {
    days()
        .iter()
        .filter(|day| day.traded())
        .zip(1..)
        .map(|(day, trade_id)| {
            let row = daily_row(day);
            let mut kept = trade(trade_id, true);
            kept.entry_date = day.date;
            kept.weekday = row.weekday;
            kept.entry_ts = row.first_entry_ts.unwrap_or_default();
            kept.exit_ts = Some(kept.entry_ts + 3_600_000);
            kept.dte = row.dte_nearest;
            kept.gross_pnl = row.gross_pnl;
            kept.charges = row.charges.map(|paise| i128::from(paise) * NANO);
            kept.net_pnl = row.net_pnl.map(|paise| i128::from(paise) * NANO);
            ViewTrade {
                trade: kept,
                pct_slippage: Some(i128::from(PCT_PAISE) * NANO),
            }
        })
        .collect()
}

pub fn view_record() -> ViewRecord {
    ViewRecord {
        settings: Settings {
            slippage_pct_ppb: Some(5_000_000),
            slippage_scope: SlippageScope::EntryOnly,
            dte: Some(vec![0, 1, 2, 3, 4]),
            ..Settings::default()
        },
        capital_paise: Some(50_000_000),
        risk_free_rates: vec![RateUsed {
            id: 3,
            effective_from: date!(2026 - 06 - 06),
            rate_ppb: 55_000_000,
        }],
        sessions_per_year: Some(8.0 * 365.25 / 11.0),
        kept_days: 7,
        removed_days: BTreeMap::from([("dte".to_string(), 1)]),
        gap_days: 2,
        strategy: StrategyVersion {
            strategy_id: "0192f5a0-0000-7000-8000-000000000001".to_string(),
            version: 3,
        },
        ssp_core_version: "0.1.0".to_string(),
    }
}

pub fn equity() -> Vec<EquityPoint> {
    [
        (0, 0, 0, 1),
        (60_000, 0, -12_000, 1),
        (3_600_000, 81_250, 0, 0),
    ]
    .into_iter()
    .map(|(after, realised, unrealised, open)| EquityPoint {
        ts: OPEN_MS + after,
        date: FIRST_DAY,
        realised,
        unrealised,
        equity: realised + unrealised,
        open_positions: open,
    })
    .collect()
}

pub fn events() -> Vec<Event> {
    vec![
        Event {
            ts: OPEN_MS,
            date: FIRST_DAY,
            kind: "order".to_string(),
            leg: Some(1),
            key: Some(key(TRADED)),
            detail: r#"{"side":"sell","note":"₹ entry"}"#.to_string(),
        },
        Event {
            ts: OPEN_MS + 60_000,
            date: FIRST_DAY,
            kind: "gap".to_string(),
            leg: None,
            key: None,
            detail: "{}".to_string(),
        },
    ]
}

pub fn market() -> Vec<MarketRow> {
    vec![
        MarketRow {
            date: FIRST_DAY,
            spot_open: Some(2_455_000),
            spot_close: Some(2_456_100),
            vix_open: Some(1_230),
            vix_close: Some(1_240),
            realised_var_1s: Some(1.234_567_890_123_456_7e-5),
            atm_iv_open: Some(0.123_456_789_012_345_68),
            atm_iv_close: Some(0.118_75),
        },
        MarketRow {
            date: FIRST_DAY + Duration::days(1),
            spot_open: None,
            spot_close: Some(2_449_900),
            vix_open: None,
            vix_close: None,
            realised_var_1s: None,
            atm_iv_open: None,
            atm_iv_close: None,
        },
    ]
}
