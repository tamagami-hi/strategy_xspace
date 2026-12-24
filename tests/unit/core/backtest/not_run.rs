use super::*;
use crate::backtest::input::FillModel;
use crate::results::settings::SpecialSessions;
use crate::spec::series::BarTimeframe;
use crate::spec::validate::validate;
use serde_json::{Value, json};
use std::fs;
use tempfile::TempDir;
use time::macros::date;

struct Bench {
    archive: TempDir,
    candles: TempDir,
}

impl Bench {
    fn new(archive: &[&str], candles: &[&str]) -> Self {
        let bench = Self {
            archive: tempfile::tempdir().unwrap(),
            candles: tempfile::tempdir().unwrap(),
        };
        for (root, files) in [(&bench.archive, archive), (&bench.candles, candles)] {
            for file in files {
                let path = root.path().join(format!("{file}.bin.zst"));
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, b"").unwrap();
            }
        }
        bench
    }

    fn found(&self, document: &Document, fields: &RunFields) -> Vec<(Reason, Vec<String>)> {
        let folders = Folders {
            archive: self.archive.path(),
            candles: Some(self.candles.path()),
        };
        let named = days_not_run(document, fields, folders);
        named
            .into_iter()
            .map(|one| (one.reason, one.dates))
            .collect()
    }
}

fn fields(mode: DataMode, bar: Option<BarTimeframe>) -> RunFields {
    RunFields {
        date_from: date!(2026 - 10 - 01),
        date_to: date!(2026 - 10 - 31),
        data_mode: mode,
        bar_timeframe: bar,
        fill_model: FillModel::NextTouch,
        fill_delay_seconds: None,
        capital_paise: None,
        benchmark_sharpe: None,
        include_untrusted_days: false,
        special_sessions: SpecialSessions::default(),
    }
}

fn seconds() -> RunFields {
    fields(DataMode::PerSecond, None)
}

fn minutes(bar: BarTimeframe) -> RunFields {
    fields(DataMode::Ohlc, Some(bar))
}

fn hybrid() -> RunFields {
    fields(DataMode::Hybrid, Some(BarTimeframe::M1))
}

fn document(underlying: Value, instruments: &[Value]) -> Document {
    let mut json = crate::backtest::ohlc_support::on_a_stock("M&M", json!([]));
    json["underlying"] = underlying;
    let legs = instruments.iter().enumerate().map(|(at, instrument)| {
        let option = instrument["type"] == "option";
        let strike = match option {
            true => json!({ "type": "strike_type", "selection": "ATM" }),
            false => Value::Null,
        };
        crate::backtest::ohlc_support::leg(&format!("leg{at}"), instrument.clone(), "sell", strike)
    });
    json["legs"] = legs.collect();
    let checked = validate(&json.to_string());
    checked
        .document
        .unwrap_or_else(|| panic!("{:?}", checked.issues))
}

fn nifty() -> Document {
    let index = json!({ "type": "index", "name": "NIFTY" });
    document(index, &[json!({ "type": "option", "side": "PE" })])
}

fn stock(instruments: &[Value]) -> Document {
    document(json!({ "type": "stock", "symbol": "M&M" }), instruments)
}

fn equity() -> Value {
    json!({ "type": "equity" })
}

fn future() -> Value {
    json!({ "type": "future", "slot": "current" })
}

fn dates(days: &[u8]) -> Vec<String> {
    days.iter().map(|day| format!("2026-10-{day:02}")).collect()
}

const CHAIN: &str = "1MIN/CHAIN/NSE/NIFTY/2026/2026-10-";

#[test]
fn a_seconds_run_names_the_days_the_candles_alone_hold_within_its_range() {
    let bench = Bench::new(
        &["INDICES/NIFTY/2026-10-20", "INDICES/BANKNIFTY/2026-10-21"],
        &[
            "1MIN/CHAIN/NSE/NIFTY/2026/2026-09-30",
            &format!("{CHAIN}19"),
            &format!("{CHAIN}20"),
            &format!("{CHAIN}21"),
            "1MIN/INDEX/NSE/NIFTY/2026/2026-10-22",
        ],
    );
    assert_eq!(
        bench.found(&nifty(), &seconds()),
        [(Reason::OnlyCandles, dates(&[19]))]
    );
    assert_eq!(bench.found(&nifty(), &hybrid()), []);
}

