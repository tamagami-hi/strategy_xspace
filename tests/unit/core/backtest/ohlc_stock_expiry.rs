use crate::archive::source::opens::take;
use crate::backtest::candle_trials::stock_spot_tests::swept_on;
use crate::backtest::input::RunError;
use crate::backtest::ohlc_stock_support::{DAY, future, run_document_in, sids, stock_bench};
use crate::backtest::ohlc_support::{SLIPPAGE, ohlc_fields, on_a_stock};
use crate::candles::support::copied;
use crate::results::daily::{DAILY_FILE, DailyRow, DataSource, DayStatus};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, FillReason};
use crate::results::table::read_table;
use crate::results::trades::{TRADES_FILE, Trade};
use crate::spec::series::BarTimeframe;
use serde_json::{Value, json};
use std::os::unix::fs::symlink;
use std::path::Path;
use tempfile::TempDir;

const EQUITY: &str = "1MIN/EQUITY/NSE/2026/2026-10-29.bin.zst";
const FUTURES: &str = "1MIN/FUTURES/NSE/M_M/2026/2026-10-29.bin.zst";
const LISTED: &[u8] = b"2026-11-24";
const LAST_CASH_PRICE: i64 = 320_240;

fn expiring_that_day() -> TempDir {
    let root = copied(&sids());
    let file = root.path().join(FUTURES);
    let mut raw = zstd::decode_all(std::fs::read(&file).unwrap().as_slice()).unwrap();
    let at = raw.windows(LISTED.len()).position(|text| text == LISTED);
    let at = at.unwrap();
    raw[at..at + LISTED.len()].copy_from_slice(b"2026-10-29");
    std::fs::write(&file, zstd::encode_all(raw.as_slice(), 1).unwrap()).unwrap();
    root
}

fn held(edit: impl FnOnce(&mut Value)) -> Value {
    let mut json = on_a_stock("M&M", json!([future()]));
    json["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:17:00" });
    json["timing"]["exit_time"] = Value::Null;
    json["timing"]["no_reentry_after"] = Value::Null;
    edit(&mut json);
    json
}

struct Ran {
    fills: Vec<Fill>,
    trades: Vec<Trade>,
    settlement: Option<Value>,
    unknown: Vec<String>,
    cycles_left_out: Vec<Value>,
    days_left_out: usize,
    day: DailyRow,
    equity_read: u32,
}

fn ran_at(root: &Path, json: Value, bar: BarTimeframe) -> Ran {
    let mut fields = ohlc_fields(DAY, DAY);
    fields.bar_timeframe = Some(bar);
    take(root);
    let (folder, result) = run_document_in(root, &stock_bench(), ("M&M", json), (fields, SLIPPAGE));
    let days_left_out = result.unwrap().left_out.len();
    let read = take(root);
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    let said = |kind: &str| {
        let named = events.iter().filter(|event| event.kind == kind);
        named
            .map(|event| serde_json::from_str::<Value>(&event.detail).unwrap())
            .collect::<Vec<_>>()
    };
    let unknown = said("spot_unknown").into_iter();
    let mut days: Vec<DailyRow> = read_table(&folder.path().join(DAILY_FILE)).unwrap();
    Ran {
        fills: read_table(&folder.path().join(FILLS_FILE)).unwrap(),
        trades: read_table(&folder.path().join(TRADES_FILE)).unwrap(),
        settlement: said("settlement").pop(),
        unknown: unknown
            .map(|detail| detail["why"].as_str().unwrap().to_string())
            .collect(),
        cycles_left_out: said("cycle_left_out"),
        days_left_out,
        day: days.remove(0),
        equity_read: read
            .iter()
            .filter(|(path, _)| path.starts_with("1MIN/EQUITY"))
            .map(|(_, count)| count.decodes())
            .sum(),
    }
}

fn ran(root: &Path, json: Value) -> Ran {
    ran_at(root, json, BarTimeframe::M1)
}

#[test]
fn a_stock_s_future_held_through_its_expiry_settles_at_the_stock_s_own_last_price() {
    let root = expiring_that_day();
    let ran = ran(root.path(), held(|_| {}));
    let settled = &ran.fills[1];
    assert_eq!(settled.reason, FillReason::Expiry);
    assert_eq!(settled.fill_price, LAST_CASH_PRICE);
    assert!(settled.settlement_approximate);
    let gross = (LAST_CASH_PRICE - ran.fills[0].fill_price) * 200;
    assert_eq!(ran.trades[0].gross_pnl, Some(gross));
    let detail = ran.settlement.unwrap();
    assert_eq!(detail["source"], "STOCKS/M&M/spot");
    assert_eq!(detail["exercise_basis"], "delivery");
    assert_eq!(detail["unknown"], Value::Null);
    assert_eq!(ran.equity_read, 1);
    assert_eq!((ran.day.spot_open, ran.day.spot_close), (None, None));
}

#[test]
fn it_settles_as_a_strategy_that_already_reads_the_stock_s_spot_does_at_every_bar() {
    let root = expiring_that_day();
    for bar in [BarTimeframe::M1, BarTimeframe::M3] {
        let plain = ran_at(root.path(), held(|_| {}), bar);
        let far = json!({ "type": "underlying", "value_paise": 90_000 });
        let reading = held(|json| json["legs"][0]["risk"]["stop_loss"] = far);
        let reading = ran_at(root.path(), reading, bar);
        assert_eq!(plain.fills, reading.fills, "{bar:?}");
        assert_eq!(plain.settlement, reading.settlement, "{bar:?}");
        assert_eq!((plain.equity_read, reading.equity_read), (1, 1));
    }
}

