use crate::catalogue::{Catalogues, Sources};
use crate::clock::Clock;
use crate::db::audit;
use crate::db::freeze_import::{self, IMPORTED};
use crate::db::lot_days::{self, LotFile, LotRow, LotSource};
use crate::db::lot_refresh::{keep_current, lock, system_event};
use crate::db::settings;
use crate::db::tables::TablesError;
use crate::db::tick_sizes;
use crate::jobs::lot_nse::{NseLots, contract_file, read_nse};
use crate::jobs::lot_rises::LotRises;
use crate::jobs::runner::ARCHIVE_POLL;
use crate::jobs::split_proposals;
use aws_lc_rs::digest::{Digest, SHA256, digest};
use flate2::read::MultiGzDecoder;
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use ssp_core::span::folder::SpanFolder;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use time::{Date, OffsetDateTime};

const PARTIAL: &str = ".partial";

pub struct LotDays {
    pub pool: PgPool,
    pub span: Option<PathBuf>,
    pub catalogues: Arc<Catalogues>,
    pub sources: Sources,
    pub clock: Arc<dyn Clock>,
    pub rises: Arc<LotRises>,
}

pub struct Seen {
    len: u64,
    modified: SystemTime,
    sha256: String,
}

pub struct Found {
    pub day: Date,
    pub path: PathBuf,
    pub name: String,
    pub partial: bool,
    pub sha256: String,
}

pub struct Recorded {
    pub disagreements: usize,
    pub lot_sizes: Value,
}

pub type Seens = HashMap<PathBuf, Seen>;

