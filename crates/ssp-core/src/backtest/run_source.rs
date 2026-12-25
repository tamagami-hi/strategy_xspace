use super::input::{RunError, RunInput};
use super::matrix::{chosen_by_chain, needs_chain, needs_matrix, sources};
use super::session::no_chain_file;
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::{Underlying as Folder, chain_day_files, matrix_day_files};
use crate::calendar::days::IndexDay;
use crate::clock::sources::{SourceDays, Sources};
use crate::clock::{ClockError, Opens};
use crate::spec::document::Document;
use crate::store::day_source::{StoreAccess, StoredSources};
use std::path::Path;
use time::Date;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct RunSource {
    sources: Sources,
    store: Option<StoreAccess>,
    matrix_optional: bool,
    chain_optional: bool,
    untrusted: bool,
    asks_axis: bool,
}

pub fn readable_chain(archive: &Path, underlying: Folder, date: Date, untrusted: bool) -> bool {
    unread_chain(archive, underlying, date, untrusted).is_none()
}

fn unread_chain(archive: &Path, underlying: Folder, date: Date, untrusted: bool) -> Option<String> {
    match chain_day_files(archive, underlying, date) {
        Ok(Some(files)) => IndexDay::read(files)
            .left_out(untrusted)
            .map(|(_, why)| why),
        Ok(None) => Some(no_chain_file(underlying.name())),
        Err(_) => None,
    }
}

impl RunSource {
    fn held_on(&self, date: Date) -> (Sources, Option<String>) {
        let mut sources = self.sources.clone();
        let archive = &self.sources.archive;
        if self.matrix_optional {
            let absent = |kind| matches!(matrix_day_files(archive, kind, date), Ok(None));
            sources.matrices.retain(|source| !absent(source.kind));
        }
        let unread = sources
            .chain
            .as_ref()
            .filter(|_| self.chain_optional)
            .and_then(|source| unread_chain(archive, source.underlying, date, self.untrusted));
        if unread.is_some() {
            sources.chain = None;
        }
        (sources, unread)
    }
}

impl Opens for RunSource {
    type Day = SourceDays;

    fn open(&self, date: Date) -> Result<SourceDays, ClockError> {
        let (sources, unread) = self.held_on(date);
        let day = match &self.store {
            None => sources.open(date),
            Some(store) => {
                let store = store.clone();
                StoredSources { sources, store }.open(date)
            }
        }?;
        if self.asks_axis && day.chain().is_some_and(DayColumns::axis_untrusted) {
            return Err(ClockError::UntrustedAxis);
        }
        Ok(day.with_chain_unread(unread))
    }
}

pub(super) fn run_source(
    input: &RunInput<'_>,
    documents: &[Document],
) -> Result<RunSource, RunError> {
    let document = documents
        .first()
        .ok_or_else(|| RunError::Unsupported("a wave holds no trial".into()))?;
    Ok(RunSource {
        sources: sources(input, documents)?,
        store: input.store.cloned(),
        matrix_optional: needs_matrix(document).is_none(),
        chain_optional: !needs_chain(document),
        untrusted: input.fields.include_untrusted_days,
        asks_axis: !input.fields.include_untrusted_days && chosen_by_chain(document),
    })
}
