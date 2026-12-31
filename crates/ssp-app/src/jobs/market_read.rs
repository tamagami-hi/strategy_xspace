use crate::db::analysis_rows::{self, AnalysisRow};
use crate::db::{runs, tables};
use crate::jobs::analysis::{self, FAILED};
use crate::jobs::builder::{run_folder, text};
use crate::jobs::queue::{self, JobRow, Kind};
use crate::jobs::runner::{Handler, Outcome, StopOnDrop};
use crate::jobs::transcode::LIMIT_BYTES;
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use ssp_core::backtest::record::{ANALYSIS_DIR, BASE_VIEW};
use ssp_core::exposure::attribution::{Attribution, Given, STEP_SECONDS};
use ssp_core::exposure::both::Both;
use ssp_core::exposure::day::Market;
use ssp_core::exposure::held_on::run::HeldOnRun;
use ssp_core::exposure::held_on::{HeldOn, HeldOnGiven};
use ssp_core::exposure::market_time::MarketTime;
use ssp_core::exposure::step::{Place, read_market};
use ssp_core::exposure::stored::StoredView;
use ssp_core::margin::rows::MarginRecord;
use ssp_core::margin::stored as margins;
use ssp_core::margin::walk::{self as margin, margin_days};
use ssp_core::results::view::VIEW_DIR;
use ssp_core::smile::part::{self as smile, SmileDays};
use ssp_core::span::folder::{SpanFolder, TABLES_FOLDER};
use ssp_core::store::day_source::StoreAccess;
use ssp_core::tables::{HolidayRow, RiskFreeRateRow, SessionRow};
use ssp_core::whatif::clock::LeastDays;
use ssp_core::whatif::held::Tables;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use time::{Date, OffsetDateTime};
use tokio::sync::watch;
use uuid::Uuid;

pub const ATTRIBUTION: &str = "attribution";
pub const SMILE: &str = "smile";
pub const MARGIN: &str = "margin";
pub const NO_SPAN_FILES: &str = "the SPAN files are not configured, so no margin is worked out";
const READS_MARKET: [&str; 3] = [ATTRIBUTION, SMILE, MARGIN];

pub struct MarketRead {
    pub pool: PgPool,
    pub archive: PathBuf,
    pub app_data: PathBuf,
    pub cache: Option<PathBuf>,
    pub span: Option<PathBuf>,
    pub candles: Option<PathBuf>,
}

pub enum ReadEnd<'a> {
    Done,
    Failed(&'a str),
    Cancelled,
    Queued,
}

struct Request {
    kind: String,
    view_name: String,
    run: PathBuf,
    view: PathBuf,
    output: PathBuf,
    archive: PathBuf,
    store: Option<StoreAccess>,
    candles: Option<PathBuf>,
    span: Option<SpanFolder>,
    sessions: Vec<SessionRow>,
    holidays: Vec<HolidayRow>,
    rates: Vec<RiskFreeRateRow>,
}

pub fn reads_market(kind: &str) -> bool {
    READS_MARKET.contains(&kind)
}

pub fn folder_name(view: &str, kind: &str) -> String {
    format!("{view}-{kind}")
}

pub fn analysis_of(row: &JobRow) -> Option<Uuid> {
    if row.kind != Kind::MarketRead.name() {
        return None;
    }
    row.target.0.get("analysis_id")?.as_str()?.parse().ok()
}

pub fn handler(step: Arc<MarketRead>) -> Handler {
    Arc::new(move |job| {
        let step = step.clone();
        Box::pin(async move { step.attempt(job).await.unwrap_or_else(Outcome::Failed) })
    })
}

fn view_name(row: &AnalysisRow) -> String {
    row.adjustment_id
        .map_or(BASE_VIEW.to_string(), |id| id.to_string())
}

fn read_view(
    request: &Request,
    progress: &mut dyn FnMut(usize, usize),
    stop: &AtomicBool,
) -> Result<(), String> {
    if !reads_market(&request.kind) {
        return Err(format!("a {} analysis reads no market data", request.kind));
    }
    if request.kind == MARGIN {
        return read_margin(request, progress, stop);
    }
    let stored = StoredView::read(&request.run, &request.view).map_err(text)?;
    match request.kind.as_str() {
        SMILE => read_smile(request, &stored, progress, stop),
        _ => read_attribution(request, &stored, progress, stop),
    }
}

