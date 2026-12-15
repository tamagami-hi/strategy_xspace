use crate::replay::ended::{Ended, ended_of, unended_pnl};
use crate::replay::margin::MarginBook;
use crate::replay::step_day::{CandleStep, StepDay, Warm};
use serde_json::{Value, json};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::backtest::RunError;
use ssp_core::backtest::day::{DayOutcome, DayRun, DaySetup, Held, Start};
use ssp_core::backtest::input::AdminRows;
use ssp_core::backtest::level_book::LevelsSince;
use ssp_core::backtest::matrix::name;
use ssp_core::backtest::prior::{WindowDay, day_range};
use ssp_core::backtest::session::exchange;
use ssp_core::backtest::vix::VixDay;
use ssp_core::calendar::market::Unannualised;
use ssp_core::catalogue::object::Reason;
use ssp_core::costs::brokerage::Plan;
use ssp_core::costs::freeze::{FreezeRow, Freezes};
use ssp_core::costs::ticks::TickRow;
use ssp_core::registry::market::MarketRow;
use ssp_core::registry::minutes::MinuteRow;
use ssp_core::registry::table::Registry;
use ssp_core::results::events::Event;
use ssp_core::results::fills::Fill;
use ssp_core::results::settings::Settings;
use ssp_core::results::trades::Trade;
use ssp_core::results::view::StrategyVersion;
use ssp_core::sim::fill::Model;
use ssp_core::spec::breakout::DayRange;
use ssp_core::spec::document::{Document, StrategyType};
use ssp_core::spec::expressions::{ExpressionDay, Expressions};
use ssp_core::tables::{
    BrokeragePlanRow, ChargeRow, HolidayRow, LotSizeRow, RiskFreeRateRow, SessionRow,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, PoisonError};
use time::Date;

pub struct Attached {
    pub document: Document,
    pub strategy: StrategyVersion,
    pub capital_paise: Option<i64>,
    pub model: Model,
    pub vix: Option<Arc<DayColumns>>,
    pub prior_range: DayRange,
    pub prior_refused: Vec<(Date, Vec<Reason>)>,
    pub sessions: Vec<SessionRow>,
    pub holidays: Vec<HolidayRow>,
    pub lot_sizes: Vec<LotSizeRow>,
    pub charges: Vec<ChargeRow>,
    pub plan: Option<(String, Vec<BrokeragePlanRow>)>,
    pub freezes: Vec<FreezeRow>,
    pub ticks: Vec<TickRow>,
    pub risk_free_rates: Vec<RiskFreeRateRow>,
    pub market_rows: Vec<MarketRow>,
    pub minute_rows: Vec<MinuteRow>,
    pub expressions: Option<Mutex<Expressions>>,
    pub named_vix: Vec<(String, VixDay)>,
    pub sessions_per_year: Result<f64, Unannualised>,
    pub include_untrusted_days: bool,
    pub warm: Option<Warm>,
    pub settings: Settings,
    pub archived_dates: Arc<BTreeSet<Date>>,
    pub labels: Vec<String>,
    pub opening: Vec<Event>,
    pub candle: Option<CandleStep>,
}

pub struct Stepper<'a, D = Arc<DayColumns>> {
    attached: &'a Attached,
    registry: &'a Registry,
    day: D,
    run: Option<DayRun<'a, D>>,
    ended: Option<Ended>,
    traded: Vec<Trade>,
    fills: Vec<Value>,
    events: Vec<Value>,
    sent: Sent,
    stop: AtomicBool,
    last_levels: Option<LevelsSince>,
}

#[derive(Default)]
struct Sent {
    fills: usize,
    events: BTreeMap<String, usize>,
}

impl Sent {
    fn note(&mut self, fills: usize, events: &[Value]) {
        self.fills += fills;
        for each in events {
            *self.events.entry(each.to_string()).or_default() += 1;
        }
    }

    fn unsent(&mut self, outcome: &DayOutcome) -> (Vec<Value>, Vec<Value>) {
        let fills = outcome.fills.iter().skip(self.fills).map(fill).collect();
        let events = outcome
            .events
            .iter()
            .map(event)
            .filter(|each| match self.events.get_mut(&each.to_string()) {
                Some(count) if *count > 0 => {
                    *count -= 1;
                    false
                }
                _ => true,
            })
            .collect();
        (fills, events)
    }
}

fn text(error: &RunError) -> String {
    error.to_string()
}

