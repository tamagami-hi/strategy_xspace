use super::manifest::ManifestError;
use super::publication::Catalog;
use super::read::{ReadError, StoredMatrixPlan, StoredSource};
use super::read_chain::StoredChainPlan;
use crate::archive::chain::columns::Column;
use crate::archive::chain::day::DayColumns;
use crate::archive::chain::plan::{DayPlan, files_of_day, plan_day};
use crate::archive::error::DayError;
use crate::archive::layout::Underlying;
use crate::archive::matrix::day::MatrixDay;
use crate::archive::matrix::plan::{MatrixPlan, matrix_files_of_day, plan_matrix_day};
use crate::clock::sources::{MatrixSource, SourceDays, Sources};
use crate::clock::{ClockError, DaySource, Opens, within_budget};
use crate::registry::register::source_of;
use std::path::{Path, PathBuf};
use time::Date;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreAccess {
    pub cache: PathBuf,
    pub limit: usize,
    pub allow_untrusted: bool,
}

impl StoreAccess {
    fn open(&self, source: &str, date: Date, archive: &Path) -> Option<StoredSource> {
        let located = Catalog::open(&self.cache, self.limit)
            .and_then(|catalog| catalog.locate(date, source, archive, self.allow_untrusted));
        let place = match located {
            Ok(place) => place?,
            Err(ManifestError::Untrusted) => return None,
            Err(error) => {
                refused(source, date, &error);
                return None;
            }
        };
        StoredSource::open(place, source, date, self.limit)
            .inspect_err(|error| refused(source, date, error))
            .ok()
    }
}

fn refused(source: &str, date: Date, error: &dyn std::fmt::Display) {
    tracing::warn!(%source, %date, %error, "the stored day is refused; reading the archive");
}

enum ChainPlan<'a> {
    Stored(Box<StoredChainPlan<'a>>),
    Archive(Box<DayPlan>),
}

impl<'a> ChainPlan<'a> {
    fn new(
        stored: Option<&'a StoredSource>,
        archive: &Path,
        underlying: Underlying,
        date: Date,
        columns: &[Column],
    ) -> Result<Self, DayError> {
        if let Some(stored) = stored {
            match stored.plan_chain(columns) {
                Ok(plan) => return Ok(Self::Stored(Box::new(plan))),
                Err(error) => refused(&source_of(underlying), date, &error),
            }
        }
        Ok(Self::Archive(Box::new(plan_day(
            files_of_day(archive, underlying, date)?,
            columns,
        )?)))
    }

    fn heap_bytes(&self) -> usize {
        match self {
            Self::Stored(plan) => plan.heap_bytes(),
            Self::Archive(plan) => plan.heap_bytes(),
        }
    }

    fn build(
        self,
        archive: &Path,
        underlying: Underlying,
        date: Date,
        columns: &[Column],
    ) -> Result<DayColumns, DayError> {
        match self {
            Self::Archive(plan) => (*plan).build(),
            Self::Stored(plan) => (*plan).build().or_else(|error: ReadError| {
                refused(&source_of(underlying), date, &error);
                plan_day(files_of_day(archive, underlying, date)?, columns)?.build()
            }),
        }
    }
}

enum MatrixDayPlan<'a> {
    Stored(Box<StoredMatrixPlan<'a>>),
    Archive(Box<MatrixPlan>),
}

impl<'a> MatrixDayPlan<'a> {
    fn new(
        stored: Option<&'a StoredSource>,
        archive: &Path,
        source: &MatrixSource,
        date: Date,
    ) -> Result<Self, DayError> {
        if let Some(stored) = stored {
            match stored.plan_matrix(&source.symbols, &source.columns) {
                Ok(plan) => return Ok(Self::Stored(Box::new(plan))),
                Err(error) => refused(source.kind.folder(), date, &error),
            }
        }
        let files = matrix_files_of_day(archive, source.kind, date)?;
        Ok(Self::Archive(Box::new(plan_matrix_day(
            files,
            &source.symbols,
            &source.columns,
        )?)))
    }

    fn heap_bytes(&self) -> usize {
        match self {
            Self::Stored(plan) => plan.heap_bytes(),
            Self::Archive(plan) => plan.heap_bytes(),
        }
    }

    fn build(
        self,
        archive: &Path,
        source: &MatrixSource,
        date: Date,
    ) -> Result<MatrixDay, DayError> {
        match self {
            Self::Archive(plan) => (*plan).build(),
            Self::Stored(plan) => (*plan).build().or_else(|error: ReadError| {
                refused(source.kind.folder(), date, &error);
                let files = matrix_files_of_day(archive, source.kind, date)?;
                plan_matrix_day(files, &source.symbols, &source.columns)?.build()
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredDaySource {
    pub source: DaySource,
    pub store: StoreAccess,
}

impl Opens for StoredDaySource {
    type Day = DayColumns;

    fn open(&self, date: Date) -> Result<DayColumns, ClockError> {
        let DaySource {
            archive,
            underlying,
            columns,
            day_budget_bytes,
        } = &self.source;
        let stored = self.store.open(&source_of(*underlying), date, archive);
        let plan = ChainPlan::new(stored.as_ref(), archive, *underlying, date, columns)?;
        within_budget(plan.heap_bytes(), *day_budget_bytes)?;
        Ok(plan.build(archive, *underlying, date, columns)?)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredSources {
    pub sources: Sources,
    pub store: StoreAccess,
}

impl Opens for StoredSources {
    type Day = SourceDays;

    fn open(&self, date: Date) -> Result<SourceDays, ClockError> {
        let archive = &self.sources.archive;
        let stored_chain = self.sources.chain.as_ref().and_then(|source| {
            self.store
                .open(&source_of(source.underlying), date, archive)
        });
        let stored_matrices: Vec<Option<StoredSource>> = self
            .sources
            .matrices
            .iter()
            .map(|source| self.store.open(source.kind.folder(), date, archive))
            .collect();
        let chain = match &self.sources.chain {
            Some(source) => Some(ChainPlan::new(
                stored_chain.as_ref(),
                archive,
                source.underlying,
                date,
                &source.columns,
            )?),
            None => None,
        };
        let mut plans = Vec::with_capacity(stored_matrices.len());
        for (source, stored) in self.sources.matrices.iter().zip(&stored_matrices) {
            plans.push(MatrixDayPlan::new(stored.as_ref(), archive, source, date)?);
        }
        let bytes = chain.as_ref().map_or(0, ChainPlan::heap_bytes)
            + plans.iter().map(MatrixDayPlan::heap_bytes).sum::<usize>();
        within_budget(bytes, self.sources.day_budget_bytes)?;
        let chain = match (chain, &self.sources.chain) {
            (Some(plan), Some(source)) => {
                Some(plan.build(archive, source.underlying, date, &source.columns)?)
            }
            _ => None,
        };
        let mut matrices = Vec::with_capacity(plans.len());
        for (plan, source) in plans.into_iter().zip(&self.sources.matrices) {
            matrices.push(plan.build(archive, source, date)?);
        }
        Ok(SourceDays::new(date, chain, matrices))
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/store/day_source.rs"]
mod tests;