fn read_margin(
    request: &Request,
    progress: &mut dyn FnMut(usize, usize),
    stop: &AtomicBool,
) -> Result<(), String> {
    let folder = request.span.as_ref().ok_or(NO_SPAN_FILES)?;
    let stored = margins::read_view(&request.run, &request.view).map_err(text)?;
    let given = margin::Given {
        kind: stored.kind,
        trades: &stored.trades,
        days: &stored.days,
        exchange: stored.exchange,
        sessions: &request.sessions,
        holidays: &request.holidays,
        folder,
    };
    let walked = margin_days(&given, progress, stop).map_err(text)?;
    let (underlying, exchange) = (&stored.underlying, stored.exchange.name());
    let record = MarginRecord::of(&request.view_name, underlying, exchange, &walked);
    let stored = stored_days(folder);
    margins::write_days(
        &request.view,
        &request.output,
        &record,
        &walked.days,
        &stored,
    )
    .map_err(text)
}

fn stored_days(folder: &SpanFolder) -> Value {
    let dates = folder
        .dates()
        .inspect_err(|error| tracing::warn!("market_read: the SPAN days were not listed: {error}"))
        .unwrap_or_default();
    json!({
        "stored_from": dates.first().map(Date::to_string),
        "stored_to": dates.last().map(Date::to_string),
    })
}

fn read_smile(
    request: &Request,
    stored: &StoredView,
    progress: &mut dyn FnMut(usize, usize),
    stop: &AtomicBool,
) -> Result<(), String> {
    let part = SmileDays::new(smile::Given {
        view: &request.view_name,
        underlying: &stored.underlying,
        days: &stored.days,
        rates: &request.rates,
        sessions: &request.sessions,
    });
    let place = Place {
        view: &request.view,
        output: &request.output,
        sources: smile::sources(&stored.underlying, &request.archive),
        store: request.store.as_ref(),
        minutes: None,
    };
    read_market(part, place, progress, stop).map_err(text)
}

fn market_time(request: &Request, stored: &StoredView) -> Option<MarketTime> {
    let candles = request.candles.as_deref()?;
    let tables = Tables {
        sessions: &request.sessions,
        rates: &request.rates,
        holidays: &request.holidays,
        admin_sha256: "",
    };
    let read = MarketTime::of_a_run(stored, candles, (tables, LeastDays::PLAN))?;
    let read = read.inspect_err(|why| tracing::warn!("attribution: by the calendar: {why}"));
    read.ok()
}

fn read_attribution(
    request: &Request,
    stored: &StoredView,
    progress: &mut dyn FnMut(usize, usize),
    stop: &AtomicBool,
) -> Result<(), String> {
    let time = market_time(request, stored);
    let part = Attribution::new(Given {
        view: &request.view_name,
        holdings: stored.holdings(),
        days: &stored.days,
        market: Market {
            exchange: stored.exchange,
            rates: &request.rates,
            sessions: &request.sessions,
            step_seconds: STEP_SECONDS,
            time: time.as_ref(),
        },
        candle_folder: request.candles.is_some(),
    });
    let run = HeldOnRun::read(&request.run).map_err(text)?;
    let held_on = HeldOn::new(HeldOnGiven {
        trades: &stored.trades,
        days: &stored.days,
        run: &run,
        kind: stored.kind,
        candle_folder: request.candles.is_some(),
    });
    let candles = request.candles.as_deref();
    let place = Place {
        view: &request.view,
        output: &request.output,
        sources: stored.sources(&request.archive),
        store: request.store.as_ref(),
        minutes: candles.map(|root| stored.minute_days(root)),
    };
    read_market(Both::new(part, held_on), place, progress, stop).map_err(text)
}

