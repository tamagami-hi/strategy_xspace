use super::walk::{DayPart, Stopped, walk};
use crate::clock::sources::{SourceDays, Sources};
use crate::clock::{ClockError, Opens};
use crate::results::ResultsError;
use crate::results::daily::DAILY_FILE;
use crate::results::folder::PartialFolder;
use crate::results::trades::TRADES_FILE;
use crate::results::view::{VIEW_DIR, VIEW_FILE};
use crate::store::day_source::{StoreAccess, StoredSources};
use std::fs;
use std::io;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use time::Date;

pub trait ViewPart: DayPart {
    fn dates(&self) -> Vec<Date>;
    fn write(self, view: &Path) -> Result<(), ResultsError>;
}

pub struct Place<'a> {
    pub view: &'a Path,
    pub output: &'a Path,
    pub sources: Sources,
    pub store: Option<&'a StoreAccess>,
}

#[derive(Debug, thiserror::Error)]
pub enum StepError {
    #[error(transparent)]
    Stopped(#[from] Stopped),
    #[error(transparent)]
    Results(#[from] ResultsError),
    #[error("the analysis's folder: {0}")]
    Io(#[from] io::Error),
}

enum Source {
    Archive(Sources),
    Stored(StoredSources),
}

impl Opens for Source {
    type Day = SourceDays;

    fn open(&self, date: Date) -> Result<SourceDays, ClockError> {
        match self {
            Self::Archive(sources) => sources.open(date),
            Self::Stored(sources) => sources.open(date),
        }
    }
}

fn source_of(sources: Sources, store: Option<&StoreAccess>) -> Source {
    match store {
        None => Source::Archive(sources),
        Some(store) => Source::Stored(StoredSources {
            sources,
            store: store.clone(),
        }),
    }
}

pub fn published(
    from: &Path,
    output: &Path,
    write: impl FnOnce(&Path) -> Result<(), ResultsError>,
) -> Result<(), StepError> {
    let leftover = output.join(format!(".{VIEW_DIR}.partial"));
    if leftover.exists() {
        fs::remove_dir_all(&leftover)?;
    }
    let done = output.join(VIEW_DIR);
    if done.exists() {
        fs::remove_dir_all(&done)?;
    }
    let partial = PartialFolder::create(output, VIEW_DIR)?;
    for name in [VIEW_FILE, DAILY_FILE, TRADES_FILE] {
        fs::copy(from.join(name), partial.path().join(name))?;
    }
    write(partial.path())?;
    partial.finish()?;
    Ok(())
}

pub fn read_market<P: ViewPart>(
    mut part: P,
    place: Place<'_>,
    progress: &mut dyn FnMut(usize, usize),
    stop: &AtomicBool,
) -> Result<(), StepError> {
    let dates = part.dates();
    let source = source_of(place.sources, place.store);
    walk(source, dates, &mut part, progress, stop)?;
    published(place.view, place.output, |view| part.write(view))
}
