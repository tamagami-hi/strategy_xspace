use ssp_core::archive::chain::day::DayColumns;
use ssp_core::backtest::daily::seed_day;
use ssp_core::backtest::day::{DayRun, DaySetup};
use ssp_core::backtest::expressions::{ChainWarm, warm_day};
use ssp_core::backtest::vix::VixDay;
use ssp_core::candles::daily::DailySpots;
use ssp_core::clock::sources::{SourceDays, Sources};
use ssp_core::costs::ticks::SaleTicks;
use ssp_core::results::events::Event;
use ssp_core::spec::document::Document;
use ssp_core::spec::expressions::Expressions;
use ssp_core::spec::series::{BarTimeframe, DataMode};
use ssp_core::view::Holds;
use std::collections::BTreeSet;
use std::sync::Arc;
use time::Date;

pub struct CandleStep {
    pub day: Arc<SourceDays>,
    pub bar: BarTimeframe,
    pub ticks: Option<SaleTicks>,
    pub events: Vec<Event>,
}

impl CandleStep {
    pub fn vix(&self) -> VixDay {
        VixDay::Sources(Arc::clone(&self.day))
    }

    pub fn expressions(&self, document: &Document) -> Result<Option<Expressions>, String> {
        Expressions::of_run(document, (DataMode::Ohlc, Some(self.bar)))
    }
}

pub enum Warm {
    Chain(ChainWarm),
    Sources { source: Sources, dates: Vec<Date> },
    Daily(DailySpots),
}

pub trait StepDay: Holds + Clone {
    fn own_vix(&self) -> VixDay;
    fn warm<'a>(
        run: &mut DayRun<'a, Self>,
        setup: &DaySetup<'a>,
        warm: &Warm,
        archived: &BTreeSet<Date>,
    );
}

impl StepDay for Arc<DayColumns> {
    fn own_vix(&self) -> VixDay {
        VixDay::Chain(Arc::clone(self))
    }

    fn warm<'a>(
        run: &mut DayRun<'a, Self>,
        setup: &DaySetup<'a>,
        warm: &Warm,
        archived: &BTreeSet<Date>,
    ) {
        if let Warm::Chain(chain) = warm {
            warm_day(run, setup, &chain.source, &chain.dates, archived);
        }
    }
}

impl StepDay for Arc<SourceDays> {
    fn own_vix(&self) -> VixDay {
        VixDay::Missing
    }

    fn warm<'a>(
        run: &mut DayRun<'a, Self>,
        setup: &DaySetup<'a>,
        warm: &Warm,
        archived: &BTreeSet<Date>,
    ) {
        match warm {
            Warm::Sources { source, dates } => {
                warm_day(run, setup, source, dates, archived);
            }
            Warm::Daily(daily) => seed_day(run, daily.view(daily.lookback())),
            Warm::Chain(_) => {}
        }
    }
}
