use crate::check_whatif_exam::chosen;
use crate::check_whatif_redraw::FORM;
use crate::config::AppConfig;
use crate::db::market_events::{self, Entry};
use crate::db::tables::{self, TablesError};
use crate::replay::whatif::drawer::Drawer;
use crate::replay::whatif::shares_held::SharesHeld;
use sqlx::PgPool;
use ssp_core::tables::{HolidayRow, RiskFreeRateRow, SessionRow};
use ssp_core::whatif::along_spreads::SpreadTable;
use ssp_core::whatif::answered::{Answered, Method};
use ssp_core::whatif::clock::LeastDays;
use ssp_core::whatif::days::Index;
use ssp_core::whatif::events::Entered;
use ssp_core::whatif::ground::Ground;
use ssp_core::whatif::held::Tables;
use ssp_core::whatif::how_many::THROWN_AS;
use ssp_core::whatif::judging::form_name;
use ssp_core::whatif::known::NotKnown;
use ssp_core::whatif::level_marks::Marks;
use ssp_core::whatif::lock::RULE_FILE;
use ssp_core::whatif::looking::{self, Asks, LaterDay, ToLookAt};
use ssp_core::whatif::notes::{Note, Notes};
use ssp_core::whatif::past_file::read_table_of;
use ssp_core::whatif::past_table::PastTable;
use ssp_core::whatif::rule::ChosenRule;
use ssp_core::whatif::start::{NoStart, Start};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use time::Date;
use tokio::sync::watch;

const MINUTES: &str = "minutes";
const SPREADS_FILE: &str = "spreads.json";
const UNREAD: &str = "unread";
const READING_THREADS: usize = 2;

pub struct Folders {
    pub whatif: PathBuf,
    pub candles: PathBuf,
    pub recorder: Option<PathBuf>,
}

pub struct Rows {
    pub sessions: Vec<SessionRow>,
    pub rates: Vec<RiskFreeRateRow>,
    pub holidays: Vec<HolidayRow>,
    pub events: Vec<Entry>,
}

impl Rows {
    pub async fn read(pool: &PgPool) -> Result<Self, TablesError> {
        Ok(Self {
            sessions: tables::sessions(pool).await?,
            rates: tables::risk_free_rates(pool).await?,
            holidays: tables::holidays(pool).await?,
            events: market_events::entries(pool).await?,
        })
    }

    fn entered(&self, index: Index) -> Vec<Entered> {
        let is_its = |event: &&Entry| {
            let underlying = event.underlying.as_deref();
            underlying.is_none_or(|name| name == index.name())
        };
        let events = self.events.iter().filter(is_its);
        let entered = events.map(|event| Entered::of(event.date, &event.kind, &event.description));
        entered.flatten().collect()
    }

    fn tables<'a>(&'a self, admin_sha256: &'a str) -> Tables<'a> {
        Tables {
            sessions: &self.sessions,
            rates: &self.rates,
            holidays: &self.holidays,
            admin_sha256,
        }
    }
}

#[derive(Debug)]
pub struct Installed {
    pub rule: ChosenRule,
    pub rule_sha256: String,
    pub answered: Answered,
    pub notes: Vec<Note>,
    pub level_marks: Marks,
    pub table: PastTable,
    pub ground: Ground,
    pub candles: PathBuf,
    pub recorder: Option<PathBuf>,
    pub spreads: Option<SpreadTable>,
    pub shares: Option<SharesHeld>,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum NotInstalled {
    #[error("no measured rule is installed")]
    NotSetUp,
    #[error("{0}")]
    NoRule(String),
    #[error("{0}")]
    NoPast(String),
}

impl NotInstalled {
    pub fn name(&self) -> &'static str {
        match self {
            Self::NotSetUp | Self::NoRule(_) => "no_rule",
            Self::NoPast(_) => "no_past",
        }
    }
}

impl From<String> for NotInstalled {
    fn from(why: String) -> Self {
        Self::NoRule(why)
    }
}

