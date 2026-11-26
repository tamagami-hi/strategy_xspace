use crate::replay::step_day::{StepDay, Warm};
use serde_json::{Value, json};
use ssp_core::adjust::view::{Run, Stored};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::backtest::RunError;
use ssp_core::backtest::day::{DayOutcome, DayRun, DaySetup, Held, Start};
use ssp_core::backtest::input::AdminRows;
use ssp_core::backtest::matrix::kind;
use ssp_core::backtest::run::base_adjusted;
use ssp_core::backtest::session::exchange;
use ssp_core::backtest::vix::VixDay;
use ssp_core::costs::brokerage::Plan;
use ssp_core::costs::charges::Tables;
use ssp_core::metrics::report::OPTIMISTIC_FILLS;
use ssp_core::metrics::unknowns::{PlanSeen, Sources, unknowns};
use ssp_core::registry::market::MarketRow;
use ssp_core::registry::table::Registry;
use ssp_core::results::events::Event;
use ssp_core::results::fills::Fill;
use ssp_core::results::settings::Settings;
use ssp_core::results::trades::Trade;
use ssp_core::results::view::{RateUsed, StrategyVersion};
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
    pub sessions: Vec<SessionRow>,
    pub holidays: Vec<HolidayRow>,
    pub lot_sizes: Vec<LotSizeRow>,
    pub charges: Vec<ChargeRow>,
    pub plan: Option<(String, Vec<BrokeragePlanRow>)>,
    pub risk_free_rates: Vec<RiskFreeRateRow>,
    pub market_rows: Vec<MarketRow>,
    pub expressions: Option<Mutex<Expressions>>,
    pub named_vix: Vec<(String, VixDay)>,
    pub sessions_per_year: Option<f64>,
    pub warm: Option<Warm>,
    pub settings: Settings,
    pub archived_dates: Arc<BTreeSet<Date>>,
    pub optimistic: bool,
}

pub struct Stepper<'a, D = Arc<DayColumns>> {
    attached: &'a Attached,
    registry: &'a Registry,
    day: D,
    run: Option<DayRun<'a, D>>,
    ended: Option<Value>,
    closed: Vec<Value>,
    fills: Vec<Value>,
    events: Vec<Value>,
    sent: Sent,
    stop: AtomicBool,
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

fn plan_of(attached: &Attached) -> Option<Plan<'_>> {
    let plan = attached.plan.as_ref();
    plan.map(|(name, rows)| Plan { name, rows })
}

fn ended_of(attached: &Attached, outcome: &DayOutcome) -> Result<Value, String> {
    let document = &attached.document;
    let exchange = exchange(document).map_err(|error| text(&error))?;
    let rate = |row: &RiskFreeRateRow| RateUsed {
        id: row.id,
        effective_from: row.effective_from,
        rate_ppb: row.rate_ppb,
    };
    let run_kind = kind(document).map_err(|error| text(&error))?;
    let run = Run {
        exchange,
        kind: run_kind,
        tables: Tables {
            charges: &attached.charges,
            plan: plan_of(attached),
        },
        unverified_rates: outcome.unverified_rates,
        capital_paise: attached.capital_paise,
        benchmark_sharpe: None,
        risk_free_rates: attached.risk_free_rates.iter().map(rate).collect(),
        strategy: attached.strategy.clone(),
        intraday: document.strategy_type == StrategyType::Intraday,
    };
    let stored = Stored {
        fills: &outcome.fills,
        trades: &outcome.trades,
        days: std::slice::from_ref(&outcome.row),
        path: &outcome.path,
    };
    let adjusted = base_adjusted(&stored, document, &run);
    let mut metrics = adjusted.metrics;
    if attached.optimistic {
        metrics.labels.push(OPTIMISTIC_FILLS.to_string());
    }
    let metrics = serde_json::to_value(metrics).map_err(|error| error.to_string())?;
    let sources = Sources {
        days: &adjusted.days,
        trades: &adjusted.trades,
        fills: &outcome.fills,
        events: &outcome.events,
    };
    let seen = plan_of(attached).map(|plan| PlanSeen { plan, run_kind });
    let unknown = unknowns(&sources, seen, &metrics);
    Ok(json!({ "summary": metrics, "unknown": unknown }))
}

