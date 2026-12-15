use crate::db::audit;
use crate::db::freeze_import;
use crate::db::lot_refresh::system_event;
use crate::db::settings::{self, NSE_FREEZES_READ};
use crate::jobs::lot_days::{Found, LotDays, Seens, import_source, read_file, stored_files};
use crate::jobs::lot_nse::NseLots;
use serde_json::{Value, json};
use std::path::Path;

type Read = (Found, Result<(String, NseLots), String>);

fn every_file(span: &Path, seen: &mut Seens) -> Vec<Read> {
    match stored_files(span, seen) {
        Ok(found) => found
            .into_iter()
            .map(|file| {
                let lots = read_file(&file.path);
                (file, lots)
            })
            .collect(),
        Err(error) => {
            tracing::warn!("lot_days: the stored NSE files were not listed: {error}");
            Vec::new()
        }
    }
}

impl LotDays {
    pub async fn read_freezes(&self, span: &Path, seen: &mut Seens) -> anyhow::Result<()> {
        if settings::nse_freezes_read(&self.pool).await? {
            return Ok(());
        }
        let (span, mut known) = (span.to_path_buf(), std::mem::take(seen));
        let (read, known) = tokio::task::spawn_blocking(move || {
            let read = every_file(&span, &mut known);
            (read, known)
        })
        .await?;
        *seen = known;
        if read.is_empty() {
            return Ok(());
        }
        let now = self.clock.now();
        let mut transaction = self.pool.begin().await?;
        let (mut days, mut refused) = (Vec::<Value>::new(), Vec::<Value>::new());
        for (file, lots) in &read {
            let date = file.day.to_string();
            match lots {
                Ok((_, lots)) => {
                    let source = import_source(file);
                    let imported = freeze_import::import(
                        &mut transaction,
                        file.day,
                        &source,
                        &lots.freezes,
                        now,
                    )
                    .await?;
                    let mut day = imported.view(&lots.freezes);
                    day["date"] = json!(date);
                    days.push(day);
                }
                Err(error) => refused.push(json!({ "date": date, "error": error })),
            }
        }
        let detail = json!({ "days": days, "refused": refused });
        audit::record(
            &mut transaction,
            &system_event("nse_freezes_read", detail),
            now,
        )
        .await?;
        settings::set_true(&mut transaction, NSE_FREEZES_READ, now).await?;
        transaction.commit().await?;
        Ok(())
    }
}