fn spreads(folder: &Path, index: Index) -> Result<Option<SpreadTable>, String> {
    let path = folder.join(SPREADS_FILE);
    let named = |error: String| format!("{}: {error}", path.display());
    match std::fs::read(&path) {
        Ok(bytes) => SpreadTable::read(&bytes, index).map(Some).map_err(named),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(named(error.to_string())),
    }
}

fn notes(folder: &Path, (index, method): (Index, Method)) -> Vec<Note> {
    let read = Notes::read(folder, index, method);
    let read = read.inspect_err(|why| tracing::warn!("what if: no note is shown: {why}"));
    read.unwrap_or_default()
}

fn level_marks(folder: &Path, rule_sha256: &str) -> Marks {
    let read = Marks::read(folder, rule_sha256);
    let read = read.inspect_err(|why| tracing::warn!("what if: no needed level is told: {why}"));
    read.unwrap_or_default()
}

impl Installed {
    pub fn read(folders: &Folders, rows: &Rows) -> Result<Self, NotInstalled> {
        let chosen = chosen(&folders.whatif.join(RULE_FILE))?;
        let made_on = &chosen.rule.made_on;
        let index = Index::from_name(made_on);
        let index = index.ok_or_else(|| format!("the rule was made on {made_on}"))?;
        let method = Method::of(&chosen.rule, FORM);
        let answered = Answered::read(&folders.whatif, method, &chosen.sha256)?;
        let table = folders.whatif.join(MINUTES).join(index.name());
        let past = read_table_of(&table);
        let named = |error| NotInstalled::NoPast(format!("{}: {error}", table.display()));
        let past = past.map_err(named)?;
        let tables = rows.tables(&chosen.rule.inputs.admin_sha256);
        let least = LeastDays::PLAN;
        let ground = Ground::read(&folders.candles, index, tables, least, READING_THREADS);
        Ok(Self {
            shares: SharesHeld::read(&folders.whatif, (index, method), &past),
            table: past,
            ground: ground.map_err(|error| error.to_string())?,
            level_marks: level_marks(&folders.whatif, &chosen.sha256),
            rule: chosen.rule,
            rule_sha256: chosen.sha256,
            answered,
            notes: notes(&folders.whatif, (index, method)),
            candles: folders.candles.clone(),
            recorder: folders.recorder.clone(),
            spreads: spreads(&folders.whatif, index)?,
        })
    }

    pub fn version(&self) -> String {
        format!("{}_{}_{THROWN_AS}", self.rule_sha256, form_name(FORM))
    }

    fn shut(&self, asks: Asks<'_>, date: Date) -> Option<NoStart> {
        if !asks.may_start(self.ground.index(), date) {
            return Some(NoStart::Locked(date));
        }
        if self.rule.for_day(date).is_some() {
            return None;
        }
        let begins = self.rule.years.iter().map(|held| held.year).min();
        Some(match begins.is_some_and(|first| date.year() < first) {
            true => NoStart::BeforeTheRule(date),
            false => NotKnown::NoRule.into(),
        })
    }

    pub fn as_it_stands(&self, rows: &Rows) -> Result<Ground, String> {
        let tables = rows.tables(&self.rule.inputs.admin_sha256);
        let ground = self.ground.anew(&self.candles, tables);
        ground.map_err(|error| error.to_string())
    }

    pub fn refuses(&self, ground: &Ground, date: Date) -> Option<&'static str> {
        let shut = self.shut(self.asks(date), date);
        let shut = shut.map(|why| why.name());
        shut.or_else(|| (!ground.reads(date)).then_some(UNREAD))
    }

    fn asks(&self, date: Date) -> Asks<'_> {
        let index = self.ground.index();
        if ToLookAt::is_named(index, date) {
            return Asks::ToLook;
        }
        let later = LaterDay::of(index, date);
        later.map_or(Asks::ToStart(&self.answered), Asks::ToStartLater)
    }

    pub fn start(&self, rows: &Rows, date: Date, expiry: Date) -> Result<Start, NoStart> {
        let asks = self.asks(date);
        if let Some(shut) = self.shut(asks, date) {
            return Err(shut);
        }
        let ground = self.as_it_stands(rows).map_err(NoStart::Unread)?;
        let start = Start::of(
            (&ground, &self.table),
            looking::Folders {
                candles: &self.candles,
                recorder: self.recorder.as_deref(),
                asks,
            },
            (date, expiry),
            FORM,
        )?;
        Ok(start.with_events(rows.entered(ground.index())))
    }
}

