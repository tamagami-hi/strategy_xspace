pub mod price;
pub mod row;
pub mod run;
pub mod stops;

use super::attribution::{AXIS_UNTRUSTED, NO_MARKET_DATA};
use super::holding::{Contract, Holding};
use super::minutes::{NO_CANDLE_FOLDER, minute_dates, not_opened_reason};
use super::step::ViewPart;
use super::walk::DayPart;
use crate::archive::chain::day::DayColumns;
use crate::clock::ClockError;
use crate::clock::sources::SourceDays;
use crate::exchange::UnderlyingKind;
use crate::registry::table::Registry;
use crate::results::ResultsError;
use crate::results::fills::Side;
use crate::results::table::write_table;
use crate::results::trades::Trade;
use crate::results::view::ViewDay;
use crate::view::View;
use price::{Pricing, SETTLEMENT, price_at};
use row::{HELD_ON_FILE, HeldOnRow};
use run::HeldOnRun;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;
use stops::{NO_STOPPED_TRADE, Stop, stops_of};
use time::Date;

const MS_PER_SECOND: i64 = 1000;

pub struct HeldOnGiven<'a> {
    pub trades: &'a [Trade],
    pub days: &'a [ViewDay],
    pub run: &'a HeldOnRun,
    pub kind: UnderlyingKind,
    pub candle_folder: bool,
}

struct Pending {
    row: usize,
    second: u64,
    contract: Contract,
    closing: Side,
}

pub struct HeldOn {
    rows: Vec<HeldOnRow>,
    pending: BTreeMap<Date, Vec<Pending>>,
    minute_dates: BTreeSet<Date>,
    pricing: Pricing,
    registry: Registry,
}

fn row_of(stop: &Stop<'_>) -> HeldOnRow {
    HeldOnRow {
        date: stop.date,
        stop_ts: stop.ts,
        by: stop.by.clone(),
        on: stop.on.clone(),
        trade_id: stop.trade.map(|trade| trade.trade_id),
        held_to_ts: None,
        held_to_price: None,
        price_basis: None,
        unknown: None,
    }
}

impl HeldOn {
    pub fn new(given: HeldOnGiven<'_>) -> Self {
        let mut held = Self {
            rows: Vec::new(),
            pending: BTreeMap::new(),
            minute_dates: minute_dates(given.days),
            pricing: given.run.pricing,
            registry: Registry::default(),
        };
        for stop in stops_of(given.run, given.trades) {
            held.plan(&stop, &given);
        }
        held
    }

    fn plan(&mut self, stop: &Stop<'_>, given: &HeldOnGiven<'_>) {
        let mut row = row_of(stop);
        let holding = stop.trade.and_then(|trade| Holding::of(trade, given.kind));
        let why = match (stop.held_to, holding, stop.trade) {
            (Err(why), _, _) => why,
            (Ok(_), None, _) | (Ok(_), _, None) => NO_STOPPED_TRADE,
            (Ok(to), Some(holding), Some(trade)) => {
                row.held_to_ts = Some(to.second as i64 * MS_PER_SECOND);
                if let Some(cash) = to.settlement {
                    row.held_to_price = Some(cash);
                    row.price_basis = Some(SETTLEMENT.to_string());
                    self.rows.push(row);
                    return;
                }
                if self.minute_dates.contains(&to.date) && !given.candle_folder {
                    NO_CANDLE_FOLDER
                } else {
                    let pending = Pending {
                        row: self.rows.len(),
                        second: to.second,
                        contract: holding.contract,
                        closing: trade.side.opposite(),
                    };
                    self.pending.entry(to.date).or_default().push(pending);
                    NO_MARKET_DATA
                }
            }
        };
        row.unknown = Some(why.to_string());
        self.rows.push(row);
    }

    pub fn finish(self) -> Vec<HeldOnRow> {
        self.rows
    }
}

impl DayPart for HeldOn {
    fn read_day(&mut self, day: &Arc<SourceDays>) {
        let Some(mut waiting) = self.pending.remove(&day.date()) else {
            return;
        };
        waiting.sort_by_key(|pending| pending.second);
        let minute = self.minute_dates.contains(&day.date());
        let untrusted = day.chain().is_some_and(DayColumns::axis_untrusted);
        let mut view = View::new(Arc::clone(day), &self.registry);
        for pending in waiting {
            let option = matches!(pending.contract, Contract::Option { .. });
            view.advance(pending.second);
            let read = match option && untrusted {
                true => Err(AXIS_UNTRUSTED),
                false => price_at(
                    &view,
                    &pending.contract,
                    (pending.closing, pending.second),
                    (self.pricing, minute),
                ),
            };
            let row = &mut self.rows[pending.row];
            match read {
                Ok((price, basis)) => {
                    row.held_to_price = Some(price);
                    row.price_basis = Some(basis.to_string());
                    row.unknown = None;
                }
                Err(why) => row.unknown = Some(why.to_string()),
            }
        }
    }

    fn not_opened(&mut self, date: Date, error: &ClockError) {
        let Some(waiting) = self.pending.remove(&date) else {
            return;
        };
        let why = match self.minute_dates.contains(&date) {
            true => not_opened_reason(error),
            false => NO_MARKET_DATA,
        };
        for pending in waiting {
            self.rows[pending.row].unknown = Some(why.to_string());
        }
    }
}

impl ViewPart for HeldOn {
    fn dates(&self) -> Vec<Date> {
        self.pending.keys().copied().collect()
    }

    fn write(self, view: &Path) -> Result<(), ResultsError> {
        write_table(&view.join(HELD_ON_FILE), &self.rows)
    }
}
