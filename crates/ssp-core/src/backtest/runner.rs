use super::candle_fills::{FillMarks, day_candles};
use super::carry::Holding;
use super::daily::seed_day;
use super::day::{CycleOutcome, DayRun, DaySetup, Start};
use super::days::{Keep, Simulated, annualised_on};
use super::expressions::{Warm, WarmStart, warm_begin, warm_end, warm_take};
use super::input::{LeftOut, RunError, RunInput};
use super::left_out::{CycleDay, CycleDays};
use super::prior::Past;
use super::record::TRIAL_EVENT_KINDS;
use super::source_switch::{SourceSwitch, restarted};
use super::spill::{DayRows, RowSpill};
use super::splits::{Night, Splits, crossing};
use super::unmarked::Bridged;
use super::vix::VixDay;
use super::warm::Warms;
use crate::calendar::days::IndexDay;
use crate::candles::daily::DailyView;
use crate::clock::sources::SourceDays;
use crate::costs::ticks::SaleTicks;
use crate::market_table::minutes::MinuteRow;
use crate::market_table::rows::MarketRow;
use crate::results::daily::{DailyRow, DataSource, DayStatus};
use crate::results::events::Event;
use crate::results::settings::Settings;
use crate::sim::fill::Model;
use crate::spec::breakout::{DayRange, prior_dates, prior_range};
use crate::spec::document::{Document, DteBasis, StrategyType};
use crate::spec::expressions::{ExpressionDay, Expressions};
use crate::tables::RiskFreeRateRow;
use crate::view::wave_pricing::WavePricing;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use time::Date;

pub(super) struct Today<'a> {
    setup: DaySetup<'a>,
    run: DayRun<'a, Arc<SourceDays>>,
    warm: Option<WarmStart>,
}

pub(super) struct Runner<'a> {
    pub(super) input: &'a RunInput<'a>,
    pub(super) document: &'a Document,
    pub(super) in_run: Option<&'a Settings>,
    pub(super) risk_free_rates: &'a [RiskFreeRateRow],
    pub(super) keep: Keep,
    pub(super) out: Simulated,
    pub(super) realised_before: Option<i64>,
    pub(super) held: Option<Holding<'a>>,
    pub(super) cycle_from: Option<u32>,
    pub(super) cycle_days: Vec<CycleDay>,
    pub(super) waiting: Vec<Bridged>,
    pub(super) archived_dates: Arc<BTreeSet<Date>>,
    pub(super) past: Past,
    pub(super) expressions: Option<ExpressionDay<'a>>,
    pub(super) market_rows: &'a [MarketRow],
    pub(super) minute_rows: &'a [MinuteRow],
    pub(super) warm: Option<Warm<'a>>,
    pub(super) warmed: bool,
    pub(super) fresh: Option<Expressions>,
    pub(super) switch: Option<SourceSwitch>,
    pub(super) entries_end: Option<u64>,
    pub(super) pricing: Option<&'a WavePricing>,
    pub(super) ticks: Option<&'a SaleTicks>,
    pub(super) model: Model,
    pub(super) today: Option<Today<'a>>,
    pub(super) daily: Option<DailyView<'a>>,
    pub(super) spill: Option<RowSpill>,
    pub(super) marks: FillMarks,
    pub(super) splits: &'a Splits,
    pub(super) last: Option<LastDay>,
    pub(super) split_met: Option<Date>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct LastDay {
    date: Date,
    close: Option<i64>,
    on_candles: bool,
}

impl<'a> Runner<'a> {
    fn with_state(&self, act: impl FnOnce(&mut Expressions)) {
        if let Some(day) = self.expressions {
            act(&mut day
                .state
                .lock()
                .unwrap_or_else(|poison| poison.into_inner()));
        }
    }

    pub(super) fn note_named_vix(&self, named: &[(String, VixDay)]) {
        self.with_state(|state| state.set_named_vix(named.to_vec()));
    }

    pub(super) fn window(&self, first: Date) -> Vec<Date> {
        prior_dates(self.document, &self.archived_dates, first)
    }

