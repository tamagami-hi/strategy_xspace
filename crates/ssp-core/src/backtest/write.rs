use super::days::Simulated;
use super::record::{ANALYSIS_DIR, BASE_VIEW, RUN_FILE, RunRecord};
use crate::adjust::view::Adjusted;
use crate::metrics::report::METRICS_FILE;
use crate::results::ResultsError;
use crate::results::daily::DAILY_FILE;
use crate::results::entry_iv::ENTRY_IV_FILE;
use crate::results::equity::EQUITY_FILE;
use crate::results::events::EVENTS_FILE;
use crate::results::fills::FILLS_FILE;
use crate::results::floors::{SALE_FLOORS_FILE, SaleFloors};
use crate::results::json::write_json;
use crate::results::orders::{BROKERAGE_ORDERS_FILE, BrokerageOrders};
use crate::results::path::PATH_FILE;
use crate::results::positions::POSITIONS_FILE;
use crate::results::table::write_table;
use crate::results::trades::TRADES_FILE;
use crate::results::view::{FILL_TICKS_FILE, FillTicks, VIEW_DIR, VIEW_FILE};
use std::fs;
use std::path::Path;

pub fn write_trial(
    folder: &Path,
    simulated: &Simulated,
    record: &RunRecord,
    base: &Adjusted,
) -> Result<(), ResultsError> {
    fs::create_dir_all(folder)?;
    write_table(&folder.join(FILLS_FILE), &simulated.fills)?;
    write_table(&folder.join(TRADES_FILE), &simulated.trades)?;
    write_table(&folder.join(DAILY_FILE), &simulated.days)?;
    write_table(&folder.join(PATH_FILE), &simulated.path)?;
    write_json(&folder.join(RUN_FILE), record)?;
    write_json(&folder.join(METRICS_FILE), &base.metrics)?;
    write_base_view(folder, base)
}

fn write_base_view(folder: &Path, base: &Adjusted) -> Result<(), ResultsError> {
    let view = folder.join(ANALYSIS_DIR).join(BASE_VIEW).join(VIEW_DIR);
    fs::create_dir_all(&view)?;
    write_json(&view.join(VIEW_FILE), &base.record)?;
    write_table(&view.join(DAILY_FILE), &base.days)?;
    write_table(&view.join(TRADES_FILE), &base.trades)?;
    write_table(&view.join(POSITIONS_FILE), &base.positions)?;
    write_json(&view.join(METRICS_FILE), &base.metrics)?;
    let ticks = FillTicks {
        ticks: base.fill_ticks.clone(),
    };
    write_json(&view.join(FILL_TICKS_FILE), &ticks)?;
    Ok(())
}

pub fn write_run(
    folder: &Path,
    simulated: &Simulated,
    record: &RunRecord,
    base: &Adjusted,
) -> Result<(), ResultsError> {
    write_table(&folder.join(FILLS_FILE), &simulated.fills)?;
    write_table(&folder.join(TRADES_FILE), &simulated.trades)?;
    write_table(&folder.join(DAILY_FILE), &simulated.days)?;
    write_table(&folder.join(EQUITY_FILE), &simulated.equity)?;
    write_table(&folder.join(PATH_FILE), &simulated.path)?;
    write_table(&folder.join(EVENTS_FILE), &simulated.events)?;
    write_table(&folder.join(ENTRY_IV_FILE), &simulated.entry_ivs)?;
    let orders = BrokerageOrders {
        fills: simulated.brokerage_orders.clone(),
    };
    write_json(&folder.join(BROKERAGE_ORDERS_FILE), &orders)?;
    let floors = SaleFloors {
        floors: simulated.floors.clone(),
    };
    write_json(&folder.join(SALE_FLOORS_FILE), &floors)?;
    write_json(&folder.join(RUN_FILE), record)?;
    write_json(&folder.join(METRICS_FILE), &base.metrics)?;
    write_base_view(folder, base)
}
