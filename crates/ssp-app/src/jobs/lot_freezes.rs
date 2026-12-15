use crate::db::audit;
use crate::db::freeze_import;
use crate::db::lot_refresh::system_event;
use crate::db::settings::{self, NSE_FREEZES_READ, NSE_TICKS_READ};
use crate::db::tick_sizes;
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

#[derive(Default)]
struct Passed {
    freezes: Vec<Value>,
    ticks: Vec<Value>,
    refused: Vec<Value>,
}

impl LotDays {
    pub async fn read_freezes(&self, span: &Path, seen: &mut Seens) -> anyhow::Result<()> {
        let freezes_due = !settings::nse_freezes_read(&self.pool).await?;
        let ticks_due = !settings::nse_ticks_read(&self.pool).await?;
        if !freezes_due && !ticks_due {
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
        let mut passed = Passed::default();
        for (file, lots) in &read {
            let date = file.day.to_string();
            let lots = match lots {
                Ok((_, lots)) => lots,
                Err(error) => {
                    passed.refused.push(json!({ "date": date, "error": error }));
                    continue;
                }
            };
            let source = import_source(file);
            if freezes_due {
                let imported =
                    freeze_import::import(&mut transaction, file.day, &source, &lots.freezes, now)
                        .await?;
                let mut day = imported.view(&lots.freezes);
                day["date"] = json!(date);
                passed.freezes.push(day);
            }
            if ticks_due {
                let added =
                    tick_sizes::import(&mut transaction, file.day, &source, &lots.ticks).await?;
                let mut day = tick_sizes::view(added, &lots.ticks);
                day["date"] = json!(date);
                passed.ticks.push(day);
            }
        }
        let passes = [
            (
                freezes_due,
                "nse_freezes_read",
                NSE_FREEZES_READ,
                passed.freezes,
            ),
            (ticks_due, "nse_ticks_read", NSE_TICKS_READ, passed.ticks),
        ];
        for (due, event, key, days) in passes {
            if !due {
                continue;
            }
            let detail = json!({ "days": days, "refused": passed.refused });
            audit::record(&mut transaction, &system_event(event, detail), now).await?;
            settings::set_true(&mut transaction, key, now).await?;
        }
        transaction.commit().await?;
        Ok(())
    }
}
