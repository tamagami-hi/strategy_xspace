use ssp_core::metrics::report::{ViewBasis, ViewFacts, compute};
use ssp_core::metrics::value::Metric;
use ssp_core::results::json::read_json;
use ssp_core::results::table::read_table;
use ssp_core::results::view::{ViewDay, ViewRecord, ViewTrade};
use std::collections::BTreeMap;
use std::path::Path;

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let folder = Path::new(&arguments[1]);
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
        risk_free_rates: &record.risk_free_rates,
        sessions_per_year: record.sessions_per_year,
        trades_index: true,
        charges_by_component: BTreeMap::new(),
        intraday_max_drawdown: Metric::paise(None, 0),
    };
    let metrics = compute(&days, &trades, facts, basis);
    println!("{}", serde_json::to_string_pretty(&metrics).unwrap());
}