#[test]
fn a_minutes_run_names_the_days_the_archive_alone_holds_of_its_own_index() {
    let bench = Bench::new(
        &[
            "INDICES/NIFTY/2026-10-20",
            "INDICES/NIFTY/2026-10-23",
            "INDICES/NIFTY/2026-10-26",
            "INDICES/BANKNIFTY/2026-10-27",
        ],
        &[
            &format!("{CHAIN}20"),
            "5MIN/CHAIN/NSE/NIFTY/2026/2026-10-23",
        ],
    );
    let found = |bar| bench.found(&nifty(), &minutes(bar));
    assert_eq!(
        found(BarTimeframe::M1),
        [(Reason::OnlyArchive, dates(&[26]))]
    );
    assert_eq!(
        found(BarTimeframe::M5),
        [(Reason::OnlyArchive, dates(&[26]))]
    );
}

#[test]
fn a_stock_run_names_the_days_whose_candles_hold_only_what_it_does_not_trade() {
    let bench = Bench::new(
        &["STOCKS/2026-10-28", "STOCKS/2026-10-30"],
        &[
            "1MIN/EQUITY/NSE/2026/2026-10-29",
            "1MIN/FUTURES/NSE/M_M/2026/2026-10-27",
            "1MIN/FUTURES/NSE/M_M/2026/2026-10-28",
            "1MIN/FUTURES/NSE/M_M/2026/2026-10-29",
        ],
    );
    let on_minutes = |legs: &[Value]| bench.found(&stock(legs), &minutes(BarTimeframe::M1));
    let archive = |days: &[u8]| (Reason::OnlyArchive, dates(days));
    let others = |days: &[u8]| (Reason::OtherInstruments, dates(days));
    assert_eq!(on_minutes(&[equity()]), [archive(&[28, 30]), others(&[27])]);
    assert_eq!(on_minutes(&[future()]), [archive(&[30])]);
    assert_eq!(on_minutes(&[equity(), future()]), [archive(&[30])]);
    let on_both = bench.found(&stock(&[equity()]), &hybrid());
    assert_eq!(on_both, [others(&[27])]);
    let per_second = bench.found(&stock(&[equity()]), &seconds());
    assert_eq!(per_second, [(Reason::OnlyCandles, dates(&[29]))]);
}

#[test]
fn what_a_sweep_can_vary_of_a_leg_changes_no_day() {
    let bench = Bench::new(
        &["STOCKS/2026-10-28", "STOCKS/2026-10-30"],
        &[
            "1MIN/EQUITY/NSE/2026/2026-10-27",
            "1MIN/FUTURES/NSE/M_M/2026/2026-10-28",
        ],
    );
    let of_slot = |slot: &str| {
        let leg = json!({ "type": "future", "slot": slot });
        bench.found(&stock(&[leg]), &minutes(BarTimeframe::M1))
    };
    let expected = [
        (Reason::OnlyArchive, dates(&[30])),
        (Reason::OtherInstruments, dates(&[27])),
    ];
    for slot in ["current", "mid", "far"] {
        assert_eq!(of_slot(slot), expected, "{slot}");
    }
    let mut spec = crate::backtest::ohlc_support::on_a_stock("M&M", json!([]));
    let kind = json!({ "type": { "param": "kind" } });
    spec["legs"] = json!([crate::backtest::ohlc_support::leg(
        "one",
        kind,
        "sell",
        Value::Null
    )]);
    spec["parameters"] =
        json!({ "kind": { "value": "equity", "sweep": { "values": ["equity"] } } });
    let checked = validate(&spec.to_string());
    assert!(checked.document.is_none(), "a leg's type is never swept");
}

#[test]
fn a_day_no_source_could_run_the_strategy_on_is_not_named_as_left_out() {
    let bench = Bench::new(
        &["STOCKS/2026-10-28"],
        &["1MIN/CHAIN/NSE/M_M/2026/2026-10-29", &format!("{CHAIN}29")],
    );
    let option = json!({ "type": "option", "side": "CE" });
    let options = stock(std::slice::from_ref(&option));
    assert_eq!(bench.found(&options, &minutes(BarTimeframe::M1)), []);
    let index = json!({ "type": "index", "name": "NIFTY" });
    let with_a_future = document(index, &[option, future()]);
    assert_eq!(bench.found(&with_a_future, &seconds()), []);
}

#[test]
fn folders_that_cannot_be_listed_are_said_and_no_candle_folder_names_nothing() {
    let bench = Bench::new(&["INDICES/NIFTY/2026-10-20"], &[]);
    let folders = Folders {
        archive: bench.archive.path(),
        candles: None,
    };
    assert_eq!(days_not_run(&nifty(), &seconds(), folders), []);
    let file = bench
        .archive
        .path()
        .join("INDICES/NIFTY/2026-10-20.bin.zst");
    let folders = Folders {
        archive: &file,
        candles: None,
    };
    let said = days_not_run(&nifty(), &seconds(), folders);
    assert_eq!((said[0].reason, said.len()), (Reason::Unread, 1));
    assert!(
        said[0].detail.contains("could not be listed"),
        "{}",
        said[0].detail
    );
}
