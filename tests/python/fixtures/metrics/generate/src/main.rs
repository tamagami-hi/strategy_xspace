use ssp_core::metrics::report::{Metrics, ViewBasis, ViewFacts, compute};
use ssp_core::metrics::value::Metric;
use ssp_core::results::json::read_json;
use ssp_core::results::summary::TrialSummary;
use ssp_core::results::table::{read_table, write_table};
use ssp_core::results::view::{ViewDay, ViewRecord, ViewTrade};
use ssp_core::spec::values::{ParamValue, ParamValues};
use std::collections::BTreeMap;
use std::path::Path;

fn metrics_of(folder: &Path) -> Metrics {
    let days: Vec<ViewDay> = read_table(&folder.join("daily.parquet")).unwrap();
    let trades: Vec<ViewTrade> = read_table(&folder.join("trades.parquet")).unwrap();
    let record: ViewRecord = read_json(&folder.join("view.json")).unwrap();
    let facts = ViewFacts {
        fills: trades.len() * 2,
        lots: trades.len() as i64,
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
    compute(&days, &trades, facts, basis)
}

fn summary(folder: &Path, path: &Path) {
    let metrics = serde_json::to_string(&metrics_of(folder)).unwrap();
    let chosen = ParamValues::from([
        ("sl_pct".to_string(), ParamValue::Number("25".to_string())),
        ("entry".to_string(), ParamValue::Text("09:20:00".to_string())),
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
        trial("0192f5a0-0000-7000-8000-0000000000d2", 1, Some(true), Some(3)),
    ];
    write_table(path, &rows).unwrap();
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    if arguments[1] == "summary" {
        summary(Path::new(&arguments[2]), Path::new(&arguments[3]));
        return;
    }
    let metrics = metrics_of(Path::new(&arguments[1]));
    println!("{}", serde_json::to_string_pretty(&metrics).unwrap());
}
