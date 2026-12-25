use crate::http::error::ApiError;
use crate::http::results::Opened;
use ssp_core::adjust::counted::CountedOn;
use ssp_core::backtest::left_out::{LeftOutCycle, counted_events, counted_fills, left_out_trades};
use ssp_core::backtest::record::{RUN_FILE, RunRecord};
use ssp_core::metrics::positions::Books;
use ssp_core::metrics::stored::document_in;
use ssp_core::results::daily::DAILY_FILE;
use ssp_core::results::events::{EVENTS_FILE, Event};
use ssp_core::results::fills::{FILLS_FILE, Fill};
use ssp_core::results::json::read_json;
use ssp_core::results::table::{Table, read_table};
use ssp_core::results::trades::{TRADES_FILE, Trade};
use ssp_core::results::view::{ViewDay, ViewTrade};
use ssp_core::spec::document::Document;
use std::path::Path;
use std::sync::OnceLock;

type Kept<T> = OnceLock<Result<T, String>>;

pub(crate) struct RunFiles<'o> {
    pub(crate) opened: &'o Opened,
    record: Kept<Option<RunRecord>>,
    document: Kept<Document>,
    books: Kept<Books>,
    fills: Kept<Vec<Fill>>,
    view_days: Kept<Vec<ViewDay>>,
    view_trades: Kept<Vec<ViewTrade>>,
    events: Kept<Option<Vec<Event>>>,
}

fn rows<T: Table>(path: &Path) -> Result<Vec<T>, String> {
    read_table(path).map_err(|error| error.to_string())
}

fn served<T>(kept: &Result<T, String>) -> Result<&T, ApiError> {
    kept.as_ref().map_err(ApiError::internal)
}

impl<'o> RunFiles<'o> {
    pub(crate) fn new(opened: &'o Opened) -> Self {
        Self {
            opened,
            record: OnceLock::new(),
            document: OnceLock::new(),
            books: OnceLock::new(),
            fills: OnceLock::new(),
            view_days: OnceLock::new(),
            view_trades: OnceLock::new(),
            events: OnceLock::new(),
        }
    }

    pub(crate) fn kept_record(&self) -> &Result<Option<RunRecord>, String> {
        self.record.get_or_init(|| {
            let path = self.opened.folder.join(RUN_FILE);
            match path.exists() {
                true => read_json(&path)
                    .map(Some)
                    .map_err(|error| error.to_string()),
                false => Ok(None),
            }
        })
    }

    pub(crate) fn record(&self) -> Result<Option<&RunRecord>, ApiError> {
        served(self.kept_record()).map(Option::as_ref)
    }

    pub(crate) fn document(&self) -> Result<&Document, String> {
        let kept = self.document.get_or_init(|| {
            let record = self.kept_record().as_ref().map_err(Clone::clone)?;
            let record = record.as_ref().ok_or_else(|| format!("no {RUN_FILE}"))?;
            document_in(record).map_err(|error| error.to_string())
        });
        kept.as_ref().map_err(Clone::clone)
    }

    pub(crate) fn books(&self) -> Result<&Books, String> {
        let kept = self.books.get_or_init(|| self.document().map(Books::of));
        kept.as_ref().map_err(Clone::clone)
    }

    pub(crate) fn left_out(&self) -> Result<&[LeftOutCycle], String> {
        let record = self.kept_record().as_ref().map_err(Clone::clone)?;
        let cycles = record
            .as_ref()
            .and_then(|record| record.left_out_cycles.as_deref());
        Ok(cycles.unwrap_or_default())
    }

    pub(crate) fn counted_on(&self) -> Result<CountedOn, ApiError> {
        let record = self.record()?;
        Ok(record.map_or_else(CountedOn::default, |record| CountedOn::of(&record.left_out)))
    }

    pub(crate) fn stored_trades(&self) -> Result<Vec<Trade>, String> {
        rows(&self.opened.folder.join(TRADES_FILE))
    }

    pub(crate) fn kept_fills(&self) -> &Result<Vec<Fill>, String> {
        self.fills.get_or_init(|| {
            let fills = rows(&self.opened.folder.join(FILLS_FILE))?;
            let left_out = left_out_trades(self.left_out()?);
            match left_out.is_empty() {
                true => Ok(fills),
                false => Ok(counted_fills(fills, &self.stored_trades()?, &left_out)),
            }
        })
    }

    pub(crate) fn fills(&self) -> Result<&[Fill], ApiError> {
        served(self.kept_fills()).map(Vec::as_slice)
    }

    pub(crate) fn kept_view_days(&self) -> &Result<Vec<ViewDay>, String> {
        self.view_days
            .get_or_init(|| rows(&self.opened.view_file(DAILY_FILE)))
    }

    pub(crate) fn view_days(&self) -> Result<&[ViewDay], ApiError> {
        served(self.kept_view_days()).map(Vec::as_slice)
    }

    pub(crate) fn kept_view_trades(&self) -> &Result<Vec<ViewTrade>, String> {
        self.view_trades
            .get_or_init(|| rows(&self.opened.view_file(TRADES_FILE)))
    }

    pub(crate) fn view_trades(&self) -> Result<&[ViewTrade], ApiError> {
        served(self.kept_view_trades()).map(Vec::as_slice)
    }

    pub(crate) fn events(&self) -> Result<Option<&[Event]>, ApiError> {
        let kept = self.events.get_or_init(|| {
            let path = self.opened.folder.join(EVENTS_FILE);
            match path.is_file() {
                true => Ok(Some(counted_events(rows(&path)?, self.left_out()?))),
                false => Ok(None),
            }
        });
        served(kept).map(|events| events.as_deref())
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/http/run_files.rs"]
mod tests;
