use crate::check_run::Given;
use crate::check_run_report::Refused;
use ssp_core::adjust::view::{Run, Stored, adjust_run};
use ssp_core::backtest::matrix;
use ssp_core::backtest::record::{RUN_FILE, RunRecord};
use ssp_core::backtest::session::traded_underlying;
use ssp_core::costs::charges::Tables;
use ssp_core::metrics::positions::Books;
use ssp_core::metrics::report::{Metrics, UNVERIFIED_RATES};
use ssp_core::results::daily::{DAILY_FILE, DailyRow};
use ssp_core::results::fills::{FILLS_FILE, Fill};
use ssp_core::results::floors::SaleFloors;
use ssp_core::results::json::read_json;
use ssp_core::results::path::{PATH_FILE, Stretch};
use ssp_core::results::settings::Settings;
use ssp_core::results::table::read_table;
use ssp_core::results::trades::{TRADES_FILE, Trade};
use ssp_core::results::view::RateUsed;
use ssp_core::spec::document::StrategyType;
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) struct Files {
    pub(crate) fills: Vec<Fill>,
    pub(crate) trades: Vec<Trade>,
    pub(crate) days: Vec<DailyRow>,
    pub(crate) path: Vec<Stretch>,
    pub(crate) floors: SaleFloors,
    pub(crate) record: RunRecord,
}

impl Files {
    pub(crate) fn read(folder: &Path) -> Result<Self, Refused> {
        let refused =
            |error: ssp_core::results::ResultsError| Refused::other("results", error.to_string());
        let record: RunRecord = read_json(&folder.join(RUN_FILE)).map_err(refused)?;
        Ok(Self {
            fills: read_table(&folder.join(FILLS_FILE)).map_err(refused)?,
            trades: read_table(&folder.join(TRADES_FILE)).map_err(refused)?,
            days: read_table(&folder.join(DAILY_FILE)).map_err(refused)?,
            path: read_table(&folder.join(PATH_FILE)).map_err(refused)?,
            floors: SaleFloors::read(folder).map_err(refused)?,
            record,
        })
    }
}

pub(crate) fn adjusted(
    given: &Given,
    base: &Metrics,
    rates: &[RateUsed],
    stored: &Files,
    settings: &Settings,
) -> Result<Metrics, Refused> {
    let (_, exchange) = traded_underlying(&given.document).map_err(|error| Refused::of(&error))?;
    let kind = matrix::kind(&given.document).map_err(|error| Refused::of(&error))?;
    let own = &given.rows.charges;
    let stood = stored.record.stand_ins.as_ref();
    let stood = stood.map(|stood| stood.charge_rows(own));
    let run = Run {
        exchange,
        kind,
        tables: Tables {
            charges: stood.as_ref().unwrap_or(own),
            plan: None,
        },
        unverified_rates: base.labels.iter().any(|label| label == UNVERIFIED_RATES),
        capital_paise: None,
        benchmark_sharpe: None,
        risk_free_rates: rates.to_vec(),
        strategy: given.strategy.clone(),
        intraday: given.document.strategy_type == StrategyType::Intraday,
        books: Books::of(&given.document),
        special_days: BTreeSet::new(),
        floors: stored.floors.clone(),
        session_dte: stored.record.session_dte.clone(),
    };
    let record = &stored.record;
    let stored = Stored {
        fills: &stored.fills,
        trades: &stored.trades,
        days: &stored.days,
        path: &stored.path,
    };
    Ok(adjust_run(&stored, settings, &run, record).metrics)
}