pub fn range_of<D: StepDay>(
    attached: &Attached,
    registry: &Registry,
    day: &D,
) -> Result<DayRange, String> {
    let setup = setup_of(attached, registry, None);
    let run = run_of(&setup, attached, day)?;
    let outcome = run.finish(&AtomicBool::new(false));
    outcome
        .map(|outcome| outcome.day_range)
        .map_err(|error| text(&error))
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
        },
        brokerage: plan_of(attached),
        model: attached.model,
        in_run: held.then_some(&attached.settings),
        risk_free_rates: &attached.risk_free_rates,
        prior_range: attached.prior_range,
        expressions,
        market_rows: &attached.market_rows,
        entries_end: None,
    }
}

fn run_of<'a, D: StepDay>(
    setup: &DaySetup<'a>,
    attached: &Attached,
    day: &D,
) -> Result<DayRun<'a, D>, String> {
    let vix = match &attached.vix {
        Some(vix) => VixDay::of(Some(Arc::clone(vix))),
        None => day.own_vix(),
    };
    let dates = Arc::clone(&attached.archived_dates);
    DayRun::open_with_days(setup, day.clone(), vix, Start::DAY, dates).map_err(|error| text(&error))
}

fn fresh_expressions(attached: &Attached) -> Result<Option<ExpressionDay<'_>>, String> {
    let Some(state) = &attached.expressions else {
        return Ok(None);
    };
    let fresh = Expressions::of(&attached.document)?;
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
        if let Some(warm) = &attached.warm {
            D::warm(&mut run, &setup, warm);
        }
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
            closed: Vec::new(),
            fills: Vec::new(),
            events: Vec::new(),
            sent: Sent::default(),
            stop: AtomicBool::new(false),
        })
    }

    pub fn restart(&mut self, second: u64) -> Result<(), String> {
        self.run = Some(Self::opened(self.attached, self.registry, &self.day)?);
        self.sent = Sent::default();
        self.ended = None;
        self.closed.clear();
        self.fills.clear();
        self.events.clear();
        self.step_to(second)?;
        self.fills.clear();
        self.events.clear();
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
        match &self.run {
            Some(run) => Value::Array(run.closed().iter().map(closed).collect()),
            None => json!(self.closed),
        }
    }

    pub fn pnl(&self) -> Value {
        let Some(run) = &self.run else {
            return self.ended_pnl();
        };
        let state = run.state();
        json!({
            "realised_paise": state.realised,
            "unrealised_paise": state.unrealised,
            "charges_paise": state.charges,
            "slippage_paise": state.slippage,
            "slippage_pct_paise": state.pct_slippage,
        })
    }

    fn ended_pnl(&self) -> Value {
        let summary = self.ended.as_ref().map(|ended| &ended["summary"]);
        let value =
            |key: &str| summary.map_or(Value::Null, |summary| summary[key]["value"].clone());
        json!({
            "realised_paise": value("gross_pnl"),
            "unrealised_paise": 0,
            "charges_paise": value("charges"),
            "slippage_paise": value("slippage_measured"),
            "slippage_pct_paise": value("slippage_pct"),
        })
    }

    pub fn finish(&mut self) -> Result<Value, String> {
        if let Some(ended) = &self.ended {
            return Ok(ended.clone());
        }
        let run = self.run.take().ok_or("the day has already ended")?;
        let outcome = run.finish(&self.stop).map_err(|error| text(&error))?;
        let (fills, events) = self.sent.unsent(&outcome);
        self.fills.extend(fills);
        self.events.extend(events);
        self.closed = outcome.trades.iter().map(closed).collect();
        let ended = ended_of(self.attached, &outcome)?;
        self.ended = Some(ended.clone());
        Ok(ended)
    }
}
