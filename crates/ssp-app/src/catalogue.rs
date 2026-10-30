use crate::auth::login::unix_ms;
use crate::db::tables;
use sqlx::PgPool;
use ssp_core::archive::layout::INDICES;
use ssp_core::calendar::days::{IndexDay, index_days};
use ssp_core::catalogue::build::{Inputs, Query, build_catalogue};
use ssp_core::catalogue::object::{Catalogue, Reason};
use ssp_core::registry::log::{LOG_FILE, read_log};
use ssp_core::registry::table::Registry;
use ssp_core::tables::{ChargeRow, LotSizeRow, SessionRow};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock};
use time::{Date, OffsetDateTime};

pub const OPTIONS: &str = "options";

#[derive(Debug, Clone)]
pub struct Sources {
    pub archive: PathBuf,
    pub registry: PathBuf,
}

struct Read {
    days: Vec<IndexDay>,
    registry: Registry,
    lot_sizes: Vec<LotSizeRow>,
    charges: Vec<ChargeRow>,
    sessions: Vec<SessionRow>,
    built_ts: u64,
}

#[derive(Default)]
pub struct Catalogues {
    current: RwLock<Option<Arc<Read>>>,
}

fn read_sources(archive: &Path, registry: &Path) -> anyhow::Result<(Vec<IndexDay>, Registry)> {
    let days = if archive.join(INDICES).is_dir() {
        index_days(archive)?
    } else {
        Vec::new()
    };
    let registry = match std::fs::read(registry.join(LOG_FILE)) {
        Ok(bytes) => read_log(&bytes).registry,
        Err(error) if error.kind() == ErrorKind::NotFound => Registry::default(),
        Err(error) => return Err(error.into()),
    };
    Ok((days, registry))
}

impl Catalogues {
    pub async fn rebuild(
        &self,
        pool: &PgPool,
        sources: &Sources,
        now: OffsetDateTime,
    ) -> anyhow::Result<()> {
        let (archive, registry) = (sources.archive.clone(), sources.registry.clone());
        let (days, registry) =
            tokio::task::spawn_blocking(move || read_sources(&archive, &registry)).await??;
        let read = Read {
            days,
            registry,
            lot_sizes: tables::lot_sizes(pool).await?,
            charges: tables::charges(pool).await?,
            sessions: tables::sessions(pool).await?,
            built_ts: unix_ms(now).max(0) as u64,
        };
        *self.current.write().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(read));
        Ok(())
    }

    pub fn answer(&self, query: &Query) -> Option<Catalogue> {
        let read = self
            .current
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()?;
        let inputs = Inputs {
            days: &read.days,
            registry: &read.registry,
            lot_sizes: &read.lot_sizes,
            charges: &read.charges,
            sessions: &read.sessions,
        };
        Some(build_catalogue(&inputs, query, read.built_ts))
    }
}

fn no_days(name: &str, instrument: &'static str, query: &Query) -> Reason {
    let text = |date: Option<Date>| date.map(|date| date.to_string()).unwrap_or_default();
    let (from, to) = (text(query.from), text(query.to));
    let message = format!("the archive holds no {instrument} day of {name} from {from} to {to}");
    Reason::new("no_days", Some(instrument), message)
        .with("from", from)
        .with("to", to)
}

pub fn refusals(
    catalogue: &Catalogue,
    name: &str,
    traded: &[&'static str],
    query: &Query,
) -> Vec<Reason> {
    let Some(entry) = catalogue
        .underlyings
        .iter()
        .find(|entry| entry.name == name)
    else {
        return traded
            .iter()
            .map(|instrument| no_days(name, instrument, query))
            .collect();
    };
    let mut reasons = Vec::new();
    for instrument in traded {
        let listed = entry
            .instruments
            .iter()
            .find(|item| item.instrument == *instrument);
        match listed {
            Some(item) if item.backtestable == Some(true) => {}
            Some(item) => reasons.extend(item.reasons.iter().flatten().cloned()),
            None if entry.reasons.is_empty() => reasons.push(no_days(name, instrument, query)),
            None => reasons.extend(entry.reasons.iter().cloned()),
        }
    }
    reasons
}
