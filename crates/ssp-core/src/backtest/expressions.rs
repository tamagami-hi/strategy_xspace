use super::day::DaySetup;
use super::input::{RunError, RunInput};
use super::session::{exchange, window};
use super::vix::{CANONICAL_SOURCE, VixSource};
use crate::clock::sources::Sources;
use crate::spec::document::Document;
use crate::spec::expr_texts::programs;
use crate::spec::expressions::Expressions;
use crate::tables::InstrumentKind;
use std::collections::BTreeSet;
use std::sync::Mutex;
use time::{Date, Time};

#[derive(Debug, Clone, Copy)]
pub(super) struct Warm<'a> {
    pub(super) source: &'a Sources,
    pub(super) dates: &'a [Date],
}

pub(super) fn session_close(setup: &DaySetup<'_>, date: Date) -> Option<Time> {
    let document = setup.document;
    let exchange = exchange(document).ok()?;
    let kind = if super::matrix::trades_options(document) {
        InstrumentKind::IndexOption
    } else {
        super::matrix::kind(document).ok()?
    };
    let opened = window(setup.tables.sessions, document, exchange, date, kind, None);
    opened.ok().map(|window| window.close_time)
}

pub(super) fn expression_states(
    documents: &[Document],
) -> Result<Vec<Option<Mutex<Expressions>>>, RunError> {
    documents
        .iter()
        .map(|document| {
            let state = Expressions::of(document).map_err(RunError::Unsupported)?;
            Ok(state.map(Mutex::new))
        })
        .collect()
}

pub(super) fn named_sources(
    input: &RunInput<'_>,
    documents: &[Document],
    own: Option<&str>,
    dates: &[Date],
) -> Vec<(String, VixSource)> {
    let own = own.unwrap_or(CANONICAL_SOURCE);
    let names: BTreeSet<String> = documents
        .iter()
        .flat_map(programs)
        .flat_map(|program| program.vix_origins().to_vec())
        .map(|origin| origin.unwrap_or_else(|| CANONICAL_SOURCE.to_string()))
        .filter(|name| name != own)
        .collect();
    let Some(document) = documents.first() else {
        return Vec::new();
    };
    let traded = super::matrix::name(document);
    let chain = super::matrix::trades_options(document);
    names
        .into_iter()
        .map(|name| {
            let source = VixSource::new(input.archive, traded, Some(&name), dates, chain);
            (name, source)
        })
        .collect()
}
