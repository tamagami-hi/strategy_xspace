use crate::jobs::runner::{Handler, Outcome};
use serde_json::{Value, json};
use ssp_core::registry::register::register_index_chains;
use ssp_core::registry::writer::RegistryWriter;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const FOLDER: &str = "registry";

pub fn folder(app_data: &Path) -> PathBuf {
    app_data.join(FOLDER)
}

pub fn handler(archive: PathBuf, registry: PathBuf) -> Handler {
    Arc::new(move |job| {
        let (archive, registry) = (archive.clone(), registry.clone());
        Box::pin(async move {
            tracing::info!("registry_check: started, queued {}", job.target.0);
            match tokio::task::spawn_blocking(move || register(&archive, &registry)).await {
                Ok(Ok(summary)) => Outcome::Done(Some(summary)),
                Ok(Err(error)) => Outcome::Failed(error),
                Err(error) => Outcome::Failed(format!("registration failed: {error}")),
            }
        })
    })
}

pub fn register(archive: &Path, registry: &Path) -> Result<Value, String> {
    fs::create_dir_all(registry)
        .map_err(|error| format!("could not make {}: {error}", registry.display()))?;
    let mut writer = RegistryWriter::open(registry).map_err(|error| error.to_string())?;
    if writer.opened().created {
        tracing::info!("registry_check: created {}", writer.log_path().display());
    }
    let registration =
        register_index_chains(archive, &mut writer).map_err(|error| error.to_string())?;
    if !registration.indices_found {
        tracing::warn!(
            "registry_check: {} has no INDICES folder, so nothing was registered",
            archive.display()
        );
    }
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
        .collect();
    let unclassified: Vec<Value> = registration
        .unclassified
        .iter()
        .map(|day| json!({ "underlying": day.underlying.name(), "date": day.date.to_string() }))
        .collect();
    tracing::info!(
        "registry_check: {} source-days registered on {} dates, {} new keys, {} already, \
         {} refused, {} unclassified",
        registration.source_days,
        registration.dates,
        registration.new_keys,
        registration.already_registered,
        refused.len(),
        unclassified.len(),
    );
    Ok(json!({
        "indices_found": registration.indices_found,
        "dates": registration.dates,
        "source_days": registration.source_days,
        "new_keys": registration.new_keys,
        "already_registered": registration.already_registered,
        "refused": refused,
        "unclassified": unclassified,
    }))
}
