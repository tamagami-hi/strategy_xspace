use crate::archive::chain::columns::{Column, PriceField, Side};
use crate::archive::layout::Underlying;
use crate::backtest::candle::CandleRun;
use crate::backtest::ohlc_support::{
    OhlcBench, WEDNESDAY, candles, ohlc_fields, put_credit, run_week,
};
use crate::backtest::record::RUN_FILE;
use crate::backtest::support::read_only;
use crate::candles::iv::{EntryIvForm, IvForm};
use crate::candles::path::PathOrder;
use crate::candles::replay_day::CandleReplayDay;
use crate::results::daily::DAILY_FILE;
use crate::results::entry_iv::{EntryIv, read_entry_ivs};
use crate::results::events::EVENTS_FILE;
use crate::results::fills::FILLS_FILE;
use crate::results::trades::TRADES_FILE;
use crate::tables::RiskFreeRateRow;
use serde_json::{Value, json};
use std::fs;
use time::macros::date;

const RATE: RiskFreeRateRow = RiskFreeRateRow {
    id: 7,
    effective_from: date!(2026 - 01 - 01),
    rate_ppb: 65_000_000,
};
const MINUTE: u64 = 60;
const PERCENT: f64 = 100.0;

struct Ran {
    kept: Vec<EntryIv>,
    files: Vec<Vec<u8>>,
    candles: Value,
}

fn ran(iv: Option<IvForm>, entry_iv: Option<EntryIvForm>, rates: &[RiskFreeRateRow]) -> Ran {
    let root = run_week();
    let mut bench = OhlcBench::new();
    bench.rates = rates.to_vec();
    let on = CandleRun {
        iv,
        entry_iv,
        ..candles(&root, PathOrder::Adverse)
    };
    let document = read_only(&put_credit());
    let (folder, result) = bench.run(&document, ohlc_fields(WEDNESDAY, WEDNESDAY), &on);
    assert!(result.is_ok(), "{result:?}");
    let read = |name: &str| fs::read(folder.path().join(name)).unwrap();
    let record: Value = serde_json::from_slice(&read(RUN_FILE)).unwrap();
    Ran {
        kept: read_entry_ivs(folder.path()).unwrap(),
        files: [FILLS_FILE, TRADES_FILE, DAILY_FILE, EVENTS_FILE]
            .map(read)
            .to_vec(),
        candles: record["candles"].clone(),
    }
}

fn saved_by_fyers(second: u64) -> f64 {
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let ltp = [Column::Price(PriceField::Ltp)];
    let day = CandleReplayDay::open_index(&run_week(), nifty, WEDNESDAY, &ltp).unwrap();
    let frame = day.closed_by(second).unwrap();
    assert_eq!(day.second(frame), second);
    let spot = day.spot(frame).close().unwrap();
    let nearest = |at: &usize| (day.strikes()[*at] - spot).abs();
    let atm = (0..day.strikes().len()).min_by_key(nearest).unwrap();
    let iv = |side| day.leg(frame, side, atm).unwrap().iv().unwrap();
    (iv(Side::Call) + iv(Side::Put)) / 2.0 / PERCENT
}

#[test]
fn neither_choice_nor_none_changes_a_trade_a_fill_the_profit_or_an_event() {
    for iv in [None, Some(IvForm::Fyers), Some(IvForm::Black76Frames)] {
        let before = ran(iv, None, &[RATE]);
        assert!(!before.kept.is_empty());
        for form in [EntryIvForm::Own, EntryIvForm::Fyers] {
            assert_eq!(
                ran(iv, Some(form), &[RATE]).files,
                before.files,
                "{iv:?} {form:?}"
            );
        }
    }
}

#[test]
fn our_own_is_worked_out_at_the_entry_itself_whatever_iv_the_strategy_reads() {
    let frames = ran(Some(IvForm::Black76Frames), None, &[RATE]).kept;
    assert!(frames.iter().all(|row| row.atm_iv.is_some()), "{frames:?}");
    for iv in [None, Some(IvForm::Fyers), Some(IvForm::Black76)] {
        assert_eq!(
            ran(iv, Some(EntryIvForm::Own), &[RATE]).kept,
            frames,
            "{iv:?}"
        );
    }
    let without_rate = ran(None, Some(EntryIvForm::Own), &[]);
    assert!(without_rate.kept.iter().all(|row| row.atm_iv.is_none()));
    assert_eq!(without_rate.files, ran(None, None, &[]).files);
}

#[test]
fn fyers_is_that_of_the_last_minute_that_had_closed_and_never_a_later_one() {
    for iv in [None, Some(IvForm::Black76Frames)] {
        let kept = ran(iv, Some(EntryIvForm::Fyers), &[]).kept;
        assert!(!kept.is_empty());
        for row in kept {
            let second = row.ts as u64 / 1_000;
            assert_ne!(second % MINUTE, 0, "the entry is inside a minute");
            let expected = saved_by_fyers(second - second % MINUTE);
            assert!(
                (row.atm_iv.unwrap() - expected).abs() < 1e-12,
                "{row:?} {expected}"
            );
        }
    }
}

#[test]
fn run_json_names_the_choice_and_a_run_stored_before_it_has_none() {
    let stored = json!({ "path": "adverse", "slippage_paise": 50, "iv": null });
    assert_eq!(ran(None, None, &[]).candles, stored);
    for form in [EntryIvForm::Own, EntryIvForm::Fyers] {
        let mut named = stored.clone();
        named["entry_iv"] = json!(form.name());
        assert_eq!(ran(None, Some(form), &[]).candles, named);
        assert_eq!(EntryIvForm::from_name(form.name()), Some(form));
    }
    assert_eq!(EntryIvForm::from_name("black76"), None);
}
