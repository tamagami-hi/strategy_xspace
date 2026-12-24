use crate::db::runs::RunRow;
use crate::db::{freeze_rows, stock_splits, tables, tick_sizes};
use crate::jobs::builder::{Builder, run_of, text};
use crate::jobs::charged::{self, BROKERAGE_ROWS, CHARGE_ROWS, FREEZE_ROWS, LOT_SIZE_ROWS};
use crate::jobs::market;
use crate::jobs::queue::{self, JobRow, Kind};
use crate::jobs::transcode::LIMIT_BYTES;
use serde_json::{Value, json};
use ssp_core::archive::layout::{Underlying, list_chain_days};
use ssp_core::backtest::RunSummary;
use ssp_core::backtest::input::RunFields;
use ssp_core::backtest::matrix;
use ssp_core::costs::brokerage::Plan;
use ssp_core::costs::freeze::{FreezeRow, Freezes};
use ssp_core::costs::ticks::TickRow;
use ssp_core::market_table::minutes::MinuteRow;
use ssp_core::market_table::rows::MarketRow;
use ssp_core::metrics::report::UNVERIFIED_RATES;
use ssp_core::scan::source_of;
use ssp_core::spec::document::{Document, Underlying as Named};
use ssp_core::splits::StockSplit;
use ssp_core::store::day_source::StoreAccess;
use ssp_core::tables::{
    BrokeragePlanRow, ChargeRow, HolidayRow, LotSizeRow, RiskFreeRateRow, SessionRow,
};

pub(crate) struct Charged {
    pub(crate) charges: Vec<ChargeRow>,
    pub(crate) brokerage: Vec<BrokeragePlanRow>,
    pub(crate) lot_sizes: Vec<LotSizeRow>,
    pub(crate) freezes: Vec<FreezeRow>,
}

pub(crate) struct Tables {
    pub(crate) sessions: Vec<SessionRow>,
    pub(crate) lot_sizes: Vec<LotSizeRow>,
    pub(crate) charges: Vec<ChargeRow>,
    pub(crate) plan: Option<(String, Vec<BrokeragePlanRow>)>,
    pub(crate) freezes: Vec<FreezeRow>,
    pub(crate) ticks: Vec<TickRow>,
    pub(crate) risk_free_rates: Vec<RiskFreeRateRow>,
    pub(crate) market_rows: Vec<MarketRow>,
    pub(crate) minute_rows: Vec<MinuteRow>,
    pub(crate) holidays: Vec<HolidayRow>,
    pub(crate) splits: Vec<StockSplit>,
}

impl Tables {
    pub(crate) fn plan<'a>(&'a self, underlying: &'a str) -> Option<Plan<'a>> {
        Plan::of(self.plan.as_ref(), Freezes::of(underlying, &self.freezes))
    }

    pub(crate) fn charged(&self) -> Charged {
        Charged {
            charges: self.charges.clone(),
            brokerage: self
                .plan
                .as_ref()
                .map(|(_, rows)| rows.clone())
                .unwrap_or_default(),
            lot_sizes: self.lot_sizes.clone(),
            freezes: self.freezes.clone(),
        }
    }
}

pub(crate) fn summary_of(
    summary: &RunSummary,
    folder: &str,
    bytes: Option<u64>,
    charged: &Charged,
) -> Result<Value, String> {
    let unverified = summary
        .metrics
        .labels
        .iter()
        .any(|label| label == UNVERIFIED_RATES);
    let used = &summary.rows;
    Ok(json!({
        "folder": folder,
        "days_total": summary.days_total,
        "days_traded": summary.days_traded,
        "left_out": serde_json::to_value(&summary.left_out).map_err(text)?,
        "metrics": serde_json::to_value(&summary.metrics).map_err(text)?,
        "rows": serde_json::to_value(used).map_err(text)?,
        CHARGE_ROWS: charged::charges_used(&charged.charges, &used.charges)?,
        BROKERAGE_ROWS: charged::brokerage_used(&charged.brokerage, &used.brokerage)?,
        LOT_SIZE_ROWS: charged::lots_used(&charged.lot_sizes, &used.lot_sizes)?,
        FREEZE_ROWS: charged::freezes_used(&charged.freezes, &used.freeze_quantities)?,
        "unknown_charges": summary.unknown_charges,
        "cost_rows_unverified": unverified,
        "results_bytes": bytes,
    }))
}

impl Builder {
    pub(crate) fn store_of(&self, fields: &RunFields) -> Option<StoreAccess> {
        self.cache.as_ref().map(|cache| StoreAccess {
            cache: cache.clone(),
            limit: LIMIT_BYTES,
            allow_untrusted: fields.include_untrusted_days,
        })
    }

    pub(crate) async fn tables(&self, run: &RunRow, document: &Document) -> Result<Tables, String> {
        let pool = &self.pool;
        let underlying = Underlying::from_name(matrix::name(document));
        let market_rows = underlying.map_or_else(Vec::new, |underlying| {
            market::market_rows(&self.app_data, underlying)
        });
        let minute_rows = underlying.map_or_else(Vec::new, |underlying| {
            market::minute_rows(&self.app_data, underlying)
        });
        let plan = match run.brokerage_plan_id {
            None => None,
            Some(plan) => Some(
                tables::brokerage_plan(pool, plan)
                    .await
                    .map_err(text)?
                    .ok_or("the run's brokerage plan is gone")?,
            ),
        };
        Ok(Tables {
            sessions: tables::sessions(pool).await.map_err(text)?,
            lot_sizes: tables::lot_sizes(pool).await.map_err(text)?,
            charges: tables::charges(pool).await.map_err(text)?,
            plan,
            freezes: freeze_rows::freeze_rows(pool).await.map_err(text)?,
            ticks: tick_sizes::tick_rows(pool).await.map_err(text)?,
            risk_free_rates: tables::risk_free_rates(pool).await.map_err(text)?,
            market_rows,
            minute_rows,
            holidays: tables::holidays(pool).await.map_err(text)?,
            splits: stock_splits::rows(pool).await.map_err(text)?,
        })
    }

    pub(crate) async fn awaiting(
        &self,
        job: &JobRow,
        document: &Document,
        fields: &RunFields,
    ) -> Result<bool, String> {
        let Named::Index { name } = &document.underlying else {
            return Ok(false);
        };
        let Some(underlying) = Underlying::from_name(name) else {
            return Ok(false);
        };
        let scans = self.catalogues.scans().unwrap_or_default();
        let listing = list_chain_days(&self.archive, Some(underlying)).map_err(text)?;
        let source = source_of(underlying);
        let pending = listing.days.iter().any(|day| {
            (fields.date_from..=fields.date_to).contains(&day.date)
                && scans.state(day.date, &source).is_none()
        });
        if !pending {
            return Ok(false);
        }
        let last = queue::last_finished(&self.pool, Kind::MarketScan)
            .await
            .map_err(text)?;
        if last.is_some_and(|last| last >= job.created_at) {
            return Ok(false);
        }
        if !queue::has_pending(&self.pool, Kind::MarketScan)
            .await
            .map_err(text)?
        {
            let mut connection = self.pool.acquire().await.map_err(text)?;
            let target = json!({ "for_run": run_of(job) });
            let now = self.clock.now();
            queue::enqueue(&mut connection, None, Kind::MarketScan, &target, now)
                .await
                .map_err(text)?;
        }
        Ok(true)
    }
}