pub struct Desk {
    pub installed: Arc<Installed>,
    pub drawer: Arc<Drawer>,
}

impl Desk {
    pub fn sharing(installed: Arc<Installed>) -> Self {
        let drawer = Arc::new(Drawer::default());
        let (held, working) = (Arc::clone(&installed), Arc::clone(&drawer));
        std::thread::spawn(move || working.work(&held));
        Self { installed, drawer }
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        self.drawer.close();
    }
}

#[derive(Clone)]
pub enum Standing {
    Absent(NotInstalled),
    BeingRead,
    Installed(Arc<Desk>),
}

#[derive(Clone)]
pub struct WhatIf {
    stands: watch::Sender<Standing>,
    folders: Option<Arc<Folders>>,
}

impl WhatIf {
    pub async fn start(config: &AppConfig, pool: Option<&PgPool>) -> Result<Self, TablesError> {
        let folders = config.whatif_dir.clone().zip(config.candles_dir.clone());
        let Some(((whatif, candles), pool)) = folders.zip(pool) else {
            tracing::info!(
                "what if: SSP_WHATIF_DIR or SSP_CANDLES_DIR is unset, so no rule is offered"
            );
            return Ok(Self::absent());
        };
        let rows = Rows::read(pool).await?;
        let folders = Folders {
            whatif,
            candles,
            recorder: config.archive_dir.clone(),
        };
        Ok(Self::reading(folders, rows))
    }

    pub fn absent() -> Self {
        Self {
            stands: watch::Sender::new(Standing::Absent(NotInstalled::NotSetUp)),
            folders: None,
        }
    }

    pub fn reading(folders: Folders, rows: Rows) -> Self {
        let folders = Arc::new(folders);
        let what_if = Self {
            stands: watch::Sender::new(Standing::BeingRead),
            folders: Some(folders.clone()),
        };
        let stands = what_if.stands.clone();
        tokio::spawn(async move {
            stands.send_replace(match desk_of(folders, rows).await {
                Ok(desk) => Standing::Installed(desk),
                Err(why) => {
                    tracing::warn!("what if: no rule is offered: {why}");
                    Standing::Absent(why)
                }
            });
        });
        what_if
    }

    pub async fn read_again(&self, rows: Rows) -> Result<(), NotInstalled> {
        let Some(folders) = self.folders.clone() else {
            return Ok(());
        };
        self.desk().await.ok();
        let desk = desk_of(folders, rows).await?;
        self.stands.send_replace(Standing::Installed(desk));
        Ok(())
    }

    pub fn is_set_up(&self) -> bool {
        self.folders.is_some()
    }

    pub fn standing(&self) -> Standing {
        self.stands.borrow().clone()
    }

    pub async fn desk(&self) -> Result<Arc<Desk>, NotInstalled> {
        let mut stands = self.stands.subscribe();
        let read = stands.wait_for(|stands| !matches!(stands, Standing::BeingRead));
        match read.await.as_deref() {
            Ok(Standing::Installed(desk)) => Ok(Arc::clone(desk)),
            Ok(Standing::Absent(why)) => Err(why.clone()),
            _ => Err(NotInstalled::NotSetUp),
        }
    }
}

async fn desk_of(folders: Arc<Folders>, rows: Rows) -> Result<Arc<Desk>, NotInstalled> {
    let read = tokio::task::spawn_blocking(move || Installed::read(&folders, &rows)).await;
    let installed = read.map_err(|error| error.to_string())??;
    let days = installed.ground.trading().dates().len();
    tracing::info!("what if: the rule is installed, {days} trading days are held");
    Ok(Arc::new(Desk::sharing(Arc::new(installed))))
}

#[cfg(test)]
#[path = "../../../../../tests/unit/app/replay/whatif/installed.rs"]
pub(crate) mod tests;
