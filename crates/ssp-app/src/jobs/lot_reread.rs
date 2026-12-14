use crate::db::audit;
use crate::db::lot_days::{self, LotFile, LotSource};
use crate::db::lot_refresh::{keep_current, lock, system_event};
use crate::db::settings::{self, NSE_LOTS_REREAD};
use crate::jobs::lot_days::{
    Found, LotDays, Seens, audit_disagreements, read_file, rows_of, stored_files,
};
use crate::jobs::lot_nse::NseLots;
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use time::{Date, OffsetDateTime};

type Read = (Found, Result<(String, NseLots), String>);

fn kept_files(span: &Path, kept: &BTreeMap<Date, String>, seen: &mut Seens) -> Vec<Read> {
    let found = match stored_files(span, seen) {
        Ok(found) => found,
        Err(error) => {
            tracing::warn!("lot_days: the stored NSE files were not listed: {error}");
            return Vec::new();
        }
    };
    found
        .into_iter()
        .filter(|file| kept.get(&file.day) == Some(&file.sha256))
        .map(|file| {
            let lots = read_file(&file.path);
            (file, lots)
        })
        .collect()
}

async fn add_day(
    connection: &mut PgConnection,
    file: &Found,
    lots: &NseLots,
    held: &BTreeSet<String>,
    now: OffsetDateTime,
) -> sqlx::Result<u64> {
    let lot_file = LotFile {
        source: LotSource::Nse,
        day: file.day,
        name: &file.name,
        sha256: Some(&file.sha256),
    };
    let added = lot_days::add_missing(connection, &lot_file, &rows_of(lots)).await?;
    if added > 0 {
        let disagreements = lot_days::disagreements(connection, &lot_file, held).await?;
        audit_disagreements(connection, file.day, &disagreements, now).await?;
    }
    Ok(added)
}

impl LotDays {
    pub async fn reread(
        &self,
        span: &Path,
        held: &BTreeSet<String>,
        seen: &mut Seens,
    ) -> anyhow::Result<usize> {
        if !settings::nse_lots_reread(&self.pool).await? {
            return Ok(0);
        }
        let kept = lot_days::days_kept(&self.pool, LotSource::Nse).await?;
        let (span, mut known) = (span.to_path_buf(), std::mem::take(seen));
        let (read, known) = tokio::task::spawn_blocking(move || {
            let read = kept_files(&span, &kept, &mut known);
            (read, known)
        })
        .await?;
        *seen = known;
        let now = self.clock.now();
        let mut transaction = self.pool.begin().await?;
        lock(&mut transaction).await?;
        let (mut days, mut refused) = (Vec::<Value>::new(), Vec::<Value>::new());
        for (file, lots) in &read {
            let date = file.day.to_string();
            match lots {
                Ok((sha256, lots)) if *sha256 == file.sha256 => {
                    let added = add_day(&mut transaction, file, lots, held, now).await?;
                    days.push(json!({ "date": date, "added": added }));
                }
                Ok(_) => tracing::info!("lot_days: {} changed while read again", file.name),
                Err(error) => refused.push(json!({ "date": date, "error": error })),
            }
        }
        let lot_sizes = keep_current(&mut transaction, held, now).await?;
        let detail = json!({ "days": days, "refused": refused, "lot_sizes": lot_sizes });
        audit::record(
            &mut transaction,
            &system_event("nse_lots_reread", detail),
            now,
        )
        .await?;
        sqlx::query("delete from settings where key = $1")
            .bind(NSE_LOTS_REREAD)
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await?;
        Ok(days.iter().filter(|day| day["added"] != 0).count())
    }
}