pub fn hex(digest: &Digest) -> String {
    digest
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn held_underlyings(catalogues: &Catalogues) -> Option<BTreeSet<String>> {
    catalogues.held_underlyings()
}

fn sha256_of(path: &Path, seen: &mut Seens) -> io::Result<String> {
    let found = fs::metadata(path)?;
    let (len, modified) = (found.len(), found.modified()?);
    if let Some(known) = seen.get(path)
        && known.len == len
        && known.modified == modified
    {
        return Ok(known.sha256.clone());
    }
    let sha256 = hex(&digest(&SHA256, &fs::read(path)?));
    let known = Seen {
        len,
        modified,
        sha256: sha256.clone(),
    };
    seen.insert(path.to_path_buf(), known);
    Ok(sha256)
}

fn found_on(folder: &SpanFolder, day: Date, seen: &mut Seens) -> Option<Found> {
    let place = match folder.folder(day) {
        Ok(place) => place?,
        Err(refused) => {
            tracing::warn!("lot_days: the day {day} is skipped: {refused}");
            return None;
        }
    };
    let name = contract_file(day);
    let path = place.join(&name);
    if !path.is_file() {
        return None;
    }
    let sha256 = sha256_of(&path, seen)
        .map_err(|error| tracing::warn!("lot_days: {} is skipped: {error}", path.display()))
        .ok()?;
    let partial = place.to_string_lossy().ends_with(PARTIAL);
    Some(Found {
        day,
        path,
        name,
        partial,
        sha256,
    })
}

pub fn stored_files(span: &Path, seen: &mut Seens) -> io::Result<Vec<Found>> {
    let folder = SpanFolder::new(span.to_path_buf(), PathBuf::new());
    let dates = match folder.dates() {
        Ok(dates) => dates,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    Ok(dates
        .into_iter()
        .filter_map(|day| found_on(&folder, day, seen))
        .collect())
}

pub fn files_to_read(
    span: &Path,
    read: &BTreeMap<Date, Option<String>>,
    seen: &mut Seens,
) -> io::Result<Vec<Found>> {
    let unchanged = |file: &Found| {
        read.get(&file.day)
            .is_some_and(|known| known.as_deref() == Some(file.sha256.as_str()))
    };
    let found = stored_files(span, seen)?;
    Ok(found.into_iter().filter(|file| !unchanged(file)).collect())
}

pub fn read_file(path: &Path) -> Result<(String, NseLots), String> {
    let bytes = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let sha256 = hex(&digest(&SHA256, &bytes));
    let lots =
        read_nse(MultiGzDecoder::new(bytes.as_slice())).map_err(|error| error.to_string())?;
    Ok((sha256, lots))
}

pub fn import_source(file: &Found) -> String {
    format!("{IMPORTED}{} {}", file.name, file.day)
}

pub fn rows_of(lots: &NseLots) -> Vec<LotRow> {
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

fn unequal_view(lots: &NseLots) -> Vec<Value> {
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

pub async fn record_day(
    connection: &mut PgConnection,
    file: &LotFile<'_>,
    rows: &[LotRow],
    held: &BTreeSet<String>,
    now: OffsetDateTime,
) -> Result<Recorded, TablesError> {
    lock(connection).await?;
    lot_days::record(connection, file, rows, now).await?;
    let disagreements = lot_days::disagreements(connection, file, held).await?;
    let lot_sizes = keep_current(connection, held, now).await?;
    audit_disagreements(connection, file.day, &disagreements, now).await?;
    Ok(Recorded {
        disagreements: disagreements.len(),
        lot_sizes,
    })
}

pub async fn audit_disagreements(
    connection: &mut PgConnection,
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

impl LotDays {
    pub async fn watch(self: Arc<Self>, tick: Duration) {
        let (mut looked_at, mut planned, mut seen) = (None, BTreeSet::new(), Seens::new());
        let (mut seeded, mut scanned) = (false, false);
        loop {
            let now = self.clock.now();
            if looked_at.is_none_or(|at| now - at >= ARCHIVE_POLL) {
                looked_at = Some(now);
                if let Err(error) = self
                    .look(&mut planned, &mut seen, (&mut seeded, &mut scanned))
                    .await
                {
                    tracing::warn!("lot_days: the day lots were not kept: {error}");
                }
            }
            tokio::time::sleep(tick).await;
        }
    }

    async fn look(
        &self,
        planned: &mut BTreeSet<String>,
        seen: &mut Seens,
        (seeded, scanned): (&mut bool, &mut bool),
    ) -> anyhow::Result<()> {
        let held = held_underlyings(&self.catalogues).unwrap_or_default();
        let read = self.read_files(&held, seen).await;
        let is_new = !matches!(read, Ok(0));
        let proposed = (is_new || !*scanned) && self.propose_splits(scanned).await;
        let changed = match read {
            Ok(read) => self.plan_again(read, held, planned, seeded).await,
            Err(error) => Err(error),
        };
        if proposed || matches!(changed, Ok(true)) {
            let now = self.clock.now();
            if let Err(error) = self
                .catalogues
                .rebuild(&self.pool, &self.sources, now)
                .await
            {
                tracing::warn!("lot_days: the catalogue was not rebuilt: {error}");
            }
        }
        changed.map(|_| ())
    }

    async fn read_files(&self, held: &BTreeSet<String>, seen: &mut Seens) -> anyhow::Result<usize> {
        let Some(span) = &self.span else {
            return Ok(0);
        };
        let read = self.read_new(span, held, seen).await? + self.reread(span, held, seen).await?;
        self.read_freezes(span, seen).await?;
        Ok(read)
    }

    async fn propose_splits(&self, scanned: &mut bool) -> bool {
        let now = self.clock.now();
        let proposed = split_proposals::propose(&self.pool, &self.rises, now).await;
        *scanned = proposed.is_ok();
        proposed
            .inspect_err(|error| tracing::warn!("lot_days: no split was proposed: {error}"))
            .is_ok_and(|proposed| proposed > 0)
    }

    async fn plan_again(
        &self,
        read: usize,
        held: BTreeSet<String>,
        planned: &mut BTreeSet<String>,
        seeded: &mut bool,
    ) -> anyhow::Result<bool> {
        let now_seeded = settings::stock_option_rows_seeded(&self.pool).await?;
        let newly_seeded = now_seeded && !*seeded;
        let replan = !held.is_subset(planned) || newly_seeded;
        let changed = match (read, replan) {
            (0, true) => self.plan(&held).await?,
            _ => read > 0,
        };
        *planned = held;
        *seeded = now_seeded;
        Ok(changed)
    }

    async fn plan(&self, held: &BTreeSet<String>) -> anyhow::Result<bool> {
        let now = self.clock.now();
        let mut transaction = self.pool.begin().await?;
        let summary = keep_current(&mut transaction, held, now).await?;
        let changed = summary["added"] != 0 || summary["corrected"] != 0;
        if changed {
            let event = system_event("lot_days_planned", summary);
            audit::record(&mut transaction, &event, now).await?;
        }
        transaction.commit().await?;
        Ok(changed)
    }

    async fn read_new(
        &self,
        span: &Path,
        held: &BTreeSet<String>,
        seen: &mut Seens,
    ) -> anyhow::Result<usize> {
        let read = lot_days::days_read(&self.pool, LotSource::Nse).await?;
        let (span, mut kept) = (span.to_path_buf(), std::mem::take(seen));
        let (found, kept) = tokio::task::spawn_blocking(move || {
            let found = files_to_read(&span, &read, &mut kept);
            (found, kept)
        })
        .await?;
        *seen = kept;
        let mut recorded = 0;
        for file in found? {
            let path = file.path.clone();
            let lots = tokio::task::spawn_blocking(move || read_file(&path)).await?;
            recorded += usize::from(self.record(&file, lots, held).await?);
        }
        Ok(recorded)
    }

    async fn record(
        &self,
        file: &Found,
        lots: Result<(String, NseLots), String>,
        held: &BTreeSet<String>,
    ) -> anyhow::Result<bool> {
        let now = self.clock.now();
        let (date, name) = (file.day.to_string(), file.name.as_str());
        let (sha256, lots) = match lots {
            Ok(read) => read,
            Err(error) if file.partial => {
                tracing::info!("lot_days: {name} of a partial day is not read yet: {error}");
                return Ok(false);
            }
            Err(error) => {
                tracing::warn!("lot_days: {name} is refused: {error}");
                let lot_file = LotFile {
                    source: LotSource::Nse,
                    day: file.day,
                    name,
                    sha256: Some(&file.sha256),
                };
                let mut transaction = self.pool.begin().await?;
                lot_days::refuse(&mut transaction, &lot_file, &error, now).await?;
                let detail = json!({ "date": date, "file": name, "error": error });
                let event = system_event("nse_lots_refused", detail);
                audit::record(&mut transaction, &event, now).await?;
                transaction.commit().await?;
                return Ok(false);
            }
        };
        let lot_file = LotFile {
            source: LotSource::Nse,
            day: file.day,
            name,
            sha256: Some(&sha256),
        };
        let rows = rows_of(&lots);
        let mut transaction = self.pool.begin().await?;
        let recorded = record_day(&mut transaction, &lot_file, &rows, held, now).await?;
        let source = import_source(file);
        let freezes =
            freeze_import::import(&mut transaction, file.day, &source, &lots.freezes, now).await?;
        let ticks = tick_sizes::import(&mut transaction, file.day, &source, &lots.ticks).await?;
        let detail = json!({
            "date": date, "file": name, "sha256": sha256, "lots": rows.len(),
            "unequal": unequal_view(&lots), "disagreements": recorded.disagreements,
            "lot_sizes": recorded.lot_sizes, "freezes": freezes.view(&lots.freezes),
            "ticks": tick_sizes::view(ticks, &lots.ticks),
        });
        audit::record(
            &mut transaction,
            &system_event("nse_lots_read", detail),
            now,
        )
        .await?;
        transaction.commit().await?;
        Ok(true)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/jobs/lot_days.rs"]
mod tests;
