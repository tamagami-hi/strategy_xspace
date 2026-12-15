use super::price::Pricing;
use super::stops::Legs;
use crate::backtest::record::{RUN_FILE, RunRecord};
use crate::metrics::positions::Books;
use crate::results::ResultsError;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::json::read_json;
use crate::results::table::read_table;
use crate::spec::read_alone::read_alone;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct HeldOnRun {
    pub events: Vec<Event>,
    pub legs: Option<Legs>,
    pub pricing: Pricing,
}

impl HeldOnRun {
    pub fn read(run: &Path) -> Result<Self, ResultsError> {
        let record: RunRecord = read_json(&run.join(RUN_FILE))?;
        let logged = run.join(EVENTS_FILE);
        let events = match logged.is_file() {
            true => read_table(&logged)?,
            false => Vec::new(),
        };
        let document = read_alone(&record.document.to_string()).document;
        let legs = document.map(|document| Legs {
            ids: document.every_leg().map(|leg| leg.id.clone()).collect(),
            books: Books::of(&document),
        });
        let slippage = record
            .candles
            .as_ref()
            .map(|candles| candles.slippage_paise);
        Ok(Self {
            events,
            legs,
            pricing: Pricing::of(&record.fill_model, slippage),
        })
    }
}
