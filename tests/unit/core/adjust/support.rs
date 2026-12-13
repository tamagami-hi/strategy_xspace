use crate::adjust::slippage::OnCandles;
use crate::adjust::view::Run;
use crate::costs::support::tables;
use crate::exchange::Exchange;
use crate::metrics::positions::Books;
use crate::results::daily::{DailyRow, DataSource, DayStatus};
use crate::results::fills::{FillReason, Side};
use crate::results::settings::DayOfWeek;
use crate::results::view::StrategyVersion;
use crate::sim::book::Sim;
use crate::sim::day::Day;
use crate::sim::fill::Model;
use crate::sim::order::Context;
use crate::sim::support::{CE, Script, order};
use crate::tables::InstrumentKind;
use std::collections::BTreeMap;
use time::Date;

pub const SECOND_0: u64 = 1_793_158_200;

pub fn simulated(date: Date, open: u64, exit_ask: i64) -> Day {
    numbered(date, open, exit_ask, 1, 1)
}

pub fn numbered(date: Date, open: u64, exit_ask: i64, first_fill: u32, first_trade: u32) -> Day {
    let mut script = Script::default();
    script.quote(CE, open, 10_170, 10_150, 10_190);
    script.quote(CE, open + 1, 10_160, 10_140, 10_180);
    script.quote(CE, open + 10, exit_ask - 30, exit_ask - 50, exit_ask - 10);
    script.quote(CE, open + 11, exit_ask - 20, exit_ask - 40, exit_ask);
    let context = Context {
        date,
        exchange: Exchange::Nse,
        close_second: open + 1_000,
        tables: tables(true),
        model: Model::NEXT_TOUCH,
    };
    let mut sim = Sim::new(context, "NIFTY", first_fill, first_trade);
    script.at_now(open);
    sim.decide(&script, open, order(CE, 0, Side::Sell, FillReason::Entry))
        .unwrap();
    script.at_now(open + 1);
    sim.fill_pending(&script, open + 1);
    script.at_now(open + 10);
    sim.exit(&script, open + 10, 0, FillReason::StopLoss)
        .unwrap();
    script.at_now(open + 11);
    sim.fill_pending(&script, open + 11);
    sim.close_day()
}

pub fn daily(
    date: Date,
    day: &Day,
    dte: Option<i16>,
    vix_open: Option<i64>,
    vix_entry: Option<i64>,
) -> DailyRow {
    let totals = &day.totals;
    DailyRow {
        date,
        status: if totals.trades > 0 {
            DayStatus::Traded
        } else {
            DayStatus::NoTrade
        },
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
        vix_entry,
        vix_close: None,
        regime_labels: BTreeMap::new(),
        spot_open: None,
        spot_close: None,
        gaps: 0,
        data_source: Some(DataSource::Archive),
    }
}

pub fn gap(date: Date) -> DailyRow {
    DailyRow {
        date,
        status: DayStatus::NoData,
        trades: 0,
        gross_pnl: None,
        spread_slippage: None,
        charges: None,
        net_pnl: None,
        max_open_profit: 0,
        max_open_loss: 0,
        max_profit_ts: None,
        max_loss_ts: None,
        dte_nearest: None,
        weekday: DayOfWeek::of(date),
        first_entry_ts: None,
        vix_open: None,
        vix_entry: None,
        vix_close: None,
        regime_labels: BTreeMap::new(),
        spot_open: None,
        spot_close: None,
        gaps: 0,
        data_source: None,
    }
}

pub fn run(plan: bool) -> Run<'static> {
    Run {
        exchange: Exchange::Nse,
        charged_elsewhere: Default::default(),
        kind: InstrumentKind::IndexOption,
        tables: tables(plan),
        unverified_rates: false,
        capital_paise: Some(50_000_000),
        benchmark_sharpe: None,
        risk_free_rates: Vec::new(),
        strategy: StrategyVersion {
            strategy_id: "s1".to_string(),
            version: 1,
        },
        intraday: true,
        books: Books::one(),
        special_days: Default::default(),
        on_candles: OnCandles::Never,
        floors: crate::results::floors::SaleFloors::default(),
    }
}
