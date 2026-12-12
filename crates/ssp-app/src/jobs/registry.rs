use crate::catalogue::{Catalogues, Sources};
use crate::clock::Clock;
use crate::jobs::market::{self, MarketInputs};
use crate::jobs::runner::{Handler, Outcome, StopOnDrop};
use crate::jobs::transcode;
use crate::register_report::candle_report;
use serde_json::{Value, json};
use sqlx::PgPool;
use ssp_core::registry::candles::register_candles;
use ssp_core::registry::rebuild::rebuild_check_with;
use ssp_core::registry::register::register_archive;
use ssp_core::registry::writer::RegistryWriter;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use time::Date;

pub const FOLDER: &str = "registry";
pub const STOPPED: &str = "registry_check stopped before it wrote every market row";
pub const REBUILD_CHECK: &str = "rebuild_check";

pub fn folder(app_data: &Path) -> PathBuf {
    app_data.join(FOLDER)
}

pub struct Registration {
    pub sources: Sources,
    pub app_data: PathBuf,
    pub catalogues: Arc<Catalogues>,
    pub pool: PgPool,
    pub clock: Arc<dyn Clock>,
    pub cache: Option<PathBuf>,
    pub candles: Option<PathBuf>,
}

pub fn handler(registration: Arc<Registration>) -> Handler {
    Arc::new(move |job| {
        let registration = registration.clone();
        Box::pin(async move {
            tracing::info!("registry_check: started, queued {}", job.target.0);
            let pool = &registration.pool;
            let inputs = match market::inputs(pool, &registration.app_data, &job.target.0).await {
                Ok(inputs) => inputs,
                Err(error) => return Outcome::Failed(error),
            };
            let sources = registration.sources.clone();
            let archive = sources.archive.clone();
            let stop = Arc::new(AtomicBool::new(false));
            let _stop_on_drop = StopOnDrop(stop.clone());
            let rebuild = job.target.0.get(REBUILD_CHECK).is_some();
            let candles = registration.candles.clone();
            let registered = tokio::task::spawn_blocking(move || {
                let (archive, registry) = (&sources.archive, &sources.registry);
                let candles = candles.as_deref();
                let summary = register(archive, candles, registry, &inputs, &stop)?;
                Ok(match rebuild {
                    true => with_rebuild(summary, archive, candles, registry),
                    false => summary,
                })
            })
            .await;
            let now = registration.clock.now();
            let catalogues = &registration.catalogues;
            if let Err(error) = catalogues
                .rebuild(&registration.pool, &registration.sources, now)
                .await
            {
                tracing::warn!("registry_check: the catalogue was not rebuilt: {error}");
            }
            match registered {
                Ok(Ok(summary)) => {
                    if let Some(cache) = &registration.cache
                        && let Err(error) =
                            transcode::queue_days(pool, cache, &archive, catalogues, &summary, now)
                                .await
                    {
                        tracing::warn!("registry_check: no transcode was queued: {error}");
                    }
                    Outcome::Done(Some(summary))
                }
                Ok(Err(error)) => Outcome::Failed(error),
                Err(error) => Outcome::Failed(format!("registration failed: {error}")),
            }
        })
    })
}

fn with_rebuild(
    mut summary: Value,
    archive: &Path,
    candles: Option<&Path>,
    registry: &Path,
) -> Value {
    let rebuild = rebuild_check_with(archive, candles, registry);
    summary["rebuild"] = json!({
        "reproduced": rebuild.reproduced(),
        "source_days": rebuild.source_days,
        "keys": rebuild.keys,
        "withdrawn": rebuild.withdrawn,
        "difference": rebuild.difference.map(|difference| difference.detail),
    });
    summary
}

pub fn register(
    archive: &Path,
    candles: Option<&Path>,
    registry: &Path,
    inputs: &MarketInputs,
    stop: &AtomicBool,
) -> Result<Value, String> {
    fs::create_dir_all(registry)
        .map_err(|error| format!("could not make {}: {error}", registry.display()))?;
    let mut writer = RegistryWriter::open(registry).map_err(|error| error.to_string())?;
    if writer.opened().created {
        tracing::info!("registry_check: created {}", writer.log_path().display());
    }
    let registration = register_archive(archive, &mut writer).map_err(|error| error.to_string())?;
    if !registration.indices_found {
        tracing::warn!(
            "registry_check: {} has no INDICES folder, so nothing was registered",
            archive.display()
        );
    }
    let candles = match candles {
        Some(root) => {
            let registered = register_candles(root, &mut writer).map_err(|e| e.to_string())?;
            tracing::info!(
                "registry_check: {} candle source-days registered on {} dates, {} new keys, \
                 {} already, {} refused, {} sources left out",
                registered.source_days,
                registered.dates,
                registered.new_keys,
                registered.already_registered,
                registered.refused.len(),
                registered.left_out.len(),
            );
            json!(candle_report(root, &registered))
        }
        None => Value::Null,
    };
    let mut days = registration.registered.clone();
    if let Some(span) = inputs.again {
        let registered = &registration.registered;
        days.extend(market::days_again(
            archive,
            writer.registry(),
            span,
            registered,
        )?);
    }
    let unwritten = market::days_without_a_row(archive, writer.registry(), inputs, &days)?;
    days.extend(unwritten);
    drop(writer);
    let market = market::write(archive, inputs, &days, stop);
    if stop.load(Ordering::Relaxed) {
        return Err(STOPPED.to_string());
    }
    let matrix_refused = registration.matrix_refused.iter().map(|day| {
        json!({
            "source": day.kind.folder(),
            "date": day.date.to_string(),
            "error": day.error.to_string(),
        })
    });
    let refused: Vec<Value> = registration
        .refused
        .iter()
        .map(|day| {
            json!({
                "underlying": day.underlying.name(),
                "date": day.date.to_string(),
                "error": day.error.to_string(),
            })
        })
        .chain(matrix_refused)
        .collect();
    let matrix_unclassified = registration.matrix_unclassified.iter().map(|day| {
        let names: Vec<&str> = day.underlyings.iter().map(|name| name.name()).collect();
        json!({ "source": day.kind.folder(), "date": day.date.to_string(), "underlyings": names })
    });
    let unclassified: Vec<Value> = registration
        .unclassified
        .iter()
        .map(|day| json!({ "underlying": day.underlying.name(), "date": day.date.to_string() }))
        .chain(matrix_unclassified)
        .collect();
    tracing::info!(
        "registry_check: {} source-days registered on {} dates, {} new keys, {} already, \
         {} refused, {} unclassified; {} market rows written",
        registration.source_days,
        registration.dates,
        registration.new_keys,
        registration.already_registered,
        refused.len(),
        unclassified.len(),
        market["rows"],
    );
    let chains = registration.registered.iter().map(|day| day.date);
    let matrices = registration.matrix_registered.iter().map(|day| day.date);
    let new_dates: BTreeSet<Date> = chains.chain(matrices).collect();
    Ok(json!({
        "new_dates": new_dates.iter().map(Date::to_string).collect::<Vec<_>>(),
        "indices_found": registration.indices_found,
        "dates": registration.dates,
        "source_days": registration.source_days,
        "new_keys": registration.new_keys,
        "already_registered": registration.already_registered,
        "refused": refused,
        "unclassified": unclassified,
        "candles": candles,
        "market": market,
    }))
}
