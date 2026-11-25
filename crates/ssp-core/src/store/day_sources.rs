use crate::archive::layout::{MatrixKind, Underlying, list_chain_days, matrix_day_files};
use crate::registry::register::source_of;
use crate::registry::table::Registry;
use std::io;
use std::path::Path;
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DaySource {
    Chain(Underlying),
    Matrix(MatrixKind),
}

impl DaySource {
    pub fn name(self) -> String {
        match self {
            Self::Chain(underlying) => source_of(underlying),
            Self::Matrix(kind) => kind.folder().to_string(),
        }
    }

    pub fn registered(archive: &Path, date: Date, registry: &Registry) -> io::Result<Vec<Self>> {
        let listing = list_chain_days(archive, None)?;
        let chains = listing.days.iter().filter(|day| day.date == date);
        let mut sources: Vec<Self> = chains.map(|day| Self::Chain(day.underlying)).collect();
        for kind in [MatrixKind::IndexFno, MatrixKind::Stocks] {
            if matrix_day_files(archive, kind, date)?.is_some() {
                sources.push(Self::Matrix(kind));
            }
        }
        sources.retain(|source| registry.is_registered(date, &source.name()));
        Ok(sources)
    }
}
