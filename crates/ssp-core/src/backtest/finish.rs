use super::carry::Holding;
use super::day::{DayOutcome, DayRun};
use super::input::{RowsUsed, RunError};
use crate::results::daily::{DailyRow, DataSource, DayStatus};
use crate::results::equity::EquityPoint;
use crate::results::settings::DayOfWeek;
use crate::spec::document::StrategyType;
use crate::spec::strategy::Moment;
use crate::view::Holds;
use std::sync::atomic::AtomicBool;

impl<'a, D: Holds + Clone> DayRun<'a, D> {
    pub fn finish(self, stop: &AtomicBool) -> Result<DayOutcome, RunError> {
        self.finish_session(stop, true).map(|(outcome, _)| outcome)
    }

    pub(super) fn finish_session(
        mut self,
        stop: &AtomicBool,
        final_day: bool,
    ) -> Result<(DayOutcome, Option<Holding<'a>>), RunError> {
        self.step_to(u64::MAX, stop)?;
        let lot_rows = self.strategy.lot_rows();
        let document = self.strategy.rules_document();
        let spot_open = super::matrix::spot(&self.day, document, self.window.open, true);
        let spot_close = super::matrix::spot(&self.day, document, self.window.close, false);
        let captured = super::matrix::captured(&self.day, document, self.window);
        let uncovered = super::candle::uncovered(&self.day, self.window);
        let drawn = self.drawn.unwrap_or_default();
        let drawn = drawn.resumed(self.sim.day_base());
        let DayRun {
            day,
            vix,
            window,
            dte,
            session_dte,
            lot,
            mut view,
            mut sim,
            mut strategy,
            mut curve,
            opening,
            ..
        } = self;
        let date = day.date();
        let vix_open = opening.and_then(|(_, vix)| vix);
        let last = Moment {
            second: window.end,
            realised: None,
            vix: None,
            vix_open,
            vix_second: None,
        };
        let mut lost_days = Vec::new();
        let (outcome, result, held, exposed) =
            if strategy.rules_document().strategy_type == StrategyType::Intraday {
                (
                    strategy.finish(&mut view, &mut sim, last),
                    sim.close_day(),
                    None,
                    false,
                )
            } else {
                let mut outcome = strategy.end_session(&mut view, &mut sim, last);
                view.advance(window.close);
                strategy.keep_closing_bars(&mut view, &sim);
                let mark = sim.mark(&view, window.close);
                let realised = mark.realised.and_then(|now| drawn.before.checked_add(now));
                if let (Some(realised), Some(unrealised)) = (realised, mark.unrealised)
                    && let Some(equity) = realised.checked_add(unrealised)
                {
                    curve.push(
                        EquityPoint {
                            ts: (window.close * 1000) as i64,
                            date,
                            realised,
                            unrealised,
                            equity,
                            open_positions: mark.open_positions,
                        },
                        false,
                    );
                }
                let (result, mut book, marked, exposed) = sim.carry_day(window.close, final_day);
                let ended = book.take_ended();
                let missed = strategy.missed_while_held(&ended.unfilled);
                outcome
                    .events
                    .extend(missed.filter(|_| outcome.filtered_by.is_none()));
                let drawn = match ended.lost_days.contains(&date) {
                    true => drawn,
                    false => drawn.ended(ended.equity),
                };
                lost_days = ended.lost_days;
                (
                    outcome,
                    result,
                    Some(Holding {
                        book,
                        strategy,
                        marked,
                        drawn,
                    }),
                    exposed,
                )
            };
        let totals = &result.totals;
        let status = match (outcome.filtered_by, totals.trades, exposed) {
            (Some(_), _, false) => DayStatus::Filtered,
            (None, 0, false) => DayStatus::NoTrade,
            _ => DayStatus::Traded,
        };
        let row = DailyRow {
            date,
            status,
            trades: totals.trades,
            gross_pnl: totals.gross_pnl,
            spread_slippage: totals.spread_slippage,
            charges: totals.charges,
            net_pnl: totals.net_pnl,
            max_open_profit: totals.max_open_profit,
            max_open_loss: totals.max_open_loss,
            max_profit_ts: totals.max_profit_ts,
            max_loss_ts: totals.max_loss_ts,
            dte_nearest: dte,
            weekday: DayOfWeek::of(date),
            first_entry_ts: totals.first_entry_ts,
            vix_open,
            vix_entry: outcome.vix_entry,
            vix_close: vix.last_before(window.close),
            regime_labels: outcome.regime_labels.clone(),
            spot_open,
            spot_close,
            gaps: uncovered.unwrap_or_else(|| {
                i32::try_from(window.end.saturating_sub(window.start)).unwrap_or(i32::MAX)
                    - captured as i32
            }),
            data_source: Some(match (day.walked(), day.is_from_store()) {
                (Some(_), _) => DataSource::Candles,
                (None, true) => DataSource::Store,
                (None, false) => DataSource::Archive,
            }),
        };
        let row = match lost_days.contains(&date) {
            true => row.lost(),
            false => row,
        };
        let mut rows = RowsUsed::default();
        match window.special {
            true => rows.special_sessions.insert(window.session),
            false => rows.sessions.insert(window.session),
        };
        rows.charges.extend(totals.charge_rows.iter().copied());
        rows.brokerage.extend(totals.brokerage_rows.iter().copied());
        let brokerage_orders = totals.brokerage_orders.clone();
        rows.freeze_quantities.extend(
            brokerage_orders
                .values()
                .filter_map(|slicing| slicing.freeze.map(|freeze| freeze.row)),
        );
        if let Some(lot) = lot.filter(|_| !result.fills.is_empty()) {
            rows.lot_sizes.insert(lot.row);
        }
        for fill in &result.fills {
            rows.lot_sizes.extend(lot_rows.get(&fill.leg));
        }
        rows.risk_free_rates.extend(outcome.risk_free_rate);
        let unverified_rates = totals.unverified_rates;
        let unknown_charges = totals
            .unknown_charges
            .iter()
            .map(|name| name.to_string())
            .collect();
        let mut events = result.events;
        events.extend(outcome.events);
        events.sort_by_key(|event| event.ts);
        let (equity, path) = curve.finish();
        Ok((
            DayOutcome {
                row,
                fills: result.fills,
                trades: result.trades,
                events,
                equity,
                path,
                rows,
                unverified_rates,
                unknown_charges,
                day_range: outcome.day_range,
                floors: result.floors,
                entry_ivs: result.entry_ivs,
                brokerage_orders,
                session_dte,
                lost_days,
            },
            held,
        ))
    }
}