impl MarketRead {
    async fn request(&self, row: &AnalysisRow) -> Result<Request, String> {
        let [run] = row.subject_ids[..] else {
            return Err("a market read is of one run".to_string());
        };
        let found = runs::by_id(&self.pool, run).await.map_err(text)?;
        let found = found.ok_or("the run is gone")?;
        let folder = run_folder(&self.app_data, found.owner_id, run);
        let view_name = view_name(row);
        let view = folder.join(ANALYSIS_DIR).join(&view_name).join(VIEW_DIR);
        Ok(Request {
            kind: row.kind.clone(),
            view_name,
            run: folder,
            view,
            output: self.app_data.join(&row.output_path),
            archive: self.archive.clone(),
            store: self.cache.as_ref().map(|cache| StoreAccess {
                cache: cache.clone(),
                limit: LIMIT_BYTES,
                allow_untrusted: found.include_untrusted_days,
            }),
            candles: self.candles.clone(),
            span: self
                .span
                .as_ref()
                .map(|span| SpanFolder::new(span.clone(), self.app_data.join(TABLES_FOLDER))),
            sessions: tables::sessions(&self.pool).await.map_err(text)?,
            holidays: tables::holidays(&self.pool).await.map_err(text)?,
            rates: tables::risk_free_rates(&self.pool).await.map_err(text)?,
        })
    }

    async fn attempt(&self, job: JobRow) -> Result<Outcome, String> {
        let analysis = analysis_of(&job).ok_or("the job names no analysis")?;
        let row = analysis_rows::by_id(&self.pool, analysis).await;
        let row = row.map_err(text)?.ok_or("the analysis is gone")?;
        let request = self.request(&row).await?;
        let stop = Arc::new(AtomicBool::new(false));
        let _stop_on_drop = StopOnDrop(stop.clone());
        let (progress, mut reported) = watch::channel(None::<(usize, usize)>);
        let mut task = tokio::task::spawn_blocking(move || {
            let mut report = |done: usize, total: usize| {
                progress.send_replace(Some((done, total)));
            };
            read_view(&request, &mut report, &stop)
        });
        let mut listening = true;
        let read = loop {
            tokio::select! {
                ended = &mut task => break ended.map_err(text)?,
                changed = reported.changed(), if listening => {
                    if changed.is_err() {
                        listening = false;
                        continue;
                    }
                    let step = *reported.borrow_and_update();
                    if let Some((done, total)) = step {
                        self.report(&job, done, total).await;
                    }
                }
            }
        };
        read?;
        Ok(Outcome::Done(None))
    }

    async fn report(&self, job: &JobRow, done: usize, total: usize) {
        let progress = json!({ "days_done": done, "days_total": total });
        if let Err(error) = queue::set_progress(&self.pool, job.id, &progress).await {
            tracing::warn!("market_read: progress not written: {error}");
        }
    }
}

async fn set_status(
    connection: &mut PgConnection,
    analysis: Uuid,
    status: &str,
) -> sqlx::Result<()> {
    sqlx::query("update analyses set status = $2 where id = $1")
        .bind(analysis)
        .bind(status)
        .execute(connection)
        .await?;
    Ok(())
}

pub async fn mark_running(connection: &mut PgConnection, analysis: Uuid) -> sqlx::Result<()> {
    set_status(connection, analysis, "running").await
}

async fn queue_worker(
    connection: &mut PgConnection,
    analysis: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    let owner: Option<Uuid> = sqlx::query_scalar("select owner_id from analyses where id = $1")
        .bind(analysis)
        .fetch_optional(&mut *connection)
        .await?;
    let Some(owner) = owner else {
        return Ok(());
    };
    let target = json!({ "analysis_id": analysis });
    queue::enqueue(connection, Some(owner), Kind::Analysis, &target, now).await?;
    Ok(())
}

pub async fn mirror(
    connection: &mut PgConnection,
    data: Option<&Path>,
    analysis: Uuid,
    end: ReadEnd<'_>,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    match end {
        ReadEnd::Queued => set_status(connection, analysis, "queued").await,
        ReadEnd::Done => {
            set_status(connection, analysis, "queued").await?;
            queue_worker(connection, analysis, now).await
        }
        ReadEnd::Failed(error) => {
            analysis::ended(connection, data, analysis, FAILED, Some(error), now).await
        }
        ReadEnd::Cancelled => {
            analysis::ended(connection, data, analysis, "cancelled", None, now).await
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/jobs/market_read.rs"]
mod tests;