    pub(super) fn window_setup(&self) -> Result<DaySetup<'a>, RunError> {
        self.setup(None, None)
    }

    pub(super) fn left_out(&mut self, out: LeftOut, day: Option<IndexDay>, final_day: bool) {
        let date = out.date;
        self.past.ranges.push(None);
        self.warmed = false;
        let on_candles = self.switch.as_ref().and_then(|switch| switch.last);
        let fresh = self.fresh_of(on_candles == Some(true));
        self.with_state(|state| *state = fresh.unwrap_or_default());
        if let Some(mut held) = self.held.take() {
            let gap = held.gap(date);
            self.note_events([gap]);
            if final_day {
                let (trades, events) = held.end_gap(
                    super::matrix::name(self.document),
                    date,
                    self.trades_so_far() + 1,
                );
                self.out.trades.extend(trades);
                self.note_events(events);
            }
            self.held = Some(held);
        }
        let status = DayStatus::from_name(&out.status).unwrap_or(DayStatus::NoData);
        let dte = day.and_then(|day| day.dte());
        let dte = dte.and_then(|days| i16::try_from(days).ok());
        self.out.days.push(DailyRow::left_out(date, status, dte));
        self.out.left_out.push(out);
    }

    fn fresh_of(&self, on_candles: bool) -> Option<Expressions> {
        match (&self.switch, on_candles) {
            (Some(switch), true) => switch.candles.clone(),
            _ => self.fresh.clone(),
        }
    }

    pub(super) fn walk_on(&mut self, date: Date, on_candles: bool) {
        let Some(switch) = self.switch.as_mut() else {
            return;
        };
        let was = switch.last.replace(on_candles);
        if was == Some(on_candles) {
            return;
        }
        let remembers = switch.remembers;
        self.warmed = false;
        let fresh = self.fresh_of(on_candles);
        self.with_state(|state| *state = fresh.unwrap_or_default());
        if let (Some(was), true) = (was, remembers) {
            self.note_events([restarted(date, was, on_candles)]);
        }
    }

    fn cross_split(&mut self, day: &Arc<SourceDays>) {
        let Some(last) = self.last else {
            return;
        };
        let date = day.date();
        let stepped = last.on_candles || day.walked().is_some();
        let open = stepped.then(|| super::matrix::spot(day, self.document, 0, true));
        let night = Night {
            from: last.date,
            to: date,
            prices: last.close.zip(open.flatten()),
        };
        let Some(split) = self.splits.crossed(night, self.split_met) else {
            return;
        };
        self.split_met = Some(split.first_day);
        let on_candles = self.switch.as_ref().and_then(|switch| switch.last);
        let fresh = self.fresh_of(on_candles == Some(true));
        self.with_state(|state| *state = fresh.unwrap_or_default());
        self.warmed = false;
        self.past.ranges.fill(None);
        if let Some(held) = &mut self.held {
            held.book.cross(split);
        }
        self.note_events([crossing(split, date)]);
    }

    fn is_intraday(&self) -> bool {
        self.document.strategy_type == StrategyType::Intraday
    }

    pub(super) fn open(&mut self, day: Arc<SourceDays>, vix: VixDay) -> Result<(), RunError> {
        self.cross_split(&day);
        let date = day.date();
        let sessions_per_year = annualised_on(self.input, self.document, date);
        let expressions = self.expressions.map(|expressions| ExpressionDay {
            sessions_per_year,
            ..expressions
        });
        let prior = prior_range(self.document, &self.past.ranges);
        let setup = self.setup(expressions, prior)?;
        let start = Start {
            first_fill: self.fills_so_far() + 1,
            first_trade: self.trades_so_far() + 1,
            realised_before: self.realised_before,
        };
        let mut run = DayRun::open_carried(
            &setup,
            day,
            vix,
            start,
            Arc::clone(&self.archived_dates),
            self.held.take(),
        )?;
        run.note_refused(&self.past.refused_within(&self.window(date)));
        if let Some(daily) = self.daily {
            seed_day(&mut run, daily);
        }
        let warm = match (self.warmed, self.warm) {
            (false, Some(warm)) if self.warms_today() => {
                warm_begin(&mut run, warm.dates, &self.archived_dates)
            }
            _ => None,
        };
        self.warmed = true;
        self.today = Some(Today { setup, run, warm });
        Ok(())
    }

    fn fills_so_far(&self) -> u32 {
        let spilled = self.spill.as_ref().map_or(0, |spill| spill.written().0);
        spilled + self.out.fills.len() as u32
    }

    fn trades_so_far(&self) -> u32 {
        let spilled = self.spill.as_ref().map_or(0, |spill| spill.written().1);
        spilled + self.out.trades.len() as u32
    }

    pub(super) fn spill_day(&mut self) -> Result<(), RunError> {
        match &mut self.spill {
            Some(spill) => spill.append(DayRows::taken(&mut self.out)),
            None => Ok(()),
        }
    }

    pub(super) fn note_events(&mut self, events: impl IntoIterator<Item = Event>) {
        let run_files = self.keep.run_files;
        let kept = events
            .into_iter()
            .filter(|event| run_files || TRIAL_EVENT_KINDS.contains(&event.kind.as_str()));
        self.out.events.extend(kept);
    }

    pub(super) fn warms_today(&self) -> bool {
        let on_candles = self.switch.as_ref().and_then(|switch| switch.last) == Some(true);
        !self.warmed && self.warm.is_some() && !on_candles
    }

    pub(super) fn close(&mut self, stop: &AtomicBool, final_day: bool) -> Result<(), RunError> {
        let Some(Today { mut run, warm, .. }) = self.today.take() else {
            return Ok(());
        };
        if let Some(warm) = warm {
            let ended = warm_end(&mut run, warm);
            self.note_events(ended);
        }
        let day = Arc::clone(&run.day);
        let date = day.date();
        let (outcome, held) = run.finish_session(stop, final_day)?;
        if self.switch.is_some() || day.candle_cells().is_some() {
            self.marks.extend(&outcome.events);
        }
        let on_candles = outcome.row.data_source == Some(DataSource::Candles);
        self.last = Some(LastDay {
            date,
            close: outcome.row.spot_close,
            on_candles,
        });
        if let (true, Some(cells), Some(walked)) = (on_candles, day.candle_cells(), day.walked()) {
            let found = day_candles((cells, walked), &outcome.fills, &self.marks);
            self.out.candle_fills.extend(found);
        }
        if let Some(scale) = day.share_scale() {
            self.out.share_scales.insert(date, scale.traded);
        }
        drop(day);
        self.note_named_vix(&[]);
        self.held = held;
        self.past.ranges.push(outcome.day_range);
        let rows = &mut self.out.rows;
        rows.sessions.extend(outcome.rows.sessions);
        rows.charges.extend(outcome.rows.charges);
        rows.brokerage.extend(outcome.rows.brokerage);
        rows.lot_sizes.extend(outcome.rows.lot_sizes);
        rows.risk_free_rates.extend(outcome.rows.risk_free_rates);
        if !outcome.rows.special_sessions.is_empty() {
            self.out.special_days.insert(outcome.row.date);
        }
        if self.document.dte_basis() == DteBasis::Session {
            let session = self.out.session_dte.get_or_insert_default();
            session.insert(outcome.row.date, outcome.session_dte);
        }
        rows.special_sessions.extend(outcome.rows.special_sessions);
        rows.freeze_quantities
            .extend(outcome.rows.freeze_quantities);
        self.out.unverified_rates |= outcome.unverified_rates;
        self.out.unknown_charges.extend(outcome.unknown_charges);
        if outcome.row.gross_pnl.is_some() || !self.is_intraday() {
            self.realised_before = self
                .realised_before
                .zip(outcome.row.gross_pnl)
                .and_then(|(sum, day)| sum.checked_add(day));
            self.out.path.extend(outcome.path);
            if self.keep.equity {
                self.out.equity.extend(outcome.equity);
            }
        }
        let mut cycle = outcome.cycle;
        let row = self.bridge(outcome.row, cycle.as_mut());
        self.out.days.push(row);
        if let Some(cycle) = cycle {
            self.settle_bridges(&cycle);
            self.follow_cycle(date, cycle);
        }
        self.note_events(outcome.events);
        self.out.fills.extend(outcome.fills);
        self.out.floors.extend(outcome.floors);
        if self.keep.run_files {
            self.out.brokerage_orders.extend(outcome.brokerage_orders);
            self.out.entry_ivs.extend(outcome.entry_ivs);
        }
        self.out.trades.extend(outcome.trades);
        Ok(())
    }

    fn follow_cycle(&mut self, date: Date, today: CycleOutcome) {
        if let Some(cycle) = today.left_out {
            let days = std::mem::take(&mut self.cycle_days);
            self.out.note_left_out(CycleDays { cycle, days });
        }
        if self.cycle_from.replace(today.cycle.first_fill) != Some(today.cycle.first_fill) {
            self.cycle_days.clear();
        }
        if today.held {
            let without = today.without.map(|without| without.row);
            self.cycle_days.push(CycleDay { date, without });
        }
        if today.cycle.spoiled {
            let days = self.cycle_days.clone();
            let cycle = today.cycle;
            self.out.note_left_out(CycleDays { cycle, days });
        }
    }

    fn setup(
        &self,
        expressions: Option<ExpressionDay<'a>>,
        prior_range: DayRange,
    ) -> Result<DaySetup<'a>, RunError> {
        let input = self.input;
        Ok(DaySetup {
            document: self.document,
            tables: input.tables,
            brokerage: input.brokerage,
            model: self.model,
            in_run: self.in_run,
            risk_free_rates: self.risk_free_rates,
            prior_range,
            expressions,
            market_rows: self.market_rows,
            minute_rows: self.minute_rows,
            entries_end: self.entries_end,
            pricing: self.pricing,
            ticks: self.ticks,
        })
    }
}

impl Warms<SourceDays> for Runner<'_> {
    fn short(&self) -> bool {
        let warm = self.today.as_ref().and_then(|today| today.warm.as_ref());
        warm.is_some_and(WarmStart::is_short)
    }

    fn take(&mut self, date: Date, opened: &Result<Arc<SourceDays>, String>) {
        if let Some(Today {
            setup,
            run,
            warm: Some(warm),
        }) = &mut self.today
        {
            warm_take(run, setup, warm, date, opened.clone());
        }
    }
}
