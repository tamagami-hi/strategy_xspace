use super::price::Pricing;
use super::stops::{Legs, LoneExit};
use crate::backtest::input::FillModel;
use crate::backtest::left_out::counted_events;
use crate::backtest::record::{RUN_FILE, RunRecord};
use crate::metrics::positions::Books;
use crate::results::ResultsError;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::json::read_json;
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::spec::read_alone::read_alone;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct HeldOnRun {
    pub events: Vec<Event>,
    pub legs: Option<Legs>,
    pub pricing: Pricing,
    pub lone_exit: LoneExit,
}

fn time_exit(document: &Document) -> Option<time::Time> {
    Some(document.timing.exit_time.as_ref()?.literal()?.0)
}

impl HeldOnRun {
    pub fn read(run: &Path) -> Result<Self, ResultsError> {
        let record: RunRecord = read_json(&run.join(RUN_FILE))?;
        let logged = run.join(EVENTS_FILE);
        let events = match logged.is_file() {
            true => read_table(&logged)?,
            false => Vec::new(),
        };
        let left_out = record.left_out_cycles.as_deref().unwrap_or_default();
        let events = counted_events(events, left_out);
        let document = read_alone(&record.document.to_string()).document;
        let own_delay = FillModel::from_name(&record.fill_model).map_or(0, FillModel::own_delay);
        let lone_exit = LoneExit {
            time: document.as_ref().and_then(time_exit),
            delay_seconds: u64::from(record.fill_delay_seconds.unwrap_or(own_delay)),
        };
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
            lone_exit,
        })
    }
}
