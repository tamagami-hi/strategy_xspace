use super::expressions::named_sources;
use super::input::{Extras, HeldDay, LeftOut, Progress, RowsUsed, RunError, RunInput};
use super::left_out::CycleDays;
use super::session::{RunDays, run_days, traded_underlying};
use super::splits::Splits;
use super::unmarked::Bridged;
use super::vix::VixSource;
use super::walk::{Feed, walk_wave};
use crate::calendar::market::{Unannualised, sessions_before};
use crate::candles::daily::DailySpots;
use crate::clock::Clock;
use crate::costs::freeze::Slicing;
use crate::costs::ticks::SaleTicks;
use crate::market_table::minutes::MinuteRow;
use crate::market_table::rows::MarketRow;
use crate::results::candles::FillCandle;
use crate::results::daily::DailyRow;
use crate::results::entry_iv::EntryIv;
use crate::results::equity::EquityPoint;
use crate::results::events::Event;
use crate::results::fills::Fill;
use crate::results::floors::FillFloor;
use crate::results::path::Stretch;
use crate::results::settings::Settings;
use crate::results::trades::Trade;
use crate::spec::document::Document;
use crate::tables::RiskFreeRateRow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use time::Date;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Simulated {
    pub fills: Vec<Fill>,
    pub trades: Vec<Trade>,
    pub days: Vec<DailyRow>,
    pub events: Vec<Event>,
    pub equity: Vec<EquityPoint>,
    pub path: Vec<Stretch>,
    pub left_out: Vec<LeftOut>,
    pub rows: RowsUsed,
    pub unverified_rates: bool,
    pub unknown_charges: BTreeSet<String>,
    pub largest_day: Option<HeldDay>,
    pub days_opened_cold: u32,
    pub special_days: BTreeSet<Date>,
    pub floors: BTreeMap<u32, FillFloor>,
    pub entry_ivs: Vec<EntryIv>,
    pub brokerage_orders: BTreeMap<u32, Slicing>,
    pub session_dte: Option<BTreeMap<Date, Option<i16>>>,
    pub candle_fills: Vec<FillCandle>,
    pub left_out_cycles: Vec<CycleDays>,
    pub bridged: Vec<Bridged>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Keep {
    pub equity: bool,
    pub run_files: bool,
}

impl Keep {
    pub const RUN: Self = Self {
        equity: true,
        run_files: true,
    };
    pub const TRIAL: Self = Self {
        equity: false,
        run_files: false,
    };
}

#[derive(Debug, Clone, Copy)]
pub struct Wave<'a> {
    pub documents: &'a [Document],
    pub in_run: Option<&'a Settings>,
    pub risk_free_rates: &'a [RiskFreeRateRow],
    pub market_rows: &'a [MarketRow],
    pub minute_rows: &'a [MinuteRow],
    pub threads: usize,
    pub keep: Keep,
    pub entries_end: &'a [Option<u64>],
    pub ticks: Option<&'a SaleTicks>,
    pub prepared: Option<Prepared<'a>>,
    pub daily: Option<&'a DailySpots>,
}

#[derive(Debug, Clone, Copy)]
pub struct Prepared<'a> {
    pub days: &'a RunDays,
    pub warm_dates: Option<&'a [Date]>,
    pub spill: Option<&'a [PathBuf]>,
}

pub fn simulate(
    input: &RunInput<'_>,
    document: &Document,
    in_run: Option<&Settings>,
    extras: &Extras<'_>,
    progress: &mut dyn FnMut(&Progress),
    stop: &AtomicBool,
) -> Result<Simulated, RunError> {
    let wave = Wave {
        documents: std::slice::from_ref(document),
        in_run,
        risk_free_rates: extras.risk_free_rates,
        market_rows: extras.market_rows,
        minute_rows: extras.minute_rows,
        threads: 1,
        keep: Keep::RUN,
        entries_end: &[],
        ticks: None,
        prepared: None,
        daily: None,
    };
    let mut simulated = simulate_wave(input, &wave, progress, stop)?;
    Ok(simulated.swap_remove(0))
}

pub fn simulate_wave(
    input: &RunInput<'_>,
    wave: &Wave<'_>,
    progress: &mut dyn FnMut(&Progress),
    stop: &AtomicBool,
) -> Result<Vec<Simulated>, RunError> {
    let document = wave
        .documents
        .first()
        .ok_or_else(|| RunError::Unsupported("a wave holds no trial".into()))?;
    let owned = wave.ticks.is_none().then(|| {
        let name = super::matrix::name(document);
        SaleTicks::EMPTY.with_nse(input.tables.ticks, name)
    });
    let wave = &Wave {
        ticks: wave.ticks.or(owned.as_ref()),
        ..*wave
    };
    let days = match wave.prepared {
        Some(prepared) => prepared.days.clone(),
        None => run_days_of(input, document)?,
    };
    let run_dates = days.run_dates();
    let source = super::run_source::run_source(input, wave.documents)?;
    let origin = super::vix::vix_origin(document);
    let feed = Feed {
        clock: Clock::new(source, run_dates.iter().copied()),
        vix: VixSource::new(
            input.archive,
            input.store,
            super::matrix::name(document),
            origin,
            &run_dates,
            super::vix::vix_from_own_day(document),
        ),
        named: named_sources(input, wave.documents, origin, &run_dates),
        model: input
            .fields
            .fill_model
            .per_second(input.fields.fill_delay_seconds)?,
        days,
        candle: None,
    };
    walk_wave(input, wave, feed, progress, stop)
}

pub(super) fn run_days_of(input: &RunInput<'_>, document: &Document) -> Result<RunDays, RunError> {
    let mut days = listed_days(input, document)?;
    Splits::of(input, document).leave_out(&mut days);
    Ok(days)
}

fn listed_days(input: &RunInput<'_>, document: &Document) -> Result<RunDays, RunError> {
    match super::matrix::source_kind(document) {
        Some(kind) if !super::matrix::trades_options(document) => super::matrix::days(input, kind),
        _ => run_days(input, traded_underlying(document)?.0),
    }
}

pub fn annualised_on(
    input: &RunInput<'_>,
    document: &Document,
    date: Date,
) -> Result<f64, Unannualised> {
    let exchange = super::session::exchange(document).map_err(|_| Unannualised::Unclassified)?;
    sessions_before(date, exchange, input.tables.holidays)
}