fn position(held: &Held) -> Value {
    json!({
        "leg": held.leg,
        "security_id": held.security_id,
        "qty": i64::from(held.side.sign()) * held.quantity,
        "avg_paise": held.entry_paise,
        "ltp_paise": held.ltp_paise,
        "pnl_paise": held.pnl_paise,
    })
}

fn fill(fill: &Fill) -> Value {
    json!({
        "ts": fill.ts,
        "leg": fill.leg,
        "security_id": fill.security_id,
        "side": if fill.side.sign() > 0 { "buy" } else { "sell" },
        "qty": fill.quantity,
        "price_paise": fill.fill_price,
        "reason": fill.reason.name(),
        "decision_ts": fill.decision_ts,
    })
}

fn event(event: &Event) -> Value {
    json!({
        "ts": event.ts,
        "kind": event.kind,
        "leg": event.leg,
        "security_id": event.security_id,
        "detail": event.detail,
    })
}

fn seeded(attached: &Attached) -> Vec<Value> {
    let events = attached
        .candle
        .as_ref()
        .map(|candle| candle.events.as_slice());
    let candles = events.unwrap_or_default();
    attached.opening.iter().chain(candles).map(event).collect()
}

fn closed(trade: &Trade) -> Value {
    json!({
        "leg": trade.leg,
        "security_id": trade.security_id,
        "qty": i64::from(trade.side.sign()) * trade.quantity,
        "entry_ts": trade.entry_ts,
        "entry_paise": trade.entry_price,
        "exit_ts": trade.exit_ts,
        "exit_paise": trade.exit_price,
        "reason": trade.exit_reason.name(),
        "pnl_paise": trade.gross_pnl,
    })
}

pub(crate) fn plan_of(attached: &Attached) -> Option<Plan<'_>> {
    let freezes = Freezes::of(name(&attached.document), &attached.freezes);
    Plan::of(attached.plan.as_ref(), freezes)
}

pub fn range_of<D: StepDay>(
    attached: &Attached,
    registry: &Registry,
    day: &D,
) -> Result<WindowDay, String> {
    let setup = setup_of(attached, registry, None);
    let dates = Arc::clone(&attached.archived_dates);
    let vix = vix_for(attached, day);
    day_range(&setup, day.clone(), vix, dates).map_err(|error| text(&error))
}

fn vix_for<D: StepDay>(attached: &Attached, day: &D) -> VixDay {
    if let Some(candle) = &attached.candle {
        return candle.vix();
    }
    match &attached.vix {
        Some(vix) => VixDay::of(Some(Arc::clone(vix))),
        None => day.own_vix(),
    }
}

fn setup_of<'a>(
    attached: &'a Attached,
    registry: &'a Registry,
    expressions: Option<ExpressionDay<'a>>,
) -> DaySetup<'a> {
    let held = attached.document.strategy_type != StrategyType::Intraday;
    DaySetup {
        document: &attached.document,
        registry,
        tables: AdminRows {
            sessions: &attached.sessions,
            lot_sizes: &attached.lot_sizes,
            charges: &attached.charges,
            holidays: &attached.holidays,
            ticks: &attached.ticks,
        },
        brokerage: plan_of(attached),
        model: attached.model,
        in_run: held.then_some(&attached.settings),
        risk_free_rates: &attached.risk_free_rates,
        prior_range: attached.prior_range,
        expressions,
        market_rows: &attached.market_rows,
        minute_rows: &attached.minute_rows,
        entries_end: None,
        pricing: None,
        ticks: attached
            .candle
            .as_ref()
            .and_then(|candle| candle.ticks.as_ref()),
    }
}

fn run_of<'a, D: StepDay>(
    setup: &DaySetup<'a>,
    attached: &Attached,
    day: &D,
) -> Result<DayRun<'a, D>, String> {
    let vix = vix_for(attached, day);
    let dates = Arc::clone(&attached.archived_dates);
    DayRun::open_with_days(setup, day.clone(), vix, Start::DAY, dates).map_err(|error| text(&error))
}

fn fresh_expressions(attached: &Attached) -> Result<Option<ExpressionDay<'_>>, String> {
    let Some(state) = &attached.expressions else {
        return Ok(None);
    };
    let fresh = match &attached.candle {
        Some(candle) => candle.expressions(&attached.document)?,
        None => Expressions::of(&attached.document)?,
    };
    let mut fresh = fresh.ok_or("the strategy's expressions are gone")?;
    fresh.set_named_vix(attached.named_vix.clone());
    *state.lock().unwrap_or_else(PoisonError::into_inner) = fresh;
    Ok(Some(ExpressionDay {
        state,
        sessions_per_year: attached.sessions_per_year,
    }))
}