#[test]
fn a_day_no_future_expires_opens_no_cash_file() {
    let root = copied(&sids());
    let ran = ran(root.path(), held(|_| {}));
    assert_eq!(ran.equity_read, 0);
    assert!(ran.settlement.is_none());
}

#[test]
fn an_expiry_with_no_cash_candle_leaves_the_settlement_unknown_and_named() {
    let root = expiring_that_day();
    std::fs::remove_file(root.path().join(EQUITY)).unwrap();
    let ran = ran(root.path(), held(|_| {}));
    assert_eq!(ran.fills.len(), 1);
    assert_eq!(ran.trades[0].gross_pnl, None);
    assert_eq!(ran.settlement.unwrap()["unknown"], "no_settlement_spot");
    let why =
        "no NSE:M&M-EQ candle in the EQUITY file of 2026-10-29, whose price is the stock's spot";
    assert_eq!(ran.unknown, [why]);
}

fn refused_cash_file(root: &Path) {
    let other = root.join("1MIN/FUTURES/NSE/M_M/2026/2026-10-29.bin.zst");
    std::fs::copy(other, root.join(EQUITY)).unwrap();
}

fn damaged_cash_file(root: &Path) {
    std::fs::write(root.join(EQUITY), b"not a day").unwrap();
}

#[test]
fn an_expiry_day_on_which_nothing_expiring_is_held_never_opens_the_cash_file() {
    let root = expiring_that_day();
    damaged_cash_file(root.path());
    let gone_by_the_close = held(|json| {
        json["strategy_type"] = json!({ "type": "intraday" });
        json["timing"]["exit_time"] = json!("09:17:00");
        json["timing"]["no_reentry_after"] = json!("09:17:00");
    });
    let next_month = held(|json| json["legs"][0]["instrument"]["slot"] = json!("mid"));
    let never_enters = held(|json| {
        json["timing"]["entry"] = json!({ "between": ["09:15:00", "09:17:00"] });
        json["entry"] = json!({ "type": "condition", "expr": "mtm > 99999", "max_entries": 1 });
    });
    for (json, fills) in [(gone_by_the_close, 2), (next_month, 1), (never_enters, 0)] {
        let ran = ran(root.path(), json);
        assert_eq!((ran.equity_read, ran.fills.len()), (0, fills));
        assert!(ran.settlement.is_none() && ran.unknown.is_empty());
        assert_ne!(ran.day.status, DayStatus::NoData);
    }
}

fn walked_with_its_exit_unpriced(ran: &Ran) {
    assert_eq!((ran.days_left_out, ran.fills.len()), (0, 1));
    assert_eq!(ran.fills[0].reason, FillReason::Entry);
    let unknown = &ran.settlement.as_ref().unwrap()["unknown"];
    assert_eq!(unknown, "no_settlement_spot");
    assert_eq!(ran.unknown.len(), 1);
    assert_eq!(ran.cycles_left_out.len(), 1);
    assert_eq!(ran.cycles_left_out[0]["legs"], json!(["fut"]));
    assert_eq!(ran.cycles_left_out[0]["entered"], "2026-10-29");
    assert_eq!((ran.day.status, ran.day.net_pnl), (DayStatus::NoData, None));
    assert_eq!(ran.day.data_source, Some(DataSource::Candles));
}

#[test]
fn a_refused_or_damaged_cash_file_costs_the_position_it_would_settle_and_never_the_day_s_walk() {
    for damage in [refused_cash_file, damaged_cash_file] {
        let root = expiring_that_day();
        damage(root.path());
        let ran = ran(root.path(), held(|_| {}));
        walked_with_its_exit_unpriced(&ran);
        let why = "EQUITY/NSE/2026/2026-10-29.bin.zst is refused";
        assert!(ran.unknown[0].contains(why), "{:?}", ran.unknown);
        std::fs::remove_file(root.path().join(EQUITY)).unwrap();
        let missing = self::ran(root.path(), held(|_| {}));
        walked_with_its_exit_unpriced(&missing);
        assert_eq!((ran.day, ran.fills), (missing.day, missing.fills));
    }
}

#[test]
fn a_cash_file_the_disk_will_not_read_fails_the_run_that_holds_a_future_through_its_expiry() {
    let root = expiring_that_day();
    let file = root.path().join(EQUITY);
    std::fs::remove_file(&file).unwrap();
    symlink("/proc/self/mem", &file).unwrap();
    let asked = (ohlc_fields(DAY, DAY), SLIPPAGE);
    let ran = run_document_in(root.path(), &stock_bench(), ("M&M", held(|_| {})), asked);
    let failed = matches!(&ran.1, Err(RunError::DayFailed { date, cause }) if *date == DAY && cause.contains("EQUITY"));
    assert!(failed, "{:?}", ran.1);
}

#[test]
fn swept_futures_that_expire_together_read_the_cash_file_once() {
    let root = expiring_that_day();
    let specs = [
        held(|_| {}),
        held(|json| json["legs"][0]["lots"] = json!(2)),
    ];
    for threads in [1, 3] {
        let (folders, read) = swept_on(root.path(), &specs, threads);
        assert_eq!(read.get(EQUITY), Some(&1), "{read:?}");
        for folder in folders {
            let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
            assert_eq!(fills[1].fill_price, LAST_CASH_PRICE);
        }
    }
}
