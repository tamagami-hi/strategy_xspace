use crate::catalogue::{Catalogues, Sources};
use crate::clock::Clock;
use crate::db::audit;
use crate::db::lot_days::{self, LotFile, LotRow, LotSource};
use crate::db::lot_refresh::{keep_current, lock, system_event};
use crate::jobs::lot_nse::{NseLots, contract_file, read_nse};
use crate::jobs::runner::ARCHIVE_POLL;
use aws_lc_rs::digest::{Digest, SHA256, digest};
use flate2::read::MultiGzDecoder;
use serde_json::json;
use sqlx::PgPool;
use ssp_core::registry::key::Key;
use ssp_core::span::folder::SpanFolder;
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use time::{Date, OffsetDateTime};

pub struct LotDays {
    pub pool: PgPool,
    pub span: PathBuf,
    pub catalogues: Arc<Catalogues>,
    pub sources: Sources,
    pub clock: Arc<dyn Clock>,
}

pub struct Found {
    pub day: Date,
    pub path: PathBuf,
    pub name: String,
}

pub fn hex(digest: &Digest) -> String {
    digest
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn held_underlyings(catalogues: &Catalogues) -> Option<BTreeSet<String>> {
    let registry = catalogues.registry()?;
    let held: BTreeSet<String> = registry
        .keys()
        .filter(|(_, key)| !matches!(key, Key::IndiaVix))
        .map(|(_, key)| key.symbol().to_string())
        .collect();
    (!held.is_empty()).then_some(held)
}

pub fn unread_files(span: &Path, read: &BTreeSet<Date>) -> io::Result<Vec<Found>> {
    let folder = SpanFolder::new(span.to_path_buf(), PathBuf::new());
    let dates = match folder.dates() {
        Ok(dates) => dates,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut found = Vec::new();
    for day in dates.into_iter().filter(|day| !read.contains(day)) {
        let folder = folder
            .folder(day)
            .map_err(|refused| io::Error::other(refused.to_string()))?;
        let name = contract_file(day);
        let Some(path) = folder.map(|folder| folder.join(&name)) else {
            continue;
        };
        if path.is_file() {
            found.push(Found { day, path, name });
        }
    }
    Ok(found)
}

fn read_file(path: &Path, held: &BTreeSet<String>) -> (Option<String>, Result<NseLots, String>) {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => return (None, Err(format!("{}: {error}", path.display()))),
    };
    let sha256 = hex(&digest(&SHA256, &bytes));
    let lots = read_nse(MultiGzDecoder::new(bytes.as_slice()), held);
    (Some(sha256), lots.map_err(|error| error.to_string()))
}

fn rows_of(lots: &NseLots) -> Vec<LotRow> {
    lots.contracts
        .iter()
        .map(|(contract, lot)| LotRow {
            underlying: contract.underlying.clone(),
            kind: contract.kind,
            expiry: Some(contract.expiry),
            lot: *lot,
        })
        .collect()
}

fn unequal_view(lots: &NseLots) -> Vec<serde_json::Value> {
    lots.unequal
        .iter()
        .map(|contract| {
            json!({
                "underlying": contract.underlying,
                "instrument_kind": contract.kind.name(),
                "expiry_date": contract.expiry.to_string(),
            })
        })
        .collect()
}

impl LotDays {
    pub async fn watch(self: Arc<Self>, tick: Duration) {
        let mut looked_at: Option<OffsetDateTime> = None;
        loop {
            let now = self.clock.now();
            if looked_at.is_none_or(|at| now - at >= ARCHIVE_POLL) {
                looked_at = Some(now);
                if let Err(error) = self.read_new().await {
                    tracing::warn!("lot_days: NSE's contract files were not read: {error}");
                }
            }
            tokio::time::sleep(tick).await;
        }
    }

    pub async fn read_new(&self) -> anyhow::Result<usize> {
        let read = lot_days::days_read(&self.pool, LotSource::Nse).await?;
        let span = self.span.clone();
        let found = tokio::task::spawn_blocking(move || unread_files(&span, &read)).await??;
        if found.is_empty() {
            return Ok(0);
        }
        let Some(held) = held_underlyings(&self.catalogues) else {
            tracing::info!("lot_days: the registry holds no underlying yet");
            return Ok(0);
        };
        let held = Arc::new(held);
        for file in &found {
            let (path, held) = (file.path.clone(), held.clone());
            let (sha256, lots) =
                tokio::task::spawn_blocking(move || read_file(&path, &held)).await?;
            self.record(file, sha256.as_deref(), lots).await?;
        }
        let now = self.clock.now();
        if let Err(error) = self
            .catalogues
            .rebuild(&self.pool, &self.sources, now)
            .await
        {
            tracing::warn!("lot_days: the catalogue was not rebuilt: {error}");
        }
        Ok(found.len())
    }

    async fn record(
        &self,
        file: &Found,
        sha256: Option<&str>,
        lots: Result<NseLots, String>,
    ) -> anyhow::Result<()> {
        let now = self.clock.now();
        let lot_file = LotFile {
            source: LotSource::Nse,
            day: file.day,
            name: &file.name,
            sha256,
        };
        let (date, name) = (file.day.to_string(), file.name.as_str());
        let mut transaction = self.pool.begin().await?;
        let lots = match lots {
            Ok(lots) => lots,
            Err(error) => {
                tracing::warn!("lot_days: {name} is refused: {error}");
                lot_days::refuse(&mut transaction, &lot_file, &error, now).await?;
                let detail = json!({ "date": date, "file": name, "error": error });
                let event = system_event("nse_lots_refused", detail);
                audit::record(&mut transaction, &event, now).await?;
                return Ok(transaction.commit().await?);
            }
        };
        let rows = rows_of(&lots);
        lock(&mut transaction).await?;
        lot_days::record(&mut transaction, &lot_file, &rows, now).await?;
        let disagreements = lot_days::disagreements(&mut transaction, file.day).await?;
        let kept = keep_current(&mut transaction, now).await?;
        let detail = json!({
            "date": date, "file": name, "sha256": sha256, "lots": rows.len(),
            "unequal": unequal_view(&lots), "disagreements": disagreements.len(),
            "lot_sizes": kept,
        });
        audit::record(
            &mut transaction,
            &system_event("nse_lots_read", detail),
            now,
        )
        .await?;
        audit_disagreements(&mut transaction, file.day, &disagreements, now).await?;
        Ok(transaction.commit().await?)
    }
}

pub async fn audit_disagreements(
    connection: &mut sqlx::PgConnection,
    day: Date,
    found: &[lot_days::Disagreement],
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    if found.is_empty() {
        return Ok(());
    }
    let contracts: Vec<_> = found.iter().map(lot_days::Disagreement::view).collect();
    let detail = json!({ "date": day.to_string(), "contracts": contracts });
    let event = system_event("lot_sources_disagree", detail);
    audit::record(connection, &event, now).await
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/jobs/lot_days.rs"]
mod tests;