impl<'a, D: StepDay> Stepper<'a, D> {
    fn opened(
        attached: &'a Attached,
        registry: &'a Registry,
        day: &D,
    ) -> Result<DayRun<'a, D>, String> {
        let setup = setup_of(attached, registry, fresh_expressions(attached)?);
        let mut run = run_of(&setup, attached, day)?;
        run.note_refused(&attached.prior_refused);
        if let Some(warm) = &attached.warm {
            D::warm(&mut run, &setup, warm, &attached.archived_dates);
        }
        run.record_levels();
        Ok(run)
    }

    pub fn open(attached: &'a Attached, registry: &'a Registry, day: D) -> Result<Self, String> {
        let run = Self::opened(attached, registry, &day)?;
        Ok(Self {
            attached,
            registry,
            day,
            run: Some(run),
            ended: None,
            traded: Vec::new(),
            fills: Vec::new(),
            events: seeded(attached),
            sent: Sent::default(),
            stop: AtomicBool::new(false),
            last_levels: None,
        })
    }

    pub fn restart(&mut self, second: u64) -> Result<(), String> {
        self.run = Some(Self::opened(self.attached, self.registry, &self.day)?);
        self.sent = Sent::default();
        self.ended = None;
        self.traded.clear();
        self.fills.clear();
        self.events = seeded(self.attached);
        self.step_to(second)?;
        self.fills.clear();
        self.events = seeded(self.attached);
        Ok(())
    }

    pub fn step_to(&mut self, second: u64) -> Result<(), String> {
        let Some(run) = self.run.as_mut() else {
            return Ok(());
        };
        run.step_to(second, &self.stop)
            .map_err(|error| text(&error))?;
        let news = run.take_new();
        let events: Vec<Value> = news.events.iter().map(event).collect();
        self.sent.note(news.fills.len(), &events);
        self.fills.extend(news.fills.iter().map(fill));
        self.events.extend(events);
        Ok(())
    }

    pub fn take_levels(&mut self) -> Option<LevelsSince> {
        match self.run.as_mut() {
            Some(run) => run.take_levels(),
            None => self.last_levels.take(),
        }
    }

    pub fn take_fills(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.fills)
    }

    pub fn take_events(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.events)
    }

    pub fn positions(&self) -> Value {
        let Some(run) = &self.run else {
            return json!([]);
        };
        let held = run.state().positions;
        Value::Array(held.iter().map(position).collect())
    }

    pub fn closed(&self) -> Value {
        let trades = self
            .run
            .as_ref()
            .map_or(&self.traded[..], |run| run.closed());
        Value::Array(trades.iter().map(closed).collect())
    }

    pub fn margin_book(&self, second: u64) -> Result<MarginBook, String> {
        let trades = match &self.run {
            Some(run) => run.trades_so_far(),
            None => self.traded.clone(),
        };
        Ok(MarginBook {
            second,
            date: self.day.date(),
            kind: self.attached.document.underlying.kind(),
            exchange: exchange(&self.attached.document).map_err(|error| text(&error))?,
            trades,
            sessions: self.attached.sessions.clone(),
            holidays: self.attached.holidays.clone(),
        })
    }

    pub fn pnl(&self) -> Value {
        let Some(run) = &self.run else {
            let ended = self.ended.as_ref();
            return ended.map_or_else(unended_pnl, |ended| ended.pnl.clone());
        };
        let state = run.state();
        json!({
            "realised_paise": state.realised,
            "unrealised_paise": state.unrealised,
            "charges_paise": state.charges,
            "slippage_paise": state.slippage,
            "slippage_pct_paise": state.pct_slippage,
            "brokerage_at_least": state.brokerage_floor,
        })
    }

    pub fn finish(&mut self) -> Result<Value, String> {
        if let Some(ended) = &self.ended {
            return Ok(ended.end.clone());
        }
        let mut run = self.run.take().ok_or("the day has already ended")?;
        self.last_levels = run.take_levels();
        let outcome = run.finish(&self.stop).map_err(|error| text(&error))?;
        let (fills, events) = self.sent.unsent(&outcome);
        self.fills.extend(fills);
        self.events.extend(events);
        self.traded = outcome.trades.clone();
        let ended = ended_of(self.attached, self.registry, &outcome)?;
        let end = ended.end.clone();
        self.ended = Some(ended);
        Ok(end)
    }
}
