use crate::archive::source::opens::take;
use crate::backtest::ohlc_stock_support::{DAY, future, run_document_in, sids, stock_bench};
use crate::backtest::ohlc_support::{SLIPPAGE, ohlc_fields, on_a_stock};
use crate::candles::support::copied;
use crate::results::daily::{DAILY_FILE, DailyRow};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, FillReason};
use crate::results::table::read_table;
use crate::results::trades::{TRADES_FILE, Trade};
use crate::spec::series::BarTimeframe;
use serde_json::{Value, json};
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
    day: DailyRow,
    equity_read: u32,
}

fn ran_at(root: &Path, json: Value, bar: BarTimeframe) -> Ran {
    let mut fields = ohlc_fields(DAY, DAY);
    fields.bar_timeframe = Some(bar);
    take(root);
    let (folder, result) = run_document_in(root, &stock_bench(), ("M&M", json), (fields, SLIPPAGE));
    result.unwrap();
    let read = take(root);
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    let settled = events.into_iter().find(|event| event.kind == "settlement");
    let mut days: Vec<DailyRow> = read_table(&folder.path().join(DAILY_FILE)).unwrap();
    Ran {
        fills: read_table(&folder.path().join(FILLS_FILE)).unwrap(),
        trades: read_table(&folder.path().join(TRADES_FILE)).unwrap(),
        settlement: settled.map(|event| serde_json::from_str(&event.detail).unwrap()),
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
}
