use serde_json::Value;
use ssp_core::instrument::InstrumentKey;
use ssp_core::metrics::counted::counted;
use ssp_core::metrics::joint::RunFiles;
use ssp_core::metrics::positions::{Books, Positions, positions};
use ssp_core::metrics::report::{Metrics, ViewBasis, ViewFacts, compute};
use ssp_core::metrics::value::Metric;
use ssp_core::results::fills::FillReason;
use ssp_core::results::json::read_json;
use ssp_core::results::positions::POSITIONS_FILE;
use ssp_core::results::settings::DayOfWeek;
use ssp_core::results::summary::TrialSummary;
use ssp_core::results::table::{read_table, write_table};
use ssp_core::results::trades::Trade;
use ssp_core::results::view::{ViewDay, ViewRecord, ViewTrade};
use ssp_core::spec::validate::validate;
use ssp_core::spec::values::{ParamValue, ParamValues};
use std::collections::BTreeMap;
use std::path::Path;
use time::Date;

fn metrics_of(folder: &Path) -> Metrics {
    let days: Vec<ViewDay> = read_table(&folder.join("daily.parquet")).unwrap();
    let trades: Vec<ViewTrade> = read_table(&folder.join("trades.parquet")).unwrap();
    let record: ViewRecord = read_json(&folder.join("view.json")).unwrap();
    let counted = Positions {
        lots: Ok(trades.len() as i64),
        ..positions(&trades, &Books::one(), &RunFiles::none())
    };
    let facts = ViewFacts {
        fills: trades.len() * 2,
        brokerage_plan: false,
        unverified_rates: false,
        slippage_pct_set: true,
    };
    let basis = ViewBasis {
        capital_paise: record.capital_paise,
        benchmark_sharpe: None,
        risk_free_rates: &record.risk_free_rates,
        sessions_per_year: record.sessions_per_year,
        trades_index: true,
        charges_by_component: BTreeMap::new(),
        intraday_max_drawdown: Metric::paise(None, 0),
    };
    compute(&days, &counted, facts, basis)
}

fn kept_trade(row: &Value) -> ViewTrade {
    let whole = |key: &str| row[key].as_i64().unwrap();
    let nano = |key: &str| row[key].as_str().unwrap().parse::<i128>().unwrap();
    let date = time::macros::format_description!("[year]-[month]-[day]");
    let entry_date = Date::parse(row["entry_date"].as_str().unwrap(), date).unwrap();
    let trade = Trade {
        trade_id: whole("trade_id") as u32,
        leg: whole("leg") as u16,
        key: InstrumentKey::parse("FUT:NFO:NIFTY:2026-11-24").unwrap(),
        underlying: "NIFTY".to_string(),
        option_type: None,
        strike: None,
        expiry: None,
        dte: row["dte"].as_i64().map(|dte| dte as i16),
        entry_ts: whole("entry_ts"),
        exit_ts: row["exit_ts"].as_i64(),
        entry_date,
        weekday: DayOfWeek::of(entry_date),
        side: ssp_core::results::fills::Side::Sell,
        quantity: 0,
        entry_price: 0,
        exit_price: None,
        gross_pnl: row["gross_pnl"].as_i64(),
        spread_slippage: row["spread_slippage"].as_i64(),
        charges: Some(nano("charges_nano")),
        net_pnl: Some(nano("net_pnl_nano")),
        mae: whole("mae"),
        mfe: whole("mfe"),
        holding_seconds: row["holding_seconds"].as_i64().map(|held| held as i32),
        exit_reason: FillReason::Signal,
        re_entry_count: 0,
        entry_fill_id: whole("entry_fill_id") as u32,
        exit_fill_id: row["exit_fill_id"].as_i64().map(|id| id as u32),
        vix_entry: None,
    };
    ViewTrade {
        trade,
        pct_slippage: None,
    }
}

fn positions_of(trades: &Path, document: &Path, out: &Path) {
    let kept: Value = serde_json::from_str(&std::fs::read_to_string(trades).unwrap()).unwrap();
    let trades: Vec<ViewTrade> = kept["trades"]
        .as_array()
        .unwrap()
        .iter()
        .map(kept_trade)
        .collect();
    let text = std::fs::read_to_string(document).unwrap();
    let document = validate(&text)
        .document
        .expect("the operator's document validates");
    let found = positions(&trades, &Books::of(&document), &RunFiles::none());
    write_table(&out.join(POSITIONS_FILE), &found.rows).unwrap();
    let figures = counted(&[], &found, false);
    println!("{}", serde_json::to_string_pretty(&figures).unwrap());
}

fn summary(folder: &Path, path: &Path) {
    let metrics = serde_json::to_string(&metrics_of(folder)).unwrap();
    let chosen = ParamValues::from([
        ("sl_pct".to_string(), ParamValue::Number("25".to_string())),
        (
            "entry".to_string(),
            ParamValue::Text("09:20:00".to_string()),
        ),
    ]);
    let parameters = serde_json::to_string(&chosen).unwrap();
    let trial = |run_id: &str, index, is_oos, window_index| TrialSummary {
        run_id: run_id.to_string(),
        trial_index: index,
        is_oos,
        window_index,
        parameters: parameters.clone(),
        metrics: metrics.clone(),
    };
    let rows = [
        trial("0192f5a0-0000-7000-8000-0000000000d1", 0, None, None),
        trial(
            "0192f5a0-0000-7000-8000-0000000000d2",
            1,
            Some(true),
            Some(3),
        ),
    ];
    write_table(path, &rows).unwrap();
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    if arguments[1] == "positions" {
        let at = |place: usize| Path::new(&arguments[place]);
        positions_of(at(2), at(3), at(4));
        return;
    }
    if arguments[1] == "summary" {
        summary(Path::new(&arguments[2]), Path::new(&arguments[3]));
        return;
    }
    let metrics = metrics_of(Path::new(&arguments[1]));
    println!("{}", serde_json::to_string_pretty(&metrics).unwrap());
}
